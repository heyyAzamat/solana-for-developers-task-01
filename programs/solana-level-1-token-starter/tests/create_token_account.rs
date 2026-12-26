mod common;

use common::*;
use solana_instruction_error::InstructionError;
use solana_keypair::Keypair;
use solana_signer::Signer;

#[test]
fn creates_associated_token_account() {
    let mut env = TestEnv::new();
    let owner = Keypair::new().pubkey();
    let mint = env.create_mint(TOKEN_2022);

    let address = env.create_ata(owner, mint);

    assert_eq!(env.program_owner(address), TOKEN_2022);
    let state = env.token_account(address);
    assert_eq!(state.owner, owner);
    assert_eq!(state.mint, mint);
    assert_eq!(state.amount, 0);
    assert!(state.delegate.is_none());
    assert_eq!(env.supply(mint), 0);
}

#[test]
fn rejects_token_program_that_does_not_own_the_mint() {
    let mut env = TestEnv::new();
    let owner = Keypair::new().pubkey();
    let mint = env.create_mint(TOKEN_2022);

    let ix = create_token_account_ix(env.payer.pubkey(), owner, mint, LEGACY_TOKEN);
    // `init` runs first, so the associated token CPI is what refuses the foreign mint.
    env.assert_rejected(ix, &[], InstructionError::IncorrectProgramId, &[mint]);
    assert!(env
        .svm
        .get_account(&ata(owner, mint, LEGACY_TOKEN))
        .is_none());
}
