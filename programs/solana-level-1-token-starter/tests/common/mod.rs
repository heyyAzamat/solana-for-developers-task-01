//! Shared LiteSVM harness. Every integration test is a separate crate and uses only a part of it.
#![allow(dead_code)]

use anchor_lang::{
    error::ErrorCode, prelude::Pubkey, system_program, AccountDeserialize, InstructionData,
    ToAccountMetas,
};
use anchor_spl::{
    associated_token::{self, get_associated_token_address_with_program_id},
    token, token_2022,
    token_interface::{Mint, TokenAccount},
};
use litesvm::{types::FailedTransactionMetadata, LiteSVM};
use solana_instruction_error::InstructionError;
use solana_keypair::Keypair;
use solana_level_1_token_starter::{accounts, error::TokenStarterError, instruction, ID};
use solana_message::{Instruction, Message};
use solana_signer::Signer;
use solana_transaction::Transaction;
use solana_transaction_error::TransactionError;
use std::{fs, path::PathBuf};

pub const DECIMALS: u8 = 6;
pub const TOKEN_2022: Pubkey = token_2022::ID;
pub const LEGACY_TOKEN: Pubkey = token::ID;

pub type TxResult = Result<(), Box<FailedTransactionMetadata>>;

/// Everything that must stay the same when an instruction is rejected.
#[derive(Debug, PartialEq)]
pub struct Snapshot(Vec<(Pubkey, u64, Vec<u8>)>);

pub struct TestEnv {
    pub svm: LiteSVM,
    pub payer: Keypair,
    pub authority: Keypair,
}

impl TestEnv {
    pub fn new() -> Self {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/deploy/solana_level_1_token_starter.so");
        let bytes = fs::read(&path).unwrap_or_else(|error| {
            panic!(
                "Run `anchor build --ignore-keys` before the tests. Could not read {}: {error}",
                path.display()
            )
        });
        let mut svm = LiteSVM::new();
        svm.add_program(ID, &bytes).expect("program must load");

        let payer = Keypair::new();
        svm.airdrop(&payer.pubkey(), 10_000_000_000)
            .expect("airdrop must succeed");
        Self {
            svm,
            payer,
            authority: Keypair::new(),
        }
    }

    /// Sends one instruction. The payer pays the fee and always signs.
    pub fn send(&mut self, instruction: Instruction, signers: &[&Keypair]) -> TxResult {
        // A fresh blockhash keeps two identical transactions from being deduplicated.
        self.svm.expire_blockhash();
        let message = Message::new(&[instruction], Some(&self.payer.pubkey()));
        let mut all_signers = vec![&self.payer];
        all_signers.extend_from_slice(signers);
        let transaction = Transaction::new(&all_signers, message, self.svm.latest_blockhash());
        self.svm
            .send_transaction(transaction)
            .map(|_| ())
            .map_err(Box::new)
    }

    /// Creates a mint through the program. `self.authority` is the mint authority.
    pub fn create_mint(&mut self, token_program: Pubkey) -> Pubkey {
        let mint = Keypair::new();
        let ix = create_token_ix(
            self.payer.pubkey(),
            self.authority.pubkey(),
            mint.pubkey(),
            token_program,
            DECIMALS,
        );
        let authority = self.authority.insecure_clone();
        self.send(ix, &[&authority, &mint])
            .expect("create_token must succeed");
        mint.pubkey()
    }

    /// Creates the owner's associated token account through the program.
    pub fn create_ata(&mut self, owner: Pubkey, mint: Pubkey) -> Pubkey {
        let ix = create_token_account_ix(self.payer.pubkey(), owner, mint, TOKEN_2022);
        self.send(ix, &[])
            .expect("create_token_account must succeed");
        ata(owner, mint, TOKEN_2022)
    }

    pub fn mint_to(&mut self, mint: Pubkey, destination: Pubkey, amount: u64) {
        let authority = self.authority.insecure_clone();
        let ix = mint_tokens_ix(authority.pubkey(), mint, destination, TOKEN_2022, amount);
        self.send(ix, &[&authority])
            .expect("mint_tokens must succeed");
    }

    pub fn mint(&self, address: Pubkey) -> Mint {
        let account = self.svm.get_account(&address).expect("mint must exist");
        Mint::try_deserialize(&mut account.data.as_slice()).expect("valid mint")
    }

    pub fn token_account(&self, address: Pubkey) -> TokenAccount {
        let account = self
            .svm
            .get_account(&address)
            .expect("token account must exist");
        TokenAccount::try_deserialize(&mut account.data.as_slice()).expect("valid token account")
    }

    pub fn balance(&self, address: Pubkey) -> u64 {
        self.token_account(address).amount
    }

    pub fn supply(&self, mint: Pubkey) -> u64 {
        self.mint(mint).supply
    }

    pub fn program_owner(&self, address: Pubkey) -> Pubkey {
        self.svm
            .get_account(&address)
            .expect("account must exist")
            .owner
    }

    pub fn snapshot(&self, addresses: &[Pubkey]) -> Snapshot {
        Snapshot(
            addresses
                .iter()
                .map(|address| {
                    let account = self.svm.get_account(address).expect("account must exist");
                    (account.owner, account.lamports, account.data)
                })
                .collect(),
        )
    }

    /// Sends an instruction that must fail with `expected` and must not touch `watched` accounts.
    pub fn assert_rejected(
        &mut self,
        instruction: Instruction,
        signers: &[&Keypair],
        expected: InstructionError,
        watched: &[Pubkey],
    ) {
        let before = self.snapshot(watched);
        let failure = self
            .send(instruction, signers)
            .expect_err("instruction must be rejected");
        assert_eq!(
            failure.err,
            TransactionError::InstructionError(0, expected),
            "unexpected error, logs: {:#?}",
            failure.meta.logs
        );
        assert_eq!(
            self.snapshot(watched),
            before,
            "a rejected instruction must not change state"
        );
    }
}

/// Custom error of the program itself.
pub fn program_error(error: TokenStarterError) -> InstructionError {
    InstructionError::Custom(error.into())
}

/// Error of an Anchor account constraint.
pub fn anchor_error(error: ErrorCode) -> InstructionError {
    InstructionError::Custom(error.into())
}

pub fn ata(owner: Pubkey, mint: Pubkey, token_program: Pubkey) -> Pubkey {
    get_associated_token_address_with_program_id(&owner, &mint, &token_program)
}

fn build(accounts: impl ToAccountMetas, data: impl InstructionData) -> Instruction {
    Instruction {
        program_id: ID,
        accounts: accounts.to_account_metas(None),
        data: data.data(),
    }
}

pub fn create_token_ix(
    payer: Pubkey,
    authority: Pubkey,
    mint: Pubkey,
    token_program: Pubkey,
    decimals: u8,
) -> Instruction {
    build(
        accounts::CreateToken {
            payer,
            authority,
            mint,
            token_program,
            system_program: system_program::ID,
        },
        instruction::CreateToken { decimals },
    )
}

pub fn create_token_account_ix(
    payer: Pubkey,
    owner: Pubkey,
    mint: Pubkey,
    token_program: Pubkey,
) -> Instruction {
    build(
        accounts::CreateTokenAccount {
            payer,
            owner,
            mint,
            token_account: ata(owner, mint, token_program),
            token_program,
            associated_token_program: associated_token::ID,
            system_program: system_program::ID,
        },
        instruction::CreateTokenAccount {},
    )
}

pub fn mint_tokens_ix(
    authority: Pubkey,
    mint: Pubkey,
    destination: Pubkey,
    token_program: Pubkey,
    amount: u64,
) -> Instruction {
    build(
        accounts::MintTokens {
            authority,
            mint,
            destination,
            token_program,
        },
        instruction::MintTokens { amount },
    )
}

pub fn transfer_tokens_ix(
    authority: Pubkey,
    mint: Pubkey,
    source: Pubkey,
    destination: Pubkey,
    token_program: Pubkey,
    amount: u64,
) -> Instruction {
    build(
        accounts::TransferTokens {
            authority,
            mint,
            source,
            destination,
            token_program,
        },
        instruction::TransferTokens { amount },
    )
}

pub fn burn_tokens_ix(
    authority: Pubkey,
    mint: Pubkey,
    token_account: Pubkey,
    token_program: Pubkey,
    amount: u64,
) -> Instruction {
    build(
        accounts::BurnTokens {
            authority,
            mint,
            token_account,
            token_program,
        },
        instruction::BurnTokens { amount },
    )
}
