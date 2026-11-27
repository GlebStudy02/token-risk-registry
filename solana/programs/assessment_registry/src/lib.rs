use anchor_lang::prelude::*;
use anchor_lang::system_program;

declare_id!("6Uv51mww12FKkPqUCfzKDYSpyD9Y4N5ocQoMfUXJBQYM");

pub const REGISTRY_SEED: &[u8] = b"registry";
pub const PUBLISHER_SEED: &[u8] = b"publisher";
pub const SUBJECT_SEED: &[u8] = b"subject";
pub const ASSESSMENT_SEED: &[u8] = b"assessment";

/// Risk level codes (section 2 of spec/requirements.md):
/// 0 - undisclosed, 1 - low, 2 - medium, 3 - high, 4 - critical, 5 - insufficient data.
pub const MAX_RISK_LEVEL: u8 = 5;

/// Revocation reason codes (section 7 of spec/requirements.md):
/// 0 - active (not revoked), 1 - source data error, 2 - methodology error,
/// 3 - publisher key compromise, 4 - other.
pub const MAX_REVOKE_REASON: u8 = 4;

#[program]
pub mod assessment_registry {
    use super::*;

    /// O1: Initialize the registry. Only the program upgrade authority may call this (P-10, B10).
    pub fn initialize(
        ctx: Context<Initialize>,
        initial_admin: Pubkey,
        chain_id: u64,
    ) -> Result<()> {
        require!(
            initial_admin != Pubkey::default(),
            ErrorCode::InvalidAdminAddress
        );
        require!(chain_id != 0, ErrorCode::InvalidChainId);

        let registry = &mut ctx.accounts.registry;
        registry.admin = initial_admin;
        registry.pending_admin = Pubkey::default();
        registry.paused = false;
        registry.chain_id = chain_id;
        registry.bump = ctx.bumps.registry;

        emit_cpi!(OwnershipTransferred {
            previous_owner: Pubkey::default(),
            new_owner: initial_admin,
        });

        Ok(())
    }

    /// O2a: Create a subject (token) account before the first assessment publication (P-9, P-13).
    pub fn register_subject(
        ctx: Context<RegisterSubject>,
        chain_id: u64,
        token: Pubkey,
    ) -> Result<()> {
        let subject = &mut ctx.accounts.subject;
        subject.chain_id = chain_id;
        subject.mint = token;
        subject.count = 0;
        subject.last_observed_slot = 0;
        subject.bump = ctx.bumps.subject;

        emit_cpi!(SubjectRegistered { chain_id, token });

        Ok(())
    }

    /// O2: Publish a new immutable assessment record for a registered token (P-8, P-12, P-13).
    #[allow(clippy::too_many_arguments)]
    pub fn publish(
        ctx: Context<Publish>,
        chain_id: u64,
        token: Pubkey,
        expected_index: u32,
        report_hash: [u8; 32],
        risk_level: u8,
        method_version: u16,
        observed_slot: u64,
    ) -> Result<()> {
        let subject = &mut ctx.accounts.subject;
        let assessment = &mut ctx.accounts.assessment;

        assessment.subject = subject.key();
        assessment.index = expected_index;
        assessment.report_hash = report_hash;
        assessment.publisher = ctx.accounts.publisher.key();
        assessment.observed_slot = observed_slot;
        assessment.method_version = method_version;
        assessment.risk_level = risk_level;
        assessment.revoke_reason = 0;
        assessment.bump = ctx.bumps.assessment;

        subject.count = subject
            .count
            .checked_add(1)
            .ok_or(ErrorCode::ConflictCountOverflow)?;
        subject.last_observed_slot = observed_slot;

        emit_cpi!(AssessmentPublished {
            chain_id,
            token,
            index: expected_index,
            report_hash,
            risk_level,
            method_version,
            observed_slot,
            publisher: ctx.accounts.publisher.key(),
        });

        Ok(())
    }

    /// O3: Revoke an existing assessment. Admin may revoke any record (even while paused, B9/P-6);
    /// an active publisher may revoke only their own record and only when unpaused (B8/B9).
    pub fn revoke(
        ctx: Context<Revoke>,
        chain_id: u64,
        token: Pubkey,
        index: u32,
        reason: u8,
    ) -> Result<()> {
        let registry = &ctx.accounts.registry;
        let assessment = &mut ctx.accounts.assessment;
        let authority_key = ctx.accounts.authority.key();

        let is_admin = authority_key == registry.admin;
        if !is_admin {
            let pub_acc = ctx
                .accounts
                .publisher_account
                .as_ref()
                .ok_or(ErrorCode::UnauthorizedRevoker)?;

            let (expected_pda, expected_bump) =
                Pubkey::find_program_address(&[PUBLISHER_SEED, authority_key.as_ref()], ctx.program_id);
            require_keys_eq!(pub_acc.key(), expected_pda, ErrorCode::UnauthorizedRevoker);
            require_eq!(pub_acc.bump, expected_bump, ErrorCode::UnauthorizedRevoker);
            require_keys_eq!(pub_acc.authority, authority_key, ErrorCode::UnauthorizedRevoker);
            require!(pub_acc.active, ErrorCode::UnauthorizedRevoker);
            require_keys_eq!(assessment.publisher, authority_key, ErrorCode::UnauthorizedRevoker);

            require!(!registry.paused, ErrorCode::PausedEnforced);
        }

        require!(assessment.revoke_reason == 0, ErrorCode::ConflictAlreadyRevoked);

        assessment.revoke_reason = reason;

        emit_cpi!(AssessmentRevoked {
            chain_id,
            token,
            index,
            reason,
            revoker: authority_key,
        });

        Ok(())
    }

    /// O4: Add (or reactivate) an authorized publisher (P-11, P-13). Works while paused (B9).
    pub fn add_publisher(ctx: Context<AddPublisher>, publisher: Pubkey) -> Result<()> {
        require!(
            publisher != Pubkey::default(),
            ErrorCode::InvalidPublisherAddress
        );

        let pub_info = &ctx.accounts.publisher_account;
        let bump = ctx.bumps.publisher_account;
        let space = 8 + Publisher::INIT_SPACE;

        if *pub_info.owner == system_program::ID {
            // Fresh publisher PDA (also supports pre-funded lamports safely)
            let rent = Rent::get()?;
            let min_balance = rent.minimum_balance(space);
            let current_lamports = pub_info.lamports();
            let signer_seeds: &[&[&[u8]]] = &[&[PUBLISHER_SEED, publisher.as_ref(), &[bump]]];

            if current_lamports == 0 {
                let cpi_ctx = CpiContext::new_with_signer(
                    ctx.accounts.system_program.key(),
                    system_program::CreateAccount {
                        from: ctx.accounts.payer.to_account_info(),
                        to: pub_info.to_account_info(),
                    },
                    signer_seeds,
                );
                system_program::create_account(cpi_ctx, min_balance, space as u64, ctx.program_id)?;
            } else {
                if current_lamports < min_balance {
                    let diff = min_balance
                        .checked_sub(current_lamports)
                        .ok_or(ErrorCode::ConflictCountOverflow)?;
                    let cpi_ctx = CpiContext::new(
                        ctx.accounts.system_program.key(),
                        system_program::Transfer {
                            from: ctx.accounts.payer.to_account_info(),
                            to: pub_info.to_account_info(),
                        },
                    );
                    system_program::transfer(cpi_ctx, diff)?;
                }
                let alloc_ctx = CpiContext::new_with_signer(
                    ctx.accounts.system_program.key(),
                    system_program::Allocate {
                        account_to_allocate: pub_info.to_account_info(),
                    },
                    signer_seeds,
                );
                system_program::allocate(alloc_ctx, space as u64)?;

                let assign_ctx = CpiContext::new_with_signer(
                    ctx.accounts.system_program.key(),
                    system_program::Assign {
                        account_to_assign: pub_info.to_account_info(),
                    },
                    signer_seeds,
                );
                system_program::assign(assign_ctx, ctx.program_id)?;
            }

            let state = Publisher {
                authority: publisher,
                active: true,
                bump,
            };
            let mut data = pub_info.try_borrow_mut_data()?;
            state.try_serialize(&mut &mut data[..])?;
        } else if pub_info.owner == ctx.program_id {
            let mut data = pub_info.try_borrow_mut_data()?;
            let mut state = Publisher::try_deserialize(&mut &data[..])?;
            require_keys_eq!(state.authority, publisher, ErrorCode::InvalidAccountBinding);
            require_eq!(state.bump, bump, ErrorCode::InvalidAccountBinding);
            require!(!state.active, ErrorCode::ConflictPublisherAlreadyActive);
            state.active = true;
            state.try_serialize(&mut &mut data[..])?;
        } else {
            return err!(ErrorCode::InvalidAccountOwner);
        }

        emit_cpi!(PublisherAdded { publisher });

        Ok(())
    }

    /// O5: Deactivate a publisher without closing the account (P-11, I10). Works while paused (B9).
    pub fn remove_publisher(ctx: Context<RemovePublisher>, publisher: Pubkey) -> Result<()> {
        let pub_acc = &mut ctx.accounts.publisher_account;
        require!(pub_acc.active, ErrorCode::ConflictPublisherNotActive);
        pub_acc.active = false;

        emit_cpi!(PublisherRemoved { publisher });

        Ok(())
    }

    /// O6: Pause publishing, subject registration, and publisher-initiated revocations (B9).
    pub fn pause(ctx: Context<AdminAction>) -> Result<()> {
        let registry = &mut ctx.accounts.registry;
        require!(!registry.paused, ErrorCode::ConflictAlreadyPaused);
        registry.paused = true;

        emit_cpi!(Paused {
            account: ctx.accounts.admin.key(),
        });

        Ok(())
    }

    /// O7: Unpause the registry.
    pub fn unpause(ctx: Context<AdminAction>) -> Result<()> {
        let registry = &mut ctx.accounts.registry;
        require!(registry.paused, ErrorCode::ConflictNotPaused);
        registry.paused = false;

        emit_cpi!(Unpaused {
            account: ctx.accounts.admin.key(),
        });

        Ok(())
    }

    /// O8: Nominate a successor admin (two-step transfer; Pubkey::default() cancels proposal).
    pub fn transfer_ownership(ctx: Context<AdminAction>, new_admin: Pubkey) -> Result<()> {
        let registry = &mut ctx.accounts.registry;
        registry.pending_admin = new_admin;

        emit_cpi!(OwnershipTransferStarted {
            previous_owner: ctx.accounts.admin.key(),
            new_owner: new_admin,
        });

        Ok(())
    }

    /// O9: Accept nominated administrator rights.
    pub fn accept_ownership(ctx: Context<AcceptOwnership>) -> Result<()> {
        let registry = &mut ctx.accounts.registry;
        let previous_owner = registry.admin;
        let new_owner = ctx.accounts.new_admin.key();

        registry.admin = new_owner;
        registry.pending_admin = Pubkey::default();

        emit_cpi!(OwnershipTransferred {
            previous_owner,
            new_owner,
        });

        Ok(())
    }
}

// -----------------------------------------------------------------------------
// Instruction Account Contexts
// -----------------------------------------------------------------------------

#[event_cpi]
#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    pub upgrade_authority: Signer<'info>,
    #[account(
        constraint = registry_program.programdata_address()? == Some(program_data.key())
            @ ErrorCode::UnauthorizedInitializer
    )]
    pub registry_program: Program<'info, crate::program::AssessmentRegistry>,
    #[account(
        constraint = program_data.upgrade_authority_address == Some(upgrade_authority.key())
            @ ErrorCode::UnauthorizedInitializer
    )]
    pub program_data: Account<'info, ProgramData>,
    #[account(
        init,
        payer = payer,
        space = 8 + Registry::INIT_SPACE,
        seeds = [REGISTRY_SEED],
        bump
    )]
    pub registry: Account<'info, Registry>,
    pub system_program: Program<'info, System>,
}

#[event_cpi]
#[derive(Accounts)]
#[instruction(chain_id: u64, token: Pubkey)]
pub struct RegisterSubject<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    pub publisher: Signer<'info>,
    #[account(
        seeds = [REGISTRY_SEED],
        bump = registry.bump,
        constraint = !registry.paused @ ErrorCode::PausedEnforced
    )]
    pub registry: Account<'info, Registry>,
    #[account(
        seeds = [PUBLISHER_SEED, publisher.key().as_ref()],
        bump = publisher_account.bump,
        constraint = publisher_account.authority == publisher.key() @ ErrorCode::UnauthorizedPublisher,
        constraint = publisher_account.active @ ErrorCode::UnauthorizedPublisher,
        constraint = chain_id == registry.chain_id @ ErrorCode::InvalidChainId,
        constraint = token != Pubkey::default() @ ErrorCode::InvalidTokenAddress
    )]
    pub publisher_account: Account<'info, Publisher>,
    #[account(
        init,
        payer = payer,
        space = 8 + Subject::INIT_SPACE,
        seeds = [SUBJECT_SEED, &chain_id.to_le_bytes(), token.as_ref()],
        bump
    )]
    pub subject: Account<'info, Subject>,
    pub system_program: Program<'info, System>,
}

#[event_cpi]
#[derive(Accounts)]
#[instruction(
    chain_id: u64,
    token: Pubkey,
    expected_index: u32,
    report_hash: [u8; 32],
    risk_level: u8,
    method_version: u16,
    observed_slot: u64
)]
pub struct Publish<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    pub publisher: Signer<'info>,
    #[account(
        seeds = [REGISTRY_SEED],
        bump = registry.bump,
        constraint = !registry.paused @ ErrorCode::PausedEnforced
    )]
    pub registry: Account<'info, Registry>,
    #[account(
        seeds = [PUBLISHER_SEED, publisher.key().as_ref()],
        bump = publisher_account.bump,
        constraint = publisher_account.authority == publisher.key() @ ErrorCode::UnauthorizedPublisher,
        constraint = publisher_account.active @ ErrorCode::UnauthorizedPublisher,
        constraint = chain_id == registry.chain_id @ ErrorCode::InvalidChainId,
        constraint = token != Pubkey::default() @ ErrorCode::InvalidTokenAddress,
        constraint = report_hash != [0u8; 32] @ ErrorCode::InvalidReportHash,
        constraint = method_version != 0 @ ErrorCode::InvalidMethodVersion,
        constraint = risk_level <= MAX_RISK_LEVEL @ ErrorCode::InvalidRiskLevel,
        constraint = observed_slot <= Clock::get()?.slot @ ErrorCode::InvalidObservedSlot
    )]
    pub publisher_account: Account<'info, Publisher>,
    #[account(
        mut,
        seeds = [SUBJECT_SEED, &chain_id.to_le_bytes(), token.as_ref()],
        bump = subject.bump,
        constraint = subject.chain_id == chain_id @ ErrorCode::InvalidAccountBinding,
        constraint = subject.mint == token @ ErrorCode::InvalidAccountBinding,
        constraint = observed_slot >= subject.last_observed_slot @ ErrorCode::ConflictObservedSlotOrder,
        constraint = expected_index == subject.count @ ErrorCode::ConflictUnexpectedIndex,
        constraint = subject.count < u32::MAX @ ErrorCode::ConflictCountOverflow
    )]
    pub subject: Account<'info, Subject>,
    #[account(
        init,
        payer = payer,
        space = 8 + Assessment::INIT_SPACE,
        seeds = [ASSESSMENT_SEED, subject.key().as_ref(), &expected_index.to_le_bytes()],
        bump
    )]
    pub assessment: Account<'info, Assessment>,
    pub system_program: Program<'info, System>,
}

#[event_cpi]
#[derive(Accounts)]
#[instruction(chain_id: u64, token: Pubkey, index: u32, reason: u8)]
pub struct Revoke<'info> {
    pub authority: Signer<'info>,
    #[account(
        seeds = [REGISTRY_SEED],
        bump = registry.bump,
        constraint = reason > 0 && reason <= MAX_REVOKE_REASON @ ErrorCode::InvalidRevokeReason,
        constraint = chain_id == registry.chain_id @ ErrorCode::InvalidChainId,
        constraint = token != Pubkey::default() @ ErrorCode::InvalidTokenAddress
    )]
    pub registry: Account<'info, Registry>,
    #[account(
        seeds = [SUBJECT_SEED, &chain_id.to_le_bytes(), token.as_ref()],
        bump = subject.bump,
        constraint = subject.chain_id == chain_id @ ErrorCode::InvalidAccountBinding,
        constraint = subject.mint == token @ ErrorCode::InvalidAccountBinding
    )]
    pub subject: Account<'info, Subject>,
    #[account(
        mut,
        seeds = [ASSESSMENT_SEED, subject.key().as_ref(), &index.to_le_bytes()],
        bump = assessment.bump,
        constraint = assessment.subject == subject.key() @ ErrorCode::InvalidAccountBinding,
        constraint = assessment.index == index @ ErrorCode::InvalidAccountBinding
    )]
    pub assessment: Account<'info, Assessment>,
    pub publisher_account: Option<Account<'info, Publisher>>,
}

#[event_cpi]
#[derive(Accounts)]
#[instruction(publisher: Pubkey)]
pub struct AddPublisher<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,
    pub admin: Signer<'info>,
    #[account(
        seeds = [REGISTRY_SEED],
        bump = registry.bump,
        constraint = registry.admin == admin.key() @ ErrorCode::UnauthorizedAdmin
    )]
    pub registry: Account<'info, Registry>,
    /// CHECK: Canonical PDA verified via seeds+bump; owner, type discriminator, and fields
    /// are validated explicitly in add_publisher to support both first creation and reactivation
    /// without init_if_needed (P-9, P-11, B13).
    #[account(
        mut,
        seeds = [PUBLISHER_SEED, publisher.as_ref()],
        bump
    )]
    pub publisher_account: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}

#[event_cpi]
#[derive(Accounts)]
#[instruction(publisher: Pubkey)]
pub struct RemovePublisher<'info> {
    pub admin: Signer<'info>,
    #[account(
        seeds = [REGISTRY_SEED],
        bump = registry.bump,
        constraint = registry.admin == admin.key() @ ErrorCode::UnauthorizedAdmin
    )]
    pub registry: Account<'info, Registry>,
    #[account(
        mut,
        seeds = [PUBLISHER_SEED, publisher.as_ref()],
        bump = publisher_account.bump,
        constraint = publisher_account.authority == publisher @ ErrorCode::InvalidAccountBinding
    )]
    pub publisher_account: Account<'info, Publisher>,
}

#[event_cpi]
#[derive(Accounts)]
pub struct AdminAction<'info> {
    pub admin: Signer<'info>,
    #[account(
        mut,
        seeds = [REGISTRY_SEED],
        bump = registry.bump,
        constraint = registry.admin == admin.key() @ ErrorCode::UnauthorizedAdmin
    )]
    pub registry: Account<'info, Registry>,
}

#[event_cpi]
#[derive(Accounts)]
pub struct AcceptOwnership<'info> {
    pub new_admin: Signer<'info>,
    #[account(
        mut,
        seeds = [REGISTRY_SEED],
        bump = registry.bump,
        constraint = registry.pending_admin != Pubkey::default()
            && registry.pending_admin == new_admin.key()
            @ ErrorCode::UnauthorizedPendingAdmin
    )]
    pub registry: Account<'info, Registry>,
}

// -----------------------------------------------------------------------------
// State Accounts (exact byte sizes from spec/requirements.md section 2)
// -----------------------------------------------------------------------------

#[account]
#[derive(InitSpace)]
pub struct Registry {
    pub admin: Pubkey,
    pub pending_admin: Pubkey,
    pub paused: bool,
    pub chain_id: u64,
    pub bump: u8,
}

#[account]
#[derive(InitSpace)]
pub struct Publisher {
    pub authority: Pubkey,
    pub active: bool,
    pub bump: u8,
}

/// 8 (discriminator) + 8 + 32 + 4 + 8 + 1 = 61 bytes.
#[account]
#[derive(InitSpace)]
pub struct Subject {
    pub chain_id: u64,
    pub mint: Pubkey,
    pub count: u32,
    pub last_observed_slot: u64,
    pub bump: u8,
}

/// 8 (discriminator) + 32 + 4 + 32 + 32 + 8 + 2 + 1 + 1 + 1 = 121 bytes.
#[account]
#[derive(InitSpace)]
pub struct Assessment {
    pub subject: Pubkey,
    pub index: u32,
    pub report_hash: [u8; 32],
    pub publisher: Pubkey,
    pub observed_slot: u64,
    pub method_version: u16,
    pub risk_level: u8,
    pub revoke_reason: u8,
    pub bump: u8,
}

// -----------------------------------------------------------------------------
// Events (emit_cpi!, P-12; governance event names aligned with OpenZeppelin)
// -----------------------------------------------------------------------------

#[event]
#[derive(Debug, PartialEq, Eq)]
pub struct OwnershipTransferred {
    pub previous_owner: Pubkey,
    pub new_owner: Pubkey,
}

#[event]
#[derive(Debug, PartialEq, Eq)]
pub struct OwnershipTransferStarted {
    pub previous_owner: Pubkey,
    pub new_owner: Pubkey,
}

#[event]
#[derive(Debug, PartialEq, Eq)]
pub struct Paused {
    pub account: Pubkey,
}

#[event]
#[derive(Debug, PartialEq, Eq)]
pub struct Unpaused {
    pub account: Pubkey,
}

#[event]
#[derive(Debug, PartialEq, Eq)]
pub struct PublisherAdded {
    pub publisher: Pubkey,
}

#[event]
#[derive(Debug, PartialEq, Eq)]
pub struct PublisherRemoved {
    pub publisher: Pubkey,
}

#[event]
#[derive(Debug, PartialEq, Eq)]
pub struct SubjectRegistered {
    pub chain_id: u64,
    pub token: Pubkey,
}

#[event]
#[derive(Debug, PartialEq, Eq)]
pub struct AssessmentPublished {
    pub chain_id: u64,
    pub token: Pubkey,
    pub index: u32,
    pub report_hash: [u8; 32],
    pub risk_level: u8,
    pub method_version: u16,
    pub observed_slot: u64,
    pub publisher: Pubkey,
}

#[event]
#[derive(Debug, PartialEq, Eq)]
pub struct AssessmentRevoked {
    pub chain_id: u64,
    pub token: Pubkey,
    pub index: u32,
    pub reason: u8,
    pub revoker: Pubkey,
}

// -----------------------------------------------------------------------------
// Custom Errors grouped by the 5 failure classes (spec/requirements.md, sec. 7)
// -----------------------------------------------------------------------------

#[error_code]
pub enum ErrorCode {
    // Class 1: нет прав (Unauthorized)
    #[msg("Unauthorized: caller is not the program upgrade authority")]
    UnauthorizedInitializer,
    #[msg("Unauthorized: caller is not the registry administrator")]
    UnauthorizedAdmin,
    #[msg("Unauthorized: caller is not an active publisher")]
    UnauthorizedPublisher,
    #[msg("Unauthorized: caller is neither admin nor active publisher of this assessment")]
    UnauthorizedRevoker,
    #[msg("Unauthorized: caller is not the nominated pending administrator")]
    UnauthorizedPendingAdmin,

    // Class 2: пауза (Paused)
    #[msg("Paused: registry is currently paused")]
    PausedEnforced,

    // Class 3: неверный вход (InvalidInput)
    #[msg("InvalidInput: administrator address cannot be zero")]
    InvalidAdminAddress,
    #[msg("InvalidInput: chain_id does not match registry chain_id or is zero")]
    InvalidChainId,
    #[msg("InvalidInput: token mint address cannot be zero")]
    InvalidTokenAddress,
    #[msg("InvalidInput: report hash cannot be all zeros")]
    InvalidReportHash,
    #[msg("InvalidInput: method version cannot be zero")]
    InvalidMethodVersion,
    #[msg("InvalidInput: risk level out of valid range (0..=5)")]
    InvalidRiskLevel,
    #[msg("InvalidInput: observed slot cannot exceed current cluster slot")]
    InvalidObservedSlot,
    #[msg("InvalidInput: revoke reason out of valid range (1..=4)")]
    InvalidRevokeReason,
    #[msg("InvalidInput: publisher address cannot be zero")]
    InvalidPublisherAddress,

    // Class 4: конфликт состояния (StateConflict)
    #[msg("Conflict: observed slot cannot be less than last observed slot")]
    ConflictObservedSlotOrder,
    #[msg("Conflict: expected index does not match subject assessment count")]
    ConflictUnexpectedIndex,
    #[msg("Conflict: assessment count overflow")]
    ConflictCountOverflow,
    #[msg("Conflict: assessment is already revoked")]
    ConflictAlreadyRevoked,
    #[msg("Conflict: publisher is already active")]
    ConflictPublisherAlreadyActive,
    #[msg("Conflict: publisher is not active")]
    ConflictPublisherNotActive,
    #[msg("Conflict: registry is already paused")]
    ConflictAlreadyPaused,
    #[msg("Conflict: registry is not paused")]
    ConflictNotPaused,

    // B13 account integrity checks
    #[msg("InvalidAccount: unexpected account owner")]
    InvalidAccountOwner,
    #[msg("InvalidAccount: account fields do not match instruction arguments")]
    InvalidAccountBinding,
}
