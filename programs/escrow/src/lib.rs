use anchor_lang::prelude::*;

pub mod error;
pub mod event;
pub mod instructions;
pub mod state;
mod vault;

pub use instructions::*;

declare_id!("79jaeSkuHDGEGTaYCRqm6tvrKRmc1sBZKgDQr9dmvnwG");

#[program]
pub mod escrow {
    use super::*;

    /// Creates a deal and its empty vault. Status: `Created`.
    pub fn initialize(ctx: Context<Initialize>, deal_id: u64, amount: u64) -> Result<()> {
        instructions::initialize::handler(ctx, deal_id, amount)
    }

    /// Moves exactly `amount` tokens from the sender to the vault. `Created -> Funded`.
    pub fn deposit(ctx: Context<Deposit>) -> Result<()> {
        instructions::deposit::handler(ctx)
    }

    /// Pays the receiver and closes the deal. `Funded -> Released`.
    pub fn release(ctx: Context<Release>) -> Result<()> {
        instructions::release::handler(ctx)
    }

    /// Refunds the sender and closes the deal. `Created | Funded -> Cancelled`.
    pub fn cancel(ctx: Context<Cancel>) -> Result<()> {
        instructions::cancel::handler(ctx)
    }
}
