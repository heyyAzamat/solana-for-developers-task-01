mod common;

use anchor_lang::error::ErrorCode;
use anchor_spl::token_2022::spl_token_2022::{
    extension::{metadata_pointer, transfer_fee, ExtensionType},
    instruction as token_ix,
};
use common::*;
use escrow::{error::EscrowError, state::EscrowStatus};
use solana_instruction_error::InstructionError;
use solana_keypair::Keypair;
use solana_signer::Signer;

#[test]
fn rejects_zero_amount() {
    let mut env = TestEnv::new();
    let deal = env.deal(DEAL_ID);
    let sender = env.sender.insecure_clone();
    env.assert_rejected(
        deal.initialize_ix(DEAL_ID, 0),
        &[&sender],
        program_error(EscrowError::AmountMustBePositive),
        &deal.all(),
    );
}

#[test]
fn rejects_sender_as_receiver() {
    let mut env = TestEnv::new();
    let mut deal = env.deal(DEAL_ID);
    deal.receiver = deal.sender;
    let sender = env.sender.insecure_clone();
    env.assert_rejected(
        deal.initialize_ix(DEAL_ID, AMOUNT),
        &[&sender],
        program_error(EscrowError::ReceiverIsSender),
        &deal.all(),
    );
}

#[test]
fn rejects_duplicate_deal_id() {
    let mut env = TestEnv::new();
    let deal = env.funded_deal(DEAL_ID);
    let sender = env.sender.insecure_clone();
    // System program error 0: account already in use.
    env.assert_rejected(
        deal.initialize_ix(DEAL_ID, AMOUNT + 1),
        &[&sender],
        InstructionError::Custom(0),
        &deal.all(),
    );
}

#[test]
fn rejects_missing_sender_signature() {
    let mut env = TestEnv::new();
    let deal = env.deal(DEAL_ID);
    let mut ix = deal.initialize_ix(DEAL_ID, AMOUNT);
    ix.accounts[0].is_signer = false;
    env.assert_rejected(
        ix,
        &[],
        anchor_error(ErrorCode::AccountNotSigner),
        &deal.all(),
    );
}

/// The PDA of another sender cannot be used, so nobody can open a deal in someone else's name.
#[test]
fn rejects_escrow_pda_of_another_sender() {
    let mut env = TestEnv::new();
    let mut deal = env.deal(DEAL_ID);
    deal.escrow = escrow_address(&Keypair::new().pubkey(), DEAL_ID);
    deal.vault = vault_address(&deal.escrow);
    let sender = env.sender.insecure_clone();
    env.assert_rejected(
        deal.initialize_ix(DEAL_ID, AMOUNT),
        &[&sender],
        anchor_error(ErrorCode::ConstraintSeeds),
        &deal.all(),
    );
}

#[test]
fn rejects_vault_that_is_not_the_deal_pda() {
    let mut env = TestEnv::new();
    let mut deal = env.deal(DEAL_ID);
    deal.vault = vault_address(&escrow_address(&deal.sender, DEAL_ID + 1));
    let sender = env.sender.insecure_clone();
    env.assert_rejected(
        deal.initialize_ix(DEAL_ID, AMOUNT),
        &[&sender],
        anchor_error(ErrorCode::ConstraintSeeds),
        &deal.all(),
    );
}

#[test]
fn rejects_mint_with_transfer_fee() {
    let mut env = TestEnv::new();
    env.mint = env.create_mint_with(&[ExtensionType::TransferFeeConfig], |mint| {
        vec![transfer_fee::instruction::initialize_transfer_fee_config(
            &TOKEN_2022,
            mint,
            None,
            None,
            100,
            1_000,
        )
        .unwrap()]
    });
    let deal = env.deal(DEAL_ID);
    let sender = env.sender.insecure_clone();
    env.assert_rejected(
        deal.initialize_ix(DEAL_ID, AMOUNT),
        &[&sender],
        program_error(EscrowError::UnsupportedMintExtension),
        &deal.all(),
    );
}

/// A permanent delegate could take tokens straight from the vault.
#[test]
fn rejects_mint_with_permanent_delegate() {
    let mut env = TestEnv::new();
    let delegate = Keypair::new().pubkey();
    env.mint = env.create_mint_with(&[ExtensionType::PermanentDelegate], |mint| {
        vec![token_ix::initialize_permanent_delegate(&TOKEN_2022, mint, &delegate).unwrap()]
    });
    let deal = env.deal(DEAL_ID);
    let sender = env.sender.insecure_clone();
    env.assert_rejected(
        deal.initialize_ix(DEAL_ID, AMOUNT),
        &[&sender],
        program_error(EscrowError::UnsupportedMintExtension),
        &deal.all(),
    );
}

#[test]
fn accepts_mint_with_metadata_pointer() {
    let mut env = TestEnv::new();
    env.mint = env.create_mint_with(&[ExtensionType::MetadataPointer], |mint| {
        vec![
            metadata_pointer::instruction::initialize(&TOKEN_2022, mint, None, Some(*mint))
                .unwrap(),
        ]
    });
    let deal = env.created_deal(DEAL_ID);
    assert_eq!(env.state(deal.escrow).status, EscrowStatus::Created);
}
