use {
    anchor_lang::{
        event::EVENT_IX_TAG_LE,
        prelude::Pubkey,
        solana_program::{instruction::Instruction, system_program},
        AccountDeserialize, AnchorDeserialize, Discriminator, InstructionData, ToAccountMetas,
    },
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
    std::{process::Command, thread, time::Duration},
};

const RPC_URL: &str = "http://127.0.0.1:8899";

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

fn rpc_call(body: &str) -> String {
    let out = Command::new("curl")
        .args(["-sSf", "-X", "POST", RPC_URL, "-H", "Content-Type: application/json", "-d", body])
        .output()
        .expect("curl failed");
    assert!(out.status.success(), "curl status failed: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

fn jq_extract(json: &str, expr: &str) -> String {
    let mut child = Command::new("jq")
        .args(["-r", expr])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("jq failed");
    use std::io::Write;
    child.stdin.as_mut().unwrap().write_all(json.as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

fn send_and_confirm(tx: &VersionedTransaction) -> String {
    let wire = wincode::serialize(tx).unwrap();
    let encoded = b64_encode(&wire);
    let body = format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"sendTransaction","params":["{}",{{"encoding":"base64","skipPreflight":false,"preflightCommitment":"confirmed"}}]}}"#,
        encoded
    );
    let resp = rpc_call(&body);
    let sig = jq_extract(&resp, ".result // empty");
    assert!(!sig.is_empty(), "sendTransaction failed: {}", resp);

    for _ in 0..40 {
        let status_body = format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"getSignatureStatuses","params":[["{}"],{{"searchTransactionHistory":true}}]}}"#,
            sig
        );
        let status_resp = rpc_call(&status_body);
        let conf = jq_extract(&status_resp, ".result.value[0].confirmationStatus // empty");
        if conf == "confirmed" || conf == "finalized" {
            let err = jq_extract(&status_resp, ".result.value[0].err");
            assert_eq!(err, "null", "tx failed on-chain: {}", status_resp);
            return sig;
        }
        thread::sleep(Duration::from_millis(250));
    }
    panic!("tx {} not confirmed in time", sig);
}

#[test]
#[ignore]
fn test_surfpool_end_to_end() {
    let out_dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../experiments/tooling-check/surfpool");
    let authority = Keypair::new();
    let (counter_pda, expected_bump) = Pubkey::find_program_address(
        &[probe::COUNTER_SEED, authority.pubkey().as_ref()],
        &probe::id(),
    );
    let event_authority = Pubkey::find_program_address(&[b"__event_authority"], &probe::id()).0;

    // Airdrop 2 SOL to authority
    let airdrop_resp = rpc_call(&format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"requestAirdrop","params":["{}",2000000000]}}"#,
        authority.pubkey()
    ));
    let airdrop_sig = jq_extract(&airdrop_resp, ".result // empty");
    assert!(!airdrop_sig.is_empty(), "airdrop failed: {}", airdrop_resp);
    thread::sleep(Duration::from_millis(800));

    // Fetch latest blockhash
    let bh_resp = rpc_call(r#"{"jsonrpc":"2.0","id":1,"method":"getLatestBlockhash","params":[{"commitment":"confirmed"}]}"#);
    let bh_str = jq_extract(&bh_resp, ".result.value.blockhash");
    let bh = bh_str.parse().unwrap();

    // 1. Send init
    let init_ix = Instruction::new_with_bytes(
        probe::id(),
        &probe::instruction::Init {}.data(),
        probe::accounts::Init {
            authority: authority.pubkey(),
            counter: counter_pda,
            system_program: system_program::ID,
        }
        .to_account_metas(None),
    );
    let msg = Message::new_with_blockhash(&[init_ix], Some(&authority.pubkey()), &bh);
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[&authority]).unwrap();
    let init_sig = send_and_confirm(&tx);
    println!("init_sig={}", init_sig);

    // 2. Send increment
    let bh_resp2 = rpc_call(r#"{"jsonrpc":"2.0","id":1,"method":"getLatestBlockhash","params":[{"commitment":"confirmed"}]}"#);
    let bh2 = jq_extract(&bh_resp2, ".result.value.blockhash").parse().unwrap();
    let inc_ix = Instruction::new_with_bytes(
        probe::id(),
        &probe::instruction::Increment {}.data(),
        probe::accounts::Increment {
            authority: authority.pubkey(),
            counter: counter_pda,
            event_authority,
            program: probe::id(),
        }
        .to_account_metas(None),
    );
    let msg2 = Message::new_with_blockhash(&[inc_ix], Some(&authority.pubkey()), &bh2);
    let tx2 = VersionedTransaction::try_new(VersionedMessage::Legacy(msg2), &[&authority]).unwrap();
    let inc_sig = send_and_confirm(&tx2);
    println!("increment_sig={}", inc_sig);

    // 3. Read Counter account with a single getAccountInfo call
    let acc_resp = rpc_call(&format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"getAccountInfo","params":["{}",{{"encoding":"base64","commitment":"confirmed"}}]}}"#,
        counter_pda
    ));
    std::fs::write(format!("{}/getAccountInfo.json", out_dir), &acc_resp).unwrap();
    let owner_str = jq_extract(&acc_resp, ".result.value.owner");
    assert_eq!(owner_str, probe::id().to_string());
    let data_b64 = jq_extract(&acc_resp, ".result.value.data[0]");
    let raw = b64_decode(&data_b64);
    let mut slice: &[u8] = &raw;
    let state = probe::Counter::try_deserialize(&mut slice).unwrap();
    assert_eq!(state.authority, authority.pubkey());
    assert_eq!(state.value, 1);
    assert_eq!(state.bump, expected_bump);
    println!("getAccountInfo OK: authority={} value={} bump={}", state.authority, state.value, state.bump);

    // 4. Fetch increment transaction via getTransaction and verify emit_cpi! event in innerInstructions
    let mut tx_resp = String::new();
    for _ in 0..20 {
        tx_resp = rpc_call(&format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"getTransaction","params":["{}",{{"encoding":"json","maxSupportedTransactionVersion":0,"commitment":"confirmed"}}]}}"#,
            inc_sig
        ));
        let has_result = jq_extract(&tx_resp, ".result != null");
        if has_result == "true" {
            break;
        }
        thread::sleep(Duration::from_millis(250));
    }
    std::fs::write(format!("{}/getTransaction.json", out_dir), &tx_resp).unwrap();
    let inner_data_list = jq_extract(&tx_resp, ".result.meta.innerInstructions[]?.instructions[]?.data");
    let mut found_event = false;
    for b58_data in inner_data_list.lines() {
        if b58_data.is_empty() { continue; }
        let decoded = bs58::decode(b58_data).into_vec().unwrap();
        if decoded.len() >= 16
            && &decoded[0..8] == EVENT_IX_TAG_LE
            && &decoded[8..16] == probe::CounterIncremented::DISCRIMINATOR
        {
            let evt = probe::CounterIncremented::try_from_slice(&decoded[16..]).unwrap();
            assert_eq!(evt.authority, authority.pubkey());
            assert_eq!(evt.value, 1);
            println!("emit_cpi! verified in getTransaction innerInstructions: {:?}", evt);
            found_event = true;
        }
    }
    assert!(found_event, "CounterIncremented event NOT found in getTransaction innerInstructions: {}", tx_resp);
}
