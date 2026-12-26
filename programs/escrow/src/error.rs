use anchor_lang::prelude::*;

#[error_code]
pub enum EscrowError {
    #[msg("Amount must be greater than zero")]
    AmountMustBePositive,
    #[msg("Receiver must be different from the sender")]
    ReceiverIsSender,
    #[msg("Only the sender of the deal can do this")]
    Unauthorized,
    #[msg("Receiver does not match the deal")]
    InvalidReceiver,
    #[msg("Mint does not match the deal")]
    InvalidMint,
    #[msg("The deal status does not allow this action")]
    InvalidStatus,
    #[msg("Token account balance is lower than the deal amount")]
    InsufficientBalance,
    #[msg("Mint uses a Token-2022 extension that is unsafe for escrow")]
    UnsupportedMintExtension,
    #[msg("Vault did not receive the exact deal amount")]
    InexactDeposit,
    #[msg("Vault holds less than the deal amount")]
    VaultUnderfunded,
}
