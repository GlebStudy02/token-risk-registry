mod common;

use {
    anchor_lang::prelude::{Clock, Pubkey},
    assessment_registry as reg,
    common::*,
    proptest::{
        prelude::*,
        test_runner::{Config, RngAlgorithm, RngSeed, TestRunner},
    },
    solana_keypair::Keypair,
    solana_signer::Signer,
    std::collections::BTreeMap,
};

/// Fixed deterministic seed for Solana invariant property tests (I1-I10).
const PROPTEST_SEED: u64 = 0x5370_6563_7472_6533;

#[derive(Clone, Debug)]
enum Op {
    AdvanceSlot(u8),
    AddPublisher { caller: usize, target: usize },
    RemovePublisher { caller: usize, target: usize },
    RegisterSubject { caller: usize, token: usize },
    Publish {
        caller: usize,
        token: usize,
        hash_byte: u8,
        risk_level: u8,
        method_version: u16,
        obs_mode: u8,
        wrong_index: bool,
    },
    Revoke {
        caller: usize,
        token: usize,
        index_seed: u8,
        reason: u8,
    },
    Pause { caller: usize },
    Unpause { caller: usize },
    TransferOwnership { caller: usize, target: Option<usize> },
    AcceptOwnership { caller: usize },
}

fn op_strategy() -> impl Strategy<Value = Op> {
    prop_oneof![
        (1u8..=10).prop_map(Op::AdvanceSlot),
        (0usize..3, 0usize..3).prop_map(|(caller, target)| Op::AddPublisher { caller, target }),
        (0usize..3, 0usize..3).prop_map(|(caller, target)| Op::RemovePublisher { caller, target }),
        (0usize..3, 0usize..2).prop_map(|(caller, token)| Op::RegisterSubject { caller, token }),
        (0usize..3, 0usize..2, 1u8..=255, 0u8..=6, 1u16..=5, 0u8..=5, any::<bool>()).prop_map(
            |(caller, token, hash_byte, risk_level, method_version, obs_mode, wrong_index)| {
                Op::Publish {
                    caller,
                    token,
                    hash_byte,
                    risk_level,
                    method_version,
                    obs_mode,
                    wrong_index,
                }
            }
        ),
        (0usize..3, 0usize..2, 0u8..=10, 0u8..=5).prop_map(|(caller, token, index_seed, reason)| {
            Op::Revoke {
                caller,
                token,
                index_seed,
                reason,
            }
        }),
        (0usize..3).prop_map(|caller| Op::Pause { caller }),
        (0usize..3).prop_map(|caller| Op::Unpause { caller }),
        (0usize..3, prop::option::of(0usize..3))
            .prop_map(|(caller, target)| Op::TransferOwnership { caller, target }),
        (0usize..3).prop_map(|caller| Op::AcceptOwnership { caller }),
    ]
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ModelRecord {
    report_hash: [u8; 32],
    publisher: Pubkey,
    observed_slot: u64,
    published_at_slot: u64,
    method_version: u16,
    risk_level: u8,
    revoke_reason: u8,
    was_active_publisher_at_publish: bool,
}

#[derive(Default)]
struct EventModel {
    admin: Pubkey,
    pending_admin: Pubkey,
    paused: bool,
    publishers: BTreeMap<Pubkey, bool>,
    subjects: BTreeMap<Pubkey, (u32, u64)>,
    records: BTreeMap<(Pubkey, u32), ModelRecord>,
}

impl EventModel {
    fn apply(&mut self, events: &[DecodedEvent], slot: u64) {
        for evt in events {
            match evt {
                DecodedEvent::OwnershipTransferred(e) => {
                    self.admin = e.new_owner;
                    self.pending_admin = Pubkey::default();
                }
                DecodedEvent::OwnershipTransferStarted(e) => {
                    self.pending_admin = e.new_owner;
                }
                DecodedEvent::Paused(_) => self.paused = true,
                DecodedEvent::Unpaused(_) => self.paused = false,
                DecodedEvent::PublisherAdded(e) => {
                    self.publishers.insert(e.publisher, true);
                }
                DecodedEvent::PublisherRemoved(e) => {
                    self.publishers.insert(e.publisher, false);
                }
                DecodedEvent::SubjectRegistered(e) => {
                    self.subjects.insert(e.token, (0, 0));
                }
                DecodedEvent::AssessmentPublished(e) => {
                    let was_active = *self.publishers.get(&e.publisher).unwrap_or(&false);
                    self.records.insert(
                        (e.token, e.index),
                        ModelRecord {
                            report_hash: e.report_hash,
                            publisher: e.publisher,
                            observed_slot: e.observed_slot,
                            published_at_slot: slot,
                            method_version: e.method_version,
                            risk_level: e.risk_level,
                            revoke_reason: 0,
                            was_active_publisher_at_publish: was_active,
                        },
                    );
                    self.subjects.insert(e.token, (e.index + 1, e.observed_slot));
                }
                DecodedEvent::AssessmentRevoked(e) => {
                    let rec = self
                        .records
                        .get_mut(&(e.token, e.index))
                        .expect("revoked record must exist in event model");
                    rec.revoke_reason = e.reason;
                }
            }
        }
    }
}

#[test]
fn proptest_invariants_i1_to_i10() {
    let config = Config {
        cases: 256,
        failure_persistence: None,
        rng_algorithm: RngAlgorithm::ChaCha,
        rng_seed: RngSeed::Fixed(PROPTEST_SEED),
        ..Config::default()
    };

    let mut runner = TestRunner::new(config);
    let strategy = prop::collection::vec(op_strategy(), 1..=25);

    runner
        .run(&strategy, |ops| {
            let payer = Keypair::new();
            let upgrade_auth = Keypair::new();
            let actors = [Keypair::new(), Keypair::new(), Keypair::new()];
            let tokens = [Pubkey::new_unique(), Pubkey::new_unique()];

            let mut svm = new_svm_with_upgradeable_program(Some(upgrade_auth.pubkey()));
            svm.airdrop(&payer.pubkey(), 20_000_000_000).unwrap();

            let mut current_slot: u64 = 100;
            let mut clock: Clock = svm.get_sysvar();
            clock.slot = current_slot;
            svm.set_sysvar(&clock);

            // Track minimum observed lamports for every program-owned account (I10)
            let mut tracked_lamports: BTreeMap<Pubkey, u64> = BTreeMap::new();
            let mut event_model = EventModel::default();

            // Initialize with actors[0] as initial admin
            let init_ix = ix_initialize(
                payer.pubkey(),
                upgrade_auth.pubkey(),
                program_data_pda(&reg::id()),
                actors[0].pubkey(),
                LOCAL_CHAIN_ID,
            );
            let meta = send_tx(&mut svm, &[init_ix], &payer, &[&payer, &upgrade_auth]).unwrap();
            event_model.apply(&extract_events(&meta), current_slot);

            let (reg_pda, _) = registry_pda();
            tracked_lamports.insert(reg_pda, svm.get_account(&reg_pda).unwrap().lamports);

            let mut prev_counts = [0u32; 2];

            for op in ops {
                let reg_before: reg::Registry = read_account(&svm, &reg_pda);
                let paused_before = reg_before.paused;
                let admin_before = reg_before.admin;
                let pending_before = reg_before.pending_admin;

                match op {
                    Op::AdvanceSlot(delta) => {
                        current_slot += delta as u64;
                        let mut c: Clock = svm.get_sysvar();
                        c.slot = current_slot;
                        svm.set_sysvar(&c);
                    }
                    Op::AddPublisher { caller, target } => {
                        let ix = ix_add_publisher(
                            payer.pubkey(),
                            actors[caller].pubkey(),
                            actors[target].pubkey(),
                        );
                        if let Ok(meta) = send_tx(&mut svm, &[ix], &payer, &[&payer, &actors[caller]]) {
                            event_model.apply(&extract_events(&meta), current_slot);
                            let (p_pda, _) = publisher_pda(&actors[target].pubkey());
                            let lamp = svm.get_account(&p_pda).unwrap().lamports;
                            tracked_lamports.entry(p_pda).or_insert(lamp);
                        }
                    }
                    Op::RemovePublisher { caller, target } => {
                        let ix = ix_remove_publisher(actors[caller].pubkey(), actors[target].pubkey());
                        if let Ok(meta) = send_tx(&mut svm, &[ix], &payer, &[&payer, &actors[caller]]) {
                            event_model.apply(&extract_events(&meta), current_slot);
                        }
                    }
                    Op::RegisterSubject { caller, token } => {
                        let ix = ix_register_subject(
                            payer.pubkey(),
                            actors[caller].pubkey(),
                            LOCAL_CHAIN_ID,
                            tokens[token],
                        );
                        if let Ok(meta) = send_tx(&mut svm, &[ix], &payer, &[&payer, &actors[caller]]) {
                            prop_assert!(!paused_before, "I7 violated: register_subject succeeded while paused");
                            event_model.apply(&extract_events(&meta), current_slot);
                            let (s_pda, _) = subject_pda(LOCAL_CHAIN_ID, &tokens[token]);
                            let lamp = svm.get_account(&s_pda).unwrap().lamports;
                            tracked_lamports.entry(s_pda).or_insert(lamp);
                        }
                    }
                    Op::Publish {
                        caller,
                        token,
                        hash_byte,
                        risk_level,
                        method_version,
                        obs_mode,
                        wrong_index,
                    } => {
                        let (s_pda, _) = subject_pda(LOCAL_CHAIN_ID, &tokens[token]);
                        let (cur_cnt, last_obs) = if svm.get_account(&s_pda).is_some() {
                            let s: reg::Subject = read_account(&svm, &s_pda);
                            (s.count, s.last_observed_slot)
                        } else {
                            (0, 0)
                        };
                        let expected_index = if wrong_index { cur_cnt.saturating_add(1) } else { cur_cnt };
                        let obs_slot = match obs_mode {
                            0 => current_slot + 1, // invalid future
                            1 if last_obs > 0 => last_obs - 1, // invalid order
                            2 => last_obs,
                            _ => current_slot,
                        };
                        let ix = ix_publish(
                            payer.pubkey(),
                            actors[caller].pubkey(),
                            LOCAL_CHAIN_ID,
                            tokens[token],
                            expected_index,
                            [hash_byte; 32],
                            risk_level,
                            method_version,
                            obs_slot,
                        );
                        if let Ok(meta) = send_tx(&mut svm, &[ix], &payer, &[&payer, &actors[caller]]) {
                            prop_assert!(!paused_before, "I7 violated: publish succeeded while paused");
                            event_model.apply(&extract_events(&meta), current_slot);
                            let (a_pda, _) = assessment_pda(&s_pda, expected_index);
                            let lamp = svm.get_account(&a_pda).unwrap().lamports;
                            tracked_lamports.entry(a_pda).or_insert(lamp);
                        }
                    }
                    Op::Revoke {
                        caller,
                        token,
                        index_seed,
                        reason,
                    } => {
                        let (s_pda, _) = subject_pda(LOCAL_CHAIN_ID, &tokens[token]);
                        let cur_cnt = if svm.get_account(&s_pda).is_some() {
                            read_account::<reg::Subject>(&svm, &s_pda).count
                        } else {
                            0
                        };
                        let idx = if cur_cnt == 0 { 0 } else { (index_seed as u32) % cur_cnt };
                        let caller_key = actors[caller].pubkey();
                        let pub_pda_opt = {
                            let (p, _) = publisher_pda(&caller_key);
                            if svm.get_account(&p).is_some() { Some(p) } else { None }
                        };
                        let prev_reason = event_model
                            .records
                            .get(&(tokens[token], idx))
                            .map(|r| r.revoke_reason)
                            .unwrap_or(0);

                        let ix = ix_revoke(
                            caller_key,
                            pub_pda_opt,
                            LOCAL_CHAIN_ID,
                            tokens[token],
                            idx,
                            reason,
                        );
                        if let Ok(meta) = send_tx(&mut svm, &[ix], &payer, &[&payer, &actors[caller]]) {
                            prop_assert_eq!(prev_reason, 0, "I4 violated: record revoked more than once");
                            if paused_before {
                                prop_assert_eq!(caller_key, admin_before, "I7 violated: non-admin revoked while paused");
                            }
                            event_model.apply(&extract_events(&meta), current_slot);
                        }
                    }
                    Op::Pause { caller } => {
                        let ix = ix_pause(actors[caller].pubkey());
                        if let Ok(meta) = send_tx(&mut svm, &[ix], &payer, &[&payer, &actors[caller]]) {
                            event_model.apply(&extract_events(&meta), current_slot);
                        }
                    }
                    Op::Unpause { caller } => {
                        let ix = ix_unpause(actors[caller].pubkey());
                        if let Ok(meta) = send_tx(&mut svm, &[ix], &payer, &[&payer, &actors[caller]]) {
                            event_model.apply(&extract_events(&meta), current_slot);
                        }
                    }
                    Op::TransferOwnership { caller, target } => {
                        let next = target.map(|i| actors[i].pubkey()).unwrap_or_default();
                        let ix = ix_transfer_ownership(actors[caller].pubkey(), next);
                        if let Ok(meta) = send_tx(&mut svm, &[ix], &payer, &[&payer, &actors[caller]]) {
                            event_model.apply(&extract_events(&meta), current_slot);
                        }
                    }
                    Op::AcceptOwnership { caller } => {
                        let ix = ix_accept_ownership(actors[caller].pubkey());
                        if let Ok(meta) = send_tx(&mut svm, &[ix], &payer, &[&payer, &actors[caller]]) {
                            prop_assert_eq!(actors[caller].pubkey(), pending_before, "I8 violated");
                            event_model.apply(&extract_events(&meta), current_slot);
                        }
                    }
                }

                // -------------------------------------------------------------
                // Verify ALL invariants I1-I10 after EVERY step
                // -------------------------------------------------------------
                let reg_after: reg::Registry = read_account(&svm, &reg_pda);

                // I8: Admin is always non-zero; changes only via pending_admin
                prop_assert_ne!(reg_after.admin, Pubkey::default(), "I8: zero admin");
                if reg_after.admin != admin_before {
                    prop_assert_eq!(reg_after.admin, pending_before, "I8: admin changed without nomination");
                    prop_assert_eq!(reg_after.pending_admin, Pubkey::default(), "I8: pending not cleared");
                }

                // I9: Registry state matches event-replayed model
                prop_assert_eq!(reg_after.admin, event_model.admin, "I9: admin mismatch");
                prop_assert_eq!(reg_after.pending_admin, event_model.pending_admin, "I9: pending_admin mismatch");
                prop_assert_eq!(reg_after.paused, event_model.paused, "I9: paused mismatch");

                // I9: Publisher states match event-replayed model
                for actor in &actors {
                    let (p_pda, _) = publisher_pda(&actor.pubkey());
                    if let Some(&expected_active) = event_model.publishers.get(&actor.pubkey()) {
                        let p_state: reg::Publisher = read_account(&svm, &p_pda);
                        prop_assert_eq!(p_state.active, expected_active, "I9: publisher active mismatch");
                        prop_assert_eq!(p_state.authority, actor.pubkey());
                    } else {
                        prop_assert!(svm.get_account(&p_pda).is_none());
                    }
                }

                // I1, I2, I3, I4, I5, I6, I9 per token
                for (ti, token) in tokens.iter().enumerate() {
                    let (s_pda, _) = subject_pda(LOCAL_CHAIN_ID, token);
                    if let Some(&(evt_cnt, evt_last_obs)) = event_model.subjects.get(token) {
                        let s_state: reg::Subject = read_account(&svm, &s_pda);
                        // I1: monotonic and +0 or +1 per op
                        prop_assert!(s_state.count >= prev_counts[ti], "I1: count decreased");
                        prop_assert!(s_state.count - prev_counts[ti] <= 1, "I1: count grew > 1");
                        prev_counts[ti] = s_state.count;

                        // I9: subject count and last_observed_slot match events
                        prop_assert_eq!(s_state.count, evt_cnt, "I9: subject count mismatch");
                        prop_assert_eq!(s_state.last_observed_slot, evt_last_obs, "I9: subject last_obs mismatch");

                        // I2: 0..count exist, index == count does NOT exist
                        let (next_a_pda, _) = assessment_pda(&s_pda, s_state.count);
                        prop_assert!(svm.get_account(&next_a_pda).is_none(), "I2: out-of-range assessment exists");

                        let mut prev_obs: u64 = 0;
                        for idx in 0..s_state.count {
                            let (a_pda, _) = assessment_pda(&s_pda, idx);
                            let a: reg::Assessment = read_account(&svm, &a_pda);
                            let m = event_model.records.get(&(*token, idx)).expect("I9: missing model record");

                            // I3 & I9: immutable fields match publish-time event model
                            prop_assert_eq!(a.subject, s_pda);
                            prop_assert_eq!(a.index, idx);
                            prop_assert_eq!(a.report_hash, m.report_hash, "I3/I9: hash changed");
                            prop_assert_eq!(a.publisher, m.publisher, "I3/I9: publisher changed");
                            prop_assert_eq!(a.observed_slot, m.observed_slot, "I3/I9: observed_slot changed");
                            prop_assert_eq!(a.method_version, m.method_version, "I3/I9: method_version changed");
                            prop_assert_eq!(a.risk_level, m.risk_level, "I3/I9: risk_level changed");

                            // I4 & I9: revoke_reason valid & matches event model
                            prop_assert!(a.revoke_reason <= reg::MAX_REVOKE_REASON, "I4: invalid revoke_reason");
                            prop_assert_eq!(a.revoke_reason, m.revoke_reason, "I4/I9: revoke_reason mismatch");

                            // I5: observed_slot non-decreasing and <= publish slot
                            prop_assert!(a.observed_slot >= prev_obs, "I5: observed_slot decreased");
                            prop_assert!(a.observed_slot <= m.published_at_slot, "I5: observed_slot > publish_slot");
                            prev_obs = a.observed_slot;

                            // I6: publisher was active at publish time
                            prop_assert!(m.was_active_publisher_at_publish, "I6: publisher inactive at publish");
                        }
                    } else {
                        prop_assert!(svm.get_account(&s_pda).is_none());
                    }
                }

                // I10: no program account closed and lamports never decrease
                for (addr, min_lamp) in &mut tracked_lamports {
                    let acc = svm.get_account(addr).expect("I10 violated: program account closed");
                    prop_assert_eq!(acc.owner, reg::id(), "I10 violated: account owner changed");
                    prop_assert!(acc.lamports >= *min_lamp, "I10 violated: account lamports decreased");
                    *min_lamp = acc.lamports;
                }
            }

            Ok(())
        })
        .unwrap();
}
