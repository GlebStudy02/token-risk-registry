use anchor_lang::prelude::*;

declare_id!("5AiQYgdeL5bqBtKzsxoLLYD5CHR4n7mEhrq9PtgVrccw");

pub const COUNTER_SEED: &[u8] = b"counter";

#[program]
pub mod probe {
    use super::*;

    pub fn init(ctx: Context<Init>) -> Result<()> {
        let counter = &mut ctx.accounts.counter;
        counter.authority = ctx.accounts.authority.key();
        counter.value = 0;
        counter.bump = ctx.bumps.counter;
        Ok(())
    }

    pub fn increment(ctx: Context<Increment>) -> Result<()> {
        let counter = &mut ctx.accounts.counter;
        counter.value = counter
            .value
            .checked_add(1)
            .ok_or(ErrorCode::CounterOverflow)?;
        emit_cpi!(CounterIncremented {
            authority: counter.authority,
            value: counter.value,
        });
        Ok(())
    }
}

#[derive(Accounts)]
pub struct Init<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,
    #[account(
        init,
        payer = authority,
        space = 8 + Counter::INIT_SPACE,
        seeds = [COUNTER_SEED, authority.key().as_ref()],
        bump
    )]
    pub counter: Account<'info, Counter>,
    pub system_program: Program<'info, System>,
}

#[event_cpi]
#[derive(Accounts)]
pub struct Increment<'info> {
    pub authority: Signer<'info>,
    #[account(
        mut,
        seeds = [COUNTER_SEED, authority.key().as_ref()],
        bump = counter.bump,
        has_one = authority
    )]
    pub counter: Account<'info, Counter>,
}

#[account]
#[derive(InitSpace)]
pub struct Counter {
    pub authority: Pubkey,
    pub value: u64,
    pub bump: u8,
}

#[event]
#[derive(Debug, PartialEq, Eq)]
pub struct CounterIncremented {
    pub authority: Pubkey,
    pub value: u64,
}

#[error_code]
pub enum ErrorCode {
    #[msg("Counter value overflow")]
    CounterOverflow,
}
