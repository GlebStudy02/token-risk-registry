use {
    anchor_lang::{
        event::EVENT_IX_TAG_LE,
        prelude::Pubkey,
        solana_program::{
            instruction::{AccountMeta, Instruction},
            system_program,
        },
        AccountDeserialize, AnchorDeserialize, Discriminator, InstructionData, ToAccountMetas,
    },
    litesvm::LiteSVM,
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
};

fn load_svm() -> LiteSVM {
    let mut svm = LiteSVM::new();
    let so_path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/deploy/probe.so");
    let bytes = std::fs::read(so_path).expect("probe.so must exist; run `anchor build` first");
    svm.add_program(probe::id(), &bytes).unwrap();
    svm
}

fn counter_pda(authority: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[probe::COUNTER_SEED, authority.as_ref()], &probe::id())
}

fn event_authority_pda() -> Pubkey {
    Pubkey::find_program_address(&[b"__event_authority"], &probe::id()).0
}

fn build_init_ix(authority: Pubkey) -> Instruction {
    let (counter, _) = counter_pda(&authority);
    Instruction::new_with_bytes(
        probe::id(),
        &probe::instruction::Init {}.data(),
        probe::accounts::Init {
            authority,
            counter,
            system_program: system_program::ID,
        }
        .to_account_metas(None),
    )
}

fn build_increment_ix(authority: Pubkey, counter: Pubkey) -> Instruction {
    Instruction::new_with_bytes(
        probe::id(),
        &probe::instruction::Increment {}.data(),
        probe::accounts::Increment {
            authority,
            counter,
            event_authority: event_authority_pda(),
            program: probe::id(),
        }
        .to_account_metas(None),
    )
}

#[test]
fn test_init_success() {
    let mut svm = load_svm();
    let authority = Keypair::new();
    svm.airdrop(&authority.pubkey(), 1_000_000_000).unwrap();

    let ix = build_init_ix(authority.pubkey());
    let bh = svm.latest_blockhash();
    let msg = Message::new_with_blockhash(&[ix], Some(&authority.pubkey()), &bh);
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[&authority]).unwrap();

    let res = svm.send_transaction(tx);
    assert!(res.is_ok(), "init failed: {:?}", res.err());

    let (pda, expected_bump) = counter_pda(&authority.pubkey());
    let acc = svm.get_account(&pda).expect("counter account missing");
    assert_eq!(acc.owner, probe::id());
    let mut data: &[u8] = &acc.data;
    let state = probe::Counter::try_deserialize(&mut data).unwrap();
    assert_eq!(state.authority, authority.pubkey());
    assert_eq!(state.value, 0);
    assert_eq!(state.bump, expected_bump);
}

#[test]
fn test_init_wrong_signer_fails() {
    let mut svm = load_svm();
    let victim = Keypair::new();
    let attacker = Keypair::new();
    svm.airdrop(&victim.pubkey(), 1_000_000_000).unwrap();
    svm.airdrop(&attacker.pubkey(), 1_000_000_000).unwrap();

    let (victim_pda, _) = counter_pda(&victim.pubkey());
    // Pass victim as non-signer while attacker signs the transaction as fee payer
    let ix = Instruction::new_with_bytes(
        probe::id(),
        &probe::instruction::Init {}.data(),
        vec![
            AccountMeta::new(victim.pubkey(), false),
            AccountMeta::new(victim_pda, false),
            AccountMeta::new_readonly(system_program::ID, false),
        ],
    );
    let bh = svm.latest_blockhash();
    let msg = Message::new_with_blockhash(&[ix], Some(&attacker.pubkey()), &bh);
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[&attacker]).unwrap();

    let res = svm.send_transaction(tx);
    assert!(res.is_err(), "init without authority signature must fail");
    assert!(svm.get_account(&victim_pda).is_none());
}

#[test]
fn test_increment_success_and_emit_cpi() {
    let mut svm = load_svm();
    let authority = Keypair::new();
    svm.airdrop(&authority.pubkey(), 1_000_000_000).unwrap();

    let (pda, _) = counter_pda(&authority.pubkey());

    // Init
    let bh = svm.latest_blockhash();
    let msg = Message::new_with_blockhash(&[build_init_ix(authority.pubkey())], Some(&authority.pubkey()), &bh);
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[&authority]).unwrap();
    svm.send_transaction(tx).unwrap();

    // Increment
    let bh = svm.latest_blockhash();
    let msg = Message::new_with_blockhash(
        &[build_increment_ix(authority.pubkey(), pda)],
        Some(&authority.pubkey()),
        &bh,
    );
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[&authority]).unwrap();
    let meta = svm.send_transaction(tx).expect("increment failed");

    // Verify Counter value == 1
    let acc = svm.get_account(&pda).unwrap();
    let mut data: &[u8] = &acc.data;
    let state = probe::Counter::try_deserialize(&mut data).unwrap();
    assert_eq!(state.value, 1);

    // Verify emit_cpi! event present in inner instructions
    let mut found_event = false;
    for inner_group in &meta.inner_instructions {
        for inner in inner_group {
            let ix_data = &inner.instruction.data;
            if ix_data.len() >= 16
                && &ix_data[0..8] == EVENT_IX_TAG_LE
                && &ix_data[8..16] == probe::CounterIncremented::DISCRIMINATOR
            {
                let evt = probe::CounterIncremented::try_from_slice(&ix_data[16..]).unwrap();
                assert_eq!(evt.authority, authority.pubkey());
                assert_eq!(evt.value, 1);
                found_event = true;
            }
        }
    }
    assert!(found_event, "CounterIncremented emit_cpi event not found in inner instructions");
}

#[test]
fn test_increment_wrong_signer_fails() {
    let mut svm = load_svm();
    let authority = Keypair::new();
    let attacker = Keypair::new();
    svm.airdrop(&authority.pubkey(), 1_000_000_000).unwrap();
    svm.airdrop(&attacker.pubkey(), 1_000_000_000).unwrap();

    let (pda, _) = counter_pda(&authority.pubkey());

    // Init by authority
    let bh = svm.latest_blockhash();
    let msg = Message::new_with_blockhash(&[build_init_ix(authority.pubkey())], Some(&authority.pubkey()), &bh);
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[&authority]).unwrap();
    svm.send_transaction(tx).unwrap();

    // Case A: attacker signs as authority while passing victim's counter PDA
    let bh = svm.latest_blockhash();
    let msg = Message::new_with_blockhash(
        &[build_increment_ix(attacker.pubkey(), pda)],
        Some(&attacker.pubkey()),
        &bh,
    );
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[&attacker]).unwrap();
    assert!(svm.send_transaction(tx).is_err(), "attacker must not increment victim counter");

    // Case B: pass victim authority without signature, attacker pays
    let ix = Instruction::new_with_bytes(
        probe::id(),
        &probe::instruction::Increment {}.data(),
        vec![
            AccountMeta::new_readonly(authority.pubkey(), false),
            AccountMeta::new(pda, false),
            AccountMeta::new_readonly(event_authority_pda(), false),
            AccountMeta::new_readonly(probe::id(), false),
        ],
    );
    let bh = svm.latest_blockhash();
    let msg = Message::new_with_blockhash(&[ix], Some(&attacker.pubkey()), &bh);
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[&attacker]).unwrap();
    assert!(svm.send_transaction(tx).is_err(), "unsigned authority must fail");

    // Value remains 0
    let acc = svm.get_account(&pda).unwrap();
    let mut data: &[u8] = &acc.data;
    let state = probe::Counter::try_deserialize(&mut data).unwrap();
    assert_eq!(state.value, 0);
}
