use {
    litesvm::LiteSVM,
    litesvm_persistence::{from_bytes, to_bytes},
    solana_address::Address,
    solana_keypair::Keypair,
    solana_signer::Signer,
    solana_system_interface::instruction::transfer,
    solana_transaction::Transaction,
};

#[test]
fn configured_capacity_survives_empty_and_populated_snapshots() {
    for capacity in [1, 4, 33] {
        let payer = Keypair::new();
        let recipient = Address::new_unique();
        let mut svm = LiteSVM::new().with_transaction_history(0);
        svm.airdrop(&payer.pubkey(), 10_000_000).unwrap();
        svm.airdrop(&recipient, 1_000_000).unwrap();
        svm = svm.with_transaction_history(capacity);
        for populated in [false, true] {
            let mut restored = from_bytes(&to_bytes(&svm).unwrap()).unwrap();
            assert_eq!(restored.transaction_history_capacity(), capacity);
            let mut signatures = Vec::new();
            for amount in 1..=capacity as u64 + 1 {
                let tx = Transaction::new_signed_with_payer(
                    &[transfer(&payer.pubkey(), &recipient, amount)],
                    Some(&payer.pubkey()),
                    &[&payer],
                    restored.latest_blockhash(),
                );
                signatures.push(restored.send_transaction(tx).unwrap().signature);
            }
            assert!(restored.get_transaction(&signatures[0]).is_none());
            for signature in &signatures[1..] {
                assert!(restored.get_transaction(signature).is_some());
            }
            assert_eq!(restored.transaction_history_capacity(), capacity);
            if !populated {
                svm = restored;
                svm.expire_blockhash();
            }
        }
    }
}

#[test]
fn snapshots_leave_out_evicted_transactions() {
    let payer = Keypair::new();
    let recipient = Address::new_unique();
    let mut svm = LiteSVM::new().with_transaction_history(0);
    svm.airdrop(&payer.pubkey(), 10_000_000).unwrap();
    svm.airdrop(&recipient, 1_000_000).unwrap();
    svm = svm.with_transaction_history(4);
    let mut signatures = Vec::new();
    for amount in 1..=6 {
        let tx = Transaction::new_signed_with_payer(
            &[transfer(&payer.pubkey(), &recipient, amount)],
            Some(&payer.pubkey()),
            &[&payer],
            svm.latest_blockhash(),
        );
        signatures.push(svm.send_transaction(tx).unwrap().signature);
    }
    let live = svm.transaction_history_entries();
    assert_eq!(live.keys().copied().collect::<Vec<_>>(), signatures[2..]);
    assert!(live.get(&signatures[1]).is_none());
    assert!(live.get(&signatures[2]).is_some());

    let restored = from_bytes(&to_bytes(&svm).unwrap())
        .unwrap()
        .with_transaction_history(32);
    let restored_entries = restored.transaction_history_entries();
    let kept: Vec<_> = restored_entries.keys().copied().collect();
    assert_eq!(kept, signatures[2..]);
    assert!(restored_entries.get(&signatures[1]).is_none());
    assert!(restored_entries.get(&signatures[2]).is_some());
}
