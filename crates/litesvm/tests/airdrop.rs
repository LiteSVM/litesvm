use {
    litesvm::LiteSVM, solana_address::Address, solana_keypair::Keypair, solana_signer::Signer,
    solana_system_interface::instruction::transfer, solana_transaction::Transaction,
    solana_transaction_error::TransactionError,
};

#[test]
fn repeated_airdrops_add_up() {
    let mut svm = LiteSVM::new();
    let recipient = Address::new_unique();

    for airdrops in 1..=3 {
        svm.airdrop(&recipient, 1_000_000).unwrap();
        assert_eq!(svm.get_balance(&recipient), Some(airdrops * 1_000_000));
    }
}

#[test]
fn airdrop_keeps_rejecting_other_duplicates() {
    let mut svm = LiteSVM::new();
    let payer = Keypair::new();
    let recipient = Address::new_unique();
    svm.airdrop(&payer.pubkey(), 10_000_000).unwrap();

    let tx = Transaction::new_signed_with_payer(
        &[transfer(&payer.pubkey(), &recipient, 1_000_000)],
        Some(&payer.pubkey()),
        &[&payer],
        svm.latest_blockhash(),
    );
    svm.send_transaction(tx.clone()).unwrap();
    svm.airdrop(&payer.pubkey(), 10_000_000).unwrap();

    assert_eq!(
        svm.send_transaction(tx).unwrap_err().err,
        TransactionError::AlreadyProcessed
    );
    assert_eq!(svm.get_balance(&recipient), Some(1_000_000));
}
