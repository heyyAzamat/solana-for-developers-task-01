//! Shared LiteSVM harness. Every integration test is a separate crate and uses only a part of it.
#![allow(dead_code)]

use anchor_lang::{
    error::ErrorCode, prelude::Pubkey, system_program, AccountDeserialize, InstructionData,
    ToAccountMetas,
};
use anchor_spl::{
    associated_token::{
        get_associated_token_address_with_program_id, spl_associated_token_account,
    },
    token,
    token_2022::{
        self,
        spl_token_2022::{extension::ExtensionType, instruction as token_ix, state::Mint},
    },
    token_interface::TokenAccount,
};
use escrow::{
    accounts,
    error::EscrowError,
    instruction,
    state::{EscrowState, ESCROW_SEED, VAULT_SEED},
    ID,
};
use litesvm::{types::FailedTransactionMetadata, LiteSVM};
use solana_instruction_error::InstructionError;
use solana_keypair::Keypair;
use solana_message::{Instruction, Message};
use solana_signer::Signer;
use solana_transaction::Transaction;
use solana_transaction_error::TransactionError;
use std::{fs, path::PathBuf};

pub const DECIMALS: u8 = 6;
pub const TOKEN_2022: Pubkey = token_2022::ID;
pub const LEGACY_TOKEN: Pubkey = token::ID;
pub const MINTED: u64 = 1_000_000;
pub const AMOUNT: u64 = 400_000;
pub const DEAL_ID: u64 = 7;

pub type TxResult = Result<(), Box<FailedTransactionMetadata>>;

/// Two wallets with token accounts. The sender holds `MINTED` tokens.
/// A separate payer covers fees, so the sender's lamports change only because of rent.
pub struct TestEnv {
    pub svm: LiteSVM,
    pub payer: Keypair,
    pub mint_authority: Keypair,
    pub sender: Keypair,
    pub receiver: Keypair,
    pub token_program: Pubkey,
    pub mint: Pubkey,
}

/// Accounts of one deal. Tests replace single fields to model an attack.
#[derive(Clone, Copy)]
pub struct Deal {
    pub sender: Pubkey,
    pub receiver: Pubkey,
    pub mint: Pubkey,
    pub escrow: Pubkey,
    pub vault: Pubkey,
    pub sender_token_account: Pubkey,
    pub receiver_token_account: Pubkey,
    pub token_program: Pubkey,
}

impl TestEnv {
    pub fn new() -> Self {
        Self::with_token_program(TOKEN_2022)
    }

    pub fn with_token_program(token_program: Pubkey) -> Self {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/deploy/escrow.so");
        let bytes = fs::read(&path).unwrap_or_else(|error| {
            panic!(
                "Run `anchor build --ignore-keys` before the tests. Could not read {}: {error}",
                path.display()
            )
        });
        let mut svm = LiteSVM::new();
        svm.add_program(ID, &bytes).expect("program must load");

        let mut env = Self {
            svm,
            payer: Keypair::new(),
            mint_authority: Keypair::new(),
            sender: Keypair::new(),
            receiver: Keypair::new(),
            token_program,
            mint: Pubkey::default(),
        };
        for wallet in [env.payer.pubkey(), env.sender.pubkey()] {
            env.svm
                .airdrop(&wallet, 10_000_000_000)
                .expect("airdrop must succeed");
        }
        env.mint = env.create_mint();
        let (sender, receiver, mint) = (env.sender.pubkey(), env.receiver.pubkey(), env.mint);
        let source = env.create_ata(sender, mint);
        env.create_ata(receiver, mint);
        env.mint_to(mint, source, MINTED);
        env
    }

    /// Sends one transaction. The payer pays the fee and always signs.
    pub fn send(&mut self, instructions: &[Instruction], signers: &[&Keypair]) -> TxResult {
        // A fresh blockhash keeps two identical transactions from being deduplicated.
        self.svm.expire_blockhash();
        let message = Message::new(instructions, Some(&self.payer.pubkey()));
        let mut all_signers = vec![&self.payer];
        all_signers.extend_from_slice(signers);
        let transaction = Transaction::new(&all_signers, message, self.svm.latest_blockhash());
        self.svm
            .send_transaction(transaction)
            .map(|_| ())
            .map_err(Box::new)
    }

    pub fn send_as_sender(&mut self, instruction: Instruction) -> TxResult {
        let sender = self.sender.insecure_clone();
        self.send(&[instruction], &[&sender])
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
            .send(&[instruction], signers)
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

    /// Owner, lamports and data of every account. `None` for an account that does not exist.
    pub fn snapshot(&self, addresses: &[Pubkey]) -> Vec<Option<(Pubkey, u64, Vec<u8>)>> {
        addresses
            .iter()
            .map(|address| {
                self.svm
                    .get_account(address)
                    .map(|account| (account.owner, account.lamports, account.data))
            })
            .collect()
    }

    pub fn create_mint(&mut self) -> Pubkey {
        self.create_mint_with(&[], |_| vec![])
    }

    /// Creates a mint directly through the token program, optionally with extensions.
    pub fn create_mint_with(
        &mut self,
        extensions: &[ExtensionType],
        initialize_extensions: impl Fn(&Pubkey) -> Vec<Instruction>,
    ) -> Pubkey {
        let mint = Keypair::new();
        let space = ExtensionType::try_calculate_account_len::<Mint>(extensions).unwrap();
        let mut instructions = vec![solana_system_interface::instruction::create_account(
            &self.payer.pubkey(),
            &mint.pubkey(),
            self.svm.minimum_balance_for_rent_exemption(space),
            space as u64,
            &self.token_program,
        )];
        instructions.extend(initialize_extensions(&mint.pubkey()));
        instructions.push(
            token_ix::initialize_mint2(
                &self.token_program,
                &mint.pubkey(),
                &self.mint_authority.pubkey(),
                None,
                DECIMALS,
            )
            .unwrap(),
        );
        self.send(&instructions, &[&mint])
            .expect("mint must be created");
        mint.pubkey()
    }

    pub fn create_ata(&mut self, owner: Pubkey, mint: Pubkey) -> Pubkey {
        let ix = spl_associated_token_account::instruction::create_associated_token_account(
            &self.payer.pubkey(),
            &owner,
            &mint,
            &self.token_program,
        );
        self.send(&[ix], &[]).expect("ATA must be created");
        get_associated_token_address_with_program_id(&owner, &mint, &self.token_program)
    }

    pub fn mint_to(&mut self, mint: Pubkey, destination: Pubkey, amount: u64) {
        let authority = self.mint_authority.insecure_clone();
        let ix = token_ix::mint_to_checked(
            &self.token_program,
            &mint,
            &destination,
            &authority.pubkey(),
            &[],
            amount,
            DECIMALS,
        )
        .unwrap();
        self.send(&[ix], &[&authority]).expect("mint must succeed");
    }

    /// A plain token transfer from the sender's account, outside of the escrow program.
    pub fn donate(&mut self, destination: Pubkey, amount: u64) {
        let ix = token_ix::transfer_checked(
            &self.token_program,
            &self.deal(DEAL_ID).sender_token_account,
            &self.mint,
            &destination,
            &self.sender.pubkey(),
            &[],
            amount,
            DECIMALS,
        )
        .unwrap();
        self.send_as_sender(ix).expect("transfer must succeed");
    }

    /// Correct accounts of the sender's deal with this id.
    pub fn deal(&self, deal_id: u64) -> Deal {
        let (sender, receiver) = (self.sender.pubkey(), self.receiver.pubkey());
        let ata = |owner| {
            get_associated_token_address_with_program_id(owner, &self.mint, &self.token_program)
        };
        let escrow = escrow_address(&sender, deal_id);
        Deal {
            sender,
            receiver,
            mint: self.mint,
            escrow,
            vault: vault_address(&escrow),
            sender_token_account: ata(&sender),
            receiver_token_account: ata(&receiver),
            token_program: self.token_program,
        }
    }

    /// A deal in status `Created`.
    pub fn created_deal(&mut self, deal_id: u64) -> Deal {
        let deal = self.deal(deal_id);
        self.send_as_sender(deal.initialize_ix(deal_id, AMOUNT))
            .expect("initialize must succeed");
        deal
    }

    /// A deal in status `Funded`.
    pub fn funded_deal(&mut self, deal_id: u64) -> Deal {
        let deal = self.created_deal(deal_id);
        self.send_as_sender(deal.deposit_ix())
            .expect("deposit must succeed");
        deal
    }

    pub fn state(&self, escrow: Pubkey) -> EscrowState {
        let account = self.svm.get_account(&escrow).expect("escrow must exist");
        assert_eq!(account.owner, ID);
        EscrowState::try_deserialize(&mut account.data.as_slice()).expect("valid escrow")
    }

    pub fn token_account(&self, address: Pubkey) -> TokenAccount {
        let account = self
            .svm
            .get_account(&address)
            .expect("token account must exist");
        assert_eq!(account.owner, self.token_program);
        TokenAccount::try_deserialize(&mut account.data.as_slice()).expect("valid token account")
    }

    pub fn balance(&self, address: Pubkey) -> u64 {
        self.token_account(address).amount
    }

    pub fn lamports(&self, address: Pubkey) -> u64 {
        self.svm.get_balance(&address).unwrap_or(0)
    }

    pub fn assert_closed(&self, deal: &Deal) {
        for address in [deal.escrow, deal.vault] {
            assert_eq!(self.lamports(address), 0);
            assert!(self
                .svm
                .get_account(&address)
                .is_none_or(|account| account.data.is_empty() && account.owner != ID));
        }
    }
}

impl Deal {
    /// Every account whose state matters for the deal.
    pub fn all(&self) -> [Pubkey; 5] {
        [
            self.escrow,
            self.vault,
            self.sender_token_account,
            self.receiver_token_account,
            self.sender,
        ]
    }

    pub fn initialize_ix(&self, deal_id: u64, amount: u64) -> Instruction {
        build(
            accounts::Initialize {
                sender: self.sender,
                receiver: self.receiver,
                mint: self.mint,
                escrow: self.escrow,
                vault: self.vault,
                token_program: self.token_program,
                system_program: system_program::ID,
            },
            instruction::Initialize { deal_id, amount },
        )
    }

    pub fn deposit_ix(&self) -> Instruction {
        build(
            accounts::Deposit {
                sender: self.sender,
                escrow: self.escrow,
                mint: self.mint,
                sender_token_account: self.sender_token_account,
                vault: self.vault,
                token_program: self.token_program,
            },
            instruction::Deposit {},
        )
    }

    pub fn release_ix(&self) -> Instruction {
        build(
            accounts::Release {
                sender: self.sender,
                receiver: self.receiver,
                escrow: self.escrow,
                mint: self.mint,
                receiver_token_account: self.receiver_token_account,
                vault: self.vault,
                token_program: self.token_program,
            },
            instruction::Release {},
        )
    }

    pub fn cancel_ix(&self) -> Instruction {
        build(
            accounts::Cancel {
                sender: self.sender,
                escrow: self.escrow,
                mint: self.mint,
                sender_token_account: self.sender_token_account,
                vault: self.vault,
                token_program: self.token_program,
            },
            instruction::Cancel {},
        )
    }
}

pub fn escrow_address(sender: &Pubkey, deal_id: u64) -> Pubkey {
    Pubkey::find_program_address(&[ESCROW_SEED, sender.as_ref(), &deal_id.to_le_bytes()], &ID).0
}

pub fn vault_address(escrow: &Pubkey) -> Pubkey {
    Pubkey::find_program_address(&[VAULT_SEED, escrow.as_ref()], &ID).0
}

/// Custom error of the program itself.
pub fn program_error(error: EscrowError) -> InstructionError {
    InstructionError::Custom(error.into())
}

/// Error of an Anchor account constraint.
pub fn anchor_error(error: ErrorCode) -> InstructionError {
    InstructionError::Custom(error.into())
}

fn build(accounts: impl ToAccountMetas, data: impl InstructionData) -> Instruction {
    Instruction {
        program_id: ID,
        accounts: accounts.to_account_metas(None),
        data: data.data(),
    }
}
