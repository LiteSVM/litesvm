//! With `remove_accounts_executable_flag_checks` active, as on mainnet, Agave does not
//! check the executable flag of a program account. It loads every transaction account
//! that is a deployed program, and calling any other loader-owned account fails the
//! instruction instead of the transaction.

use {
    agave_feature_set::remove_accounts_executable_flag_checks,
    litesvm::{types::TransactionResult, LiteSVM},
    solana_account::Account,
    solana_address::Address,
    solana_instruction::Instruction,
    solana_instruction_error::InstructionError,
    solana_keypair::Keypair,
    solana_message::Message,
    solana_program_pack::Pack,
    solana_sdk_ids::{bpf_loader, bpf_loader_deprecated, bpf_loader_upgradeable},
    solana_signer::Signer,
    solana_transaction::Transaction,
    solana_transaction_error::TransactionError,
    spl_associated_token_account_interface::{
        address::get_associated_token_address, instruction::create_associated_token_account,
    },
    spl_token_interface::state::{Account as TokenAccount, Mint},
};

const MEMO_V1_ELF: &[u8] = include_bytes!("../src/programs/elf/spl_memo-1.0.0.so");
const MEMO_V4_ELF: &[u8] = include_bytes!("../src/programs/elf/spl_memo-4.0.0.so");

/// Sends a transaction that calls `program_id`, paid by a new account.
fn call_program(
    svm: &mut LiteSVM,
    program_id: Address,
    data: &[u8],
) -> (Address, TransactionResult) {
    let payer_keypair = Keypair::new();
    let payer = payer_keypair.pubkey();
    svm.airdrop(&payer, 1_000_000_000).unwrap();
    let instruction = Instruction::new_with_bytes(program_id, data, vec![]);
    let tx = Transaction::new(
        &[&payer_keypair],
        Message::new(&[instruction], Some(&payer)),
        svm.latest_blockhash(),
    );
    (payer, svm.send_transaction(tx))
}

fn account(owner: Address, data: Vec<u8>) -> Account {
    Account {
        lamports: 1_000_000_000,
        data,
        owner,
        executable: false,
        rent_epoch: 0,
    }
}

/// `UpgradeableLoaderState::Buffer { authority_address: None }`
fn loader_v3_buffer() -> Account {
    account(bpf_loader_upgradeable::id(), vec![1, 0, 0, 0, 0])
}

fn assert_unsupported_program(result: TransactionResult, log: &str) {
    let err = result.unwrap_err();
    assert_eq!(
        err.err,
        TransactionError::InstructionError(0, InstructionError::UnsupportedProgramId)
    );
    assert!(
        err.meta.logs.iter().any(|line| line == log),
        "{:?}",
        err.meta.logs
    );
}

#[test_log::test]
fn calling_a_loader_v3_buffer_fails_the_instruction() {
    let mut svm = LiteSVM::new();
    let buffer = Address::new_unique();
    svm.set_account(buffer, loader_v3_buffer()).unwrap();

    let (payer, result) = call_program(&mut svm, buffer, &[]);
    assert_unsupported_program(result, "Program is not cached");
    assert_eq!(svm.get_balance(&payer).unwrap(), 1_000_000_000 - 5000);
}

#[test_log::test]
fn calling_a_loader_v3_buffer_with_executable_flag_checks_fails_to_load() {
    let mut feature_set = LiteSVM::mainnet_feature_set();
    feature_set.deactivate(&remove_accounts_executable_flag_checks::id());
    let mut svm = LiteSVM::new().with_feature_set(feature_set);
    let buffer = Address::new_unique();
    svm.set_account(buffer, loader_v3_buffer()).unwrap();

    let (payer, result) = call_program(&mut svm, buffer, &[]);
    assert_eq!(
        result.unwrap_err().err,
        TransactionError::InvalidProgramForExecution
    );
    assert_eq!(svm.get_balance(&payer).unwrap(), 1_000_000_000 - 5000);
}

#[test_log::test]
fn calling_a_non_executable_program_runs_it() {
    let mut svm = LiteSVM::new();
    let memo = Address::new_unique();
    svm.set_account(
        memo,
        account(bpf_loader_deprecated::id(), MEMO_V1_ELF.to_vec()),
    )
    .unwrap();

    let (_, result) = call_program(&mut svm, memo, b"hello");
    assert!(result
        .unwrap()
        .logs
        .contains(&format!("Program {memo} success")));
}

#[test_log::test]
fn non_elf_data_is_not_cached_as_a_program() {
    let mut svm = LiteSVM::new();
    for loader in [bpf_loader::id(), bpf_loader_deprecated::id()] {
        let program = Address::new_unique();
        svm.set_account(program, account(loader, vec![1, 2, 3]))
            .unwrap();
        let (_, result) = call_program(&mut svm, program, &[]);
        assert_unsupported_program(result, "Program is not cached");
    }
}

#[test_log::test]
fn calling_a_non_executable_program_with_an_invalid_elf_fails_the_instruction() {
    let mut svm = LiteSVM::new();
    let program = Address::new_unique();
    svm.set_account(program, account(bpf_loader::id(), b"\x7fELF".to_vec()))
        .unwrap();

    let (_, result) = call_program(&mut svm, program, &[]);
    assert_unsupported_program(result, "Program is not deployed");
}

#[test_log::test]
fn calling_a_non_executable_loader_v3_program_directly_runs_it() {
    let mut svm = LiteSVM::new();
    let memo = Address::new_unique();
    svm.add_program(memo, MEMO_V4_ELF).unwrap();

    let mut program = svm.get_account(&memo).unwrap();
    program.executable = false;
    svm.set_account(memo, program).unwrap();

    let program = svm.get_account(&memo).unwrap();
    assert_eq!(program.owner, bpf_loader_upgradeable::id());
    assert!(!program.executable);

    let (_, result) = call_program(&mut svm, memo, b"hello");
    assert!(result
        .unwrap()
        .logs
        .contains(&format!("Program {memo} success")));
}

#[test_log::test]
fn calling_a_non_executable_loader_v3_program_via_cpi_runs_it() {
    let mut svm = LiteSVM::new();

    let mut token_program = svm.get_account(&spl_token_interface::ID).unwrap();
    token_program.executable = false;
    svm.set_account(spl_token_interface::ID, token_program)
        .unwrap();

    let token_program = svm.get_account(&spl_token_interface::ID).unwrap();
    assert_eq!(token_program.owner, bpf_loader_upgradeable::id());
    assert!(!token_program.executable);

    let mint = Address::new_unique();
    let mut mint_data = vec![0u8; Mint::LEN];
    Mint::pack(
        Mint {
            is_initialized: true,
            ..Mint::default()
        },
        &mut mint_data,
    )
    .unwrap();
    svm.set_account(
        mint,
        Account {
            lamports: svm.minimum_balance_for_rent_exemption(Mint::LEN),
            data: mint_data,
            owner: spl_token_interface::ID,
            executable: false,
            rent_epoch: 0,
        },
    )
    .unwrap();

    let payer_keypair = Keypair::new();
    let payer = payer_keypair.pubkey();
    svm.airdrop(&payer, 1_000_000_000).unwrap();

    let ix = create_associated_token_account(&payer, &payer, &mint, &spl_token_interface::ID);
    let tx = Transaction::new(
        &[&payer_keypair],
        Message::new(&[ix], Some(&payer)),
        svm.latest_blockhash(),
    );
    svm.send_transaction(tx).unwrap();

    let ata = get_associated_token_address(&payer, &mint);
    let ata_account = svm.get_account(&ata).unwrap();
    assert_eq!(ata_account.owner, spl_token_interface::ID);
    let token_account = TokenAccount::unpack(&ata_account.data).unwrap();
    assert_eq!(token_account.mint, mint);
    assert_eq!(token_account.owner, payer);
}
