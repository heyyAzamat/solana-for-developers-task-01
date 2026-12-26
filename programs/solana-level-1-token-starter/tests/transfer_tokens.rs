mod common;

use anchor_lang::{error::ErrorCode, prelude::Pubkey};
use common::*;
use solana_keypair::Keypair;
use solana_level_1_token_starter::error::TokenStarterError;
use solana_signer::Signer;

const MINTED: u64 = 1_000_000;
const AMOUNT: u64 = 400_000;

struct Transfer {
    env: TestEnv,
    sender: Keypair,
    receiver: Pubkey,
    mint: Pubkey,
    source: Pubkey,
    destination: Pubkey,
}

/// A sender with `MINTED` tokens and a receiver with an empty account of the same mint.
fn setup() -> Transfer {
    let mut env = TestEnv::new();
    let sender = Keypair::new();
    let receiver = Keypair::new().pubkey();
    let mint = env.create_mint(TOKEN_2022);
    let source = env.create_ata(sender.pubkey(), mint);
    let destination = env.create_ata(receiver, mint);
    env.mint_to(mint, source, MINTED);
    Transfer {
        env,
        sender,
        receiver,
        mint,
        source,
        destination,
    }
}

#[test]
fn moves_tokens_without_changing_supply() {
    let mut t = setup();
    let ix = transfer_tokens_ix(
        t.sender.pubkey(),
        t.mint,
        t.source,
        t.destination,
        TOKEN_2022,
        AMOUNT,
    );
    t.env
        .send(ix, &[&t.sender])
        .expect("transfer_tokens must succeed");

    assert_eq!(t.env.balance(t.source), MINTED - AMOUNT);
    assert_eq!(t.env.balance(t.destination), AMOUNT);
    assert_eq!(t.env.supply(t.mint), MINTED);
}

#[test]
fn rejects_zero_amount() {
    let mut t = setup();
    let ix = transfer_tokens_ix(
        t.sender.pubkey(),
        t.mint,
        t.source,
        t.destination,
        TOKEN_2022,
        0,
    );
    let expected = program_error(TokenStarterError::AmountMustBePositive);
    t.env.assert_rejected(
        ix,
        &[&t.sender],
        expected,
        &[t.mint, t.source, t.destination],
    );
}

#[test]
fn rejects_wrong_authority() {
    let mut t = setup();
    let attacker = Keypair::new();
    let ix = transfer_tokens_ix(
        attacker.pubkey(),
        t.mint,
        t.source,
        t.destination,
        TOKEN_2022,
        AMOUNT,
    );
    let expected = anchor_error(ErrorCode::ConstraintTokenOwner);
    t.env.assert_rejected(
        ix,
        &[&attacker],
        expected,
        &[t.mint, t.source, t.destination],
    );
}

#[test]
fn rejects_another_mint_account() {
    let mut t = setup();
    let other_mint = t.env.create_mint(TOKEN_2022);
    let ix = transfer_tokens_ix(
        t.sender.pubkey(),
        other_mint,
        t.source,
        t.destination,
        TOKEN_2022,
        AMOUNT,
    );
    let expected = anchor_error(ErrorCode::ConstraintTokenMint);
    t.env.assert_rejected(
        ix,
        &[&t.sender],
        expected,
        &[t.mint, t.source, t.destination],
    );
}

#[test]
fn rejects_destination_of_another_mint() {
    let mut t = setup();
    let other_mint = t.env.create_mint(TOKEN_2022);
    let destination = t.env.create_ata(t.receiver, other_mint);
    let ix = transfer_tokens_ix(
        t.sender.pubkey(),
        t.mint,
        t.source,
        destination,
        TOKEN_2022,
        AMOUNT,
    );
    let expected = anchor_error(ErrorCode::ConstraintTokenMint);
    t.env
        .assert_rejected(ix, &[&t.sender], expected, &[t.mint, t.source, destination]);
}

#[test]
fn rejects_same_source_and_destination() {
    let mut t = setup();
    let ix = transfer_tokens_ix(
        t.sender.pubkey(),
        t.mint,
        t.source,
        t.source,
        TOKEN_2022,
        AMOUNT,
    );
    // Anchor 1.x refuses duplicate mutable accounts before the program's own
    // `SourceEqualsDestination` constraint is evaluated.
    let expected = anchor_error(ErrorCode::ConstraintDuplicateMutableAccount);
    t.env
        .assert_rejected(ix, &[&t.sender], expected, &[t.mint, t.source]);
}
