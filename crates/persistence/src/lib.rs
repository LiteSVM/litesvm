mod error;
mod legacy_features;
mod types;

pub use error::PersistenceError;
use {
    litesvm::LiteSVM,
    std::{marker::PhantomData, path::Path},
    types::{
        AccountEntryWire, ComputeBudgetV2Wire, ComputeBudgetV4Wire, FeatureSetSnapshot,
        LiteSvmSnapshot, LiteSvmSnapshotV6, LiteSvmState, TxResult,
    },
    wincode::{Deserialize, Serialize},
};

const V1_STATE_VERSION: u8 = 1;
const V2_STATE_VERSION: u8 = 2;
const V3_STATE_VERSION: u8 = 3;
const V4_STATE_VERSION: u8 = 4;
const V5_STATE_VERSION: u8 = 5;
const STATE_VERSION: u8 = 6;

fn extract_state(svm: &LiteSVM) -> LiteSvmState {
    LiteSvmState {
        // AccountSharedData::clone is an Arc bump — no underlying data copy.
        // The actual data bytes are written once during serialization via AccountSchema.
        accounts: svm
            .accounts_db()
            .inner
            .iter()
            .map(|(k, v)| AccountEntryWire::from((*k, v.clone())))
            .collect(),
        airdrop_kp: *svm.airdrop_keypair_bytes(),
        feature_set: FeatureSetSnapshot::from_feature_set(svm.get_feature_set_ref()),
        latest_blockhash: svm.latest_blockhash(),
        history: svm
            .transaction_history_entries()
            .iter()
            .map(|(k, v)| (*k, TxResult::from_result(v.clone())))
            .collect(),
        history_capacity: svm.transaction_history_capacity() as u64,
        compute_budget: svm.get_compute_budget(),
        sigverify: svm.get_sigverify(),
        blockhash_check: svm.get_blockhash_check(),
        fee_structure: svm.get_fee_structure().clone(),
        log_bytes_limit: svm.get_log_bytes_limit().map(|v| v as u64),
        budget_layout: PhantomData,
    }
}

fn extract_snapshot_v6(svm: &LiteSVM) -> LiteSvmSnapshotV6 {
    LiteSvmSnapshotV6 {
        snapshot: extract_snapshot(svm),
        transaction_size_check: svm.get_transaction_size_check(),
    }
}

fn extract_snapshot(svm: &LiteSVM) -> LiteSvmSnapshot {
    let mut epoch_vote_stakes: Vec<_> = svm
        .epoch_vote_stakes()
        .map(|(vote_account, stake)| (*vote_account, *stake))
        .collect();
    epoch_vote_stakes.sort_unstable_by_key(|(vote_account, _)| *vote_account);
    LiteSvmSnapshot {
        state: extract_state(svm),
        epoch_vote_stakes,
    }
}

fn restore_from_snapshot(snapshot: LiteSvmSnapshotV6) -> Result<LiteSVM, PersistenceError> {
    let LiteSvmSnapshotV6 {
        snapshot: LiteSvmSnapshot {
            state,
            mut epoch_vote_stakes,
        },
        transaction_size_check,
    } = snapshot;
    let feature_set = state.feature_set.into_feature_set();
    let mut svm = LiteSVM::default().with_feature_set(feature_set);

    svm = svm
        .with_sigverify(state.sigverify)
        .with_blockhash_check(state.blockhash_check)
        .with_transaction_size_check(transaction_size_check)
        .with_log_bytes_limit(state.log_bytes_limit.map(|v| v as usize));

    if let Some(cb) = state.compute_budget {
        svm = svm.with_compute_budget(cb);
    }

    svm.set_fee_structure(state.fee_structure);
    svm.set_latest_blockhash(state.latest_blockhash);
    svm.set_airdrop_keypair(state.airdrop_kp);
    epoch_vote_stakes.sort_unstable_by_key(|(vote_account, _)| *vote_account);
    if let Some(entries) = epoch_vote_stakes
        .windows(2)
        .find(|entries| entries[0].0 == entries[1].0)
    {
        return Err(PersistenceError::DuplicateEpochStake(entries[0].0));
    }
    svm.set_epoch_stakes(epoch_vote_stakes)
        .map_err(PersistenceError::InvalidEpochStakes)?;

    for (address, account) in state.accounts.into_iter().map(Into::into) {
        svm.set_account_no_checks(address, account);
    }

    svm.restore_transaction_history(
        state
            .history
            .into_iter()
            .map(|(k, v)| (k, v.into_result()))
            .collect(),
        state.history_capacity as usize,
    );

    svm.rebuild_caches()?;

    Ok(svm)
}

fn deserialize_snapshot(version: u8, bytes: &[u8]) -> Result<LiteSvmSnapshotV6, PersistenceError> {
    let snapshot: LiteSvmSnapshot = match version {
        V1_STATE_VERSION => LiteSvmState::<ComputeBudgetV4Wire>::deserialize(bytes)?
            .with_layout()
            .into(),
        V2_STATE_VERSION => LiteSvmState::<ComputeBudgetV2Wire>::deserialize(bytes)?
            .with_layout()
            .into(),
        V3_STATE_VERSION => {
            LiteSvmSnapshot::<ComputeBudgetV2Wire>::deserialize(bytes)?.with_layout()
        }
        V4_STATE_VERSION => {
            LiteSvmSnapshot::<ComputeBudgetV4Wire>::deserialize(bytes)?.with_layout()
        }
        V5_STATE_VERSION => LiteSvmSnapshot::deserialize(bytes)?,
        STATE_VERSION => return Ok(LiteSvmSnapshotV6::deserialize(bytes)?),
        version => return Err(PersistenceError::UnsupportedVersion(version)),
    };
    // Versions before 6 predate the transaction size check: it comes back disabled.
    Ok(LiteSvmSnapshotV6 {
        snapshot,
        transaction_size_check: false,
    })
}

/// Saves the full LiteSVM state to a file.
pub fn save_to_file(svm: &LiteSVM, path: impl AsRef<Path>) -> Result<(), PersistenceError> {
    std::fs::write(path, to_bytes(svm)?)?;
    Ok(())
}

/// Loads a full LiteSVM state from a file.
pub fn load_from_file(path: impl AsRef<Path>) -> Result<LiteSVM, PersistenceError> {
    from_bytes(&std::fs::read(path)?)
}

/// Serializes the full LiteSVM state to bytes.
pub fn to_bytes(svm: &LiteSVM) -> Result<Vec<u8>, PersistenceError> {
    let snapshot = extract_snapshot_v6(svm);
    let payload_size = LiteSvmSnapshotV6::serialized_size(&snapshot)? as usize;
    let mut buf = Vec::with_capacity(1 + payload_size);
    buf.push(STATE_VERSION);
    LiteSvmSnapshotV6::serialize_into(&mut buf, &snapshot)?;
    Ok(buf)
}

/// Deserializes the full LiteSVM state from bytes.
pub fn from_bytes(bytes: &[u8]) -> Result<LiteSVM, PersistenceError> {
    let (version, rest) = bytes.split_first().ok_or(PersistenceError::EmptyInput)?;
    let mut snapshot = deserialize_snapshot(*version, rest)?;
    if *version <= V4_STATE_VERSION {
        legacy_features::migrate(&mut snapshot.snapshot.state)?;
    }
    restore_from_snapshot(snapshot)
}

#[cfg(test)]
mod tests {
    use {super::*, solana_compute_budget::compute_budget::ComputeBudget};

    fn serialize<T: Serialize<Src = T>>(version: u8, snapshot: &T) -> Vec<u8> {
        let mut bytes = vec![version];
        T::serialize_into(&mut bytes, snapshot).unwrap();
        bytes
    }

    fn custom_budget() -> ComputeBudget {
        ComputeBudget {
            compute_unit_limit: 123,
            big_modular_exponentiation_base_cost: 7,
            secp256r1_add_cost: 9,
            ..ComputeBudget::new_with_defaults(false)
        }
    }

    #[test]
    fn version_two_snapshot_is_still_loadable() {
        let mut svm = LiteSVM::new().with_compute_budget(custom_budget());
        svm.set_epoch_stake(solana_address::Address::new_unique(), 456)
            .unwrap();

        let state = extract_state(&svm).with_layout::<ComputeBudgetV2Wire>();
        let restored = from_bytes(&serialize(V2_STATE_VERSION, &state)).unwrap();
        assert_eq!(restored.epoch_total_stake(), 0);
        // Version 2 predates the modexp costs: they come back as defaults.
        let budget = restored.get_compute_budget().unwrap();
        assert_eq!(budget.compute_unit_limit, 123);
        assert_eq!(
            budget.big_modular_exponentiation_base_cost,
            ComputeBudget::new_with_defaults(false).big_modular_exponentiation_base_cost
        );
    }

    #[test]
    fn version_three_snapshot_is_still_loadable() {
        let mut svm = LiteSVM::new().with_compute_budget(custom_budget());
        svm.set_epoch_stake(solana_address::Address::new_unique(), 456)
            .unwrap();

        let snapshot = extract_snapshot(&svm).with_layout::<ComputeBudgetV2Wire>();
        let restored = from_bytes(&serialize(V3_STATE_VERSION, &snapshot)).unwrap();
        assert_eq!(restored.epoch_total_stake(), 456);
        assert_eq!(
            restored.get_compute_budget().unwrap().compute_unit_limit,
            123
        );
    }

    #[test]
    fn legacy_snapshot_migrates_inactive_feature_ids() {
        let old =
            solana_address::Address::from_str_const("EBq48m8irRKuE7ZnMTLvLg2UuGSqhe8s8oMqnmja1fJw");
        let current = agave_feature_set::enable_big_mod_exp_syscall::ID;
        let mut state = extract_state(&LiteSVM::new()).with_layout::<ComputeBudgetV2Wire>();
        state.feature_set.inactive.retain(|id| *id != current);
        state.feature_set.inactive.push(old);
        let restored = from_bytes(&serialize(V2_STATE_VERSION, &state)).unwrap();
        let features = restored.get_feature_set_ref();
        assert!(features.inactive().contains(&current));
        assert!(!features.inactive().contains(&old));
        assert!(!features.is_active(&current));
    }

    #[test]
    fn legacy_snapshot_merges_only_matching_activation_slots() {
        let old =
            solana_address::Address::from_str_const("EBq48m8irRKuE7ZnMTLvLg2UuGSqhe8s8oMqnmja1fJw");
        let newer =
            solana_address::Address::from_str_const("expH2ppKPW2ANEdEmAjfhSEcnBQJfmoX4FjuNpe9ttg");
        let current = agave_feature_set::enable_big_mod_exp_syscall::ID;
        let mut state = extract_state(&LiteSVM::default()).with_layout::<ComputeBudgetV4Wire>();
        state.feature_set.active = vec![(old, 42).into(), (newer, 42).into()];
        let restored = from_bytes(&serialize(V1_STATE_VERSION, &state)).unwrap();
        let features = restored.get_feature_set_ref();
        assert_eq!(features.activated_slot(&current), Some(42));
        assert!(!features.is_active(&old));
        assert!(!features.is_active(&newer));
        assert!(!features.inactive().contains(&current));

        state.feature_set.active[1].slot = 43;
        assert!(matches!(
            from_bytes(&serialize(V1_STATE_VERSION, &state)),
            Err(PersistenceError::FeatureAddressConflict(id)) if id == current
        ));
    }

    #[test]
    fn legacy_snapshot_migrates_feature_membership_and_account_only_before_v5() {
        let old =
            solana_address::Address::from_str_const("6TkHkRmP7JZy1fdM6fg5uXn76wChQBWGokHBJzrLB3mj");
        let current = agave_feature_set::raise_cpi_nesting_limit_to_8::ID;
        let mut features = LiteSVM::mainnet_feature_set();
        features.activate(&old, 42);
        let svm = LiteSVM::new()
            .with_feature_set(features)
            .with_feature_accounts();
        let account = svm.get_account(&old).unwrap();
        let mut snapshot = extract_snapshot(&svm).with_layout::<ComputeBudgetV4Wire>();
        snapshot
            .state
            .feature_set
            .inactive
            .retain(|id| *id != current);
        let restored = from_bytes(&serialize(V4_STATE_VERSION, &snapshot)).unwrap();
        let features = restored.get_feature_set_ref();
        assert_eq!(features.activated_slot(&current), Some(42));
        assert!(!features.is_active(&old));
        assert_eq!(restored.get_account(&current), Some(account.clone()));
        assert!(restored.get_account(&old).is_none());

        snapshot
            .state
            .accounts
            .push(AccountEntryWire::from((current, account.clone().into())));
        assert!(matches!(
            from_bytes(&serialize(V4_STATE_VERSION, &snapshot)),
            Err(PersistenceError::FeatureAddressConflict(id)) if id == current
        ));

        for bytes in [
            serialize(V5_STATE_VERSION, &extract_snapshot(&svm)),
            to_bytes(&svm).unwrap(),
        ] {
            let unchanged = from_bytes(&bytes).unwrap();
            assert_eq!(
                unchanged.get_feature_set_ref().activated_slot(&old),
                Some(42)
            );
            assert_eq!(unchanged.get_account(&old), Some(account.clone()));
            assert!(unchanged.get_account(&current).is_none());
        }
    }

    #[test]
    fn version_five_snapshot_is_still_loadable() {
        let mut svm = LiteSVM::new()
            .with_compute_budget(custom_budget())
            .with_transaction_size_check(true);
        svm.set_epoch_stake(solana_address::Address::new_unique(), 456)
            .unwrap();

        let snapshot = extract_snapshot(&svm);
        let restored = from_bytes(&serialize(V5_STATE_VERSION, &snapshot)).unwrap();
        assert_eq!(restored.epoch_total_stake(), 456);
        assert_eq!(restored.get_compute_budget().unwrap().secp256r1_add_cost, 9);
        // Version 5 predates the transaction size check: it comes back disabled.
        assert!(!restored.get_transaction_size_check());
    }

    #[test]
    fn version_four_snapshot_is_still_loadable() {
        let mut svm = LiteSVM::new()
            .with_compute_budget(custom_budget())
            .with_transaction_size_check(true);
        svm.set_epoch_stake(solana_address::Address::new_unique(), 456)
            .unwrap();

        let snapshot = extract_snapshot(&svm).with_layout::<ComputeBudgetV4Wire>();
        let restored = from_bytes(&serialize(V4_STATE_VERSION, &snapshot)).unwrap();
        assert_eq!(restored.epoch_total_stake(), 456);
        let budget = restored.get_compute_budget().unwrap();
        assert_eq!(budget.compute_unit_limit, 123);
        assert_eq!(budget.big_modular_exponentiation_base_cost, 7);
        // Version 4 predates the transaction size check: it comes back disabled.
        assert!(!restored.get_transaction_size_check());
        // Version 4 predates the secp256r1 curve-op costs: they come back as defaults.
        assert_eq!(
            budget.secp256r1_add_cost,
            ComputeBudget::new_with_defaults(false).secp256r1_add_cost
        );
    }

    #[test]
    fn modexp_and_secp256r1_costs_round_trip() {
        let svm = LiteSVM::new().with_compute_budget(custom_budget());
        let restored = from_bytes(&to_bytes(&svm).unwrap()).unwrap();
        let budget = restored.get_compute_budget().unwrap();
        assert_eq!(budget.big_modular_exponentiation_base_cost, 7);
        assert_eq!(budget.secp256r1_add_cost, 9);
    }

    #[test]
    fn duplicate_epoch_stakes_are_rejected() {
        let vote_account = solana_address::Address::new_unique();
        let mut snapshot = extract_snapshot_v6(&LiteSVM::new());
        snapshot.snapshot.epoch_vote_stakes = vec![(vote_account, 100), (vote_account, 200)];

        assert!(matches!(
            from_bytes(&serialize(STATE_VERSION, &snapshot)),
            Err(PersistenceError::DuplicateEpochStake(address)) if address == vote_account
        ));
    }

    #[test]
    fn overflowing_unique_epoch_stakes_are_rejected() {
        let mut snapshot = extract_snapshot_v6(&LiteSVM::new());
        snapshot.snapshot.epoch_vote_stakes = vec![
            (solana_address::Address::new_unique(), u64::MAX),
            (solana_address::Address::new_unique(), 1),
        ];

        assert!(matches!(
            from_bytes(&serialize(STATE_VERSION, &snapshot)),
            Err(PersistenceError::InvalidEpochStakes(
                litesvm::error::LiteSVMError::EpochStakeOverflow
            ))
        ));
    }
}
