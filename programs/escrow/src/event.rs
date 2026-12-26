use anchor_lang::prelude::*;

use crate::state::EscrowStatus;

/// Emitted on every transition. Finished deals are closed, so events are their history.
#[event]
pub struct DealStatusChanged {
    pub escrow: Pubkey,
    pub sender: Pubkey,
    pub receiver: Pubkey,
    pub mint: Pubkey,
    pub amount: u64,
    pub deal_id: u64,
    pub status: EscrowStatus,
}
