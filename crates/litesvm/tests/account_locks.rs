use {
    agave_feature_set::{increase_tx_v1_account_lock_limit, FeatureSet},
    litesvm::LiteSVM,
    solana_address::Address,
    solana_compute_budget::compute_budget_limits::{
        MAX_COMPUTE_UNIT_LIMIT, MAX_LOADED_ACCOUNTS_DATA_SIZE_BYTES,
    },
    solana_hash::Hash,
    solana_instruction::{AccountMeta, Instruction},
    solana_keypair::Keypair,
    solana_message::{
        compiled_instruction::CompiledInstruction,
        v1::{self, TransactionConfig},
        Message, MessageHeader, VersionedMessage,
    },
    solana_sdk_ids::system_program,
    solana_signature::Signature,
    solana_signer::Signer,
    solana_system_interface::instruction::{transfer, SystemInstruction},
    solana_transaction::{versioned::VersionedTransaction, Transaction},
    solana_transaction_error::TransactionError,
    wincode::Serialize,
};

const DEFAULT_LOCK_LIMIT: usize = 64;
const V1_INCREASED_LOCK_LIMIT: usize = 96;

/// Builds a single transfer instruction referencing exactly `total_accounts`
/// unique account keys (`payer` + `system_program` + 1 recipient + trailing
/// readonly accounts), keeping instruction count at 1 (well below the
/// 64-instruction trace limit).
fn transfer_ix_with_accounts(payer_pk: &Address, total_accounts: usize) -> Instruction {
    let mut ix = transfer(payer_pk, &Address::new_unique(), 1_000_000);
    ix.accounts.extend(
        (0..total_accounts - 3).map(|_| AccountMeta::new_readonly(Address::new_unique(), false)),
    );
    ix
}

/// Builds a legacy transfer transaction with exactly `total_accounts` unique
/// account keys.
fn legacy_tx_with_accounts(
    payer_kp: &Keypair,
    blockhash: Hash,
    total_accounts: usize,
) -> Transaction {
    let payer_pk = payer_kp.pubkey();
    let ix = transfer_ix_with_accounts(&payer_pk, total_accounts);
    let message = Message::new(&[ix], Some(&payer_pk));
    assert_eq!(message.account_keys.len(), total_accounts);
    Transaction::new(&[payer_kp], message, blockhash)
}

/// Builds a v1 transfer transaction with exactly `total_accounts` unique
/// account keys.
fn v1_tx_with_accounts(
    payer_kp: &Keypair,
    blockhash: Hash,
    total_accounts: usize,
) -> VersionedTransaction {
    let payer_pk = payer_kp.pubkey();
    let ix = transfer_ix_with_accounts(&payer_pk, total_accounts);
    let config = TransactionConfig::empty()
        .with_compute_unit_limit(MAX_COMPUTE_UNIT_LIMIT)
        .with_loaded_accounts_data_size_limit(MAX_LOADED_ACCOUNTS_DATA_SIZE_BYTES.get());
    let message =
        v1::Message::try_compile_with_config(&payer_pk, &[ix], blockhash, config).unwrap();
    assert_eq!(message.account_keys.len(), total_accounts);
    VersionedTransaction::try_new(VersionedMessage::V1(message), &[payer_kp]).unwrap()
}

#[test]
fn test_account_loaded_twice() {
    let mut svm = LiteSVM::new();
    let payer_kp = Keypair::new();
    let payer_pk = payer_kp.pubkey();
    svm.airdrop(&payer_pk, 1_000_000_000).unwrap();

    // Create an account that we'll reference twice
    let duplicate_account = Address::new_unique();

    let data =
        SystemInstruction::serialize(&SystemInstruction::Transfer { lamports: 500_000 }).unwrap();
    // Construct a transaction that references the same account as twice
    let mut tx = Transaction {
        signatures: vec![Signature::default()],
        message: Message {
            header: MessageHeader {
                num_required_signatures: 1,
                num_readonly_signed_accounts: 0,
                num_readonly_unsigned_accounts: 1,
            },
            account_keys: vec![
                payer_pk,
                duplicate_account,
                duplicate_account,
                system_program::id(),
            ],
            recent_blockhash: Hash::default(),
            instructions: vec![
                CompiledInstruction {
                    program_id_index: 3,
                    accounts: [0, 1].to_vec(),
                    data: data.clone(),
                },
                CompiledInstruction {
                    program_id_index: 3,
                    accounts: [0, 2].to_vec(),
                    data,
                },
            ],
        },
    };

    tx.sign(&[&payer_kp], svm.latest_blockhash());

    let result = svm.send_transaction(tx);

    assert_eq!(
        result.unwrap_err().err,
        TransactionError::AccountLoadedTwice,
        "Expected AccountLoadedTwice error when same account is both writable and read-only"
    );
}

#[test]
fn test_too_many_account_locks() {
    let mut svm = LiteSVM::new();
    let payer_kp = Keypair::new();
    let payer_pk = payer_kp.pubkey();
    svm.airdrop(&payer_pk, 1_000_000_000_000).unwrap();

    // Exactly 64 account locks is allowed.
    let tx_ok = legacy_tx_with_accounts(&payer_kp, svm.latest_blockhash(), DEFAULT_LOCK_LIMIT);
    svm.simulate_transaction(tx_ok.clone()).unwrap();
    svm.send_transaction(tx_ok).unwrap();

    // 65 account locks exceeds the default limit of 64.
    let tx_too_many =
        legacy_tx_with_accounts(&payer_kp, svm.latest_blockhash(), DEFAULT_LOCK_LIMIT + 1);
    assert_eq!(
        svm.simulate_transaction(tx_too_many.clone())
            .unwrap_err()
            .err,
        TransactionError::TooManyAccountLocks,
        "Expected TooManyAccountLocks error when transaction has more than 64 accounts"
    );
    assert_eq!(
        svm.send_transaction(tx_too_many).unwrap_err().err,
        TransactionError::TooManyAccountLocks,
        "Expected TooManyAccountLocks error when transaction has more than 64 accounts"
    );
}

#[test]
fn test_too_many_account_locks_without_sigverify() {
    let mut svm = LiteSVM::new().with_sigverify(false);
    let payer_kp = Keypair::new();
    let payer_pk = payer_kp.pubkey();
    svm.airdrop(&payer_pk, 1_000_000_000_000).unwrap();

    let tx = legacy_tx_with_accounts(&payer_kp, svm.latest_blockhash(), DEFAULT_LOCK_LIMIT + 1);

    let sim = svm.simulate_transaction(tx.clone());
    assert_eq!(
        sim.unwrap_err().err,
        TransactionError::TooManyAccountLocks,
        "simulate_transaction with sigverify disabled must still enforce the account-lock limit"
    );

    let result = svm.send_transaction(tx);
    assert_eq!(
        result.unwrap_err().err,
        TransactionError::TooManyAccountLocks,
        "send_transaction with sigverify disabled must still enforce the account-lock limit"
    );
}

#[test]
fn test_v1_account_lock_limits() {
    // Default (feature inactive): v1 transactions are capped at 64 accounts.
    let mut svm = LiteSVM::new();
    let payer_kp = Keypair::new();
    let payer_pk = payer_kp.pubkey();
    svm.airdrop(&payer_pk, 1_000_000_000_000).unwrap();

    let tx_64 = v1_tx_with_accounts(&payer_kp, svm.latest_blockhash(), DEFAULT_LOCK_LIMIT);
    svm.simulate_transaction(tx_64.clone()).unwrap();
    svm.send_transaction(tx_64).unwrap();

    let tx_65 = v1_tx_with_accounts(&payer_kp, svm.latest_blockhash(), DEFAULT_LOCK_LIMIT + 1);
    assert_eq!(
        svm.simulate_transaction(tx_65.clone()).unwrap_err().err,
        TransactionError::TooManyAccountLocks,
    );
    assert_eq!(
        svm.send_transaction(tx_65).unwrap_err().err,
        TransactionError::TooManyAccountLocks,
    );

    // With `increase_tx_v1_account_lock_limit` active: v1 allows up to 96 accounts,
    // while legacy remains capped at 64.
    let mut feature_set = FeatureSet::default();
    feature_set.activate(&increase_tx_v1_account_lock_limit::ID, 0);
    let mut svm = LiteSVM::new().with_feature_set(feature_set);
    svm.airdrop(&payer_pk, 1_000_000_000_000).unwrap();

    let tx_96 = v1_tx_with_accounts(&payer_kp, svm.latest_blockhash(), V1_INCREASED_LOCK_LIMIT);
    svm.simulate_transaction(tx_96.clone()).unwrap();
    svm.send_transaction(tx_96).unwrap();

    let tx_97 = v1_tx_with_accounts(
        &payer_kp,
        svm.latest_blockhash(),
        V1_INCREASED_LOCK_LIMIT + 1,
    );
    assert_eq!(
        svm.simulate_transaction(tx_97.clone()).unwrap_err().err,
        TransactionError::TooManyAccountLocks,
    );
    assert_eq!(
        svm.send_transaction(tx_97).unwrap_err().err,
        TransactionError::TooManyAccountLocks,
    );

    let legacy_65 =
        legacy_tx_with_accounts(&payer_kp, svm.latest_blockhash(), DEFAULT_LOCK_LIMIT + 1);
    assert_eq!(
        svm.send_transaction(legacy_65).unwrap_err().err,
        TransactionError::TooManyAccountLocks,
    );
}
