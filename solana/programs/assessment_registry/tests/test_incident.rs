mod common;

use {
    anchor_lang::{AccountDeserialize, prelude::Pubkey},
    assessment_registry as reg,
    common::*,
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
    std::{env, io::Write, process::Command, thread, time::Duration},
};

const HASH_1: [u8; 32] = [0x11; 32];
const HASH_2: [u8; 32] = [0x22; 32];
const HASH_3: [u8; 32] = [0x33; 32];

fn fetch_registry(svm: &litesvm::LiteSVM) -> reg::Registry {
    let acc = svm.get_account(&registry_pda().0).expect("registry missing");
    let mut slice: &[u8] = &acc.data;
    reg::Registry::try_deserialize(&mut slice).unwrap()
}

fn fetch_publisher(svm: &litesvm::LiteSVM, authority: &Pubkey) -> reg::Publisher {
    let acc = svm
        .get_account(&publisher_pda(authority).0)
        .expect("publisher missing");
    let mut slice: &[u8] = &acc.data;
    reg::Publisher::try_deserialize(&mut slice).unwrap()
}

fn fetch_subject(svm: &litesvm::LiteSVM, chain_id: u64, token: &Pubkey) -> reg::Subject {
    let acc = svm
        .get_account(&subject_pda(chain_id, token).0)
        .expect("subject missing");
    let mut slice: &[u8] = &acc.data;
    reg::Subject::try_deserialize(&mut slice).unwrap()
}

fn fetch_assessment(svm: &litesvm::LiteSVM, subject: &Pubkey, index: u32) -> reg::Assessment {
    let acc = svm
        .get_account(&assessment_pda(subject, index).0)
        .expect("assessment missing");
    let mut slice: &[u8] = &acc.data;
    reg::Assessment::try_deserialize(&mut slice).unwrap()
}

#[test]
fn test_incident_publisher_key_compromise_litesvm() {
    let payer = Keypair::new();
    let admin = Keypair::new();
    let pub_a = Keypair::new();
    let pub_b = Keypair::new();
    let token1 = Pubkey::new_unique();
    let token2 = Pubkey::new_unique();
    let chain_id = LOCAL_CHAIN_ID;

    let mut svm = new_svm_with_upgradeable_program(Some(admin.pubkey()));
    svm.airdrop(&payer.pubkey(), 20_000_000_000).unwrap();
    svm.airdrop(&admin.pubkey(), 5_000_000_000).unwrap();
    svm.airdrop(&pub_a.pubkey(), 5_000_000_000).unwrap();
    svm.airdrop(&pub_b.pubkey(), 5_000_000_000).unwrap();

    // Advance slot so observed_slot <= current_slot
    svm.warp_to_slot(10_000);

    // Setup: initialize, add publisher A, register both token subjects
    let prog_data = program_data_pda(&reg::id());
    send_tx(
        &mut svm,
        &[ix_initialize(
            payer.pubkey(),
            admin.pubkey(),
            prog_data,
            admin.pubkey(),
            chain_id,
        )],
        &payer,
        &[&payer, &admin],
    )
    .unwrap();
    send_tx(
        &mut svm,
        &[ix_add_publisher(payer.pubkey(), admin.pubkey(), pub_a.pubkey())],
        &payer,
        &[&payer, &admin],
    )
    .unwrap();
    send_tx(
        &mut svm,
        &[ix_register_subject(
            payer.pubkey(),
            pub_a.pubkey(),
            chain_id,
            token1,
        )],
        &payer,
        &[&payer, &pub_a],
    )
    .unwrap();
    send_tx(
        &mut svm,
        &[ix_register_subject(
            payer.pubkey(),
            pub_a.pubkey(),
            chain_id,
            token2,
        )],
        &payer,
        &[&payer, &pub_a],
    )
    .unwrap();

    let (subj1, _) = subject_pda(chain_id, &token1);
    let (subj2, _) = subject_pda(chain_id, &token2);

    // --- Incident phase: compromised publisher A publishes 3 fake assessments across 2 tokens ---
    send_tx(
        &mut svm,
        &[ix_publish(
            payer.pubkey(),
            pub_a.pubkey(),
            chain_id,
            token1,
            0,
            HASH_1,
            1,
            1,
            9_900,
        )],
        &payer,
        &[&payer, &pub_a],
    )
    .unwrap();
    send_tx(
        &mut svm,
        &[ix_publish(
            payer.pubkey(),
            pub_a.pubkey(),
            chain_id,
            token1,
            1,
            HASH_2,
            1,
            1,
            9_910,
        )],
        &payer,
        &[&payer, &pub_a],
    )
    .unwrap();
    send_tx(
        &mut svm,
        &[ix_publish(
            payer.pubkey(),
            pub_a.pubkey(),
            chain_id,
            token2,
            0,
            HASH_3,
            1,
            1,
            9_920,
        )],
        &payer,
        &[&payer, &pub_a],
    )
    .unwrap();

    // Postconditions after malicious publishes
    assert_eq!(fetch_subject(&svm, chain_id, &token1).count, 2);
    assert_eq!(fetch_subject(&svm, chain_id, &token2).count, 1);
    let a0 = fetch_assessment(&svm, &subj1, 0);
    assert_eq!(a0.publisher, pub_a.pubkey());
    assert_eq!(a0.report_hash, HASH_1);
    assert_eq!(a0.revoke_reason, 0);
    let a1 = fetch_assessment(&svm, &subj1, 1);
    assert_eq!(a1.publisher, pub_a.pubkey());
    assert_eq!(a1.report_hash, HASH_2);
    assert_eq!(a1.revoke_reason, 0);
    let a2 = fetch_assessment(&svm, &subj2, 0);
    assert_eq!(a2.publisher, pub_a.pubkey());
    assert_eq!(a2.report_hash, HASH_3);
    assert_eq!(a2.revoke_reason, 0);

    // --- Response phase (10 transactions: pause -> last re-publish) ---

    // Tx 1: admin pauses registry
    send_tx(&mut svm, &[ix_pause(admin.pubkey())], &payer, &[&payer, &admin]).unwrap();
    assert!(fetch_registry(&svm).paused);
    // Compromised publisher A cannot publish while paused
    let blocked = send_tx(
        &mut svm,
        &[ix_publish(
            payer.pubkey(),
            pub_a.pubkey(),
            chain_id,
            token2,
            1,
            [0x99; 32],
            1,
            1,
            9_925,
        )],
        &payer,
        &[&payer, &pub_a],
    );
    assert!(blocked.is_err(), "publish by A must fail while paused");

    // Tx 2: admin removes compromised publisher A while paused
    send_tx(
        &mut svm,
        &[ix_remove_publisher(admin.pubkey(), pub_a.pubkey())],
        &payer,
        &[&payer, &admin],
    )
    .unwrap();
    assert!(!fetch_publisher(&svm, &pub_a.pubkey()).active);

    // Tx 3-5: admin revokes all 3 fraudulent records while paused with reason 3
    send_tx(
        &mut svm,
        &[ix_revoke(admin.pubkey(), None, chain_id, token1, 0, 3)],
        &payer,
        &[&payer, &admin],
    )
    .unwrap();
    send_tx(
        &mut svm,
        &[ix_revoke(admin.pubkey(), None, chain_id, token1, 1, 3)],
        &payer,
        &[&payer, &admin],
    )
    .unwrap();
    send_tx(
        &mut svm,
        &[ix_revoke(admin.pubkey(), None, chain_id, token2, 0, 3)],
        &payer,
        &[&payer, &admin],
    )
    .unwrap();

    // Postconditions after revocations
    let r0 = fetch_assessment(&svm, &subj1, 0);
    let r1 = fetch_assessment(&svm, &subj1, 1);
    let r2 = fetch_assessment(&svm, &subj2, 0);
    assert_eq!(r0.revoke_reason, 3);
    assert_eq!(r0.report_hash, HASH_1);
    assert_eq!(r0.publisher, pub_a.pubkey());
    assert_eq!(r1.revoke_reason, 3);
    assert_eq!(r1.report_hash, HASH_2);
    assert_eq!(r1.publisher, pub_a.pubkey());
    assert_eq!(r2.revoke_reason, 3);
    assert_eq!(r2.report_hash, HASH_3);
    assert_eq!(r2.publisher, pub_a.pubkey());
    assert_eq!(fetch_subject(&svm, chain_id, &token1).count, 2);
    assert_eq!(fetch_subject(&svm, chain_id, &token2).count, 1);

    // Tx 6: admin adds clean publisher B while paused
    send_tx(
        &mut svm,
        &[ix_add_publisher(payer.pubkey(), admin.pubkey(), pub_b.pubkey())],
        &payer,
        &[&payer, &admin],
    )
    .unwrap();
    assert!(fetch_publisher(&svm, &pub_b.pubkey()).active);

    // Tx 7: admin unpauses registry
    send_tx(
        &mut svm,
        &[ix_unpause(admin.pubkey())],
        &payer,
        &[&payer, &admin],
    )
    .unwrap();
    assert!(!fetch_registry(&svm).paused);

    // Removed publisher A still cannot publish after unpause
    let still_blocked = send_tx(
        &mut svm,
        &[ix_publish(
            payer.pubkey(),
            pub_a.pubkey(),
            chain_id,
            token2,
            1,
            [0x88; 32],
            1,
            1,
            9_930,
        )],
        &payer,
        &[&payer, &pub_a],
    );
    assert!(still_blocked.is_err(), "removed publisher A must stay blocked");

    // Tx 8-10: clean publisher B republishes records with the same report hashes
    send_tx(
        &mut svm,
        &[ix_publish(
            payer.pubkey(),
            pub_b.pubkey(),
            chain_id,
            token1,
            2,
            HASH_1,
            3,
            1,
            9_950,
        )],
        &payer,
        &[&payer, &pub_b],
    )
    .unwrap();
    send_tx(
        &mut svm,
        &[ix_publish(
            payer.pubkey(),
            pub_b.pubkey(),
            chain_id,
            token1,
            3,
            HASH_2,
            4,
            1,
            9_960,
        )],
        &payer,
        &[&payer, &pub_b],
    )
    .unwrap();
    send_tx(
        &mut svm,
        &[ix_publish(
            payer.pubkey(),
            pub_b.pubkey(),
            chain_id,
            token2,
            1,
            HASH_3,
            2,
            1,
            9_970,
        )],
        &payer,
        &[&payer, &pub_b],
    )
    .unwrap();

    // Final postconditions
    assert_eq!(fetch_subject(&svm, chain_id, &token1).count, 4);
    assert_eq!(fetch_subject(&svm, chain_id, &token2).count, 2);

    let n0 = fetch_assessment(&svm, &subj1, 2);
    let n1 = fetch_assessment(&svm, &subj1, 3);
    let n2 = fetch_assessment(&svm, &subj2, 1);
    assert_eq!(n0.publisher, pub_b.pubkey());
    assert_eq!(n0.report_hash, HASH_1);
    assert_eq!(n0.risk_level, 3);
    assert_eq!(n0.revoke_reason, 0);
    assert_eq!(n1.publisher, pub_b.pubkey());
    assert_eq!(n1.report_hash, HASH_2);
    assert_eq!(n1.risk_level, 4);
    assert_eq!(n1.revoke_reason, 0);
    assert_eq!(n2.publisher, pub_b.pubkey());
    assert_eq!(n2.report_hash, HASH_3);
    assert_eq!(n2.risk_level, 2);
    assert_eq!(n2.revoke_reason, 0);
    // Old revoked records still preserved
    assert_eq!(fetch_assessment(&svm, &subj1, 0).revoke_reason, 3);
    assert_eq!(fetch_assessment(&svm, &subj1, 1).revoke_reason, 3);
    assert_eq!(fetch_assessment(&svm, &subj2, 0).revoke_reason, 3);
}

// --- Live Surfpool runner for slot-span measurement ---

fn b64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}

fn b64_decode(s: &str) -> Vec<u8> {
    fn val(c: u8) -> u8 {
        match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => 0,
        }
    }
    let bytes: Vec<u8> = s.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let mut out = Vec::new();
    for chunk in bytes.chunks(4) {
        if chunk.len() < 4 { break; }
        let n = ((val(chunk[0]) as u32) << 18)
            | ((val(chunk[1]) as u32) << 12)
            | ((val(chunk[2]) as u32) << 6)
            | (val(chunk[3]) as u32);
        out.push(((n >> 16) & 0xff) as u8);
        if chunk[2] != b'=' { out.push(((n >> 8) & 0xff) as u8); }
        if chunk[3] != b'=' { out.push((n & 0xff) as u8); }
    }
    out
}

fn rpc_call(rpc_url: &str, body: &str) -> String {
    let out = Command::new("curl")
        .args(["-sSf", "-X", "POST", rpc_url, "-H", "Content-Type: application/json", "-d", body])
        .output()
        .expect("curl failed");
    assert!(out.status.success(), "curl failed");
    String::from_utf8(out.stdout).unwrap()
}

fn jq_extract(json: &str, expr: &str) -> String {
    let mut child = Command::new("jq")
        .args(["-r", expr])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("jq failed");
    child.stdin.as_mut().unwrap().write_all(json.as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

fn read_keypair_file(path: &str) -> Keypair {
    let text = std::fs::read_to_string(path).expect("failed to read keypair file");
    let nums: Vec<u8> = text
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .split(',')
        .map(|s| s.trim().parse::<u8>().unwrap())
        .collect();
    Keypair::try_from(nums.as_slice()).expect("invalid keypair bytes")
}

fn rpc_send_and_confirm(
    rpc_url: &str,
    label: &str,
    ix: anchor_lang::solana_program::instruction::Instruction,
    payer: &Keypair,
    signers: &[&Keypair],
) -> (String, u64) {
    let bh_resp = rpc_call(
        rpc_url,
        r#"{"jsonrpc":"2.0","id":1,"method":"getLatestBlockhash","params":[{"commitment":"confirmed"}]}"#,
    );
    let bh_str = jq_extract(&bh_resp, ".result.value.blockhash");
    let bh: solana_message::Hash = bh_str.parse().unwrap();
    let msg = Message::new_with_blockhash(&[ix], Some(&payer.pubkey()), &bh);
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), signers).unwrap();
    let raw = wincode::serialize(&tx).unwrap();
    let b64 = b64_encode(&raw);

    let send_resp = rpc_call(
        rpc_url,
        &format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"sendTransaction","params":["{}",{{"encoding":"base64","preflightCommitment":"confirmed"}}]}}"#,
            b64
        ),
    );
    let sig = jq_extract(&send_resp, ".result");
    assert!(
        sig != "null" && !sig.is_empty(),
        "sendTransaction failed on {}: {}",
        label,
        send_resp
    );

    for _ in 0..40 {
        let tx_resp = rpc_call(
            rpc_url,
            &format!(
                r#"{{"jsonrpc":"2.0","id":1,"method":"getTransaction","params":["{}",{{"encoding":"json","maxSupportedTransactionVersion":0,"commitment":"confirmed"}}]}}"#,
                sig
            ),
        );
        let slot_str = jq_extract(&tx_resp, ".result.slot // empty");
        if !slot_str.is_empty() {
            let err_str = jq_extract(&tx_resp, ".result.meta.err");
            assert_eq!(err_str, "null", "tx {} failed on-chain: {}", label, tx_resp);
            let slot: u64 = slot_str.parse().unwrap();
            println!("{}|{}|{}", label, sig, slot);
            return (sig, slot);
        }
        thread::sleep(Duration::from_millis(200));
    }
    panic!("timeout confirming {}", label);
}

#[test]
#[ignore]
fn test_incident_publisher_key_compromise_surfpool() {
    let rpc_url = env::var("SOLANA_RPC_URL").unwrap_or_else(|_| "http://127.0.0.1:18899".to_string());
    let wallet_path = env::var("SOLANA_WALLET_PATH")
        .unwrap_or_else(|_| format!("{}/.config/solana/id.json", env::var("HOME").unwrap()));
    let admin = read_keypair_file(&wallet_path);
    let pub_a = Keypair::new();
    let pub_b = Keypair::new();
    let token1 = Pubkey::new_unique();
    let token2 = Pubkey::new_unique();
    let chain_id = LOCAL_CHAIN_ID;

    // Setup: add publisher A, register subjects for token1 and token2
    rpc_send_and_confirm(
        &rpc_url,
        "setup_add_pubA",
        ix_add_publisher(admin.pubkey(), admin.pubkey(), pub_a.pubkey()),
        &admin,
        &[&admin],
    );
    rpc_send_and_confirm(
        &rpc_url,
        "setup_reg_t1",
        ix_register_subject(admin.pubkey(), pub_a.pubkey(), chain_id, token1),
        &admin,
        &[&admin, &pub_a],
    );
    let (_, slot_setup) = rpc_send_and_confirm(
        &rpc_url,
        "setup_reg_t2",
        ix_register_subject(admin.pubkey(), pub_a.pubkey(), chain_id, token2),
        &admin,
        &[&admin, &pub_a],
    );

    // Incident phase: 3 malicious publishes by A
    rpc_send_and_confirm(
        &rpc_url,
        "incident_01_pubA_t1_i0",
        ix_publish(admin.pubkey(), pub_a.pubkey(), chain_id, token1, 0, HASH_1, 1, 1, slot_setup),
        &admin,
        &[&admin, &pub_a],
    );
    rpc_send_and_confirm(
        &rpc_url,
        "incident_02_pubA_t1_i1",
        ix_publish(admin.pubkey(), pub_a.pubkey(), chain_id, token1, 1, HASH_2, 1, 1, slot_setup),
        &admin,
        &[&admin, &pub_a],
    );
    rpc_send_and_confirm(
        &rpc_url,
        "incident_03_pubA_t2_i0",
        ix_publish(admin.pubkey(), pub_a.pubkey(), chain_id, token2, 0, HASH_3, 1, 1, slot_setup),
        &admin,
        &[&admin, &pub_a],
    );

    // Response phase (10 transactions: pause -> last re-publish)
    let (_, pause_slot) = rpc_send_and_confirm(
        &rpc_url,
        "resp_01_pause",
        ix_pause(admin.pubkey()),
        &admin,
        &[&admin],
    );
    rpc_send_and_confirm(
        &rpc_url,
        "resp_02_remove_pubA",
        ix_remove_publisher(admin.pubkey(), pub_a.pubkey()),
        &admin,
        &[&admin],
    );
    rpc_send_and_confirm(
        &rpc_url,
        "resp_03_revoke_t1_i0",
        ix_revoke(admin.pubkey(), None, chain_id, token1, 0, 3),
        &admin,
        &[&admin],
    );
    rpc_send_and_confirm(
        &rpc_url,
        "resp_04_revoke_t1_i1",
        ix_revoke(admin.pubkey(), None, chain_id, token1, 1, 3),
        &admin,
        &[&admin],
    );
    rpc_send_and_confirm(
        &rpc_url,
        "resp_05_revoke_t2_i0",
        ix_revoke(admin.pubkey(), None, chain_id, token2, 0, 3),
        &admin,
        &[&admin],
    );
    rpc_send_and_confirm(
        &rpc_url,
        "resp_06_add_pubB",
        ix_add_publisher(admin.pubkey(), admin.pubkey(), pub_b.pubkey()),
        &admin,
        &[&admin],
    );
    let (_, unpause_slot) = rpc_send_and_confirm(
        &rpc_url,
        "resp_07_unpause",
        ix_unpause(admin.pubkey()),
        &admin,
        &[&admin],
    );
    rpc_send_and_confirm(
        &rpc_url,
        "resp_08_repub_t1_i2",
        ix_publish(admin.pubkey(), pub_b.pubkey(), chain_id, token1, 2, HASH_1, 3, 1, unpause_slot),
        &admin,
        &[&admin, &pub_b],
    );
    rpc_send_and_confirm(
        &rpc_url,
        "resp_09_repub_t1_i3",
        ix_publish(admin.pubkey(), pub_b.pubkey(), chain_id, token1, 3, HASH_2, 4, 1, unpause_slot),
        &admin,
        &[&admin, &pub_b],
    );
    let (_, last_slot) = rpc_send_and_confirm(
        &rpc_url,
        "resp_10_repub_t2_i1",
        ix_publish(admin.pubkey(), pub_b.pubkey(), chain_id, token2, 1, HASH_3, 2, 1, unpause_slot),
        &admin,
        &[&admin, &pub_b],
    );

    // Live RPC postcondition check
    let subj1_resp = rpc_call(
        &rpc_url,
        &format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"getAccountInfo","params":["{}",{{"encoding":"base64","commitment":"confirmed"}}]}}"#,
            subject_pda(chain_id, &token1).0
        ),
    );
    let s1_raw = b64_decode(&jq_extract(&subj1_resp, ".result.value.data[0]"));
    let s1 = reg::Subject::try_deserialize(&mut s1_raw.as_slice()).unwrap();
    assert_eq!(s1.count, 4);

    let subj2_resp = rpc_call(
        &rpc_url,
        &format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"getAccountInfo","params":["{}",{{"encoding":"base64","commitment":"confirmed"}}]}}"#,
            subject_pda(chain_id, &token2).0
        ),
    );
    let s2_raw = b64_decode(&jq_extract(&subj2_resp, ".result.value.data[0]"));
    let s2 = reg::Subject::try_deserialize(&mut s2_raw.as_slice()).unwrap();
    assert_eq!(s2.count, 2);

    let delta = last_slot - pause_slot;
    println!(
        "SUMMARY: incident_txs=3 response_txs=10 total_txs=13 pause_slot={} last_republish_slot={} slot_delta={} slots_inclusive={} count_t1={} count_t2={}",
        pause_slot, last_slot, delta, delta + 1, s1.count, s2.count
    );
}
