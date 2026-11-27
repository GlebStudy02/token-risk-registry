use {
    anchor_lang::{
        prelude::Pubkey,
        solana_program::{instruction::Instruction, system_program},
        AccountDeserialize, InstructionData, ToAccountMetas,
    },
    litesvm::LiteSVM,
    proptest::{
        prelude::*,
        test_runner::{Config, RngAlgorithm, RngSeed, TestRunner},
    },
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
    std::sync::OnceLock,
};

const FIXED_SEED: u64 = 0x5370_6563_7472_6532;

fn program_bytes() -> &'static [u8] {
    static BYTES: OnceLock<Vec<u8>> = OnceLock::new();
    BYTES.get_or_init(|| {
        let so_path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/deploy/probe.so");
        std::fs::read(so_path).expect("probe.so must exist; run `anchor build` first")
    })
}

fn counter_pda(authority: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[probe::COUNTER_SEED, authority.as_ref()], &probe::id()).0
}

fn event_authority_pda() -> Pubkey {
    Pubkey::find_program_address(&[b"__event_authority"], &probe::id()).0
}

#[derive(Clone, Debug)]
enum Op {
    Init { actor: usize },
    Increment { target: usize, signer: usize },
}

fn op_strategy() -> impl Strategy<Value = Op> {
    prop_oneof![
        (0usize..3).prop_map(|actor| Op::Init { actor }),
        (0usize..3, 0usize..3).prop_map(|(target, signer)| Op::Increment { target, signer }),
    ]
}

#[test]
fn proptest_probe_sequences() {
    let config = Config {
        cases: 256,
        failure_persistence: None,
        rng_algorithm: RngAlgorithm::ChaCha,
        rng_seed: RngSeed::Fixed(FIXED_SEED),
        ..Config::default()
    };

    let mut runner = TestRunner::new(config);
    let strategy = prop::collection::vec(op_strategy(), 1..=20);

    runner
        .run(&strategy, |ops| {
            let mut svm = LiteSVM::new();
            svm.add_program(probe::id(), program_bytes()).unwrap();

            let keys = [Keypair::new(), Keypair::new(), Keypair::new()];
            let pdas: [Pubkey; 3] = std::array::from_fn(|i| counter_pda(&keys[i].pubkey()));
            for k in &keys {
                svm.airdrop(&k.pubkey(), 1_000_000_000).unwrap();
            }

            let mut initialized = [false; 3];
            let mut expected_increments = [0u64; 3];
            let mut last_observed_value = [0u64; 3];

            for op in ops {
                // Expire blockhash or keep unique tx by advancing slot slightly
                match op {
                    Op::Init { actor } => {
                        let ix = Instruction::new_with_bytes(
                            probe::id(),
                            &probe::instruction::Init {}.data(),
                            probe::accounts::Init {
                                authority: keys[actor].pubkey(),
                                counter: pdas[actor],
                                system_program: system_program::ID,
                            }
                            .to_account_metas(None),
                        );
                        let bh = svm.latest_blockhash();
                        let msg = Message::new_with_blockhash(&[ix], Some(&keys[actor].pubkey()), &bh);
                        let tx = VersionedTransaction::try_new(
                            VersionedMessage::Legacy(msg),
                            &[&keys[actor]],
                        )
                        .unwrap();
                        let res = svm.send_transaction(tx);
                        if !initialized[actor] {
                            prop_assert!(res.is_ok(), "fresh init must succeed: {:?}", res.err());
                            initialized[actor] = true;
                        } else {
                            prop_assert!(res.is_err(), "duplicate init must fail");
                        }
                    }
                    Op::Increment { target, signer } => {
                        let ix = Instruction::new_with_bytes(
                            probe::id(),
                            &probe::instruction::Increment {}.data(),
                            probe::accounts::Increment {
                                authority: keys[signer].pubkey(),
                                counter: pdas[target],
                                event_authority: event_authority_pda(),
                                program: probe::id(),
                            }
                            .to_account_metas(None),
                        );
                        // Ensure unique blockhash between identical consecutive transactions
                        svm.expire_blockhash();
                        let bh = svm.latest_blockhash();
                        let msg = Message::new_with_blockhash(&[ix], Some(&keys[signer].pubkey()), &bh);
                        let tx = VersionedTransaction::try_new(
                            VersionedMessage::Legacy(msg),
                            &[&keys[signer]],
                        )
                        .unwrap();
                        let res = svm.send_transaction(tx);
                        if initialized[target] && signer == target {
                            prop_assert!(res.is_ok(), "authorized increment must succeed: {:?}", res.err());
                            expected_increments[target] += 1;
                        } else {
                            prop_assert!(res.is_err(), "unauthorized or uninitialized increment must fail");
                        }
                    }
                }

                // After EVERY step verify invariants for all 3 authorities
                for i in 0..3 {
                    if initialized[i] {
                        let acc = svm.get_account(&pdas[i]).expect("initialized counter must exist");
                        let mut data: &[u8] = &acc.data;
                        let state = probe::Counter::try_deserialize(&mut data).unwrap();
                        prop_assert_eq!(state.authority, keys[i].pubkey());
                        prop_assert!(
                            state.value >= last_observed_value[i],
                            "counter value decreased: {} < {}",
                            state.value,
                            last_observed_value[i]
                        );
                        prop_assert_eq!(
                            state.value,
                            expected_increments[i],
                            "counter value {} != expected {}",
                            state.value,
                            expected_increments[i]
                        );
                        last_observed_value[i] = state.value;
                    } else {
                        prop_assert!(svm.get_account(&pdas[i]).is_none());
                    }
                }
            }

            Ok(())
        })
        .unwrap();
}
