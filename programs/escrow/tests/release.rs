mod common;

use anchor_lang::error::ErrorCode;
use common::*;
use escrow::error::EscrowError;
use solana_keypair::Keypair;
use solana_signer::Signer;

#[test]
fn rejects_release_before_deposit() {
    let mut env = TestEnv::new();
    let deal = env.created_deal(DEAL_ID);
    let sender = env.sender.insecure_clone();
    env.assert_rejected(
        deal.release_ix(),
        &[&sender],
        program_error(EscrowError::InvalidStatus),
        &deal.all(),
    );
}

/// The receiver must not be able to pay themselves.
#[test]
fn rejects_wrong_signer() {
    let mut env = TestEnv::new();
    let deal = env.funded_deal(DEAL_ID);
    let receiver = env.receiver.insecure_clone();
    let mut attack = deal;
    attack.sender = receiver.pubkey();
    env.assert_rejected(
        attack.release_ix(),
        &[&receiver],
        program_error(EscrowError::Unauthorized),
        &deal.all(),
    );
}

#[test]
fn rejects_missing_sender_signature() {
    let mut env = TestEnv::new();
    let deal = env.funded_deal(DEAL_ID);
    let mut ix = deal.release_ix();
    ix.accounts[0].is_signer = false;
    env.assert_rejected(
        ix,
        &[],
        anchor_error(ErrorCode::AccountNotSigner),
        &deal.all(),
    );
}

#[test]
fn rejects_substituted_receiver() {
    let mut env = TestEnv::new();
    let deal = env.funded_deal(DEAL_ID);
    let sender = env.sender.insecure_clone();
    let mut attack = deal;
    attack.receiver = Keypair::new().pubkey();
    attack.receiver_token_account = env.create_ata(attack.receiver, deal.mint);
    env.assert_rejected(
        attack.release_ix(),
        &[&sender],
        program_error(EscrowError::InvalidReceiver),
        &deal.all(),
    );
}

#[test]
fn rejects_token_account_of_another_receiver() {
    let mut env = TestEnv::new();
    let deal = env.funded_deal(DEAL_ID);
    let sender = env.sender.insecure_clone();
    let mut attack = deal;
    attack.receiver_token_account = env.create_ata(Keypair::new().pubkey(), deal.mint);
    env.assert_rejected(
        attack.release_ix(),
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
    attack.receiver_token_account = env.create_ata(deal.receiver, attack.mint);
    env.assert_rejected(
        attack.release_ix(),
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
        attack.release_ix(),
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
        attack.release_ix(),
        &[&sender],
        anchor_error(ErrorCode::ConstraintMintTokenProgram),
        &deal.all(),
    );
}

#[test]
fn rejects_any_action_after_release() {
    let mut env = TestEnv::new();
    let deal = env.funded_deal(DEAL_ID);
    let sender = env.sender.insecure_clone();
    env.send_as_sender(deal.release_ix())
        .expect("release must succeed");
    for ix in [deal.release_ix(), deal.cancel_ix(), deal.deposit_ix()] {
        env.assert_rejected(
            ix,
            &[&sender],
            anchor_error(ErrorCode::AccountNotInitialized),
            &deal.all(),
        );
    }
}
