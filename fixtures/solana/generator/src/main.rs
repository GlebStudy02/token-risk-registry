use {
    anchor_lang::{
        prelude::Pubkey,
        solana_program::{instruction::Instruction, system_program},
        InstructionData, ToAccountMetas,
    },
    assessment_registry as reg,
    serde_json::{json, Value},
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
    std::{env, fs, process::Command, thread, time::Duration},
};

const CHAIN_ID: u64 = 104;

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

fn rpc_call(rpc_url: &str, body: &Value) -> Value {
    let payload = serde_json::to_string(body).unwrap();
    let out = Command::new("curl")
        .args(["-sSf", "-X", "POST", rpc_url, "-H", "Content-Type: application/json", "-d", &payload])
        .output()
        .expect("curl failed");
    assert!(out.status.success(), "curl stderr: {}", String::from_utf8_lossy(&out.stderr));
    serde_json::from_slice(&out.stdout).expect("invalid JSON-RPC response")
}

fn read_keypair_file(path: &str) -> Keypair {
    let text = fs::read_to_string(path).expect("failed to read keypair");
    let nums: Vec<u8> = text
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .split(',')
        .map(|s| s.trim().parse::<u8>().unwrap())
        .collect();
    Keypair::try_from(nums.as_slice()).expect("invalid keypair")
}

fn get_slot(rpc_url: &str) -> u64 {
    let r = rpc_call(rpc_url, &json!({"jsonrpc":"2.0","id":1,"method":"getSlot","params":[{"commitment":"confirmed"}]}));
    r["result"].as_u64().expect("getSlot failed")
}

fn send_tx(
    rpc_url: &str,
    ix: Instruction,
    payer: &Keypair,
    signers: &[&Keypair],
    expect_success: bool,
) -> (String, Value, u64, String) {
    let bh_resp = rpc_call(
        rpc_url,
        &json!({"jsonrpc":"2.0","id":1,"method":"getLatestBlockhash","params":[{"commitment":"confirmed"}]}),
    );
    let bh = bh_resp["result"]["value"]["blockhash"].as_str().unwrap().parse().unwrap();
    let msg = Message::new_with_blockhash(&[ix], Some(&payer.pubkey()), &bh);
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), signers).unwrap();
    let encoded = b64_encode(&wincode::serialize(&tx).unwrap());

    let send_resp = rpc_call(
        rpc_url,
        &json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "sendTransaction",
            "params": [encoded, {
                "encoding": "base64",
                "skipPreflight": !expect_success,
                "preflightCommitment": "confirmed"
            }]
        }),
    );
    let sig = send_resp["result"]
        .as_str()
        .unwrap_or_else(|| panic!("sendTransaction failed: {}", send_resp))
        .to_string();

    // Poll getTransaction until available
    let mut tx_json = Value::Null;
    for _ in 0..60 {
        let resp = rpc_call(
            rpc_url,
            &json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "getTransaction",
                "params": [sig, {
                    "encoding": "json",
                    "maxSupportedTransactionVersion": 0,
                    "commitment": "confirmed"
                }]
            }),
        );
        if !resp["result"].is_null() {
            tx_json = resp;
            break;
        }
        thread::sleep(Duration::from_millis(250));
    }
    assert!(!tx_json.is_null(), "getTransaction returned null for {}", sig);

    let err = &tx_json["result"]["meta"]["err"];
    if expect_success {
        assert!(err.is_null(), "expected tx {} to succeed, got err={}", sig, err);
    } else {
        assert!(!err.is_null(), "expected tx {} to fail on-chain, got err=null", sig);
    }

    let slot = tx_json["result"]["slot"].as_u64().expect("missing slot");
    let mut block_hash = String::new();
    let mut last_block_resp = Value::Null;
    for _ in 0..30 {
        let block_resp = rpc_call(
            rpc_url,
            &json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "getBlock",
                "params": [slot, {
                    "encoding": "json",
                    "transactionDetails": "none",
                    "rewards": false,
                    "maxSupportedTransactionVersion": 0,
                    "commitment": "confirmed"
                }]
            }),
        );
        if let Some(h) = block_resp["result"]["blockhash"].as_str() {
            block_hash = h.to_string();
            break;
        }
        last_block_resp = block_resp;
        thread::sleep(Duration::from_millis(250));
    }
    assert!(!block_hash.is_empty(), "getBlock({}) missing blockhash: {}", slot, last_block_resp);

    (sig, tx_json, slot, block_hash)
}

fn hex32(b: &[u8; 32]) -> String {
    let mut s = String::with_capacity(66);
    s.push_str("0x");
    for x in b {
        s.push_str(&format!("{:02x}", x));
    }
    s
}

fn main() {
    let rpc_url = env::var("SOLANA_RPC_URL").unwrap_or_else(|_| "http://127.0.0.1:8899".to_string());
    let out_dir = env::var("FIXTURES_OUT_DIR").expect("FIXTURES_OUT_DIR required");
    let wallet_path = env::var("SOLANA_WALLET_PATH")
        .unwrap_or_else(|_| format!("{}/.config/solana/id.json", env::var("HOME").unwrap()));

    let admin = read_keypair_file(&wallet_path);
    let payer = &admin;
    let pub1 = Keypair::new();
    let next_admin = Keypair::new();
    let token_a = Pubkey::new_unique();

    let genesis_hash = rpc_call(&rpc_url, &json!({"jsonrpc":"2.0","id":1,"method":"getGenesisHash"}))["result"]
        .as_str()
        .unwrap()
        .to_string();

    let program_id = reg::id();
    let (config_pda, _) = Pubkey::find_program_address(&[reg::REGISTRY_SEED], &program_id);
    let (event_authority, _) = Pubkey::find_program_address(&[b"__event_authority"], &program_id);
    let (pub1_pda, _) = Pubkey::find_program_address(&[reg::PUBLISHER_SEED, pub1.pubkey().as_ref()], &program_id);
    let (subj_pda, _) = Pubkey::find_program_address(&[reg::SUBJECT_SEED, &CHAIN_ID.to_le_bytes(), token_a.as_ref()], &program_id);
    let (a0_pda, _) = Pubkey::find_program_address(&[reg::ASSESSMENT_SEED, subj_pda.as_ref(), &0u32.to_le_bytes()], &program_id);
    let (a1_pda, _) = Pubkey::find_program_address(&[reg::ASSESSMENT_SEED, subj_pda.as_ref(), &1u32.to_le_bytes()], &program_id);
    let (a2_pda, _) = Pubkey::find_program_address(&[reg::ASSESSMENT_SEED, subj_pda.as_ref(), &2u32.to_le_bytes()], &program_id);

    let write_case = |name: &str, sig: &str, tx_json: &Value, slot: u64, block_hash: &str, accept: bool, reject_reason: Option<&str>, expected_events: Value| {
        fs::write(
            format!("{}/{}.tx.json", out_dir, name),
            serde_json::to_string_pretty(tx_json).unwrap() + "\n",
        )
        .unwrap();
        let expected = json!({
            "case": name,
            "chain": "solana:localnet",
            "registryChainId": CHAIN_ID.to_string(),
            "genesisHash": genesis_hash,
            "programId": program_id.to_string(),
            "configPda": config_pda.to_string(),
            "eventAuthority": event_authority.to_string(),
            "signature": sig,
            "slot": slot.to_string(),
            "blockHash": block_hash,
            "accept": accept,
            "rejectReason": reject_reason,
            "expectedEvents": expected_events
        });
        fs::write(
            format!("{}/{}.expected.json", out_dir, name),
            serde_json::to_string_pretty(&expected).unwrap() + "\n",
        )
        .unwrap();
        println!("Recorded {} (slot {}, sig {})", name, slot, sig);
    };

    // 01. O4: add_publisher
    let ix01 = Instruction::new_with_bytes(
        program_id,
        &reg::instruction::AddPublisher { publisher: pub1.pubkey() }.data(),
        reg::accounts::AddPublisher {
            payer: payer.pubkey(), admin: admin.pubkey(), registry: config_pda,
            publisher_account: pub1_pda, system_program: system_program::ID,
            event_authority, program: program_id,
        }.to_account_metas(None),
    );
    let (sig, tx, slot, bh) = send_tx(&rpc_url, ix01, payer, &[payer], true);
    write_case("01-add-publisher", &sig, &tx, slot, &bh, true, None, json!([
        {"name": "PublisherAdded", "args": {"publisher": pub1.pubkey().to_string()}}
    ]));

    // 02. O2a: register_subject
    let ix02 = Instruction::new_with_bytes(
        program_id,
        &reg::instruction::RegisterSubject { chain_id: CHAIN_ID, token: token_a }.data(),
        reg::accounts::RegisterSubject {
            payer: payer.pubkey(), publisher: pub1.pubkey(), registry: config_pda,
            publisher_account: pub1_pda, subject: subj_pda, system_program: system_program::ID,
            event_authority, program: program_id,
        }.to_account_metas(None),
    );
    let (sig, tx, slot, bh) = send_tx(&rpc_url, ix02, payer, &[payer, &pub1], true);
    write_case("02-register-subject", &sig, &tx, slot, &bh, true, None, json!([
        {"name": "SubjectRegistered", "args": {"chainId": CHAIN_ID.to_string(), "token": token_a.to_string()}}
    ]));

    // 03. O2: publish first assessment (index 0)
    let obs1 = get_slot(&rpc_url);
    let h1 = [0x11u8; 32];
    let ix03 = Instruction::new_with_bytes(
        program_id,
        &reg::instruction::Publish {
            chain_id: CHAIN_ID, token: token_a, expected_index: 0, report_hash: h1,
            risk_level: 2, method_version: 1, observed_slot: obs1,
        }.data(),
        reg::accounts::Publish {
            payer: payer.pubkey(), publisher: pub1.pubkey(), registry: config_pda,
            publisher_account: pub1_pda, subject: subj_pda, assessment: a0_pda,
            system_program: system_program::ID, event_authority, program: program_id,
        }.to_account_metas(None),
    );
    let (sig, tx, slot, bh) = send_tx(&rpc_url, ix03, payer, &[payer, &pub1], true);
    write_case("03-publish-first", &sig, &tx, slot, &bh, true, None, json!([
        {"name": "AssessmentPublished", "args": {
            "chainId": CHAIN_ID.to_string(), "token": token_a.to_string(), "index": 0,
            "reportHash": hex32(&h1), "riskLevel": 2, "methodVersion": 1,
            "observedSlot": obs1.to_string(), "publisher": pub1.pubkey().to_string()
        }}
    ]));

    // 04. O2: publish second assessment (token with history, index 1)
    let obs2 = get_slot(&rpc_url).max(obs1);
    let h2 = [0x22u8; 32];
    let ix04 = Instruction::new_with_bytes(
        program_id,
        &reg::instruction::Publish {
            chain_id: CHAIN_ID, token: token_a, expected_index: 1, report_hash: h2,
            risk_level: 4, method_version: 2, observed_slot: obs2,
        }.data(),
        reg::accounts::Publish {
            payer: payer.pubkey(), publisher: pub1.pubkey(), registry: config_pda,
            publisher_account: pub1_pda, subject: subj_pda, assessment: a1_pda,
            system_program: system_program::ID, event_authority, program: program_id,
        }.to_account_metas(None),
    );
    let (sig, tx, slot, bh) = send_tx(&rpc_url, ix04, payer, &[payer, &pub1], true);
    write_case("04-publish-history", &sig, &tx, slot, &bh, true, None, json!([
        {"name": "AssessmentPublished", "args": {
            "chainId": CHAIN_ID.to_string(), "token": token_a.to_string(), "index": 1,
            "reportHash": hex32(&h2), "riskLevel": 4, "methodVersion": 2,
            "observedSlot": obs2.to_string(), "publisher": pub1.pubkey().to_string()
        }}
    ]));

    // 05. O3: revoke by publisher (index 0, reason 1)
    let ix05 = Instruction::new_with_bytes(
        program_id,
        &reg::instruction::Revoke { chain_id: CHAIN_ID, token: token_a, index: 0, reason: 1 }.data(),
        reg::accounts::Revoke {
            authority: pub1.pubkey(), registry: config_pda, subject: subj_pda, assessment: a0_pda,
            publisher_account: Some(pub1_pda), event_authority, program: program_id,
        }.to_account_metas(None),
    );
    let (sig, tx, slot, bh) = send_tx(&rpc_url, ix05, payer, &[payer, &pub1], true);
    write_case("05-revoke-by-publisher", &sig, &tx, slot, &bh, true, None, json!([
        {"name": "AssessmentRevoked", "args": {
            "chainId": CHAIN_ID.to_string(), "token": token_a.to_string(), "index": 0,
            "reason": 1, "revoker": pub1.pubkey().to_string()
        }}
    ]));

    // 06. O6: pause
    let ix06 = Instruction::new_with_bytes(
        program_id,
        &reg::instruction::Pause {}.data(),
        reg::accounts::AdminAction { admin: admin.pubkey(), registry: config_pda, event_authority, program: program_id }.to_account_metas(None),
    );
    let (sig, tx, slot, bh) = send_tx(&rpc_url, ix06, payer, &[payer], true);
    write_case("06-pause", &sig, &tx, slot, &bh, true, None, json!([
        {"name": "Paused", "args": {"account": admin.pubkey().to_string()}}
    ]));

    // 07. O3: revoke by admin while paused (index 1, reason 3)
    let ix07 = Instruction::new_with_bytes(
        program_id,
        &reg::instruction::Revoke { chain_id: CHAIN_ID, token: token_a, index: 1, reason: 3 }.data(),
        reg::accounts::Revoke {
            authority: admin.pubkey(), registry: config_pda, subject: subj_pda, assessment: a1_pda,
            publisher_account: None, event_authority, program: program_id,
        }.to_account_metas(None),
    );
    let (sig, tx, slot, bh) = send_tx(&rpc_url, ix07, payer, &[payer], true);
    write_case("07-revoke-by-admin", &sig, &tx, slot, &bh, true, None, json!([
        {"name": "AssessmentRevoked", "args": {
            "chainId": CHAIN_ID.to_string(), "token": token_a.to_string(), "index": 1,
            "reason": 3, "revoker": admin.pubkey().to_string()
        }}
    ]));

    // 08. O7: unpause
    let ix08 = Instruction::new_with_bytes(
        program_id,
        &reg::instruction::Unpause {}.data(),
        reg::accounts::AdminAction { admin: admin.pubkey(), registry: config_pda, event_authority, program: program_id }.to_account_metas(None),
    );
    let (sig, tx, slot, bh) = send_tx(&rpc_url, ix08, payer, &[payer], true);
    write_case("08-unpause", &sig, &tx, slot, &bh, true, None, json!([
        {"name": "Unpaused", "args": {"account": admin.pubkey().to_string()}}
    ]));

    // 09. O5: remove_publisher
    let ix09 = Instruction::new_with_bytes(
        program_id,
        &reg::instruction::RemovePublisher { publisher: pub1.pubkey() }.data(),
        reg::accounts::RemovePublisher {
            admin: admin.pubkey(), registry: config_pda, publisher_account: pub1_pda,
            event_authority, program: program_id,
        }.to_account_metas(None),
    );
    let (sig, tx, slot, bh) = send_tx(&rpc_url, ix09, payer, &[payer], true);
    write_case("09-remove-publisher", &sig, &tx, slot, &bh, true, None, json!([
        {"name": "PublisherRemoved", "args": {"publisher": pub1.pubkey().to_string()}}
    ]));

    // 10. O8: transfer_ownership
    let ix10 = Instruction::new_with_bytes(
        program_id,
        &reg::instruction::TransferOwnership { new_admin: next_admin.pubkey() }.data(),
        reg::accounts::AdminAction { admin: admin.pubkey(), registry: config_pda, event_authority, program: program_id }.to_account_metas(None),
    );
    let (sig, tx, slot, bh) = send_tx(&rpc_url, ix10, payer, &[payer], true);
    write_case("10-transfer-ownership", &sig, &tx, slot, &bh, true, None, json!([
        {"name": "OwnershipTransferStarted", "args": {
            "previousOwner": admin.pubkey().to_string(),
            "newOwner": next_admin.pubkey().to_string()
        }}
    ]));

    // 11. O9: accept_ownership
    let ix11 = Instruction::new_with_bytes(
        program_id,
        &reg::instruction::AcceptOwnership {}.data(),
        reg::accounts::AcceptOwnership {
            new_admin: next_admin.pubkey(), registry: config_pda, event_authority, program: program_id,
        }.to_account_metas(None),
    );
    let (sig, tx, slot, bh) = send_tx(&rpc_url, ix11, payer, &[payer, &next_admin], true);
    write_case("11-accept-ownership", &sig, &tx, slot, &bh, true, None, json!([
        {"name": "OwnershipTransferred", "args": {
            "previousOwner": admin.pubkey().to_string(),
            "newOwner": next_admin.pubkey().to_string()
        }}
    ]));

    // 12. Reject case 1: AssessmentPublished with identical discriminator emitted by decoy program
    let decoy_id = decoy_emitter::id();
    let (decoy_evt_auth, _) = Pubkey::find_program_address(&[b"__event_authority"], &decoy_id);
    let obs_fake = get_slot(&rpc_url);
    let h_fake = [0xdeu8; 32];
    let ix12 = Instruction::new_with_bytes(
        decoy_id,
        &decoy_emitter::instruction::EmitFake {
            chain_id: CHAIN_ID, token: token_a, index: 2, report_hash: h_fake,
            risk_level: 1, method_version: 1, observed_slot: obs_fake, publisher: pub1.pubkey(),
        }.data(),
        decoy_emitter::accounts::EmitFake {
            caller: payer.pubkey(), event_authority: decoy_evt_auth, program: decoy_id,
        }.to_account_metas(None),
    );
    let (sig, tx, slot, bh) = send_tx(&rpc_url, ix12, payer, &[payer], true);
    write_case("12-reject-wrong-program", &sig, &tx, slot, &bh, false, Some("wrong_program"), json!([]));

    // 13. Reject case 2: Failed on-chain transaction to assessment_registry (removed pub1 calls publish, skipPreflight=true)
    let ix13 = Instruction::new_with_bytes(
        program_id,
        &reg::instruction::Publish {
            chain_id: CHAIN_ID, token: token_a, expected_index: 2, report_hash: h_fake,
            risk_level: 1, method_version: 1, observed_slot: obs_fake,
        }.data(),
        reg::accounts::Publish {
            payer: payer.pubkey(), publisher: pub1.pubkey(), registry: config_pda,
            publisher_account: pub1_pda, subject: subj_pda, assessment: a2_pda,
            system_program: system_program::ID, event_authority, program: program_id,
        }.to_account_metas(None),
    );
    let (sig, tx, slot, bh) = send_tx(&rpc_url, ix13, payer, &[payer, &pub1], false);
    write_case("13-reject-failed-tx", &sig, &tx, slot, &bh, false, Some("failed_transaction"), json!([]));

    println!("All 13 Solana fixtures generated successfully.");
}
