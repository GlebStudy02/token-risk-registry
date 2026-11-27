use anchor_lang::prelude::*;

declare_id!("3yZqdQd5m517NhZiyWKwtCmsomSc87CxvLD44Wg67HZY");

#[program]
pub mod decoy_emitter {
    use super::*;

    #[allow(clippy::too_many_arguments)]
    pub fn emit_fake(
        ctx: Context<EmitFake>,
        chain_id: u64,
        token: Pubkey,
        index: u32,
        report_hash: [u8; 32],
        risk_level: u8,
        method_version: u16,
        observed_slot: u64,
        publisher: Pubkey,
    ) -> Result<()> {
        emit_cpi!(AssessmentPublished {
            chain_id,
            token,
            index,
            report_hash,
            risk_level,
            method_version,
            observed_slot,
            publisher,
        });
        Ok(())
    }
}

#[event_cpi]
#[derive(Accounts)]
pub struct EmitFake<'info> {
    pub caller: Signer<'info>,
}

/// Exact same event name and field layout as assessment_registry::AssessmentPublished
/// so Anchor computes the identical 8-byte discriminator.
#[event]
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
