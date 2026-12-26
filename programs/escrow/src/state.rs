use anchor_lang::prelude::*;

use crate::{error::EscrowError, event::DealStatusChanged};

pub const ESCROW_SEED: &[u8] = b"escrow";
pub const VAULT_SEED: &[u8] = b"vault";

#[derive(AnchorSerialize, AnchorDeserialize, InitSpace, Clone, Copy, Debug, PartialEq, Eq)]
pub enum EscrowStatus {
    Created,
    Funded,
    Released,
    Cancelled,
}

impl EscrowStatus {
    /// The whole state machine. `Released` and `Cancelled` are final.
    pub fn can_become(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Created, Self::Funded)
                | (Self::Funded, Self::Released)
                | (Self::Created | Self::Funded, Self::Cancelled)
        )
    }
}

/// PDA `[b"escrow", sender, deal_id as u64 LE]`.
#[account]
#[derive(InitSpace)]
pub struct EscrowState {
    pub sender: Pubkey,
    pub receiver: Pubkey,
    pub mint: Pubkey,
    pub amount: u64,
    pub deal_id: u64,
    pub bump: u8,
    pub status: EscrowStatus,
}

impl EscrowState {
    /// The only place where the status of an existing deal changes.
    pub fn transition(&mut self, escrow: Pubkey, next: EscrowStatus) -> Result<()> {
        require!(self.status.can_become(next), EscrowError::InvalidStatus);
        self.status = next;
        self.emit_status(escrow);
        Ok(())
    }

    pub fn emit_status(&self, escrow: Pubkey) {
        emit!(DealStatusChanged {
            escrow,
            sender: self.sender,
            receiver: self.receiver,
            mint: self.mint,
            amount: self.amount,
            deal_id: self.deal_id,
            status: self.status,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::EscrowStatus::{self, *};

    #[test]
    fn only_documented_transitions_are_allowed() {
        let all = [Created, Funded, Released, Cancelled];
        let allowed: Vec<(EscrowStatus, EscrowStatus)> = all
            .into_iter()
            .flat_map(|from| all.into_iter().map(move |to| (from, to)))
            .filter(|(from, to)| from.can_become(*to))
            .collect();
        assert_eq!(
            allowed,
            [
                (Created, Funded),
                (Created, Cancelled),
                (Funded, Released),
                (Funded, Cancelled),
            ]
        );
    }
}
