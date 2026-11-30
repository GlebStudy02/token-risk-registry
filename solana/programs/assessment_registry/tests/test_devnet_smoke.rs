mod common;

use {
    anchor_lang::{AccountDeserialize, prelude::Pubkey},
    assessment_registry as reg,
    common::*,
    solana_keypair::Keypair,
    solana_message::{Hash, Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
    std::{
        env,
        fs::OpenOptions,
        io::Write,
        process::Command,
        str::FromStr,
        thread,
        time::{Duration, SystemTime, UNIX_EPOCH},
    },
};

const DEVNET_CHAIN_ID: u64 = 103;
const WSOL_MINT: &str = "So11111111111111111111111111111111111111112";
const HASH_0: [u8; 32] = [0xA1; 32];
const HASH_1: [u8; 32] = [0xB2; 32];

fn now_epoch_sec() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
}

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
    for attempt in 0..6 {
        thread::sleep(Duration::from_millis(1300));
        let out = Command::new("curl")
            .args([
                "-sS",
                "-w",
                "\n%{http_code}",
                "-X",
                "POST",
                rpc_url,
                "-H",
                "Content-Type: application/json",
                "-d",
                body,
            ])
            .output()
            .expect("curl failed");
        let full = String::from_utf8(out.stdout).unwrap();
        let (resp, code) = full.rsplit_once('\n').unwrap_or((&full, "000"));
        if code == "429" && attempt < 5 {
            eprintln!("HTTP 429 on RPC, sleeping 30s (retry {}/5)...", attempt + 1);
            thread::sleep(Duration::from_secs(30));
            continue;
        }
        assert!(
            out.status.success() && code.starts_with('2'),
            "RPC failed (HTTP {}): {}",
            code,
            resp
        );
        return resp.to_string();
    }
    panic!("RPC failed after 5 retries on HTTP 429");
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

fn send_and_finalize(
    rpc_url: &str,
    log_path: &str,
    label: &str,
    ix: anchor_lang::solana_program::instruction::Instruction,
    payer: &Keypair,
    signers: &[&Keypair],
) -> (String, u64) {
    let bh_resp = rpc_call(
        rpc_url,
        r#"{"jsonrpc":"2.0","id":1,"method":"getLatestBlockhash","params":[{"commitment":"confirmed"}]}"#,
    );
    let bh: Hash = jq_extract(&bh_resp, ".result.value.blockhash").parse().unwrap();
    let msg = Message::new_with_blockhash(&[ix], Some(&payer.pubkey()), &bh);
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), signers).unwrap();
    let encoded = b64_encode(&wincode::serialize(&tx).unwrap());

    let t0 = now_epoch_sec();
    let send_resp = rpc_call(
        rpc_url,
        &format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"sendTransaction","params":["{}",{{"encoding":"base64","skipPreflight":false,"preflightCommitment":"confirmed"}}]}}"#,
            encoded
        ),
    );
    let sig = jq_extract(&send_resp, ".result // empty");
    assert!(!sig.is_empty(), "sendTransaction failed for {}: {}", label, send_resp);

    // Poll confirmationStatus == "finalized" every 5s
    let mut t_fin = 0.0_f64;
    for _ in 0..36 {
        thread::sleep(Duration::from_secs(5));
        let st_resp = rpc_call(
            rpc_url,
            &format!(
                r#"{{"jsonrpc":"2.0","id":1,"method":"getSignatureStatuses","params":[["{}"],{{"searchTransactionHistory":true}}]}}"#,
                sig
            ),
        );
        let status = jq_extract(&st_resp, ".result.value[0].confirmationStatus // empty");
        let err = jq_extract(&st_resp, ".result.value[0].err");
        assert!(err == "null" || err.is_empty(), "tx {} failed: {}", label, st_resp);
        if status == "finalized" {
            t_fin = now_epoch_sec();
            break;
        }
    }
    assert!(t_fin > 0.0, "timeout waiting for finalized on {}", label);

    let tx_resp = rpc_call(
        rpc_url,
        &format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"getTransaction","params":["{}",{{"encoding":"json","maxSupportedTransactionVersion":0,"commitment":"finalized"}}]}}"#,
            sig
        ),
    );
    let slot: u64 = jq_extract(&tx_resp, ".result.slot").parse().unwrap();
    let cu: u64 = jq_extract(&tx_resp, ".result.meta.computeUnitsConsumed").parse().unwrap();
    let fee: u64 = jq_extract(&tx_resp, ".result.meta.fee").parse().unwrap();
    let dt = t_fin - t0;

    let line = format!(
        r#"{{"label":"{}","signature":"{}","slot":{},"computeUnits":{},"feeLamports":{},"feeSol":"{:.9}","err":null,"submitEpochSec":{:.3},"finalizedEpochSec":{:.3},"timeToFinalizedSec":{:.3}}}"#,
        label,
        sig,
        slot,
        cu,
        fee,
        (fee as f64) / 1e9,
        t0,
        t_fin,
        dt
    );
    println!("{}", line);
    let mut f = OpenOptions::new().create(true).append(true).open(log_path).unwrap();
    writeln!(f, "{}", line).unwrap();
    (sig, slot)
}

#[test]
#[ignore]
fn run_devnet_stage7_smoke_and_read() {
    let rpc_url = env::var("SOLANA_DEVNET_RPC_URL")
        .unwrap_or_else(|_| "https://api.devnet.solana.com".to_string());
    let payer = read_keypair_file(&env::var("SOLANA_DEVNET_PAYER_KEYPAIR").unwrap());
    let admin = read_keypair_file(&env::var("SOLANA_DEVNET_ADMIN_KEYPAIR").unwrap());
    let publisher = read_keypair_file(&env::var("SOLANA_DEVNET_PUBLISHER_KEYPAIR").unwrap());
    let log_path = env::var("SOLANA_TX_LOG").unwrap();
    let read_out_path = env::var("SOLANA_READ_OUT").unwrap();
    let token = Pubkey::from_str(WSOL_MINT).unwrap();

    // 1. add_publisher
    send_and_finalize(
        &rpc_url,
        &log_path,
        "add_publisher",
        ix_add_publisher(payer.pubkey(), admin.pubkey(), publisher.pubkey()),
        &payer,
        &[&payer, &admin],
    );

    // 2. register_subject
    let (_, slot_subj) = send_and_finalize(
        &rpc_url,
        &log_path,
        "register_subject",
        ix_register_subject(payer.pubkey(), publisher.pubkey(), DEVNET_CHAIN_ID, token),
        &payer,
        &[&payer, &publisher],
    );

    // 3. publish index 0
    let (_, slot_p0) = send_and_finalize(
        &rpc_url,
        &log_path,
        "publish_0",
        ix_publish(
            payer.pubkey(),
            publisher.pubkey(),
            DEVNET_CHAIN_ID,
            token,
            0,
            HASH_0,
            2,
            1,
            slot_subj,
        ),
        &payer,
        &[&payer, &publisher],
    );

    // 4. publish index 1
    send_and_finalize(
        &rpc_url,
        &log_path,
        "publish_1",
        ix_publish(
            payer.pubkey(),
            publisher.pubkey(),
            DEVNET_CHAIN_ID,
            token,
            1,
            HASH_1,
            3,
            1,
            slot_p0,
        ),
        &payer,
        &[&payer, &publisher],
    );

    // 5. revoke index 0 (reason 1) by publisher
    let (pub_pda, _) = publisher_pda(&publisher.pubkey());
    send_and_finalize(
        &rpc_url,
        &log_path,
        "revoke_0",
        ix_revoke(
            publisher.pubkey(),
            Some(pub_pda),
            DEVNET_CHAIN_ID,
            token,
            0,
            1,
        ),
        &publisher,
        &[&publisher],
    );

    // 6. Read assessments 0 and 1 via single getAccountInfo each & verify hashes
    let (subj_pda, _) = subject_pda(DEVNET_CHAIN_ID, &token);
    let (a0_pda, _) = assessment_pda(&subj_pda, 0);
    let (a1_pda, _) = assessment_pda(&subj_pda, 1);

    let r0 = rpc_call(
        &rpc_url,
        &format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"getAccountInfo","params":["{}",{{"encoding":"base64","commitment":"finalized"}}]}}"#,
            a0_pda
        ),
    );
    let r1 = rpc_call(
        &rpc_url,
        &format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"getAccountInfo","params":["{}",{{"encoding":"base64","commitment":"finalized"}}]}}"#,
            a1_pda
        ),
    );

    let raw0 = b64_decode(&jq_extract(&r0, ".result.value.data[0]"));
    let raw1 = b64_decode(&jq_extract(&r1, ".result.value.data[0]"));
    let a0 = reg::Assessment::try_deserialize(&mut raw0.as_slice()).unwrap();
    let a1 = reg::Assessment::try_deserialize(&mut raw1.as_slice()).unwrap();

    assert_eq!(a0.report_hash, HASH_0);
    assert_eq!(a0.publisher, publisher.pubkey());
    assert_eq!(a0.risk_level, 2);
    assert_eq!(a0.method_version, 1);
    assert_eq!(a0.revoke_reason, 1);

    assert_eq!(a1.report_hash, HASH_1);
    assert_eq!(a1.publisher, publisher.pubkey());
    assert_eq!(a1.risk_level, 3);
    assert_eq!(a1.method_version, 1);
    assert_eq!(a1.revoke_reason, 0);

    let hex0: String = a0.report_hash.iter().map(|b| format!("{:02x}", b)).collect();
    let hex1: String = a1.report_hash.iter().map(|b| format!("{:02x}", b)).collect();

    let summary = format!(
        "rpc={}\nprogram_id={}\ntoken={}\nsubject_pda={}\nassessment_0_pda={}\nassessment_0_raw={}\nassessment_0_decoded=hash=0x{} publisher={} observed_slot={} method_version={} risk_level={} revoke_reason={}\nassessment_1_pda={}\nassessment_1_raw={}\nassessment_1_decoded=hash=0x{} publisher={} observed_slot={} method_version={} risk_level={} revoke_reason={}\nHASH_0_MATCH=OK\nHASH_1_MATCH=OK\n",
        rpc_url,
        reg::id(),
        token,
        subj_pda,
        a0_pda,
        r0,
        hex0,
        a0.publisher,
        a0.observed_slot,
        a0.method_version,
        a0.risk_level,
        a0.revoke_reason,
        a1_pda,
        r1,
        hex1,
        a1.publisher,
        a1.observed_slot,
        a1.method_version,
        a1.risk_level,
        a1.revoke_reason
    );
    std::fs::write(&read_out_path, &summary).unwrap();
    println!("{}", summary);
}
