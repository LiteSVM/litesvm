use {
    litesvm::LiteSVM, solana_account::Account, solana_instruction::Instruction,
    solana_keypair::Keypair, solana_signer::Signer, solana_transaction::Transaction,
    solana_transaction_error::TransactionError,
};

// Agave checks a program's owner against the list of loaders and does not
// load the loader account, so the program still runs.
#[test]
fn program_runs_when_its_loader_account_is_missing() {
    let mut svm = LiteSVM::new().with_default_programs();
    let payer = Keypair::new();
    svm.airdrop(&payer.pubkey(), 1_000_000_000).unwrap();
    let program_id = spl_token_interface::ID;
    let loader = svm.get_account(&program_id).unwrap().owner;
    svm.set_account(loader, Account::default()).unwrap();

    let ix = Instruction::new_with_bytes(program_id, &[], vec![]);
    let tx = Transaction::new_signed_with_payer(
        &[ix],
        Some(&payer.pubkey()),
        &[&payer],
        svm.latest_blockhash(),
    );
    let err = svm.send_transaction(tx).unwrap_err().err;
    assert!(
        matches!(err, TransactionError::InstructionError(0, _)),
        "the program did not run: {err:?}"
    );
}
