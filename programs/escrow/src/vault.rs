use anchor_lang::prelude::*;
use anchor_spl::token_interface::{
    self, CloseAccount, Mint, TokenAccount, TokenInterface, TransferChecked,
};

use crate::state::{EscrowState, ESCROW_SEED};

/// Sends everything the vault holds to `destination` and closes the vault.
/// Rent goes to the sender of the deal.
///
/// The full balance is moved, not `escrow.amount`: a stranger can send extra tokens
/// to the vault, and a vault with leftovers could never be closed.
pub fn empty_and_close<'info>(
    escrow: &Account<'info, EscrowState>,
    vault: &InterfaceAccount<'info, TokenAccount>,
    mint: &InterfaceAccount<'info, Mint>,
    destination: &InterfaceAccount<'info, TokenAccount>,
    sender: &Signer<'info>,
    token_program: &Interface<'info, TokenInterface>,
) -> Result<()> {
    let deal_id = escrow.deal_id.to_le_bytes();
    let bump = [escrow.bump];
    let seeds: &[&[u8]] = &[ESCROW_SEED, escrow.sender.as_ref(), &deal_id, &bump];
    let signer_seeds = &[seeds];

    if vault.amount > 0 {
        let transfer = TransferChecked {
            from: vault.to_account_info(),
            mint: mint.to_account_info(),
            to: destination.to_account_info(),
            authority: escrow.to_account_info(),
        };
        token_interface::transfer_checked(
            CpiContext::new_with_signer(token_program.key(), transfer, signer_seeds),
            vault.amount,
            mint.decimals,
        )?;
    }

    let close = CloseAccount {
        account: vault.to_account_info(),
        destination: sender.to_account_info(),
        authority: escrow.to_account_info(),
    };
    token_interface::close_account(CpiContext::new_with_signer(
        token_program.key(),
        close,
        signer_seeds,
    ))
}
