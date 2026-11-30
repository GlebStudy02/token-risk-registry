mod common;

use {
    anchor_lang::{AccountDeserialize, prelude::Pubkey},
    assessment_registry as reg,
    common::*,
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
    std::{env, process::Command, thread, time::Duration},
};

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
    let pacing_ms: u64 = env::var("SOLANA_RPC_PACING_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    for attempt in 0..6 {
        if pacing_ms > 0 {
            thread::sleep(Duration::from_millis(pacing_ms));
        }
        let out = Command::new("curl")
            .args(["-sS", "-w", "\n%{http_code}", "-X", "POST", rpc_url, "-H", "Content-Type: application/json", "-d", body])
            .output()
            .expect("curl failed");
        let full = String::from_utf8(out.stdout).unwrap();
        let (resp, code) = full.rsplit_once('\n').unwrap_or((&full, "000"));
        if code == "429" && attempt < 5 {
            eprintln!("HTTP 429 on RPC, sleeping 30s (retry {}/5)...", attempt + 1);
            thread::sleep(Duration::from_secs(30));
            continue;
        }
        assert!(out.status.success() && code.starts_with('2'), "curl failed (HTTP {}): {} {}", code, resp, String::from_utf8_lossy(&out.stderr));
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
    use std::io::Write;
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

#[test]
#[ignore]
fn deploy_init_and_verify_live_rpc() {
    let rpc_url = env::var("SOLANA_RPC_URL").unwrap_or_else(|_| "http://127.0.0.1:8899".to_string());
    let wallet_path = env::var("SOLANA_WALLET_PATH")
        .unwrap_or_else(|_| format!("{}/.config/solana/id.json", env::var("HOME").unwrap()));
    let payer_path = env::var("SOLANA_PAYER_PATH").unwrap_or_else(|_| wallet_path.clone());
    let chain_id: u64 = env::var("REGISTRY_CHAIN_ID")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(LOCAL_CHAIN_ID);

    let authority = read_keypair_file(&wallet_path);
    let payer = read_keypair_file(&payer_path);
    let initial_admin: Pubkey = env::var("INITIAL_ADMIN")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| authority.pubkey());

    let bh_resp = rpc_call(&rpc_url, r#"{"jsonrpc":"2.0","id":1,"method":"getLatestBlockhash","params":[{"commitment":"confirmed"}]}"#);
    let bh = jq_extract(&bh_resp, ".result.value.blockhash").parse().unwrap();

    let ix = ix_initialize(
        payer.pubkey(),
        authority.pubkey(),
        program_data_pda(&reg::id()),
        initial_admin,
        chain_id,
    );
    let msg = Message::new_with_blockhash(&[ix], Some(&payer.pubkey()), &bh);
    let tx = if payer.pubkey() == authority.pubkey() {
        VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[&payer]).unwrap()
    } else {
        VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[&payer, &authority]).unwrap()
    };
    let encoded = b64_encode(&wincode::serialize(&tx).unwrap());

    let send_resp = rpc_call(
        &rpc_url,
        &format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"sendTransaction","params":["{}",{{"encoding":"base64","skipPreflight":false,"preflightCommitment":"confirmed"}}]}}"#,
            encoded
        ),
    );
    let sig = jq_extract(&send_resp, ".result // empty");
    assert!(!sig.is_empty(), "initialize sendTransaction failed: {}", send_resp);

    for _ in 0..40 {
        let st = rpc_call(
            &rpc_url,
            &format!(
                r#"{{"jsonrpc":"2.0","id":1,"method":"getSignatureStatuses","params":[["{}"],{{"searchTransactionHistory":true}}]}}"#,
                sig
            ),
        );
        let conf = jq_extract(&st, ".result.value[0].confirmationStatus // empty");
        if conf == "confirmed" || conf == "finalized" {
            let err = jq_extract(&st, ".result.value[0].err");
            assert_eq!(err, "null", "initialize failed on-chain: {}", st);
            break;
        }
        let poll_ms: u64 = env::var("SOLANA_POLL_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(200); thread::sleep(Duration::from_millis(poll_ms));
    }

    // Live post-init state verification (K10)
    let (config_pda, expected_bump) = registry_pda();
    let evt_auth = event_authority_pda();
    let acc_resp = rpc_call(
        &rpc_url,
        &format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"getAccountInfo","params":["{}",{{"encoding":"base64","commitment":"confirmed"}}]}}"#,
            config_pda
        ),
    );
    assert_eq!(jq_extract(&acc_resp, ".result.value.owner"), reg::id().to_string());
    let raw = b64_decode(&jq_extract(&acc_resp, ".result.value.data[0]"));
    let mut slice: &[u8] = &raw;
    let state = reg::Registry::try_deserialize(&mut slice).unwrap();
    assert_eq!(state.admin, initial_admin);
    assert_eq!(state.pending_admin, Pubkey::default());
    assert!(!state.paused);
    assert_eq!(state.chain_id, chain_id);
    assert_eq!(state.bump, expected_bump);

    println!("DEPLOY_INIT_SIG={}", sig);
    println!("DEPLOY_CONFIG_PDA={}", config_pda);
    println!("DEPLOY_EVENT_AUTHORITY={}", evt_auth);
    println!("DEPLOY_PROGRAM_ID={}", reg::id());
}
