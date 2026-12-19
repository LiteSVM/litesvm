use {
    litesvm::LiteSVM,
    solana_address::Address,
    solana_instruction::account_meta::AccountMeta,
    solana_keypair::Keypair,
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_system_interface::instruction::transfer,
    solana_transaction::versioned::VersionedTransaction,
    solana_transaction_error::TransactionError,
};

#[test]
fn checks_legacy_wire_size_in_send_and_simulate_when_enabled() {
    let mut svm = LiteSVM::new().with_transaction_size_check(true);
    let payer = Keypair::new();
    let recipient = Address::new_unique();
    svm.airdrop(&payer.pubkey(), 1_000_000_000).unwrap();

    let mut instruction = transfer(&payer.pubkey(), &recipient, 1_000_000);
    let make_transaction = |instruction, blockhash| {
        let message = Message::new_with_blockhash(&[instruction], Some(&payer.pubkey()), &blockhash);
        VersionedTransaction::try_new(VersionedMessage::Legacy(message), &[&payer]).unwrap()
    };

    let small = make_transaction(instruction.clone(), svm.latest_blockhash());
    assert!(wincode::serialized_size(&small).unwrap() <= 1232);
    assert!(svm.simulate_transaction(small.clone()).is_ok());
    assert!(svm.send_transaction(small).is_ok());

    instruction
        .accounts
        .extend((0..40).map(|_| AccountMeta::new_readonly(Address::new_unique(), false)));
    let oversized = make_transaction(instruction, svm.latest_blockhash());
    assert!(wincode::serialized_size(&oversized).unwrap() > 1232);
    assert_eq!(
        svm.simulate_transaction(oversized.clone()).unwrap_err().err,
        TransactionError::SanitizeFailure
    );
    assert_eq!(
        svm.send_transaction(oversized).unwrap_err().err,
        TransactionError::SanitizeFailure
    );
}
