use anchor_lang::prelude::*;
use anchor_spl::token_interface::{Mint, TokenAccount, TokenInterface};

use crate::{
    error::EscrowError,
    state::{EscrowState, EscrowStatus, ESCROW_SEED, VAULT_SEED},
    vault,
};

#[derive(Accounts)]
pub struct Release<'info> {
    #[account(mut)]
    pub sender: Signer<'info>,
    pub receiver: SystemAccount<'info>,
    #[account(
        mut,
        close = sender,
        seeds = [ESCROW_SEED, escrow.sender.as_ref(), &escrow.deal_id.to_le_bytes()],
        bump = escrow.bump,
        has_one = sender @ EscrowError::Unauthorized,
        has_one = receiver @ EscrowError::InvalidReceiver,
        has_one = mint @ EscrowError::InvalidMint,
    )]
    pub escrow: Box<Account<'info, EscrowState>>,
    #[account(mint::token_program = token_program)]
    pub mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(
        mut,
        associated_token::mint = mint,
        associated_token::authority = receiver,
        associated_token::token_program = token_program,
    )]
    pub receiver_token_account: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(
        mut,
        seeds = [VAULT_SEED, escrow.key().as_ref()],
        bump,
        token::mint = mint,
        token::authority = escrow,
        token::token_program = token_program,
    )]
    pub vault: Box<InterfaceAccount<'info, TokenAccount>>,
    pub token_program: Interface<'info, TokenInterface>,
}

pub fn handler(ctx: Context<Release>) -> Result<()> {
    let escrow_key = ctx.accounts.escrow.key();
    ctx.accounts
        .escrow
        .transition(escrow_key, EscrowStatus::Released)?;
    require_gte!(
        ctx.accounts.vault.amount,
        ctx.accounts.escrow.amount,
        EscrowError::VaultUnderfunded
    );

    vault::empty_and_close(
        &ctx.accounts.escrow,
        &ctx.accounts.vault,
        &ctx.accounts.mint,
        &ctx.accounts.receiver_token_account,
        &ctx.accounts.sender,
        &ctx.accounts.token_program,
    )
}
