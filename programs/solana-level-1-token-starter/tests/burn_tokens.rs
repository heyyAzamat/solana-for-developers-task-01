mod common;

use anchor_lang::{error::ErrorCode, prelude::Pubkey};
use common::*;
use solana_keypair::Keypair;
use solana_level_1_token_starter::error::TokenStarterError;
use solana_signer::Signer;

const MINTED: u64 = 1_000_000;
const AMOUNT: u64 = 250_000;

struct Burn {
    env: TestEnv,
    owner: Keypair,
    mint: Pubkey,
    token_account: Pubkey,
}

/// An owner with `MINTED` tokens.
fn setup() -> Burn {
    let mut env = TestEnv::new();
    let owner = Keypair::new();
    let mint = env.create_mint(TOKEN_2022);
    let token_account = env.create_ata(owner.pubkey(), mint);
    env.mint_to(mint, token_account, MINTED);
    Burn {
        env,
        owner,
        mint,
        token_account,
    }
}

#[test]
fn decreases_balance_and_supply_by_the_same_amount() {
    let mut b = setup();
    // Tokens of another holder make supply differ from the burned account balance.
    let holder = b.env.create_ata(Keypair::new().pubkey(), b.mint);
    b.env.mint_to(b.mint, holder, 77);

    let ix = burn_tokens_ix(
        b.owner.pubkey(),
        b.mint,
        b.token_account,
        TOKEN_2022,
        AMOUNT,
    );
    b.env
        .send(ix, &[&b.owner])
        .expect("burn_tokens must succeed");

    assert_eq!(b.env.balance(b.token_account), MINTED - AMOUNT);
    assert_eq!(b.env.supply(b.mint), MINTED + 77 - AMOUNT);
    assert_eq!(b.env.balance(holder), 77);
}

#[test]
fn burns_the_whole_balance() {
    let mut b = setup();
    let ix = burn_tokens_ix(
        b.owner.pubkey(),
        b.mint,
        b.token_account,
        TOKEN_2022,
        MINTED,
    );
    b.env
        .send(ix, &[&b.owner])
        .expect("burn_tokens must succeed");

    assert_eq!(b.env.balance(b.token_account), 0);
    assert_eq!(b.env.supply(b.mint), 0);
}

#[test]
fn rejects_zero_amount() {
    let mut b = setup();
    let ix = burn_tokens_ix(b.owner.pubkey(), b.mint, b.token_account, TOKEN_2022, 0);
    let expected = program_error(TokenStarterError::AmountMustBePositive);
    b.env
        .assert_rejected(ix, &[&b.owner], expected, &[b.mint, b.token_account]);
}

#[test]
fn rejects_wrong_authority() {
    let mut b = setup();
    let attacker = Keypair::new();
    let ix = burn_tokens_ix(
        attacker.pubkey(),
        b.mint,
        b.token_account,
        TOKEN_2022,
        AMOUNT,
    );
    let expected = anchor_error(ErrorCode::ConstraintTokenOwner);
    b.env
        .assert_rejected(ix, &[&attacker], expected, &[b.mint, b.token_account]);
}

/// The mint authority issues tokens but must not be able to burn someone else's.
#[test]
fn rejects_mint_authority_that_is_not_the_owner() {
    let mut b = setup();
    let authority = b.env.authority.insecure_clone();
    let ix = burn_tokens_ix(
        authority.pubkey(),
        b.mint,
        b.token_account,
        TOKEN_2022,
        AMOUNT,
    );
    let expected = anchor_error(ErrorCode::ConstraintTokenOwner);
    b.env
        .assert_rejected(ix, &[&authority], expected, &[b.mint, b.token_account]);
}

#[test]
fn rejects_missing_owner_signature() {
    let mut b = setup();
    let mut ix = burn_tokens_ix(
        b.owner.pubkey(),
        b.mint,
        b.token_account,
        TOKEN_2022,
        AMOUNT,
    );
    ix.accounts[0].is_signer = false;
    let expected = anchor_error(ErrorCode::AccountNotSigner);
    b.env
        .assert_rejected(ix, &[], expected, &[b.mint, b.token_account]);
}

#[test]
fn rejects_another_mint() {
    let mut b = setup();
    let other_mint = b.env.create_mint(TOKEN_2022);
    let ix = burn_tokens_ix(
        b.owner.pubkey(),
        other_mint,
        b.token_account,
        TOKEN_2022,
        AMOUNT,
    );
    let expected = anchor_error(ErrorCode::ConstraintTokenMint);
    b.env.assert_rejected(
        ix,
        &[&b.owner],
        expected,
        &[b.mint, other_mint, b.token_account],
    );
}

#[test]
fn rejects_insufficient_balance() {
    let mut b = setup();
    // Enough supply exists, so only the account balance can be the reason.
    let holder = b.env.create_ata(Keypair::new().pubkey(), b.mint);
    b.env.mint_to(b.mint, holder, MINTED);

    let ix = burn_tokens_ix(
        b.owner.pubkey(),
        b.mint,
        b.token_account,
        TOKEN_2022,
        MINTED + 1,
    );
    let expected = program_error(TokenStarterError::InsufficientBalance);
    b.env.assert_rejected(
        ix,
        &[&b.owner],
        expected,
        &[b.mint, b.token_account, holder],
    );
}

#[test]
fn rejects_token_program_that_does_not_own_the_mint() {
    let mut b = setup();
    let ix = burn_tokens_ix(
        b.owner.pubkey(),
        b.mint,
        b.token_account,
        LEGACY_TOKEN,
        AMOUNT,
    );
    let expected = anchor_error(ErrorCode::ConstraintMintTokenProgram);
    b.env
        .assert_rejected(ix, &[&b.owner], expected, &[b.mint, b.token_account]);
}
