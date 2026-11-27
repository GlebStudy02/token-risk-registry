mod common;

use {
    anchor_lang::{
        prelude::{Clock, Pubkey},
        solana_program::instruction::Instruction,
        AccountSerialize, InstructionData, Space, ToAccountMetas,
    },
    assessment_registry as reg,
    common::*,
    litesvm::LiteSVM,
    solana_account::Account,
    solana_keypair::Keypair,
    solana_signer::Signer,
};

struct TestEnv {
    svm: LiteSVM,
    payer: Keypair,
    admin: Keypair,
    next_admin: Keypair,
    pub1: Keypair,
    pub2: Keypair,
    stranger: Keypair,
    token_a: Pubkey,
}

fn setup_initialized() -> TestEnv {
    let payer = Keypair::new();
    let upgrade_auth = Keypair::new();
    let admin = Keypair::new();
    let next_admin = Keypair::new();
    let pub1 = Keypair::new();
    let pub2 = Keypair::new();
    let stranger = Keypair::new();

    let mut svm = new_svm_with_upgradeable_program(Some(upgrade_auth.pubkey()));
    svm.airdrop(&payer.pubkey(), 10_000_000_000).unwrap();

    let mut clock: Clock = svm.get_sysvar();
    clock.slot = 100;
    svm.set_sysvar(&clock);

    let ix = ix_initialize(
        payer.pubkey(),
        upgrade_auth.pubkey(),
        program_data_pda(&reg::id()),
        admin.pubkey(),
        LOCAL_CHAIN_ID,
    );
    let meta = send_tx(&mut svm, &[ix], &payer, &[&payer, &upgrade_auth]).expect("init failed");
    assert_eq!(
        extract_events(&meta),
        vec![DecodedEvent::OwnershipTransferred(reg::OwnershipTransferred {
            previous_owner: Pubkey::default(),
            new_owner: admin.pubkey(),
        })]
    );

    TestEnv {
        svm,
        payer,
        admin,
        next_admin,
        pub1,
        pub2,
        stranger,
        token_a: Pubkey::new_unique(),
    }
}

#[test]
fn test_account_sizes_match_spec() {
    assert_eq!(8 + reg::Subject::INIT_SPACE, 61);
    assert_eq!(8 + reg::Assessment::INIT_SPACE, 121);
    assert_eq!(8 + reg::Registry::INIT_SPACE, 82);
    assert_eq!(8 + reg::Publisher::INIT_SPACE, 42);
}

#[test]
fn test_o1_initialize_success_and_negatives() {
    let payer = Keypair::new();
    let upgrade_auth = Keypair::new();
    let admin = Keypair::new();
    let attacker = Keypair::new();
    let mut svm = new_svm_with_upgradeable_program(Some(upgrade_auth.pubkey()));
    svm.airdrop(&payer.pubkey(), 10_000_000_000).unwrap();

    // Negative 1 (нет прав): non-upgrade-authority caller
    let ix_bad_auth = ix_initialize(
        payer.pubkey(),
        attacker.pubkey(),
        program_data_pda(&reg::id()),
        admin.pubkey(),
        LOCAL_CHAIN_ID,
    );
    assert_custom_error(
        send_tx(&mut svm, &[ix_bad_auth], &payer, &[&payer, &attacker]),
        custom_err_code(reg::ErrorCode::UnauthorizedInitializer),
    );

    // Negative 2 (нет прав / B13): fake ProgramData claiming attacker is upgrade authority
    let fake_pd_addr = Pubkey::new_unique();
    let pd_bytes = encode_program_data_header(0, Some(attacker.pubkey()));
    svm.set_account(
        fake_pd_addr,
        Account {
            lamports: 1_000_000_000,
            data: pd_bytes,
            owner: bpf_loader_v3_id(),
            executable: false,
            rent_epoch: 0,
        },
    )
    .unwrap();
    let ix_fake_pd = ix_initialize(
        payer.pubkey(),
        attacker.pubkey(),
        fake_pd_addr,
        admin.pubkey(),
        LOCAL_CHAIN_ID,
    );
    assert_custom_error(
        send_tx(&mut svm, &[ix_fake_pd], &payer, &[&payer, &attacker]),
        custom_err_code(reg::ErrorCode::UnauthorizedInitializer),
    );

    // Negative 3 & 4 (неверный вход): zero admin, zero chain_id
    assert_custom_error(
        send_tx(
            &mut svm,
            &[ix_initialize(payer.pubkey(), upgrade_auth.pubkey(), program_data_pda(&reg::id()), Pubkey::default(), LOCAL_CHAIN_ID)],
            &payer,
            &[&payer, &upgrade_auth],
        ),
        custom_err_code(reg::ErrorCode::InvalidAdminAddress),
    );
    assert_custom_error(
        send_tx(
            &mut svm,
            &[ix_initialize(payer.pubkey(), upgrade_auth.pubkey(), program_data_pda(&reg::id()), admin.pubkey(), 0)],
            &payer,
            &[&payer, &upgrade_auth],
        ),
        custom_err_code(reg::ErrorCode::InvalidChainId),
    );

    // Positive
    let ix_ok = ix_initialize(
        payer.pubkey(),
        upgrade_auth.pubkey(),
        program_data_pda(&reg::id()),
        admin.pubkey(),
        LOCAL_CHAIN_ID,
    );
    let meta = send_tx(&mut svm, &[ix_ok], &payer, &[&payer, &upgrade_auth]).expect("init failed");
    assert_eq!(
        extract_events(&meta),
        vec![DecodedEvent::OwnershipTransferred(reg::OwnershipTransferred {
            previous_owner: Pubkey::default(),
            new_owner: admin.pubkey(),
        })]
    );

    let (reg_pda, expected_bump) = registry_pda();
    let state: reg::Registry = read_account(&svm, &reg_pda);
    assert_eq!(state.admin, admin.pubkey());
    assert_eq!(state.pending_admin, Pubkey::default());
    assert!(!state.paused);
    assert_eq!(state.chain_id, LOCAL_CHAIN_ID);
    assert_eq!(state.bump, expected_bump);

    // Negative 5 (конфликт): duplicate initialize
    let ix_dup = ix_initialize(
        payer.pubkey(),
        upgrade_auth.pubkey(),
        program_data_pda(&reg::id()),
        admin.pubkey(),
        LOCAL_CHAIN_ID,
    );
    assert!(send_tx(&mut svm, &[ix_dup], &payer, &[&payer, &upgrade_auth]).is_err());
}

#[test]
fn test_o4_o5_publisher_management() {
    let mut env = setup_initialized();

    // O4 Negative (нет прав) & (неверный вход)
    assert_custom_error(
        send_tx(&mut env.svm, &[ix_add_publisher(env.payer.pubkey(), env.stranger.pubkey(), env.pub1.pubkey())], &env.payer, &[&env.payer, &env.stranger]),
        custom_err_code(reg::ErrorCode::UnauthorizedAdmin),
    );
    assert_custom_error(
        send_tx(&mut env.svm, &[ix_add_publisher(env.payer.pubkey(), env.admin.pubkey(), Pubkey::default())], &env.payer, &[&env.payer, &env.admin]),
        custom_err_code(reg::ErrorCode::InvalidPublisherAddress),
    );

    // O4 Positive (also while paused, B9)
    send_tx(&mut env.svm, &[ix_pause(env.admin.pubkey())], &env.payer, &[&env.payer, &env.admin]).unwrap();
    let meta = send_tx(&mut env.svm, &[ix_add_publisher(env.payer.pubkey(), env.admin.pubkey(), env.pub1.pubkey())], &env.payer, &[&env.payer, &env.admin]).unwrap();
    assert_eq!(extract_events(&meta), vec![DecodedEvent::PublisherAdded(reg::PublisherAdded { publisher: env.pub1.pubkey() })]);
    let (pub1_pda, pub1_bump) = publisher_pda(&env.pub1.pubkey());
    let pub_state: reg::Publisher = read_account(&env.svm, &pub1_pda);
    assert!(pub_state.active);
    assert_eq!(pub_state.bump, pub1_bump);
    let lamports_before = env.svm.get_account(&pub1_pda).unwrap().lamports;

    // O4 Negative (конфликт): already active
    assert_custom_error(
        send_tx(&mut env.svm, &[ix_add_publisher(env.payer.pubkey(), env.admin.pubkey(), env.pub1.pubkey())], &env.payer, &[&env.payer, &env.admin]),
        custom_err_code(reg::ErrorCode::ConflictPublisherAlreadyActive),
    );

    // O5 Negative (нет прав), Positive (not closed P-11), Negative (конфликт), and Reactivation
    assert_custom_error(
        send_tx(&mut env.svm, &[ix_remove_publisher(env.stranger.pubkey(), env.pub1.pubkey())], &env.payer, &[&env.payer, &env.stranger]),
        custom_err_code(reg::ErrorCode::UnauthorizedAdmin),
    );
    let meta = send_tx(&mut env.svm, &[ix_remove_publisher(env.admin.pubkey(), env.pub1.pubkey())], &env.payer, &[&env.payer, &env.admin]).unwrap();
    assert_eq!(extract_events(&meta), vec![DecodedEvent::PublisherRemoved(reg::PublisherRemoved { publisher: env.pub1.pubkey() })]);
    assert!(!read_account::<reg::Publisher>(&env.svm, &pub1_pda).active);
    assert_eq!(env.svm.get_account(&pub1_pda).unwrap().lamports, lamports_before);

    assert_custom_error(
        send_tx(&mut env.svm, &[ix_remove_publisher(env.admin.pubkey(), env.pub1.pubkey())], &env.payer, &[&env.payer, &env.admin]),
        custom_err_code(reg::ErrorCode::ConflictPublisherNotActive),
    );

    let meta = send_tx(&mut env.svm, &[ix_add_publisher(env.payer.pubkey(), env.admin.pubkey(), env.pub1.pubkey())], &env.payer, &[&env.payer, &env.admin]).unwrap();
    assert_eq!(extract_events(&meta), vec![DecodedEvent::PublisherAdded(reg::PublisherAdded { publisher: env.pub1.pubkey() })]);
    assert!(read_account::<reg::Publisher>(&env.svm, &pub1_pda).active);
}

#[test]
fn test_o2a_register_subject_positive_and_negatives() {
    let mut env = setup_initialized();
    send_tx(&mut env.svm, &[ix_add_publisher(env.payer.pubkey(), env.admin.pubkey(), env.pub1.pubkey())], &env.payer, &[&env.payer, &env.admin]).unwrap();

    // Negative 1 (пауза): checked FIRST
    send_tx(&mut env.svm, &[ix_pause(env.admin.pubkey())], &env.payer, &[&env.payer, &env.admin]).unwrap();
    assert_custom_error(
        send_tx(&mut env.svm, &[ix_register_subject(env.payer.pubkey(), env.pub1.pubkey(), 999, Pubkey::default())], &env.payer, &[&env.payer, &env.pub1]),
        custom_err_code(reg::ErrorCode::PausedEnforced),
    );
    send_tx(&mut env.svm, &[ix_unpause(env.admin.pubkey())], &env.payer, &[&env.payer, &env.admin]).unwrap();

    // Negative 2 (нет прав): stranger & removed publisher
    assert_custom_error(
        send_tx(&mut env.svm, &[ix_register_subject(env.payer.pubkey(), env.stranger.pubkey(), LOCAL_CHAIN_ID, env.token_a)], &env.payer, &[&env.payer, &env.stranger]),
        3012,
    );
    send_tx(&mut env.svm, &[ix_remove_publisher(env.admin.pubkey(), env.pub1.pubkey())], &env.payer, &[&env.payer, &env.admin]).unwrap();
    assert_custom_error(
        send_tx(&mut env.svm, &[ix_register_subject(env.payer.pubkey(), env.pub1.pubkey(), LOCAL_CHAIN_ID, env.token_a)], &env.payer, &[&env.payer, &env.pub1]),
        custom_err_code(reg::ErrorCode::UnauthorizedPublisher),
    );
    send_tx(&mut env.svm, &[ix_add_publisher(env.payer.pubkey(), env.admin.pubkey(), env.pub1.pubkey())], &env.payer, &[&env.payer, &env.admin]).unwrap();

    // Negative 3 (неверный вход): wrong chain_id, zero token
    assert_custom_error(
        send_tx(&mut env.svm, &[ix_register_subject(env.payer.pubkey(), env.pub1.pubkey(), 101, env.token_a)], &env.payer, &[&env.payer, &env.pub1]),
        custom_err_code(reg::ErrorCode::InvalidChainId),
    );
    assert_custom_error(
        send_tx(&mut env.svm, &[ix_register_subject(env.payer.pubkey(), env.pub1.pubkey(), LOCAL_CHAIN_ID, Pubkey::default())], &env.payer, &[&env.payer, &env.pub1]),
        custom_err_code(reg::ErrorCode::InvalidTokenAddress),
    );

    // Positive (separate payer, pub1 has 0 lamports - P-13)
    assert_eq!(env.svm.get_account(&env.pub1.pubkey()).map(|a| a.lamports).unwrap_or(0), 0);
    let meta = send_tx(&mut env.svm, &[ix_register_subject(env.payer.pubkey(), env.pub1.pubkey(), LOCAL_CHAIN_ID, env.token_a)], &env.payer, &[&env.payer, &env.pub1]).unwrap();
    assert_eq!(extract_events(&meta), vec![DecodedEvent::SubjectRegistered(reg::SubjectRegistered { chain_id: LOCAL_CHAIN_ID, token: env.token_a })]);

    let (subj_pda, expected_bump) = subject_pda(LOCAL_CHAIN_ID, &env.token_a);
    assert_eq!(env.svm.get_account(&subj_pda).unwrap().data.len(), 61);
    let subj: reg::Subject = read_account(&env.svm, &subj_pda);
    assert_eq!(subj.count, 0);
    assert_eq!(subj.last_observed_slot, 0);
    assert_eq!(subj.bump, expected_bump);

    // Negative 4 (конфликт): duplicate register_subject
    assert!(send_tx(&mut env.svm, &[ix_register_subject(env.payer.pubkey(), env.pub1.pubkey(), LOCAL_CHAIN_ID, env.token_a)], &env.payer, &[&env.payer, &env.pub1]).is_err());
}

#[test]
fn test_o2_publish_positive_and_all_negatives() {
    let mut env = setup_initialized();
    send_tx(&mut env.svm, &[ix_add_publisher(env.payer.pubkey(), env.admin.pubkey(), env.pub1.pubkey())], &env.payer, &[&env.payer, &env.admin]).unwrap();
    send_tx(&mut env.svm, &[ix_register_subject(env.payer.pubkey(), env.pub1.pubkey(), LOCAL_CHAIN_ID, env.token_a)], &env.payer, &[&env.payer, &env.pub1]).unwrap();

    let h1 = [0x11u8; 32];
    let h2 = [0x22u8; 32];

    // Negative 1 (пауза)
    send_tx(&mut env.svm, &[ix_pause(env.admin.pubkey())], &env.payer, &[&env.payer, &env.admin]).unwrap();
    assert_custom_error(
        send_tx(&mut env.svm, &[ix_publish(env.payer.pubkey(), env.pub1.pubkey(), LOCAL_CHAIN_ID, env.token_a, 0, h1, 1, 1, 90)], &env.payer, &[&env.payer, &env.pub1]),
        custom_err_code(reg::ErrorCode::PausedEnforced),
    );
    send_tx(&mut env.svm, &[ix_unpause(env.admin.pubkey())], &env.payer, &[&env.payer, &env.admin]).unwrap();

    // Negative 2 (нет прав)
    send_tx(&mut env.svm, &[ix_remove_publisher(env.admin.pubkey(), env.pub1.pubkey())], &env.payer, &[&env.payer, &env.admin]).unwrap();
    assert_custom_error(
        send_tx(&mut env.svm, &[ix_publish(env.payer.pubkey(), env.pub1.pubkey(), LOCAL_CHAIN_ID, env.token_a, 0, h1, 1, 1, 90)], &env.payer, &[&env.payer, &env.pub1]),
        custom_err_code(reg::ErrorCode::UnauthorizedPublisher),
    );
    send_tx(&mut env.svm, &[ix_add_publisher(env.payer.pubkey(), env.admin.pubkey(), env.pub1.pubkey())], &env.payer, &[&env.payer, &env.admin]).unwrap();

    // Negative 3a..3f (неверный вход) - pass existing subject PDA so Anchor deserializes accounts and evaluates preconditions in order
    let (subj_pda_existing, _) = subject_pda(LOCAL_CHAIN_ID, &env.token_a);
    let (a0_pda_existing, _) = assessment_pda(&subj_pda_existing, 0);
    let (reg_pda_cur, _) = registry_pda();
    let (pub1_pda_cur, _) = publisher_pda(&env.pub1.pubkey());
    let ix_pub_bad_chain = Instruction::new_with_bytes(
        reg::id(),
        &reg::instruction::Publish { chain_id: 101, token: env.token_a, expected_index: 0, report_hash: h1, risk_level: 1, method_version: 1, observed_slot: 90 }.data(),
        reg::accounts::Publish {
            payer: env.payer.pubkey(), publisher: env.pub1.pubkey(), registry: reg_pda_cur, publisher_account: pub1_pda_cur,
            subject: subj_pda_existing, assessment: a0_pda_existing,
            system_program: anchor_lang::solana_program::system_program::ID, event_authority: event_authority_pda(), program: reg::id(),
        }.to_account_metas(None),
    );
    assert_custom_error(send_tx(&mut env.svm, &[ix_pub_bad_chain], &env.payer, &[&env.payer, &env.pub1]), custom_err_code(reg::ErrorCode::InvalidChainId));

    let ix_pub_zero_tok = Instruction::new_with_bytes(
        reg::id(),
        &reg::instruction::Publish { chain_id: LOCAL_CHAIN_ID, token: Pubkey::default(), expected_index: 0, report_hash: h1, risk_level: 1, method_version: 1, observed_slot: 90 }.data(),
        reg::accounts::Publish {
            payer: env.payer.pubkey(), publisher: env.pub1.pubkey(), registry: reg_pda_cur, publisher_account: pub1_pda_cur,
            subject: subj_pda_existing, assessment: a0_pda_existing,
            system_program: anchor_lang::solana_program::system_program::ID, event_authority: event_authority_pda(), program: reg::id(),
        }.to_account_metas(None),
    );
    assert_custom_error(send_tx(&mut env.svm, &[ix_pub_zero_tok], &env.payer, &[&env.payer, &env.pub1]), custom_err_code(reg::ErrorCode::InvalidTokenAddress));
    assert_custom_error(send_tx(&mut env.svm, &[ix_publish(env.payer.pubkey(), env.pub1.pubkey(), LOCAL_CHAIN_ID, env.token_a, 0, [0u8; 32], 1, 1, 90)], &env.payer, &[&env.payer, &env.pub1]), custom_err_code(reg::ErrorCode::InvalidReportHash));
    assert_custom_error(send_tx(&mut env.svm, &[ix_publish(env.payer.pubkey(), env.pub1.pubkey(), LOCAL_CHAIN_ID, env.token_a, 0, h1, 1, 0, 90)], &env.payer, &[&env.payer, &env.pub1]), custom_err_code(reg::ErrorCode::InvalidMethodVersion));
    assert_custom_error(send_tx(&mut env.svm, &[ix_publish(env.payer.pubkey(), env.pub1.pubkey(), LOCAL_CHAIN_ID, env.token_a, 0, h1, 6, 1, 90)], &env.payer, &[&env.payer, &env.pub1]), custom_err_code(reg::ErrorCode::InvalidRiskLevel));
    assert_custom_error(send_tx(&mut env.svm, &[ix_publish(env.payer.pubkey(), env.pub1.pubkey(), LOCAL_CHAIN_ID, env.token_a, 0, h1, 1, 1, 101)], &env.payer, &[&env.payer, &env.pub1]), custom_err_code(reg::ErrorCode::InvalidObservedSlot));

    // Negative 4 (конфликт): expected_index != count
    assert_custom_error(send_tx(&mut env.svm, &[ix_publish(env.payer.pubkey(), env.pub1.pubkey(), LOCAL_CHAIN_ID, env.token_a, 1, h1, 1, 1, 90)], &env.payer, &[&env.payer, &env.pub1]), custom_err_code(reg::ErrorCode::ConflictUnexpectedIndex));

    // Positive: publish index 0..=5
    let (subj_pda, _) = subject_pda(LOCAL_CHAIN_ID, &env.token_a);
    for lvl in 0u8..=5 {
        let obs = if lvl <= 1 { 90 } else { 100 };
        let h = [lvl + 1; 32];
        let meta = send_tx(&mut env.svm, &[ix_publish(env.payer.pubkey(), env.pub1.pubkey(), LOCAL_CHAIN_ID, env.token_a, lvl as u32, h, lvl, (lvl as u16) + 1, obs)], &env.payer, &[&env.payer, &env.pub1]).unwrap();
        assert_eq!(extract_events(&meta), vec![DecodedEvent::AssessmentPublished(reg::AssessmentPublished {
            chain_id: LOCAL_CHAIN_ID, token: env.token_a, index: lvl as u32, report_hash: h, risk_level: lvl, method_version: (lvl as u16) + 1, observed_slot: obs, publisher: env.pub1.pubkey(),
        })]);
        let (a_pda, expected_bump) = assessment_pda(&subj_pda, lvl as u32);
        assert_eq!(env.svm.get_account(&a_pda).unwrap().data.len(), 121);
        let a: reg::Assessment = read_account(&env.svm, &a_pda);
        assert_eq!(a.subject, subj_pda);
        assert_eq!(a.index, lvl as u32);
        assert_eq!(a.report_hash, h);
        assert_eq!(a.revoke_reason, 0);
        assert_eq!(a.bump, expected_bump);
    }

    let subj: reg::Subject = read_account(&env.svm, &subj_pda);
    assert_eq!(subj.count, 6);
    assert_eq!(subj.last_observed_slot, 100);

    // Negative 5 & 6 (конфликт): observed_slot order (checked before expected_index) and replay
    assert_custom_error(send_tx(&mut env.svm, &[ix_publish(env.payer.pubkey(), env.pub1.pubkey(), LOCAL_CHAIN_ID, env.token_a, 99, h2, 2, 1, 99)], &env.payer, &[&env.payer, &env.pub1]), custom_err_code(reg::ErrorCode::ConflictObservedSlotOrder));
    assert_custom_error(send_tx(&mut env.svm, &[ix_publish(env.payer.pubkey(), env.pub1.pubkey(), LOCAL_CHAIN_ID, env.token_a, 0, h2, 2, 1, 100)], &env.payer, &[&env.payer, &env.pub1]), 0);

    // Negative 7 (конфликт / B4): count == u32::MAX
    let mut subj_acc = env.svm.get_account(&subj_pda).unwrap();
    let max_subj = reg::Subject { chain_id: LOCAL_CHAIN_ID, mint: env.token_a, count: u32::MAX, last_observed_slot: 100, bump: subj.bump };
    let mut buf = Vec::new();
    max_subj.try_serialize(&mut buf).unwrap();
    subj_acc.data = buf;
    env.svm.set_account(subj_pda, subj_acc).unwrap();
    assert_custom_error(send_tx(&mut env.svm, &[ix_publish(env.payer.pubkey(), env.pub1.pubkey(), LOCAL_CHAIN_ID, env.token_a, u32::MAX, h2, 2, 1, 100)], &env.payer, &[&env.payer, &env.pub1]), custom_err_code(reg::ErrorCode::ConflictCountOverflow));
}

#[test]
fn test_o3_revoke_positive_and_all_negatives() {
    let mut env = setup_initialized();
    send_tx(&mut env.svm, &[ix_add_publisher(env.payer.pubkey(), env.admin.pubkey(), env.pub1.pubkey())], &env.payer, &[&env.payer, &env.admin]).unwrap();
    send_tx(&mut env.svm, &[ix_add_publisher(env.payer.pubkey(), env.admin.pubkey(), env.pub2.pubkey())], &env.payer, &[&env.payer, &env.admin]).unwrap();
    send_tx(&mut env.svm, &[ix_register_subject(env.payer.pubkey(), env.pub1.pubkey(), LOCAL_CHAIN_ID, env.token_a)], &env.payer, &[&env.payer, &env.pub1]).unwrap();
    send_tx(&mut env.svm, &[ix_publish(env.payer.pubkey(), env.pub1.pubkey(), LOCAL_CHAIN_ID, env.token_a, 0, [1u8; 32], 2, 1, 90)], &env.payer, &[&env.payer, &env.pub1]).unwrap();
    send_tx(&mut env.svm, &[ix_publish(env.payer.pubkey(), env.pub1.pubkey(), LOCAL_CHAIN_ID, env.token_a, 1, [2u8; 32], 3, 1, 95)], &env.payer, &[&env.payer, &env.pub1]).unwrap();

    let (pub1_pda, _) = publisher_pda(&env.pub1.pubkey());
    let (pub2_pda, _) = publisher_pda(&env.pub2.pubkey());
    let (subj_pda, _) = subject_pda(LOCAL_CHAIN_ID, &env.token_a);

    // Negative 1 (неверный вход) checked BEFORE UnauthorizedRevoker
    let (reg_pda_cur, _) = registry_pda();
    let (a0_pda, _) = assessment_pda(&subj_pda, 0);
    assert_custom_error(send_tx(&mut env.svm, &[ix_revoke(env.stranger.pubkey(), None, LOCAL_CHAIN_ID, env.token_a, 0, 0)], &env.payer, &[&env.payer, &env.stranger]), custom_err_code(reg::ErrorCode::InvalidRevokeReason));
    assert_custom_error(send_tx(&mut env.svm, &[ix_revoke(env.stranger.pubkey(), None, LOCAL_CHAIN_ID, env.token_a, 0, 5)], &env.payer, &[&env.payer, &env.stranger]), custom_err_code(reg::ErrorCode::InvalidRevokeReason));
    let ix_rev_bad_chain = Instruction::new_with_bytes(
        reg::id(),
        &reg::instruction::Revoke { chain_id: 101, token: env.token_a, index: 0, reason: 1 }.data(),
        reg::accounts::Revoke {
            authority: env.stranger.pubkey(), registry: reg_pda_cur, subject: subj_pda, assessment: a0_pda,
            publisher_account: None, event_authority: event_authority_pda(), program: reg::id(),
        }.to_account_metas(None),
    );
    assert_custom_error(send_tx(&mut env.svm, &[ix_rev_bad_chain], &env.payer, &[&env.payer, &env.stranger]), custom_err_code(reg::ErrorCode::InvalidChainId));
    let ix_rev_zero_tok = Instruction::new_with_bytes(
        reg::id(),
        &reg::instruction::Revoke { chain_id: LOCAL_CHAIN_ID, token: Pubkey::default(), index: 0, reason: 1 }.data(),
        reg::accounts::Revoke {
            authority: env.stranger.pubkey(), registry: reg_pda_cur, subject: subj_pda, assessment: a0_pda,
            publisher_account: None, event_authority: event_authority_pda(), program: reg::id(),
        }.to_account_metas(None),
    );
    assert_custom_error(send_tx(&mut env.svm, &[ix_rev_zero_tok], &env.payer, &[&env.payer, &env.stranger]), custom_err_code(reg::ErrorCode::InvalidTokenAddress));

    // Negative 2 (не найдено)
    assert_custom_error(send_tx(&mut env.svm, &[ix_revoke(env.stranger.pubkey(), None, LOCAL_CHAIN_ID, env.token_a, 99, 1)], &env.payer, &[&env.payer, &env.stranger]), 3012);

    // Negative 3 (нет прав): stranger, other active pub, removed pub
    assert_custom_error(send_tx(&mut env.svm, &[ix_revoke(env.stranger.pubkey(), None, LOCAL_CHAIN_ID, env.token_a, 0, 1)], &env.payer, &[&env.payer, &env.stranger]), custom_err_code(reg::ErrorCode::UnauthorizedRevoker));
    assert_custom_error(send_tx(&mut env.svm, &[ix_revoke(env.pub2.pubkey(), Some(pub2_pda), LOCAL_CHAIN_ID, env.token_a, 0, 1)], &env.payer, &[&env.payer, &env.pub2]), custom_err_code(reg::ErrorCode::UnauthorizedRevoker));
    send_tx(&mut env.svm, &[ix_remove_publisher(env.admin.pubkey(), env.pub1.pubkey())], &env.payer, &[&env.payer, &env.admin]).unwrap();
    assert_custom_error(send_tx(&mut env.svm, &[ix_revoke(env.pub1.pubkey(), Some(pub1_pda), LOCAL_CHAIN_ID, env.token_a, 0, 1)], &env.payer, &[&env.payer, &env.pub1]), custom_err_code(reg::ErrorCode::UnauthorizedRevoker));
    send_tx(&mut env.svm, &[ix_add_publisher(env.payer.pubkey(), env.admin.pubkey(), env.pub1.pubkey())], &env.payer, &[&env.payer, &env.admin]).unwrap();

    // Negative 4 (пауза) + Positive (admin on pause, P-6)
    send_tx(&mut env.svm, &[ix_pause(env.admin.pubkey())], &env.payer, &[&env.payer, &env.admin]).unwrap();
    assert_custom_error(send_tx(&mut env.svm, &[ix_revoke(env.pub1.pubkey(), Some(pub1_pda), LOCAL_CHAIN_ID, env.token_a, 0, 1)], &env.payer, &[&env.payer, &env.pub1]), custom_err_code(reg::ErrorCode::PausedEnforced));

    let meta = send_tx(&mut env.svm, &[ix_revoke(env.admin.pubkey(), None, LOCAL_CHAIN_ID, env.token_a, 1, 3)], &env.payer, &[&env.payer, &env.admin]).unwrap();
    assert_eq!(extract_events(&meta), vec![DecodedEvent::AssessmentRevoked(reg::AssessmentRevoked { chain_id: LOCAL_CHAIN_ID, token: env.token_a, index: 1, reason: 3, revoker: env.admin.pubkey() })]);
    assert_eq!(read_account::<reg::Assessment>(&env.svm, &assessment_pda(&subj_pda, 1).0).revoke_reason, 3);

    // Order check: publisher on pause gets PausedEnforced before ConflictAlreadyRevoked
    assert_custom_error(send_tx(&mut env.svm, &[ix_revoke(env.pub1.pubkey(), Some(pub1_pda), LOCAL_CHAIN_ID, env.token_a, 1, 1)], &env.payer, &[&env.payer, &env.pub1]), custom_err_code(reg::ErrorCode::PausedEnforced));

    // Unpause, positive by publisher, Negative 5 (конфликт): already revoked
    send_tx(&mut env.svm, &[ix_unpause(env.admin.pubkey())], &env.payer, &[&env.payer, &env.admin]).unwrap();
    let meta = send_tx(&mut env.svm, &[ix_revoke(env.pub1.pubkey(), Some(pub1_pda), LOCAL_CHAIN_ID, env.token_a, 0, 2)], &env.payer, &[&env.payer, &env.pub1]).unwrap();
    assert_eq!(extract_events(&meta), vec![DecodedEvent::AssessmentRevoked(reg::AssessmentRevoked { chain_id: LOCAL_CHAIN_ID, token: env.token_a, index: 0, reason: 2, revoker: env.pub1.pubkey() })]);
    assert_custom_error(send_tx(&mut env.svm, &[ix_revoke(env.pub1.pubkey(), Some(pub1_pda), LOCAL_CHAIN_ID, env.token_a, 0, 4)], &env.payer, &[&env.payer, &env.pub1]), custom_err_code(reg::ErrorCode::ConflictAlreadyRevoked));
    assert_custom_error(send_tx(&mut env.svm, &[ix_revoke(env.admin.pubkey(), None, LOCAL_CHAIN_ID, env.token_a, 0, 3)], &env.payer, &[&env.payer, &env.admin]), custom_err_code(reg::ErrorCode::ConflictAlreadyRevoked));
}

#[test]
fn test_o6_o7_o8_o9_pause_and_ownership() {
    let mut env = setup_initialized();

    assert_custom_error(send_tx(&mut env.svm, &[ix_pause(env.stranger.pubkey())], &env.payer, &[&env.payer, &env.stranger]), custom_err_code(reg::ErrorCode::UnauthorizedAdmin));
    let meta = send_tx(&mut env.svm, &[ix_pause(env.admin.pubkey())], &env.payer, &[&env.payer, &env.admin]).unwrap();
    assert_eq!(extract_events(&meta), vec![DecodedEvent::Paused(reg::Paused { account: env.admin.pubkey() })]);
    assert_custom_error(send_tx(&mut env.svm, &[ix_pause(env.admin.pubkey())], &env.payer, &[&env.payer, &env.admin]), custom_err_code(reg::ErrorCode::ConflictAlreadyPaused));
    assert_custom_error(send_tx(&mut env.svm, &[ix_unpause(env.stranger.pubkey())], &env.payer, &[&env.payer, &env.stranger]), custom_err_code(reg::ErrorCode::UnauthorizedAdmin));

    // O8 & O9 work while paused
    assert_custom_error(send_tx(&mut env.svm, &[ix_transfer_ownership(env.stranger.pubkey(), env.next_admin.pubkey())], &env.payer, &[&env.payer, &env.stranger]), custom_err_code(reg::ErrorCode::UnauthorizedAdmin));
    let meta = send_tx(&mut env.svm, &[ix_transfer_ownership(env.admin.pubkey(), env.next_admin.pubkey())], &env.payer, &[&env.payer, &env.admin]).unwrap();
    assert_eq!(extract_events(&meta), vec![DecodedEvent::OwnershipTransferStarted(reg::OwnershipTransferStarted { previous_owner: env.admin.pubkey(), new_owner: env.next_admin.pubkey() })]);

    // Cancel proposal
    send_tx(&mut env.svm, &[ix_transfer_ownership(env.admin.pubkey(), Pubkey::default())], &env.payer, &[&env.payer, &env.admin]).unwrap();
    assert_custom_error(send_tx(&mut env.svm, &[ix_accept_ownership(env.next_admin.pubkey())], &env.payer, &[&env.payer, &env.next_admin]), custom_err_code(reg::ErrorCode::UnauthorizedPendingAdmin));

    // Re-propose and accept
    send_tx(&mut env.svm, &[ix_transfer_ownership(env.admin.pubkey(), env.next_admin.pubkey())], &env.payer, &[&env.payer, &env.admin]).unwrap();
    assert_custom_error(send_tx(&mut env.svm, &[ix_accept_ownership(env.stranger.pubkey())], &env.payer, &[&env.payer, &env.stranger]), custom_err_code(reg::ErrorCode::UnauthorizedPendingAdmin));
    assert_custom_error(send_tx(&mut env.svm, &[ix_accept_ownership(env.admin.pubkey())], &env.payer, &[&env.payer, &env.admin]), custom_err_code(reg::ErrorCode::UnauthorizedPendingAdmin));

    let meta = send_tx(&mut env.svm, &[ix_accept_ownership(env.next_admin.pubkey())], &env.payer, &[&env.payer, &env.next_admin]).unwrap();
    assert_eq!(extract_events(&meta), vec![DecodedEvent::OwnershipTransferred(reg::OwnershipTransferred { previous_owner: env.admin.pubkey(), new_owner: env.next_admin.pubkey() })]);

    assert_custom_error(send_tx(&mut env.svm, &[ix_unpause(env.admin.pubkey())], &env.payer, &[&env.payer, &env.admin]), custom_err_code(reg::ErrorCode::UnauthorizedAdmin));
    let meta = send_tx(&mut env.svm, &[ix_unpause(env.next_admin.pubkey())], &env.payer, &[&env.payer, &env.next_admin]).unwrap();
    assert_eq!(extract_events(&meta), vec![DecodedEvent::Unpaused(reg::Unpaused { account: env.next_admin.pubkey() })]);
    assert_custom_error(send_tx(&mut env.svm, &[ix_unpause(env.next_admin.pubkey())], &env.payer, &[&env.payer, &env.next_admin]), custom_err_code(reg::ErrorCode::ConflictNotPaused));
}
