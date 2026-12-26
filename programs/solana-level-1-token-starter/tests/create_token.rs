mod common;

use anchor_lang::solana_program::program_option::COption;
use common::*;
use solana_instruction_error::InstructionError;
use solana_keypair::Keypair;
use solana_signer::Signer;
use solana_transaction_error::TransactionError;

#[test]
fn creates_token_2022_mint() {
    let mut env = TestEnv::new();
    let authority = env.authority.pubkey();
    let mint = env.create_mint(TOKEN_2022);

    assert_eq!(env.program_owner(mint), TOKEN_2022);
    let state = env.mint(mint);
    assert_eq!(state.decimals, DECIMALS);
    assert_eq!(state.mint_authority, COption::Some(authority));
    assert_eq!(state.freeze_authority, COption::Some(authority));
    assert_eq!(state.supply, 0);
    assert!(state.is_initialized);
}

#[test]
fn rejects_existing_mint() {
    let mut env = TestEnv::new();
    let authority = env.authority.insecure_clone();
    let mint = Keypair::new();
    let ix = |decimals| {
        create_token_ix(
            env.payer.pubkey(),
            authority.pubkey(),
            mint.pubkey(),
            TOKEN_2022,
            decimals,
        )
    };
    let (first, second) = (ix(DECIMALS), ix(DECIMALS + 1));
    env.send(first, &[&authority, &mint])
        .expect("first create_token must succeed");

    let before = env.snapshot(&[mint.pubkey()]);
    let failure = env
        .send(second, &[&authority, &mint])
        .expect_err("the same mint cannot be created twice");
    // System program error 0: account already in use.
    assert_eq!(
        failure.err,
        TransactionError::InstructionError(0, InstructionError::Custom(0))
    );
    assert_eq!(env.snapshot(&[mint.pubkey()]), before);
}
