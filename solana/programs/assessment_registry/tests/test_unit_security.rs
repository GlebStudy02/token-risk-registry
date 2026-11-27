mod common;

use {
    anchor_lang::{
        prelude::{Clock, Pubkey},
        solana_program::instruction::{AccountMeta, Instruction},
        AccountSerialize, InstructionData, ToAccountMetas,
    },
    assessment_registry as reg,
    common::*,
    solana_account::Account,
    solana_keypair::Keypair,
    solana_signer::Signer,
};

const NF1_MAX_PUBLISH_CU: u64 = 60_000;

/// B13: Account substitution tests (another publisher's account, foreign program owner,
/// wrong account type / type cosplay, non-canonical bump).
#[test]
fn test_b13_account_substitutions() {
    let payer = Keypair::new();
    let upgrade_auth = Keypair::new();
    let admin = Keypair::new();
    let pub1 = Keypair::new();
    let pub2 = Keypair::new();
    let stranger = Keypair::new();
    let token_a = Pubkey::new_unique();

    let mut svm = new_svm_with_upgradeable_program(Some(upgrade_auth.pubkey()));
    svm.airdrop(&payer.pubkey(), 10_000_000_000).unwrap();
    let mut clock: Clock = svm.get_sysvar();
    clock.slot = 100;
    svm.set_sysvar(&clock);

    send_tx(&mut svm, &[ix_initialize(payer.pubkey(), upgrade_auth.pubkey(), program_data_pda(&reg::id()), admin.pubkey(), LOCAL_CHAIN_ID)], &payer, &[&payer, &upgrade_auth]).unwrap();
    send_tx(&mut svm, &[ix_add_publisher(payer.pubkey(), admin.pubkey(), pub1.pubkey())], &payer, &[&payer, &admin]).unwrap();
    send_tx(&mut svm, &[ix_add_publisher(payer.pubkey(), admin.pubkey(), pub2.pubkey())], &payer, &[&payer, &admin]).unwrap();
    send_tx(&mut svm, &[ix_register_subject(payer.pubkey(), pub1.pubkey(), LOCAL_CHAIN_ID, token_a)], &payer, &[&payer, &pub1]).unwrap();
    send_tx(&mut svm, &[ix_publish(payer.pubkey(), pub1.pubkey(), LOCAL_CHAIN_ID, token_a, 0, [7u8; 32], 2, 1, 90)], &payer, &[&payer, &pub1]).unwrap();

    let (reg_pda, _) = registry_pda();
    let (pub1_pda, _) = publisher_pda(&pub1.pubkey());
    let (pub2_pda, _) = publisher_pda(&pub2.pubkey());
    let (subj_pda, _) = subject_pda(LOCAL_CHAIN_ID, &token_a);
    let (a0_pda, _) = assessment_pda(&subj_pda, 0);
    let (a1_pda, _) = assessment_pda(&subj_pda, 1);

    // 1. Account of another publisher passed while stranger signs publish
    let ix_other_pub = Instruction::new_with_bytes(
        reg::id(),
        &reg::instruction::Publish {
            chain_id: LOCAL_CHAIN_ID,
            token: token_a,
            expected_index: 1,
            report_hash: [8u8; 32],
            risk_level: 1,
            method_version: 1,
            observed_slot: 95,
        }
        .data(),
        reg::accounts::Publish {
            payer: payer.pubkey(),
            publisher: stranger.pubkey(),
            registry: reg_pda,
            publisher_account: pub1_pda,
            subject: subj_pda,
            assessment: a1_pda,
            system_program: anchor_lang::solana_program::system_program::ID,
            event_authority: event_authority_pda(),
            program: reg::id(),
        }
        .to_account_metas(None),
    );
    assert_custom_error(send_tx(&mut svm, &[ix_other_pub], &payer, &[&payer, &stranger]), 2006);

    // 1b. Account of pub1 passed while pub2 signs revoke of pub1's assessment
    assert_custom_error(
        send_tx(&mut svm, &[ix_revoke(pub2.pubkey(), Some(pub1_pda), LOCAL_CHAIN_ID, token_a, 0, 1)], &payer, &[&payer, &pub2]),
        custom_err_code(reg::ErrorCode::UnauthorizedRevoker),
    );

    // 2. Account owned by another program at canonical publisher PDA
    let foreign_prog = Pubkey::new_unique();
    let (stranger_pda, stranger_bump) = publisher_pda(&stranger.pubkey());
    let fake_pub = reg::Publisher { authority: stranger.pubkey(), active: true, bump: stranger_bump };
    let mut fake_bytes = Vec::new();
    fake_pub.try_serialize(&mut fake_bytes).unwrap();
    svm.set_account(stranger_pda, Account { lamports: 1_000_000, data: fake_bytes, owner: foreign_prog, executable: false, rent_epoch: 0 }).unwrap();

    assert_custom_error(
        send_tx(&mut svm, &[ix_publish(payer.pubkey(), stranger.pubkey(), LOCAL_CHAIN_ID, token_a, 1, [8u8; 32], 1, 1, 95)], &payer, &[&payer, &stranger]),
        3007, // AccountOwnedByWrongProgram
    );
    assert_custom_error(
        send_tx(&mut svm, &[ix_add_publisher(payer.pubkey(), admin.pubkey(), stranger.pubkey())], &payer, &[&payer, &admin]),
        custom_err_code(reg::ErrorCode::InvalidAccountOwner),
    );

    // 3. Account of another type (Registry passed in place of Publisher in revoke -> AccountDiscriminatorMismatch)
    let ix_wrong_type = Instruction::new_with_bytes(
        reg::id(),
        &reg::instruction::Revoke { chain_id: LOCAL_CHAIN_ID, token: token_a, index: 0, reason: 1 }.data(),
        vec![
            AccountMeta::new_readonly(pub2.pubkey(), true),
            AccountMeta::new_readonly(reg_pda, false),
            AccountMeta::new_readonly(subj_pda, false),
            AccountMeta::new(a0_pda, false),
            AccountMeta::new_readonly(reg_pda, false),
            AccountMeta::new_readonly(event_authority_pda(), false),
            AccountMeta::new_readonly(reg::id(), false),
        ],
    );
    assert_custom_error(send_tx(&mut svm, &[ix_wrong_type], &payer, &[&payer, &pub2]), 3002);

    // 4. Non-canonical bump PDA rejected in revoke & publish
    let (_, canon_pub_bump) = publisher_pda(&pub2.pubkey());
    let (nc_pub_addr, nc_pub_bump) = (0..canon_pub_bump)
        .rev()
        .find_map(|b| {
            Pubkey::create_program_address(&[reg::PUBLISHER_SEED, pub2.pubkey().as_ref(), &[b]], &reg::id())
                .ok()
                .map(|a| (a, b))
        })
        .expect("must find non-canonical bump");
    let mut nc_bytes = Vec::new();
    reg::Publisher { authority: pub2.pubkey(), active: true, bump: nc_pub_bump }.try_serialize(&mut nc_bytes).unwrap();
    svm.set_account(nc_pub_addr, Account { lamports: 1_000_000, data: nc_bytes, owner: reg::id(), executable: false, rent_epoch: 0 }).unwrap();

    assert_custom_error(
        send_tx(&mut svm, &[ix_revoke(pub2.pubkey(), Some(nc_pub_addr), LOCAL_CHAIN_ID, token_a, 0, 1)], &payer, &[&payer, &pub2]),
        custom_err_code(reg::ErrorCode::UnauthorizedRevoker),
    );

    let (_, canon_a_bump) = assessment_pda(&subj_pda, 1);
    let nc_a_addr = (0..canon_a_bump)
        .rev()
        .find_map(|b| {
            Pubkey::create_program_address(&[reg::ASSESSMENT_SEED, subj_pda.as_ref(), &1u32.to_le_bytes(), &[b]], &reg::id()).ok()
        })
        .expect("must find non-canonical assessment bump");
    let ix_nc_assess = Instruction::new_with_bytes(
        reg::id(),
        &reg::instruction::Publish {
            chain_id: LOCAL_CHAIN_ID, token: token_a, expected_index: 1, report_hash: [9u8; 32], risk_level: 1, method_version: 1, observed_slot: 95,
        }
        .data(),
        reg::accounts::Publish {
            payer: payer.pubkey(), publisher: pub2.pubkey(), registry: reg_pda, publisher_account: pub2_pda,
            subject: subj_pda, assessment: nc_a_addr,
            system_program: anchor_lang::solana_program::system_program::ID,
            event_authority: event_authority_pda(), program: reg::id(),
        }
        .to_account_metas(None),
    );
    assert_custom_error(send_tx(&mut svm, &[ix_nc_assess], &payer, &[&payer, &pub2]), 2006);
}

/// Pre-funded PDA DoS resistance: transferring lamports ahead of init must not block creation.
#[test]
fn test_prefunded_pda_creation_all_accounts() {
    let payer = Keypair::new();
    let upgrade_auth = Keypair::new();
    let admin = Keypair::new();
    let pub1 = Keypair::new();
    let token = Pubkey::new_unique();

    let mut svm = new_svm_with_upgradeable_program(Some(upgrade_auth.pubkey()));
    svm.airdrop(&payer.pubkey(), 10_000_000_000).unwrap();
    let mut clock: Clock = svm.get_sysvar();
    clock.slot = 50;
    svm.set_sysvar(&clock);

    let (reg_pda, _) = registry_pda();
    let (pub_pda, _) = publisher_pda(&pub1.pubkey());
    let (subj_pda, _) = subject_pda(LOCAL_CHAIN_ID, &token);
    let (assess_pda, _) = assessment_pda(&subj_pda, 0);

    svm.airdrop(&reg_pda, 900_000).unwrap();
    svm.airdrop(&pub_pda, 900_000).unwrap();
    svm.airdrop(&subj_pda, 5_000_000).unwrap();
    svm.airdrop(&assess_pda, 5_000_000).unwrap();

    send_tx(&mut svm, &[ix_initialize(payer.pubkey(), upgrade_auth.pubkey(), program_data_pda(&reg::id()), admin.pubkey(), LOCAL_CHAIN_ID)], &payer, &[&payer, &upgrade_auth]).expect("init on pre-funded PDA");
    send_tx(&mut svm, &[ix_add_publisher(payer.pubkey(), admin.pubkey(), pub1.pubkey())], &payer, &[&payer, &admin]).expect("add_publisher on pre-funded PDA");
    send_tx(&mut svm, &[ix_register_subject(payer.pubkey(), pub1.pubkey(), LOCAL_CHAIN_ID, token)], &payer, &[&payer, &pub1]).expect("register_subject on pre-funded PDA");
    assert!(svm.get_account(&subj_pda).unwrap().lamports >= 5_000_000);
    send_tx(&mut svm, &[ix_publish(payer.pubkey(), pub1.pubkey(), LOCAL_CHAIN_ID, token, 0, [0x42u8; 32], 3, 1, 50)], &payer, &[&payer, &pub1]).expect("publish on pre-funded PDA");
    assert!(svm.get_account(&assess_pda).unwrap().lamports >= 5_000_000);
}

/// NF1 compute unit measurements across all instructions + 1st, 100th, 1000th publish in LiteSVM.
#[test]
fn test_nf1_compute_units_litesvm() {
    let payer = Keypair::new();
    let upgrade_auth = Keypair::new();
    let admin = Keypair::new();
    let next_admin = Keypair::new();
    let pub1 = Keypair::new();
    let token = Pubkey::new_unique();

    let mut svm = new_svm_with_upgradeable_program(Some(upgrade_auth.pubkey()));
    svm.airdrop(&payer.pubkey(), 100_000_000_000).unwrap();
    let mut clock: Clock = svm.get_sysvar();
    clock.slot = 10_000;
    svm.set_sysvar(&clock);

    let cu_init = send_tx(&mut svm, &[ix_initialize(payer.pubkey(), upgrade_auth.pubkey(), program_data_pda(&reg::id()), admin.pubkey(), LOCAL_CHAIN_ID)], &payer, &[&payer, &upgrade_auth]).unwrap().compute_units_consumed;
    let cu_add_pub = send_tx(&mut svm, &[ix_add_publisher(payer.pubkey(), admin.pubkey(), pub1.pubkey())], &payer, &[&payer, &admin]).unwrap().compute_units_consumed;
    let cu_reg_subj = send_tx(&mut svm, &[ix_register_subject(payer.pubkey(), pub1.pubkey(), LOCAL_CHAIN_ID, token)], &payer, &[&payer, &pub1]).unwrap().compute_units_consumed;

    let mut cu_pub_1st = 0;
    let mut cu_pub_100th = 0;
    let mut cu_pub_1000th = 0;
    for i in 0u32..1000 {
        let mut h = [0u8; 32];
        h[0..4].copy_from_slice(&(i + 1).to_le_bytes());
        let meta = send_tx(&mut svm, &[ix_publish(payer.pubkey(), pub1.pubkey(), LOCAL_CHAIN_ID, token, i, h, (i % 6) as u8, 1, 1000 + i as u64)], &payer, &[&payer, &pub1]).unwrap();
        if i == 0 { cu_pub_1st = meta.compute_units_consumed; }
        if i == 99 { cu_pub_100th = meta.compute_units_consumed; }
        if i == 999 { cu_pub_1000th = meta.compute_units_consumed; }
    }

    let (pub1_pda, _) = publisher_pda(&pub1.pubkey());
    let cu_revoke_pub = send_tx(&mut svm, &[ix_revoke(pub1.pubkey(), Some(pub1_pda), LOCAL_CHAIN_ID, token, 0, 1)], &payer, &[&payer, &pub1]).unwrap().compute_units_consumed;
    let cu_pause = send_tx(&mut svm, &[ix_pause(admin.pubkey())], &payer, &[&payer, &admin]).unwrap().compute_units_consumed;
    let cu_revoke_adm = send_tx(&mut svm, &[ix_revoke(admin.pubkey(), None, LOCAL_CHAIN_ID, token, 1, 3)], &payer, &[&payer, &admin]).unwrap().compute_units_consumed;
    let cu_unpause = send_tx(&mut svm, &[ix_unpause(admin.pubkey())], &payer, &[&payer, &admin]).unwrap().compute_units_consumed;
    let cu_rem_pub = send_tx(&mut svm, &[ix_remove_publisher(admin.pubkey(), pub1.pubkey())], &payer, &[&payer, &admin]).unwrap().compute_units_consumed;
    let cu_transfer = send_tx(&mut svm, &[ix_transfer_ownership(admin.pubkey(), next_admin.pubkey())], &payer, &[&payer, &admin]).unwrap().compute_units_consumed;
    let cu_accept = send_tx(&mut svm, &[ix_accept_ownership(next_admin.pubkey())], &payer, &[&payer, &next_admin]).unwrap().compute_units_consumed;

    println!("CU_SUMMARY initialize={}", cu_init);
    println!("CU_SUMMARY add_publisher={}", cu_add_pub);
    println!("CU_SUMMARY register_subject={}", cu_reg_subj);
    println!("CU_SUMMARY publish_1st={}", cu_pub_1st);
    println!("CU_SUMMARY publish_100th={}", cu_pub_100th);
    println!("CU_SUMMARY publish_1000th={}", cu_pub_1000th);
    println!("CU_SUMMARY revoke_by_publisher={}", cu_revoke_pub);
    println!("CU_SUMMARY revoke_by_admin={}", cu_revoke_adm);
    println!("CU_SUMMARY pause={}", cu_pause);
    println!("CU_SUMMARY unpause={}", cu_unpause);
    println!("CU_SUMMARY remove_publisher={}", cu_rem_pub);
    println!("CU_SUMMARY transfer_ownership={}", cu_transfer);
    println!("CU_SUMMARY accept_ownership={}", cu_accept);

    assert!(cu_pub_1st <= NF1_MAX_PUBLISH_CU, "NF1 exceeded on 1st publish: {} > {}", cu_pub_1st, NF1_MAX_PUBLISH_CU);
    assert!(cu_pub_100th <= NF1_MAX_PUBLISH_CU, "NF1 exceeded on 100th publish: {} > {}", cu_pub_100th, NF1_MAX_PUBLISH_CU);
    assert!(cu_pub_1000th <= NF1_MAX_PUBLISH_CU, "NF1 exceeded on 1000th publish: {} > {}", cu_pub_1000th, NF1_MAX_PUBLISH_CU);
}
