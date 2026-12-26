mod common;

use anchor_lang::error::ErrorCode;
use common::*;
use escrow::error::EscrowError;
use solana_signer::Signer;

#[test]
fn rejects_wrong_signer() {
    let mut env = TestEnv::new();
    let deal = env.funded_deal(DEAL_ID);
    let receiver = env.receiver.insecure_clone();
    let mut attack = deal;
    attack.sender = receiver.pubkey();
    attack.sender_token_account = deal.receiver_token_account;
    env.assert_rejected(
        attack.cancel_ix(),
        &[&receiver],
        program_error(EscrowError::Unauthorized),
        &deal.all(),
    );
}

#[test]
fn rejects_missing_sender_signature() {
    let mut env = TestEnv::new();
    let deal = env.funded_deal(DEAL_ID);
    let mut ix = deal.cancel_ix();
    ix.accounts[0].is_signer = false;
    env.assert_rejected(
        ix,
        &[],
        anchor_error(ErrorCode::AccountNotSigner),
        &deal.all(),
    );
}

#[test]
fn rejects_refund_to_another_owner() {
    let mut env = TestEnv::new();
    let deal = env.funded_deal(DEAL_ID);
    let sender = env.sender.insecure_clone();
    let mut attack = deal;
    attack.sender_token_account = deal.receiver_token_account;
    env.assert_rejected(
        attack.cancel_ix(),
        &[&sender],
        anchor_error(ErrorCode::ConstraintTokenOwner),
        &deal.all(),
    );
}

#[test]
fn rejects_another_mint() {
    let mut env = TestEnv::new();
    let deal = env.funded_deal(DEAL_ID);
    let sender = env.sender.insecure_clone();
    let mut attack = deal;
    attack.mint = env.create_mint();
    attack.sender_token_account = env.create_ata(deal.sender, attack.mint);
    env.assert_rejected(
        attack.cancel_ix(),
        &[&sender],
        program_error(EscrowError::InvalidMint),
        &deal.all(),
    );
}

#[test]
fn rejects_vault_of_another_deal() {
    let mut env = TestEnv::new();
    let deal = env.funded_deal(1);
    let other = env.funded_deal(2);
    let sender = env.sender.insecure_clone();
    let mut attack = deal;
    attack.vault = other.vault;
    env.assert_rejected(
        attack.cancel_ix(),
        &[&sender],
        anchor_error(ErrorCode::ConstraintSeeds),
        &[deal.escrow, deal.vault, other.escrow, other.vault],
    );
}

#[test]
fn rejects_wrong_token_program() {
    let mut env = TestEnv::new();
    let deal = env.funded_deal(DEAL_ID);
    let sender = env.sender.insecure_clone();
    let mut attack = deal;
    attack.token_program = LEGACY_TOKEN;
    env.assert_rejected(
        attack.cancel_ix(),
        &[&sender],
        anchor_error(ErrorCode::ConstraintMintTokenProgram),
        &deal.all(),
    );
}

#[test]
fn rejects_any_action_after_cancel() {
    let mut env = TestEnv::new();
    let deal = env.funded_deal(DEAL_ID);
    let sender = env.sender.insecure_clone();
    env.send_as_sender(deal.cancel_ix())
        .expect("cancel must succeed");
    for ix in [deal.cancel_ix(), deal.release_ix(), deal.deposit_ix()] {
        env.assert_rejected(
            ix,
            &[&sender],
            anchor_error(ErrorCode::AccountNotInitialized),
            &deal.all(),
        );
    }
}
