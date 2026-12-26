use anchor_lang::prelude::*;
use anchor_spl::{
    token_2022::spl_token_2022::{
        extension::{BaseStateWithExtensions, ExtensionType, StateWithExtensions},
        state::Mint as MintState,
    },
    token_interface::{Mint, TokenAccount, TokenInterface},
};

use crate::{
    error::EscrowError,
    state::{EscrowState, EscrowStatus, ESCROW_SEED, VAULT_SEED},
};

#[derive(Accounts)]
#[instruction(deal_id: u64)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub sender: Signer<'info>,
    #[account(constraint = receiver.key() != sender.key() @ EscrowError::ReceiverIsSender)]
    pub receiver: SystemAccount<'info>,
    #[account(mint::token_program = token_program)]
    pub mint: Box<InterfaceAccount<'info, Mint>>,
    /// `init` fails if a deal with the same sender and `deal_id` is still open.
    #[account(
        init,
        payer = sender,
        space = 8 + EscrowState::INIT_SPACE,
        seeds = [ESCROW_SEED, sender.key().as_ref(), &deal_id.to_le_bytes()],
        bump,
    )]
    pub escrow: Box<Account<'info, EscrowState>>,
    /// A program PDA, not an ATA: nobody can create it in advance and block the deal.
    #[account(
        init,
        payer = sender,
        seeds = [VAULT_SEED, escrow.key().as_ref()],
        bump,
        token::mint = mint,
        token::authority = escrow,
        token::token_program = token_program,
    )]
    pub vault: Box<InterfaceAccount<'info, TokenAccount>>,
    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

pub fn handler(ctx: Context<Initialize>, deal_id: u64, amount: u64) -> Result<()> {
    require!(amount > 0, EscrowError::AmountMustBePositive);
    require_supported_mint(&ctx.accounts.mint.to_account_info())?;

    ctx.accounts.escrow.set_inner(EscrowState {
        sender: ctx.accounts.sender.key(),
        receiver: ctx.accounts.receiver.key(),
        mint: ctx.accounts.mint.key(),
        amount,
        deal_id,
        bump: ctx.bumps.escrow,
        status: EscrowStatus::Created,
    });
    ctx.accounts.escrow.emit_status(ctx.accounts.escrow.key());
    Ok(())
}

/// Allows plain mints and mints with metadata only. Other extensions can take tokens out of
/// the vault (permanent delegate), change the amount (transfer fee) or block a payout
/// (transfer hook, pause), so a new extension is refused until it has been reviewed.
fn require_supported_mint(mint: &AccountInfo) -> Result<()> {
    let data = mint.try_borrow_data()?;
    let state = StateWithExtensions::<MintState>::unpack(&data)?;
    let supported = state.get_extension_types()?.iter().all(|extension| {
        matches!(
            extension,
            ExtensionType::MetadataPointer | ExtensionType::TokenMetadata
        )
    });
    require!(supported, EscrowError::UnsupportedMintExtension);
    Ok(())
}
