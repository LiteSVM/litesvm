use {
    litesvm::LiteSVM,
    solana_instruction::{account_meta::AccountMeta, Instruction},
    solana_keypair::Keypair,
    solana_message::{
        v0,
        v1::{self, TransactionConfig},
        Message, VersionedMessage,
    },
    solana_signer::Signer,
    solana_system_interface::instruction::transfer,
    solana_transaction::{
        versioned::{TransactionVersion, VersionedTransaction},
        Transaction,
    },
    solana_transaction_error::TransactionError,
};

const VERSIONS_AND_LIMITS: [(TransactionVersion, usize); 3] = [
    (TransactionVersion::LEGACY, 1232),
    (TransactionVersion::Number(0), 1232),
    (TransactionVersion::Number(1), 4096),
];

/// Builds a transaction that serializes to exactly `size` bytes. It would fail
/// at execution with `ProgramAccountNotFound`, so any other error comes from an
/// earlier check.
fn transaction_of_size(
    svm: &LiteSVM,
    payer: &Keypair,
    version: &TransactionVersion,
    size: usize,
) -> VersionedTransaction {
    let build = |data_len| {
        let instruction = Instruction {
            program_id: solana_address::Address::from([7; 32]),
            accounts: vec![AccountMeta::new(payer.pubkey(), true)],
            data: vec![0; data_len],
        };
        let payer_key = payer.pubkey();
        let blockhash = svm.latest_blockhash();
        let message =
            match version {
                TransactionVersion::Legacy(_) => VersionedMessage::Legacy(
                    Message::new_with_blockhash(&[instruction], Some(&payer_key), &blockhash),
                ),
                TransactionVersion::Number(0) => VersionedMessage::V0(
                    v0::Message::try_compile(&payer_key, &[instruction], &[], blockhash).unwrap(),
                ),
                TransactionVersion::Number(_) => VersionedMessage::V1(
                    v1::Message::try_compile_with_config(
                        &payer_key,
                        &[instruction],
                        blockhash,
                        TransactionConfig::empty()
                            .with_compute_unit_limit(200_000)
                            .with_loaded_accounts_data_size_limit(1_000_000),
                    )
                    .unwrap(),
                ),
            };
        VersionedTransaction::try_new(message, &[payer]).unwrap()
    };
    // The length prefix of the instruction data has the same width for every
    // size used here, so the rest of the transaction has a fixed size.
    let overhead = wincode::serialize(&build(1000)).unwrap().len() - 1000;
    let tx = build(size - overhead);
    assert_eq!(wincode::serialize(&tx).unwrap().len(), size);
    tx
}

fn assert_send_and_simulate_fail_with(
    svm: &mut LiteSVM,
    tx: VersionedTransaction,
    expected: TransactionError,
) {
    let simulated = svm.simulate_transaction(tx.clone()).unwrap_err().err;
    assert_eq!(simulated, expected);
    assert_eq!(svm.send_transaction(tx).unwrap_err().err, expected);
}

#[test]
fn size_check_rejects_only_transactions_over_the_limit() {
    let mut svm = LiteSVM::new().with_transaction_size_check(true);
    let payer = Keypair::new();
    svm.airdrop(&payer.pubkey(), 1_000_000_000).unwrap();

    for (version, limit) in &VERSIONS_AND_LIMITS {
        let largest = transaction_of_size(&svm, &payer, version, *limit);
        assert_send_and_simulate_fail_with(
            &mut svm,
            largest,
            TransactionError::ProgramAccountNotFound,
        );

        let balance = svm.get_balance(&payer.pubkey());
        let oversized = transaction_of_size(&svm, &payer, version, limit + 1);
        assert_send_and_simulate_fail_with(&mut svm, oversized, TransactionError::SanitizeFailure);
        assert_eq!(svm.get_balance(&payer.pubkey()), balance);
    }
}

#[test]
fn size_check_accepts_a_normal_transfer() {
    let mut svm = LiteSVM::new().with_transaction_size_check(true);
    let payer = Keypair::new();
    let recipient = solana_address::Address::new_unique();
    svm.airdrop(&payer.pubkey(), 1_000_000_000).unwrap();

    let tx = VersionedTransaction::from(Transaction::new_signed_with_payer(
        &[transfer(&payer.pubkey(), &recipient, 1_000_000)],
        Some(&payer.pubkey()),
        &[&payer],
        svm.latest_blockhash(),
    ));
    svm.simulate_transaction(tx.clone()).unwrap();
    svm.send_transaction(tx).unwrap();
    assert_eq!(svm.get_balance(&recipient), Some(1_000_000));
}

#[test]
fn size_check_is_disabled_by_default() {
    let mut svm = LiteSVM::new();
    let payer = Keypair::new();
    svm.airdrop(&payer.pubkey(), 1_000_000_000).unwrap();

    for (version, limit) in &VERSIONS_AND_LIMITS {
        let oversized = transaction_of_size(&svm, &payer, version, limit + 1);
        assert_send_and_simulate_fail_with(
            &mut svm,
            oversized,
            TransactionError::ProgramAccountNotFound,
        );
    }
}
