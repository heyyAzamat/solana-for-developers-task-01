use anchor_lang::prelude::*;
use anchor_spl::token_interface::{self, Mint, TokenAccount, TokenInterface, TransferChecked};

use crate::{
    error::EscrowError,
    state::{EscrowState, EscrowStatus, ESCROW_SEED, VAULT_SEED},
};

#[derive(Accounts)]
pub struct Deposit<'info> {
    pub sender: Signer<'info>,
    #[account(
        mut,
        seeds = [ESCROW_SEED, escrow.sender.as_ref(), &escrow.deal_id.to_le_bytes()],
        bump = escrow.bump,
        has_one = sender @ EscrowError::Unauthorized,
        has_one = mint @ EscrowError::InvalidMint,
    )]
    pub escrow: Box<Account<'info, EscrowState>>,
    #[account(mint::token_program = token_program)]
    pub mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(
        mut,
        token::mint = mint,
        token::authority = sender,
        token::token_program = token_program,
    )]
    pub sender_token_account: Box<InterfaceAccount<'info, TokenAccount>>,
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

pub fn handler(ctx: Context<Deposit>) -> Result<()> {
    let escrow_key = ctx.accounts.escrow.key();
    ctx.accounts
        .escrow
        .transition(escrow_key, EscrowStatus::Funded)?;

    let amount = ctx.accounts.escrow.amount;
    require_gte!(
        ctx.accounts.sender_token_account.amount,
        amount,
        EscrowError::InsufficientBalance
    );

    let before = ctx.accounts.vault.amount;
    let transfer = TransferChecked {
        from: ctx.accounts.sender_token_account.to_account_info(),
        mint: ctx.accounts.mint.to_account_info(),
        to: ctx.accounts.vault.to_account_info(),
        authority: ctx.accounts.sender.to_account_info(),
    };
    token_interface::transfer_checked(
        CpiContext::new(ctx.accounts.token_program.key(), transfer),
        amount,
        ctx.accounts.mint.decimals,
    )?;

    ctx.accounts.vault.reload()?;
    require!(
        ctx.accounts.vault.amount.checked_sub(before) == Some(amount),
        EscrowError::InexactDeposit
    );
    Ok(())
}
