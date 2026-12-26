mod common;

use anchor_lang::prelude::Pubkey;
use common::*;
use escrow::state::EscrowStatus;

/// initialize -> deposit -> release. The receiver is paid, the sender gets all rent back.
fn release_flow(token_program: Pubkey) {
    let mut env = TestEnv::with_token_program(token_program);
    let deal = env.deal(DEAL_ID);
    let lamports = env.lamports(deal.sender);

    env.send_as_sender(deal.initialize_ix(DEAL_ID, AMOUNT))
        .expect("initialize must succeed");
    let state = env.state(deal.escrow);
    assert_eq!(state.sender, deal.sender);
    assert_eq!(state.receiver, deal.receiver);
    assert_eq!(state.mint, deal.mint);
    assert_eq!(state.amount, AMOUNT);
    assert_eq!(state.deal_id, DEAL_ID);
    assert_eq!(state.status, EscrowStatus::Created);
    let vault = env.token_account(deal.vault);
    assert_eq!(vault.owner, deal.escrow);
    assert_eq!(vault.mint, deal.mint);
    assert_eq!(vault.amount, 0);
    assert!(env.lamports(deal.sender) < lamports);

    env.send_as_sender(deal.deposit_ix())
        .expect("deposit must succeed");
    assert_eq!(env.state(deal.escrow).status, EscrowStatus::Funded);
    assert_eq!(env.balance(deal.vault), AMOUNT);
    assert_eq!(env.balance(deal.sender_token_account), MINTED - AMOUNT);
    assert_eq!(env.balance(deal.receiver_token_account), 0);

    env.send_as_sender(deal.release_ix())
        .expect("release must succeed");
    assert_eq!(env.balance(deal.sender_token_account), MINTED - AMOUNT);
    assert_eq!(env.balance(deal.receiver_token_account), AMOUNT);
    env.assert_closed(&deal);
    assert_eq!(env.lamports(deal.sender), lamports);
}

#[test]
fn release_pays_receiver_and_returns_rent() {
    release_flow(TOKEN_2022);
}

#[test]
fn release_works_with_the_original_token_program() {
    release_flow(LEGACY_TOKEN);
}

#[test]
fn cancel_refunds_sender_and_returns_rent() {
    let mut env = TestEnv::new();
    let lamports = env.lamports(env.deal(DEAL_ID).sender);
    let deal = env.funded_deal(DEAL_ID);
    assert_eq!(env.balance(deal.sender_token_account), MINTED - AMOUNT);

    env.send_as_sender(deal.cancel_ix())
        .expect("cancel must succeed");
    assert_eq!(env.balance(deal.sender_token_account), MINTED);
    assert_eq!(env.balance(deal.receiver_token_account), 0);
    env.assert_closed(&deal);
    assert_eq!(env.lamports(deal.sender), lamports);
}

#[test]
fn cancel_works_before_deposit() {
    let mut env = TestEnv::new();
    let lamports = env.lamports(env.deal(DEAL_ID).sender);
    let deal = env.created_deal(DEAL_ID);

    env.send_as_sender(deal.cancel_ix())
        .expect("cancel must succeed");
    assert_eq!(env.balance(deal.sender_token_account), MINTED);
    env.assert_closed(&deal);
    assert_eq!(env.lamports(deal.sender), lamports);
}

#[test]
fn deals_of_one_sender_are_isolated() {
    let mut env = TestEnv::new();
    let first = env.funded_deal(1);
    let second = env.funded_deal(2);
    assert_ne!(first.escrow, second.escrow);
    assert_ne!(first.vault, second.vault);

    env.send_as_sender(first.release_ix())
        .expect("release must succeed");
    env.assert_closed(&first);
    assert_eq!(env.state(second.escrow).status, EscrowStatus::Funded);
    assert_eq!(env.balance(second.vault), AMOUNT);
}

/// Extra tokens sent straight to the vault must not lock the deal.
#[test]
fn donation_to_the_vault_does_not_block_closing() {
    for release in [true, false] {
        let mut env = TestEnv::new();
        let deal = env.funded_deal(DEAL_ID);
        env.donate(deal.vault, 1);

        let (ix, paid) = if release {
            (deal.release_ix(), deal.receiver_token_account)
        } else {
            (deal.cancel_ix(), deal.sender_token_account)
        };
        let before = env.balance(paid);
        env.send_as_sender(ix).expect("the deal must be closed");
        assert_eq!(env.balance(paid), before + AMOUNT + 1);
        env.assert_closed(&deal);
    }
}

/// A donation must not count as the deposit.
#[test]
fn donation_does_not_fund_the_deal() {
    let mut env = TestEnv::new();
    let deal = env.created_deal(DEAL_ID);
    env.donate(deal.vault, AMOUNT);
    assert_eq!(env.state(deal.escrow).status, EscrowStatus::Created);

    env.send_as_sender(deal.deposit_ix())
        .expect("deposit must succeed");
    assert_eq!(env.balance(deal.vault), 2 * AMOUNT);
    assert_eq!(env.state(deal.escrow).status, EscrowStatus::Funded);
}
