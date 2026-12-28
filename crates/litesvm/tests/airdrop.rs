use {
    litesvm::LiteSVM, solana_address::Address, solana_keypair::Keypair,
    solana_signature::Signature, solana_signer::Signer,
    solana_system_interface::instruction::transfer, solana_transaction::Transaction,
    solana_transaction_error::TransactionError, std::collections::HashSet,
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

#[test]
fn repeated_airdrops_have_distinct_signatures_and_history_entries() {
    let mut svm = LiteSVM::new();
    let recipient = Address::new_unique();
    let mut signatures = Vec::new();

    for airdrops in 1..=3 {
        let meta = svm.airdrop(&recipient, 1_000_000).unwrap();
        assert_eq!(svm.get_balance(&recipient), Some(airdrops * 1_000_000));
        signatures.push(meta.signature);
    }

    let unique: HashSet<_> = signatures.iter().copied().collect();
    assert_eq!(unique.len(), signatures.len());

    for signature in signatures {
        let entry = svm
            .get_transaction(&signature)
            .expect("airdrop should be recorded in history")
            .as_ref()
            .expect("airdrop history entry should be Ok");
        assert_eq!(entry.signature, signature);
    }
}

#[test]
fn failed_repeated_airdrop_preserves_earlier_history_entry() {
    let mut svm = LiteSVM::new().with_lamports(2_500_000);
    let recipient = Address::new_unique();

    let first = svm.airdrop(&recipient, 1_500_000).unwrap();
    let second = svm.airdrop(&recipient, 1_500_000).unwrap_err();

    assert_ne!(first.signature, second.meta.signature);
    assert_eq!(svm.get_balance(&recipient), Some(1_500_000));

    let first_entry = svm
        .get_transaction(&first.signature)
        .expect("first airdrop should remain in history")
        .as_ref()
        .expect("first airdrop history entry should stay Ok");
    assert_eq!(first_entry.signature, first.signature);

    let second_entry = svm
        .get_transaction(&second.meta.signature)
        .expect("failed second airdrop should have its own history entry")
        .as_ref()
        .expect_err("second airdrop history entry should be Err");
    assert_eq!(second_entry.meta.signature, second.meta.signature);
    assert_eq!(second_entry.err, second.err);
}

#[test]
fn sigverify_unchanged_after_successful_and_failed_airdrop() {
    // With sigverify enabled: duplicates and bad signatures are still rejected.
    let mut svm = LiteSVM::new().with_lamports(5_000_000);
    let payer = Keypair::new();
    let recipient = Address::new_unique();

    svm.airdrop(&payer.pubkey(), 4_000_000).unwrap();
    assert!(svm.get_sigverify());
    svm.airdrop(&payer.pubkey(), 4_000_000).unwrap_err();
    assert!(svm.get_sigverify());

    let tx = Transaction::new_signed_with_payer(
        &[transfer(&payer.pubkey(), &recipient, 1_000_000)],
        Some(&payer.pubkey()),
        &[&payer],
        svm.latest_blockhash(),
    );
    svm.send_transaction(tx.clone()).unwrap();
    assert_eq!(
        svm.send_transaction(tx).unwrap_err().err,
        TransactionError::AlreadyProcessed
    );

    let mut bad_sig_tx = Transaction::new_signed_with_payer(
        &[transfer(&payer.pubkey(), &recipient, 1_000_001)],
        Some(&payer.pubkey()),
        &[&payer],
        svm.latest_blockhash(),
    );
    bad_sig_tx.signatures[0] = Signature::from([1u8; 64]);
    assert_eq!(
        svm.send_transaction(bad_sig_tx).unwrap_err().err,
        TransactionError::SignatureFailure
    );
    assert_eq!(svm.get_balance(&recipient), Some(1_000_000));

    // With sigverify disabled: duplicates are still accepted.
    let mut svm = LiteSVM::new()
        .with_sigverify(false)
        .with_lamports(5_000_000);
    let payer = Keypair::new();
    let recipient = Address::new_unique();

    let first = svm.airdrop(&payer.pubkey(), 4_000_000).unwrap();
    assert!(!svm.get_sigverify());
    let second = svm.airdrop(&payer.pubkey(), 4_000_000).unwrap_err();
    assert!(!svm.get_sigverify());
    assert_ne!(first.signature, second.meta.signature);

    let tx = Transaction::new_signed_with_payer(
        &[transfer(&payer.pubkey(), &recipient, 1_000_000)],
        Some(&payer.pubkey()),
        &[&payer],
        svm.latest_blockhash(),
    );
    svm.send_transaction(tx.clone()).unwrap();
    svm.send_transaction(tx).unwrap();
    assert_eq!(svm.get_balance(&recipient), Some(2_000_000));
}

#[test]
fn repeated_airdrop_stays_recent_in_history() {
    let mut svm = LiteSVM::new().with_transaction_history(3);
    let payer = Keypair::new();
    let other_recipient = Address::new_unique();
    let airdrop_recipient = Address::new_unique();
    svm.airdrop(&payer.pubkey(), 10_000_000).unwrap();

    let transfer_tx = |svm: &LiteSVM, amount: u64| {
        Transaction::new_signed_with_payer(
            &[transfer(&payer.pubkey(), &other_recipient, amount)],
            Some(&payer.pubkey()),
            &[&payer],
            svm.latest_blockhash(),
        )
    };

    let first_airdrop = svm
        .airdrop(&airdrop_recipient, 1_000_000)
        .unwrap()
        .signature;
    let tx1 = svm
        .send_transaction(transfer_tx(&svm, 1_000_000))
        .unwrap()
        .signature;
    let tx2 = svm
        .send_transaction(transfer_tx(&svm, 1_000_001))
        .unwrap()
        .signature;
    let second_airdrop = svm
        .airdrop(&airdrop_recipient, 1_000_000)
        .unwrap()
        .signature;
    let tx3 = svm
        .send_transaction(transfer_tx(&svm, 1_000_002))
        .unwrap()
        .signature;

    assert_ne!(first_airdrop, second_airdrop);
    assert!(svm.get_transaction(&first_airdrop).is_none());
    assert!(svm.get_transaction(&tx1).is_none());
    assert!(svm.get_transaction(&tx2).is_some());
    assert!(svm.get_transaction(&second_airdrop).is_some());
    assert!(svm.get_transaction(&tx3).is_some());
}

#[cfg(feature = "invocation-inspect-callback")]
#[test]
fn invocation_callback_sees_sigverify_enabled_and_recovers_after_panic() {
    use {
        litesvm::InvocationInspectCallback,
        solana_program_runtime::invoke_context::InvokeContext,
        solana_transaction::sanitized::SanitizedTransaction,
        solana_transaction_context::IndexOfAccount,
        std::{
            panic::{catch_unwind, AssertUnwindSafe},
            sync::{Arc, Mutex},
        },
    };

    struct RecordSigverifyCallback {
        observed: Arc<Mutex<Vec<bool>>>,
        panic_before: bool,
    }

    impl InvocationInspectCallback for RecordSigverifyCallback {
        fn before_invocation(
            &self,
            svm: &LiteSVM,
            _: &SanitizedTransaction,
            _: &[IndexOfAccount],
            _: &mut InvokeContext,
            _: bool,
        ) {
            self.observed.lock().unwrap().push(svm.get_sigverify());
            if self.panic_before {
                panic!("simulated callback panic");
            }
        }

        fn after_invocation(
            &self,
            svm: &LiteSVM,
            _: &SanitizedTransaction,
            _: &[IndexOfAccount],
            _: &InvokeContext,
            _: bool,
        ) {
            self.observed.lock().unwrap().push(svm.get_sigverify());
        }
    }

    let mut svm = LiteSVM::new();
    let recipient = Address::new_unique();
    let observed = Arc::new(Mutex::new(Vec::new()));
    svm.set_invocation_inspect_callback(RecordSigverifyCallback {
        observed: Arc::clone(&observed),
        panic_before: false,
    });

    svm.airdrop(&recipient, 1_000_000).unwrap();
    svm.airdrop(&recipient, 1_000_000).unwrap();
    assert_eq!(*observed.lock().unwrap(), vec![true, true, true, true]);

    let observed_panic = Arc::new(Mutex::new(Vec::new()));
    svm.set_invocation_inspect_callback(RecordSigverifyCallback {
        observed: Arc::clone(&observed_panic),
        panic_before: true,
    });

    let panic_result = catch_unwind(AssertUnwindSafe(|| {
        let _ = svm.airdrop(&recipient, 1_000_000);
    }));
    assert!(panic_result.is_err());
    assert_eq!(*observed_panic.lock().unwrap(), vec![true]);
    assert!(svm.get_sigverify());
}
