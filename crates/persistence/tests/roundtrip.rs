use {
    litesvm::LiteSVM,
    litesvm_persistence::{from_bytes, load_from_file, save_to_file, to_bytes, PersistenceError},
    solana_account::Account,
    solana_address::Address,
    solana_clock::Clock,
    solana_instruction::{account_meta::AccountMeta, Instruction},
    solana_keypair::Keypair,
    solana_message::Message,
    solana_native_token::LAMPORTS_PER_SOL,
    solana_signer::Signer,
    solana_system_interface::instruction::transfer,
    solana_transaction::Transaction,
    std::path::PathBuf,
};

/// Helper: create a seeded LiteSVM with builtins, sysvars, and an airdropped account.
fn seeded_svm() -> (LiteSVM, Keypair) {
    let mut svm = LiteSVM::new();
    let kp = Keypair::new();
    svm.airdrop(&kp.pubkey(), 10 * LAMPORTS_PER_SOL).unwrap();
    (svm, kp)
}

#[test]
fn basic_account_round_trip() {
    let (svm, kp) = seeded_svm();
    let balance_before = svm.get_balance(&kp.pubkey()).unwrap();

    let bytes = to_bytes(&svm).unwrap();
    let restored = from_bytes(&bytes).unwrap();

    assert_eq!(restored.get_balance(&kp.pubkey()).unwrap(), balance_before);
}

#[test]
fn restore_preserves_native_builtin_metadata() {
    let mut svm = LiteSVM::new();
    let system_program = Address::default();
    let mut builtin = svm.get_account(&system_program).unwrap();
    builtin.lamports = LAMPORTS_PER_SOL;
    builtin.rent_epoch = 42;
    svm.set_account(system_program, builtin.clone()).unwrap();

    let mut restored = from_bytes(&to_bytes(&svm).unwrap()).unwrap();
    assert_eq!(restored.get_account(&system_program).unwrap(), builtin);
    restored
        .airdrop(&Address::new_unique(), LAMPORTS_PER_SOL)
        .unwrap();
}

#[test]
fn restore_reinstalls_incompatible_builtin() {
    let mut svm = LiteSVM::new();
    let system_program = Address::default();
    let builtin = svm.get_account(&system_program).unwrap();
    let mut incompatible = builtin.clone();
    incompatible.owner = system_program;
    svm.set_account(system_program, incompatible).unwrap();

    let mut restored = from_bytes(&to_bytes(&svm).unwrap()).unwrap();
    assert_eq!(restored.get_account(&system_program).unwrap(), builtin);
    restored
        .airdrop(&Address::new_unique(), LAMPORTS_PER_SOL)
        .unwrap();
}

#[test]
fn multiple_accounts_round_trip() {
    let mut svm = LiteSVM::new();
    let mut addresses = Vec::new();
    for i in 0..10 {
        let addr = Address::new_unique();
        svm.airdrop(&addr, (i + 1) * LAMPORTS_PER_SOL).unwrap();
        addresses.push(addr);
    }

    let bytes = to_bytes(&svm).unwrap();
    let restored = from_bytes(&bytes).unwrap();

    for (i, addr) in addresses.iter().enumerate() {
        assert_eq!(
            restored.get_balance(addr).unwrap(),
            (i as u64 + 1) * LAMPORTS_PER_SOL
        );
    }
}

#[test]
fn sysvar_round_trip() {
    let mut svm = LiteSVM::new();
    svm.warp_to_slot(42);

    let clock_before: Clock = svm.get_sysvar();

    let bytes = to_bytes(&svm).unwrap();
    let restored = from_bytes(&bytes).unwrap();

    let clock_after: Clock = restored.get_sysvar();
    assert_eq!(clock_before.slot, clock_after.slot);
    assert_eq!(42, clock_after.slot);
}

#[test]
fn config_round_trip() {
    let svm = LiteSVM::new()
        .with_sigverify(true)
        .with_blockhash_check(true)
        .with_transaction_size_check(true)
        .with_log_bytes_limit(Some(5000));

    let bytes = to_bytes(&svm).unwrap();
    assert_eq!(bytes[0], 6, "snapshot version");
    let restored = from_bytes(&bytes).unwrap();

    assert!(restored.get_sigverify());
    assert!(restored.get_blockhash_check());
    assert!(restored.get_transaction_size_check());
    assert_eq!(restored.get_log_bytes_limit(), Some(5000));
}

#[test]
fn disabled_transaction_size_check_round_trip() {
    // LiteSVM::default() leaves the check off, unlike LiteSVM::new().
    let restored = from_bytes(&to_bytes(&LiteSVM::default()).unwrap()).unwrap();
    assert!(!restored.get_transaction_size_check());
}

#[test]
fn epoch_stakes_round_trip() {
    let mut svm = LiteSVM::new();
    let first_vote_account = Address::new_unique();
    let second_vote_account = Address::new_unique();
    svm.set_epoch_stake(first_vote_account, 1_500).unwrap();
    svm.set_epoch_stake(second_vote_account, 2_000).unwrap();

    let bytes = to_bytes(&svm).unwrap();
    let restored = from_bytes(&bytes).unwrap();

    assert_eq!(restored.epoch_total_stake(), 3_500);
    assert_eq!(restored.epoch_stake(&first_vote_account), 1_500);
    assert_eq!(restored.epoch_stake(&second_vote_account), 2_000);
}

#[test]
fn epoch_stake_serialization_is_deterministic() {
    let stakes: Vec<_> = (1..=32)
        .map(|stake| (Address::new_unique(), stake))
        .collect();
    let mut svm = LiteSVM::new();
    svm.set_epoch_stakes(stakes.iter().copied()).unwrap();
    let forward = to_bytes(&svm).unwrap();
    svm.set_epoch_stakes(stakes.iter().rev().copied()).unwrap();

    assert_eq!(forward, to_bytes(&svm).unwrap());
}

#[test]
fn blockhash_round_trip() {
    let mut svm = LiteSVM::new();
    svm.expire_blockhash();
    let bh = svm.latest_blockhash();

    let bytes = to_bytes(&svm).unwrap();
    let restored = from_bytes(&bytes).unwrap();

    assert_eq!(restored.latest_blockhash(), bh);
}

#[test]
fn airdrop_keypair_round_trip() {
    let svm = LiteSVM::new();
    let airdrop_pk = svm.airdrop_pubkey();

    let bytes = to_bytes(&svm).unwrap();
    let restored = from_bytes(&bytes).unwrap();

    assert_eq!(restored.airdrop_pubkey(), airdrop_pk);
}

#[test]
fn transaction_history_round_trip() {
    let (mut svm, kp) = seeded_svm();
    let to = Address::new_unique();
    svm.airdrop(&to, LAMPORTS_PER_SOL).unwrap();

    let ix = transfer(&kp.pubkey(), &to, 1_000);
    let tx = Transaction::new(
        &[&kp],
        Message::new(&[ix], Some(&kp.pubkey())),
        svm.latest_blockhash(),
    );
    let result = svm.send_transaction(tx).unwrap();
    let sig = result.signature;

    let bytes = to_bytes(&svm).unwrap();
    let restored = from_bytes(&bytes).unwrap();

    assert!(restored.get_transaction(&sig).is_some());
}

#[test]
fn bytes_round_trip() {
    let (svm, kp) = seeded_svm();

    let bytes = to_bytes(&svm).unwrap();
    let restored = from_bytes(&bytes).unwrap();

    assert_eq!(
        restored.get_balance(&kp.pubkey()).unwrap(),
        svm.get_balance(&kp.pubkey()).unwrap()
    );
}

#[test]
fn file_round_trip() {
    let (svm, kp) = seeded_svm();
    let balance = svm.get_balance(&kp.pubkey()).unwrap();

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("snapshot.bin");

    save_to_file(&svm, &path).unwrap();
    let restored = load_from_file(&path).unwrap();

    assert_eq!(restored.get_balance(&kp.pubkey()).unwrap(), balance);
}

#[test]
fn airdrop_works_after_restore() {
    let (svm, _kp) = seeded_svm();
    let bytes = to_bytes(&svm).unwrap();
    let mut restored = from_bytes(&bytes).unwrap();

    let new_addr = Address::new_unique();
    restored.airdrop(&new_addr, 5 * LAMPORTS_PER_SOL).unwrap();
    assert_eq!(
        restored.get_balance(&new_addr).unwrap(),
        5 * LAMPORTS_PER_SOL
    );
}

#[test]
fn send_transaction_after_restore() {
    let (svm, kp) = seeded_svm();
    let bytes = to_bytes(&svm).unwrap();
    let mut restored = from_bytes(&bytes).unwrap();

    // Need a fresh blockhash for the restored instance
    restored.expire_blockhash();

    let to = Address::new_unique();
    restored.airdrop(&to, LAMPORTS_PER_SOL).unwrap();

    let ix = transfer(&kp.pubkey(), &to, 500_000);
    let tx = Transaction::new(
        &[&kp],
        Message::new(&[ix], Some(&kp.pubkey())),
        restored.latest_blockhash(),
    );
    let result = restored.send_transaction(tx);
    assert!(result.is_ok());
}

#[test]
fn load_nonexistent_file() {
    let result = load_from_file("/tmp/nonexistent_litesvm_snapshot_abc123.bin");
    assert!(matches!(result, Err(PersistenceError::Io(_))));
}

#[test]
fn load_corrupted_data() {
    let result = from_bytes(&[3, 0, 0, 0, 0xff, 0xff]); // current version + garbage
    assert!(matches!(result, Err(PersistenceError::Read(_))));
}

#[test]
fn v1_snapshot_from_v0_15_2_is_loadable() {
    // Generated by litesvm-persistence v0.15.2 at commit 2c4534a from
    // LiteSVM::default(), with compute-unit limit 123456, the removed V1
    // modular-exponentiation fields set to 654321/321, Poseidon A set to 789,
    // sigverify enabled, and log limit 4242.
    let bytes = include_bytes!("fixtures/v1_snapshot_v0_15_2.bin");
    let restored = from_bytes(bytes).unwrap();
    let compute_budget = restored.get_compute_budget().unwrap();

    assert_eq!(compute_budget.compute_unit_limit, 123_456);
    assert_eq!(compute_budget.poseidon_cost_coefficient_a, 789);
    assert!(restored.get_sigverify());
    assert_eq!(restored.get_log_bytes_limit(), Some(4_242));

    let features = restored.get_feature_set_ref();
    for (old, current) in [
        (
            "mustRekeyVm2QHYB3JPefBiU4BY3Z6JkW2k3Scw5GWP",
            agave_feature_set::alpenglow::ID,
        ),
        (
            "CustomCommissionCo11ector111111111111111111",
            agave_feature_set::custom_commission_collector::ID,
        ),
        (
            "DEJmsCntuYqbXtL5z5TxbaxJXFUJAFjf7TqWSF7YWjQg",
            agave_feature_set::relax_post_exec_min_balance_check::ID,
        ),
        (
            "txv1hPU76QFBVeq3942jJ65e9Em2xbdbCJrzX8sM4U4",
            agave_feature_set::enable_tx_v1::ID,
        ),
    ] {
        assert!(features.inactive().contains(&current), "{current}");
        assert!(!features.inactive().contains(&Address::from_str_const(old)));
        assert!(!features.is_active(&current));
    }
}

#[test]
fn v5_snapshot_from_0aea58d_is_loadable() {
    // Generated at commit 0aea58d, before the transaction size check, from
    // LiteSVM::default() with compute-unit limit 123456, secp256r1 add cost 789,
    // sigverify enabled, log limit 4242, and epoch stake 456.
    let restored = from_bytes(include_bytes!("fixtures/v5_snapshot_0aea58d.bin")).unwrap();
    let compute_budget = restored.get_compute_budget().unwrap();
    assert_eq!(compute_budget.compute_unit_limit, 123_456);
    assert_eq!(compute_budget.secp256r1_add_cost, 789);
    assert!(restored.get_sigverify());
    assert_eq!(restored.get_log_bytes_limit(), Some(4_242));
    assert_eq!(restored.epoch_total_stake(), 456);
    assert!(!restored.get_transaction_size_check());
}

#[test]
fn v4_snapshot_from_v0_18_4_is_loadable() {
    let restored = from_bytes(include_bytes!("fixtures/v4_snapshot_v0_18_4.bin")).unwrap();
    let system_program = restored.get_account(&Address::default()).unwrap();
    assert_eq!(system_program.rent_epoch, 0);
    let budget = restored.get_compute_budget().unwrap();
    assert_eq!(budget.compute_unit_limit, 123_456);
    assert_eq!(budget.big_modular_exponentiation_base_cost, 777);
    assert_eq!(restored.get_sysvar::<Clock>().slot, 479_520_003);
    let hashes = restored.get_sysvar::<solana_slot_hashes::SlotHashes>();
    assert_eq!(hashes.slot_hashes()[0].slot, 479_520_002);
    let signature =
        "4NMCs8niirxYEV7K3zGwAYuREtW3kjqL1Mf7zNJPtvC3R7i1gjaDLM9USVLHWSS3ErcVn7mnLBmsU4BWgfjyGvLu"
            .parse()
            .unwrap();
    let failure = restored
        .get_transaction(&signature)
        .unwrap()
        .as_ref()
        .unwrap_err();
    assert!(matches!(
        failure.err,
        solana_transaction_error::TransactionError::InstructionError(0, _)
    ));
}

#[test]
fn version_check() {
    let result = from_bytes(&[255, 0, 0, 0]); // invalid version
    assert!(matches!(
        result,
        Err(PersistenceError::UnsupportedVersion(255))
    ));
}

#[test]
fn bpf_program_round_trip() {
    // Load the counter program
    let mut so_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    so_path.push("../litesvm/test_programs/target/deploy/counter.so");
    let program_bytes = std::fs::read(&so_path)
        .expect("counter.so not found — run `cd crates/litesvm/test_programs && cargo build-sbf`");

    let program_id = Address::from_str_const("GtdambwDgHWrDJdVPBkEHGhCwokqgAoch162teUjJse2");
    let counter_address = Address::from_str_const("J39wvrFY2AkoAUCke5347RMNk3ditxZfVidoZ7U6Fguf");

    // Set up SVM with a deployed BPF program and counter account
    let mut svm = LiteSVM::new();
    svm.add_program(program_id, &program_bytes).unwrap();

    let payer = Keypair::new();
    svm.airdrop(&payer.pubkey(), 10 * LAMPORTS_PER_SOL).unwrap();
    svm.set_account(
        counter_address,
        Account {
            lamports: 5,
            data: vec![0u8; std::mem::size_of::<u32>()],
            owner: program_id,
            ..Default::default()
        },
    )
    .unwrap();

    // Increment counter once before snapshot
    let ix = Instruction {
        program_id,
        accounts: vec![AccountMeta::new(counter_address, false)],
        data: vec![0, 0],
    };
    let tx = Transaction::new(
        &[&payer],
        Message::new(&[ix], Some(&payer.pubkey())),
        svm.latest_blockhash(),
    );
    svm.send_transaction(tx).unwrap();
    assert_eq!(
        svm.get_account(&counter_address).unwrap().data,
        1u32.to_le_bytes().to_vec()
    );

    // Save and restore
    let bytes = to_bytes(&svm).unwrap();
    let mut restored = from_bytes(&bytes).unwrap();

    // Verify counter value preserved
    assert_eq!(
        restored.get_account(&counter_address).unwrap().data,
        1u32.to_le_bytes().to_vec()
    );

    // Increment counter on restored instance — proves program cache was rebuilt
    restored.expire_blockhash();
    let ix = Instruction {
        program_id,
        accounts: vec![AccountMeta::new(counter_address, false)],
        data: vec![0, 1],
    };
    let tx = Transaction::new(
        &[&payer],
        Message::new(&[ix], Some(&payer.pubkey())),
        restored.latest_blockhash(),
    );
    restored.send_transaction(tx).unwrap();
    assert_eq!(
        restored.get_account(&counter_address).unwrap().data,
        2u32.to_le_bytes().to_vec()
    );
}

#[test]
fn account_with_data_round_trip() {
    let mut svm = LiteSVM::new();
    let addr = Address::new_unique();
    let owner = Address::new_unique();
    let data = vec![1, 2, 3, 4, 5, 6, 7, 8];
    svm.set_account(
        addr,
        Account {
            lamports: 1_000_000,
            data: data.clone(),
            owner,
            executable: false,
            rent_epoch: 0,
        },
    )
    .unwrap();

    let bytes = to_bytes(&svm).unwrap();
    let restored = from_bytes(&bytes).unwrap();

    let account = restored.get_account(&addr).unwrap();
    assert_eq!(account.data, data);
    assert_eq!(account.owner, owner);
    assert_eq!(account.lamports, 1_000_000);
}

#[test]
fn compute_budget_round_trip() {
    use solana_compute_budget::compute_budget::ComputeBudget;

    let mut svm = LiteSVM::new();

    let custom_budget = ComputeBudget::new_with_defaults(false);
    let expected_limit = custom_budget.compute_unit_limit;
    svm = svm.with_compute_budget(custom_budget); // This is the Some(cb), which tests the logic. Apply custome budget to svm. snapshot.compute_budget = Some()

    let bytes = to_bytes(&svm).unwrap(); // Serializing the svm
    let restored = from_bytes(&bytes).unwrap(); // Deserializing and returning restore_from_snapshot() in lib.rs

    let restored_budget = restored.get_compute_budget().unwrap();
    assert_eq!(restored_budget.compute_unit_limit, expected_limit);
}
