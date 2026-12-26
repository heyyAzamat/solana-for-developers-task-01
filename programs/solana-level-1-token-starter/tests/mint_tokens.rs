mod common;

use anchor_lang::error::ErrorCode;
use common::*;
use solana_keypair::Keypair;
use solana_level_1_token_starter::error::TokenStarterError;
use solana_signer::Signer;

const AMOUNT: u64 = 1_500_000;

#[test]
fn increases_destination_balance_and_supply() {
    let mut env = TestEnv::new();
    let mint = env.create_mint(TOKEN_2022);
    let destination = env.create_ata(Keypair::new().pubkey(), mint);
    let bystander = env.create_ata(Keypair::new().pubkey(), mint);

    env.mint_to(mint, destination, AMOUNT);
    assert_eq!(env.balance(destination), AMOUNT);
    assert_eq!(env.supply(mint), AMOUNT);

    env.mint_to(mint, destination, 1);
    assert_eq!(env.balance(destination), AMOUNT + 1);
    assert_eq!(env.supply(mint), AMOUNT + 1);
    assert_eq!(env.balance(bystander), 0);
}

#[test]
fn rejects_zero_amount() {
    let mut env = TestEnv::new();
    let authority = env.authority.insecure_clone();
    let mint = env.create_mint(TOKEN_2022);
    let destination = env.create_ata(Keypair::new().pubkey(), mint);

    let ix = mint_tokens_ix(authority.pubkey(), mint, destination, TOKEN_2022, 0);
    let expected = program_error(TokenStarterError::AmountMustBePositive);
    env.assert_rejected(ix, &[&authority], expected, &[mint, destination]);
}

#[test]
fn rejects_wrong_authority() {
    let mut env = TestEnv::new();
    let attacker = Keypair::new();
    let mint = env.create_mint(TOKEN_2022);
    let destination = env.create_ata(attacker.pubkey(), mint);

    let ix = mint_tokens_ix(attacker.pubkey(), mint, destination, TOKEN_2022, AMOUNT);
    let expected = anchor_error(ErrorCode::ConstraintMintMintAuthority);
    env.assert_rejected(ix, &[&attacker], expected, &[mint, destination]);
}

#[test]
fn rejects_destination_of_another_mint() {
    let mut env = TestEnv::new();
    let authority = env.authority.insecure_clone();
    let mint = env.create_mint(TOKEN_2022);
    let other_mint = env.create_mint(TOKEN_2022);
    let destination = env.create_ata(Keypair::new().pubkey(), other_mint);

    let ix = mint_tokens_ix(authority.pubkey(), mint, destination, TOKEN_2022, AMOUNT);
    let expected = anchor_error(ErrorCode::ConstraintTokenMint);
    env.assert_rejected(
        ix,
        &[&authority],
        expected,
        &[mint, other_mint, destination],
    );
}
