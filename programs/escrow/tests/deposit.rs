mod common;

use anchor_lang::error::ErrorCode;
use common::*;
use escrow::error::EscrowError;
use solana_signer::Signer;

#[test]
fn rejects_second_deposit() {
    let mut env = TestEnv::new();
    let deal = env.funded_deal(DEAL_ID);
    let sender = env.sender.insecure_clone();
    env.assert_rejected(
        deal.deposit_ix(),
        &[&sender],
        program_error(EscrowError::InvalidStatus),
        &deal.all(),
    );
}

#[test]
fn rejects_insufficient_balance() {
    let mut env = TestEnv::new();
    let deal = env.deal(DEAL_ID);
    env.send_as_sender(deal.initialize_ix(DEAL_ID, MINTED + 1))
        .expect("initialize must succeed");
    let sender = env.sender.insecure_clone();
    env.assert_rejected(
        deal.deposit_ix(),
        &[&sender],
        program_error(EscrowError::InsufficientBalance),
        &deal.all(),
    );
}

#[test]
fn rejects_wrong_signer() {
    let mut env = TestEnv::new();
    let deal = env.created_deal(DEAL_ID);
    let receiver = env.receiver.insecure_clone();
    env.mint_to(deal.mint, deal.receiver_token_account, AMOUNT);
    let mut attack = deal;
    attack.sender = receiver.pubkey();
    attack.sender_token_account = deal.receiver_token_account;
    env.assert_rejected(
        attack.deposit_ix(),
        &[&receiver],
        program_error(EscrowError::Unauthorized),
        &deal.all(),
    );
}

#[test]
fn rejects_missing_sender_signature() {
    let mut env = TestEnv::new();
    let deal = env.created_deal(DEAL_ID);
    let mut ix = deal.deposit_ix();
    ix.accounts[0].is_signer = false;
    env.assert_rejected(
        ix,
        &[],
        anchor_error(ErrorCode::AccountNotSigner),
        &deal.all(),
    );
}

#[test]
fn rejects_token_account_of_another_owner() {
    let mut env = TestEnv::new();
    let deal = env.created_deal(DEAL_ID);
    let sender = env.sender.insecure_clone();
    env.mint_to(deal.mint, deal.receiver_token_account, AMOUNT);
    let mut attack = deal;
    attack.sender_token_account = deal.receiver_token_account;
    env.assert_rejected(
        attack.deposit_ix(),
        &[&sender],
        anchor_error(ErrorCode::ConstraintTokenOwner),
        &deal.all(),
    );
}

#[test]
fn rejects_another_mint() {
    let mut env = TestEnv::new();
    let deal = env.created_deal(DEAL_ID);
    let sender = env.sender.insecure_clone();
    let mut attack = deal;
    attack.mint = env.create_mint();
    attack.sender_token_account = env.create_ata(deal.sender, attack.mint);
    env.mint_to(attack.mint, attack.sender_token_account, AMOUNT);
    env.assert_rejected(
        attack.deposit_ix(),
        &[&sender],
        program_error(EscrowError::InvalidMint),
        &deal.all(),
    );
}

#[test]
fn rejects_vault_of_another_deal() {
    let mut env = TestEnv::new();
    let deal = env.created_deal(1);
    let other = env.created_deal(2);
    let sender = env.sender.insecure_clone();
    let mut attack = deal;
    attack.vault = other.vault;
    env.assert_rejected(
        attack.deposit_ix(),
        &[&sender],
        anchor_error(ErrorCode::ConstraintSeeds),
        &[deal.escrow, deal.vault, other.escrow, other.vault],
    );
}

#[test]
fn rejects_wrong_token_program() {
    let mut env = TestEnv::new();
    let deal = env.created_deal(DEAL_ID);
    let sender = env.sender.insecure_clone();
    let mut attack = deal;
    attack.token_program = LEGACY_TOKEN;
    env.assert_rejected(
        attack.deposit_ix(),
        &[&sender],
        anchor_error(ErrorCode::ConstraintMintTokenProgram),
        &deal.all(),
    );
}
