#![allow(dead_code)]

use {
    anchor_lang::{
        event::EVENT_IX_TAG_LE,
        prelude::Pubkey,
        solana_program::{instruction::Instruction, system_program},
        AccountDeserialize, AnchorDeserialize, Discriminator, InstructionData, ToAccountMetas,
    },
    assessment_registry as reg,
    litesvm::{
        types::{FailedTransactionMetadata, TransactionMetadata},
        LiteSVM,
    },
    solana_account::Account,
    solana_keypair::Keypair,
    anchor_lang::solana_program::bpf_loader_upgradeable,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_transaction::versioned::VersionedTransaction,
    std::sync::OnceLock,
};

pub const LOCAL_CHAIN_ID: u64 = 104;

pub fn program_bytes() -> &'static [u8] {
    static BYTES: OnceLock<Vec<u8>> = OnceLock::new();
    BYTES.get_or_init(|| {
        let so_path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../target/deploy/assessment_registry.so"
        );
        std::fs::read(so_path).expect("assessment_registry.so must exist; run `anchor build` first")
    })
}

pub fn bpf_loader_v3_id() -> Pubkey {
    bpf_loader_upgradeable::ID
}

pub fn program_data_pda(program_id: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[program_id.as_ref()], &bpf_loader_v3_id()).0
}

pub fn encode_program_account(programdata_address: Pubkey) -> Vec<u8> {
    // UpgradeableLoaderState::Program variant index = 2u32 LE + 32-byte Pubkey
    let mut out = Vec::with_capacity(36);
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(programdata_address.as_ref());
    out
}

pub fn encode_program_data_header(slot: u64, upgrade_authority: Option<Pubkey>) -> Vec<u8> {
    // UpgradeableLoaderState::ProgramData variant index = 3u32 LE + slot u64 LE + Option<Pubkey> (1 + 32 bytes)
    let mut out = vec![0u8; 45];
    out[0..4].copy_from_slice(&3u32.to_le_bytes());
    out[4..12].copy_from_slice(&slot.to_le_bytes());
    if let Some(auth) = upgrade_authority {
        out[12] = 1;
        out[13..45].copy_from_slice(auth.as_ref());
    }
    out
}

pub fn registry_pda() -> (Pubkey, u8) {
    Pubkey::find_program_address(&[reg::REGISTRY_SEED], &reg::id())
}

pub fn publisher_pda(authority: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(&[reg::PUBLISHER_SEED, authority.as_ref()], &reg::id())
}

pub fn subject_pda(chain_id: u64, token: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(
        &[reg::SUBJECT_SEED, &chain_id.to_le_bytes(), token.as_ref()],
        &reg::id(),
    )
}

pub fn assessment_pda(subject: &Pubkey, index: u32) -> (Pubkey, u8) {
    Pubkey::find_program_address(
        &[reg::ASSESSMENT_SEED, subject.as_ref(), &index.to_le_bytes()],
        &reg::id(),
    )
}

pub fn event_authority_pda() -> Pubkey {
    Pubkey::find_program_address(&[b"__event_authority"], &reg::id()).0
}

/// Deploys `assessment_registry.so` into LiteSVM as a real BPF Loader Upgradeable v3 program
/// with both Program and ProgramData accounts so `initialize` verifies real upgrade_authority (P-10).
pub fn new_svm_with_upgradeable_program(upgrade_authority: Option<Pubkey>) -> LiteSVM {
    let mut svm = LiteSVM::new();
    let program_id = reg::id();
    let prog_data_addr = program_data_pda(&program_id);
    let elf = program_bytes();

    // 1. Program account (36 bytes: UpgradeableLoaderState::Program)
    let prog_acc = Account {
        lamports: 1_000_000_000,
        data: encode_program_account(prog_data_addr),
        owner: bpf_loader_v3_id(),
        executable: true,
        rent_epoch: 0,
    };

    // 2. ProgramData account (45-byte header + ELF bytes)
    let mut pd_bytes = encode_program_data_header(0, upgrade_authority);
    pd_bytes.extend_from_slice(elf);
    let pd_acc = Account {
        lamports: 10_000_000_000,
        data: pd_bytes,
        owner: bpf_loader_v3_id(),
        executable: false,
        rent_epoch: 0,
    };

    svm.set_account(prog_data_addr, pd_acc).unwrap();
    svm.set_account(program_id, prog_acc).unwrap();
    svm
}

pub fn send_tx(
    svm: &mut LiteSVM,
    ixs: &[Instruction],
    payer: &Keypair,
    signers: &[&Keypair],
) -> Result<TransactionMetadata, FailedTransactionMetadata> {
    svm.expire_blockhash();
    let bh = svm.latest_blockhash();
    let msg = Message::new_with_blockhash(ixs, Some(&payer.pubkey()), &bh);
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), signers).unwrap();
    svm.send_transaction(tx)
}

pub fn ix_initialize(
    payer: Pubkey,
    upgrade_authority: Pubkey,
    program_data: Pubkey,
    initial_admin: Pubkey,
    chain_id: u64,
) -> Instruction {
    let (registry, _) = registry_pda();
    Instruction::new_with_bytes(
        reg::id(),
        &reg::instruction::Initialize {
            initial_admin,
            chain_id,
        }
        .data(),
        reg::accounts::Initialize {
            payer,
            upgrade_authority,
            registry_program: reg::id(),
            program_data,
            registry,
            system_program: system_program::ID,
            event_authority: event_authority_pda(),
            program: reg::id(),
        }
        .to_account_metas(None),
    )
}

pub fn ix_add_publisher(payer: Pubkey, admin: Pubkey, publisher: Pubkey) -> Instruction {
    let (registry, _) = registry_pda();
    let (publisher_account, _) = publisher_pda(&publisher);
    Instruction::new_with_bytes(
        reg::id(),
        &reg::instruction::AddPublisher { publisher }.data(),
        reg::accounts::AddPublisher {
            payer,
            admin,
            registry,
            publisher_account,
            system_program: system_program::ID,
            event_authority: event_authority_pda(),
            program: reg::id(),
        }
        .to_account_metas(None),
    )
}

pub fn ix_remove_publisher(admin: Pubkey, publisher: Pubkey) -> Instruction {
    let (registry, _) = registry_pda();
    let (publisher_account, _) = publisher_pda(&publisher);
    Instruction::new_with_bytes(
        reg::id(),
        &reg::instruction::RemovePublisher { publisher }.data(),
        reg::accounts::RemovePublisher {
            admin,
            registry,
            publisher_account,
            event_authority: event_authority_pda(),
            program: reg::id(),
        }
        .to_account_metas(None),
    )
}

pub fn ix_register_subject(
    payer: Pubkey,
    publisher: Pubkey,
    chain_id: u64,
    token: Pubkey,
) -> Instruction {
    let (registry, _) = registry_pda();
    let (publisher_account, _) = publisher_pda(&publisher);
    let (subject, _) = subject_pda(chain_id, &token);
    Instruction::new_with_bytes(
        reg::id(),
        &reg::instruction::RegisterSubject { chain_id, token }.data(),
        reg::accounts::RegisterSubject {
            payer,
            publisher,
            registry,
            publisher_account,
            subject,
            system_program: system_program::ID,
            event_authority: event_authority_pda(),
            program: reg::id(),
        }
        .to_account_metas(None),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn ix_publish(
    payer: Pubkey,
    publisher: Pubkey,
    chain_id: u64,
    token: Pubkey,
    expected_index: u32,
    report_hash: [u8; 32],
    risk_level: u8,
    method_version: u16,
    observed_slot: u64,
) -> Instruction {
    let (registry, _) = registry_pda();
    let (publisher_account, _) = publisher_pda(&publisher);
    let (subject, _) = subject_pda(chain_id, &token);
    let (assessment, _) = assessment_pda(&subject, expected_index);
    Instruction::new_with_bytes(
        reg::id(),
        &reg::instruction::Publish {
            chain_id,
            token,
            expected_index,
            report_hash,
            risk_level,
            method_version,
            observed_slot,
        }
        .data(),
        reg::accounts::Publish {
            payer,
            publisher,
            registry,
            publisher_account,
            subject,
            assessment,
            system_program: system_program::ID,
            event_authority: event_authority_pda(),
            program: reg::id(),
        }
        .to_account_metas(None),
    )
}

pub fn ix_revoke(
    authority: Pubkey,
    publisher_account: Option<Pubkey>,
    chain_id: u64,
    token: Pubkey,
    index: u32,
    reason: u8,
) -> Instruction {
    let (registry, _) = registry_pda();
    let (subject, _) = subject_pda(chain_id, &token);
    let (assessment, _) = assessment_pda(&subject, index);
    Instruction::new_with_bytes(
        reg::id(),
        &reg::instruction::Revoke {
            chain_id,
            token,
            index,
            reason,
        }
        .data(),
        reg::accounts::Revoke {
            authority,
            registry,
            subject,
            assessment,
            publisher_account,
            event_authority: event_authority_pda(),
            program: reg::id(),
        }
        .to_account_metas(None),
    )
}

pub fn ix_pause(admin: Pubkey) -> Instruction {
    let (registry, _) = registry_pda();
    Instruction::new_with_bytes(
        reg::id(),
        &reg::instruction::Pause {}.data(),
        reg::accounts::AdminAction {
            admin,
            registry,
            event_authority: event_authority_pda(),
            program: reg::id(),
        }
        .to_account_metas(None),
    )
}

pub fn ix_unpause(admin: Pubkey) -> Instruction {
    let (registry, _) = registry_pda();
    Instruction::new_with_bytes(
        reg::id(),
        &reg::instruction::Unpause {}.data(),
        reg::accounts::AdminAction {
            admin,
            registry,
            event_authority: event_authority_pda(),
            program: reg::id(),
        }
        .to_account_metas(None),
    )
}

pub fn ix_transfer_ownership(admin: Pubkey, new_admin: Pubkey) -> Instruction {
    let (registry, _) = registry_pda();
    Instruction::new_with_bytes(
        reg::id(),
        &reg::instruction::TransferOwnership { new_admin }.data(),
        reg::accounts::AdminAction {
            admin,
            registry,
            event_authority: event_authority_pda(),
            program: reg::id(),
        }
        .to_account_metas(None),
    )
}

pub fn ix_accept_ownership(new_admin: Pubkey) -> Instruction {
    let (registry, _) = registry_pda();
    Instruction::new_with_bytes(
        reg::id(),
        &reg::instruction::AcceptOwnership {}.data(),
        reg::accounts::AcceptOwnership {
            new_admin,
            registry,
            event_authority: event_authority_pda(),
            program: reg::id(),
        }
        .to_account_metas(None),
    )
}

pub fn read_account<T: AccountDeserialize>(svm: &LiteSVM, pubkey: &Pubkey) -> T {
    let acc = svm.get_account(pubkey).expect("expected account to exist");
    assert_eq!(acc.owner, reg::id(), "unexpected account owner");
    let mut data: &[u8] = &acc.data;
    T::try_deserialize(&mut data).expect("failed to deserialize Anchor account")
}

#[derive(Debug, PartialEq, Eq)]
pub enum DecodedEvent {
    OwnershipTransferred(reg::OwnershipTransferred),
    OwnershipTransferStarted(reg::OwnershipTransferStarted),
    Paused(reg::Paused),
    Unpaused(reg::Unpaused),
    PublisherAdded(reg::PublisherAdded),
    PublisherRemoved(reg::PublisherRemoved),
    SubjectRegistered(reg::SubjectRegistered),
    AssessmentPublished(reg::AssessmentPublished),
    AssessmentRevoked(reg::AssessmentRevoked),
}

pub fn extract_events(meta: &TransactionMetadata) -> Vec<DecodedEvent> {
    let mut events = Vec::new();
    for group in &meta.inner_instructions {
        for inner in group {
            let data = &inner.instruction.data;
            if data.len() < 16 || &data[0..8] != EVENT_IX_TAG_LE {
                continue;
            }
            let disc = &data[8..16];
            let payload = &data[16..];
            if disc == reg::OwnershipTransferred::DISCRIMINATOR {
                events.push(DecodedEvent::OwnershipTransferred(
                    reg::OwnershipTransferred::try_from_slice(payload).unwrap(),
                ));
            } else if disc == reg::OwnershipTransferStarted::DISCRIMINATOR {
                events.push(DecodedEvent::OwnershipTransferStarted(
                    reg::OwnershipTransferStarted::try_from_slice(payload).unwrap(),
                ));
            } else if disc == reg::Paused::DISCRIMINATOR {
                events.push(DecodedEvent::Paused(
                    reg::Paused::try_from_slice(payload).unwrap(),
                ));
            } else if disc == reg::Unpaused::DISCRIMINATOR {
                events.push(DecodedEvent::Unpaused(
                    reg::Unpaused::try_from_slice(payload).unwrap(),
                ));
            } else if disc == reg::PublisherAdded::DISCRIMINATOR {
                events.push(DecodedEvent::PublisherAdded(
                    reg::PublisherAdded::try_from_slice(payload).unwrap(),
                ));
            } else if disc == reg::PublisherRemoved::DISCRIMINATOR {
                events.push(DecodedEvent::PublisherRemoved(
                    reg::PublisherRemoved::try_from_slice(payload).unwrap(),
                ));
            } else if disc == reg::SubjectRegistered::DISCRIMINATOR {
                events.push(DecodedEvent::SubjectRegistered(
                    reg::SubjectRegistered::try_from_slice(payload).unwrap(),
                ));
            } else if disc == reg::AssessmentPublished::DISCRIMINATOR {
                events.push(DecodedEvent::AssessmentPublished(
                    reg::AssessmentPublished::try_from_slice(payload).unwrap(),
                ));
            } else if disc == reg::AssessmentRevoked::DISCRIMINATOR {
                events.push(DecodedEvent::AssessmentRevoked(
                    reg::AssessmentRevoked::try_from_slice(payload).unwrap(),
                ));
            }
        }
    }
    events
}

pub fn assert_custom_error(res: Result<TransactionMetadata, FailedTransactionMetadata>, expected_code: u32) {
    let err = res.expect_err("expected transaction to fail");
    let err_str = format!("{:?}", err.err);
    let expected = format!("Custom({})", expected_code);
    assert!(
        err_str.contains(&expected),
        "expected error containing {}, got {:?}\nlogs: {:?}",
        expected,
        err.err,
        err.meta.logs
    );
}

pub fn custom_err_code(code: reg::ErrorCode) -> u32 {
    u32::from(code)
}
