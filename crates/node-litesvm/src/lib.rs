#![deny(clippy::all)]
#![allow(clippy::new_without_default, clippy::unit_arg)]
use {
    crate::{
        account::Account,
        compute_budget::ComputeBudget,
        feature_set::FeatureSet,
        sysvar::{
            clock::Clock,
            epoch_rewards::EpochRewards,
            epoch_schedule::EpochSchedule,
            rent::Rent,
            slot_hashes::{SlotHash, SlotHashInput},
            slot_history::SlotHistory,
            stake_history::StakeHistory,
        },
        transaction_metadata::{
            AddressAndAccount, FailedTransactionMetadata, SimulatedTransactionInfo,
            TransactionMetadata,
        },
        util::{convert_pubkey, try_parse_hash},
    },
    litesvm::{
        error::LiteSVMError,
        types::{
            FailedTransactionMetadata as FailedTransactionMetadataOriginal,
            SimulatedTransactionInfo as SimulatedTransactionInfoOriginal,
            TransactionResult as TransactionResultOriginal,
        },
        LiteSVM as LiteSVMOriginal,
    },
    litesvm_persistence::PersistenceError,
    napi::{bindgen_prelude::*, Property},
    solana_clock::Clock as ClockOriginal,
    solana_epoch_rewards::EpochRewards as EpochRewardsOriginal,
    solana_epoch_schedule::EpochSchedule as EpochScheduleOriginal,
    solana_last_restart_slot::LastRestartSlot,
    solana_rent::Rent as RentOriginal,
    solana_signature::Signature,
    solana_slot_hashes::SlotHashes,
    solana_slot_history::SlotHistory as SlotHistoryOriginal,
    solana_stake_history::StakeHistory as StakeHistoryOriginal,
    solana_transaction::{versioned::VersionedTransaction, Transaction},
    util::{bigint_to_u64, bigint_to_usize},
    wincode::deserialize,
};

mod account;
mod compute_budget;
mod feature_set;
mod native_mint;
mod sysvar;
mod transaction_error;
mod transaction_metadata;
mod util;

#[macro_use]
extern crate napi_derive;

fn to_js_error(e: LiteSVMError, msg: &str) -> Error {
    Error::new(Status::GenericFailure, format!("{msg}: {e}"))
}

fn persistence_error(e: PersistenceError, msg: &str) -> Error {
    Error::new(Status::GenericFailure, format!("{msg}: {e}"))
}

/// Use only on structs. On an enum, the class this macro registers replaces the object that holds
/// the members.
#[macro_export]
macro_rules! to_string_js {
    ($name:ident) => {
        #[napi]
        impl $name {
            #[napi(js_name = "toString")]
            pub fn js_to_string(&self) -> String {
                format!("{self:?}")
            }
        }
    };
}

/// napi-rs maps enum names to numbers. The generated types also promise a name for a number
/// (`TransactionErrorFieldless[6]`), so add that lookup.
#[napi(module_exports)]
pub fn add_enum_names(env: Env, exports: Object) -> Result<()> {
    for name in [
        "InstructionErrorFieldless",
        "SlotHistoryCheck",
        "TransactionErrorFieldless",
    ] {
        let mut members: Object = exports.get_named_property(name)?;
        let mut keys = Object::keys(&members)?;
        // The keys include what a program has added to `Object.prototype`.
        keys.retain(|key| members.has_own_property(key).unwrap_or(false));
        let properties = keys
            .into_iter()
            .map(|member| {
                let value: u32 = members.get_named_property(&member)?;
                Property::new()
                    .with_utf8_name(&value.to_string())?
                    .with_napi_value(&env, member)
            })
            .collect::<Result<Vec<_>>>()?;
        // Define own properties rather than assigning, so properties on `Object.prototype`
        // cannot intercept or block them.
        members.define_properties(&properties)?;
    }
    Ok(())
}

pub type TransactionResult = Either<TransactionMetadata, FailedTransactionMetadata>;
pub type SimulateResult = Either<SimulatedTransactionInfo, FailedTransactionMetadata>;

fn convert_transaction_result(inner: TransactionResultOriginal) -> TransactionResult {
    match inner {
        Ok(x) => TransactionResult::A(TransactionMetadata(x)),
        Err(e) => TransactionResult::B(FailedTransactionMetadata(e)),
    }
}

fn convert_sim_result(
    inner: std::result::Result<SimulatedTransactionInfoOriginal, FailedTransactionMetadataOriginal>,
) -> SimulateResult {
    match inner {
        Ok(x) => SimulateResult::A(SimulatedTransactionInfo(x)),
        Err(e) => SimulateResult::B(FailedTransactionMetadata(e)),
    }
}

/// Bytes the Node binding charges V8 for the native memory held by a single
/// `LiteSVM` instance, as a conservative upper bound. V8 uses this hint via
/// `napi_adjust_external_memory` to schedule global garbage collections sooner
/// when the wrapper is unreferenced, addressing the RSS leak reported in
/// <https://github.com/LiteSVM/litesvm/issues/345>. Measured footprint for an
/// empty `new()` is ~7.5MB; we charge a 16MB headroom so subsequent account
/// additions do not under-report.
const EXTERNAL_MEMORY_HINT_BYTES: i64 = 16 * 1024 * 1024;

/// The wrapped `LiteSVM` plus the total bytes currently charged to V8's
/// external-memory budget for this instance (see `EXTERNAL_MEMORY_HINT_BYTES`).
/// The second field keeps construction, later state loads and finalization
/// arithmetically balanced.
#[napi(custom_finalize)]
pub struct LiteSvm(LiteSVMOriginal, i64);

impl ObjectFinalize for LiteSvm {
    fn finalize(self, env: Env) -> Result<()> {
        // The wrapper is unreachable: hand back everything we charged so
        // global GC pressure decays to baseline instead of staying latched
        // to instances that no longer exist.
        if self.1 > 0 {
            let _ = env.adjust_external_memory(-self.1);
        }
        Ok(())
    }
}

#[napi]
impl LiteSvm {
    fn build(env: &Env, inner: LiteSVMOriginal, extra_bytes: i64) -> Self {
        #[cfg(not(feature = "register-tracing"))]
        if std::env::var_os("SBF_TRACE_DIR").is_some() {
            static WARNING: std::sync::Once = std::sync::Once::new();
            WARNING.call_once(|| {
                use std::io::Write;
                let _ = writeln!(std::io::stderr(), "LiteSVM: SBF_TRACE_DIR ignored. Rebuild the Node addon with `yarn build` to enable tracing.");
            });
        }
        let mut this = Self(inner, 0);
        this.charge(env, EXTERNAL_MEMORY_HINT_BYTES + extra_bytes);
        this
    }

    /// Charge `bytes` of native memory to V8 for this instance. Approximate
    /// values are explicitly supported by N-API (`napi_adjust_external_memory`):
    /// they only affect GC scheduling, and over-charging errs on the side of
    /// collecting earlier.
    fn charge(&mut self, env: &Env, bytes: i64) {
        if bytes > 0 && env.adjust_external_memory(bytes).is_ok() {
            self.1 += bytes;
        }
    }

    /// Creates the basic test environment.
    #[napi(constructor)]
    pub fn new(env: Env) -> Self {
        // Unlike in Rust, the size check is opt-in here: enabling it would break
        // existing users.
        let inner = LiteSVMOriginal::new().with_transaction_size_check(false);
        Self::build(&env, inner, 0)
    }

    #[napi(factory, js_name = "default")]
    pub fn new_default(env: Env) -> Self {
        Self::build(&env, LiteSVMOriginal::default(), 0)
    }

    #[napi(factory)]
    /// Restores an instance from a snapshot file written by `saveToFile`.
    pub fn load_from_file(path: String, env: Env) -> Result<Self> {
        let loaded = litesvm_persistence::load_from_file(path.clone())
            .map_err(|e| persistence_error(e, "Failed to load snapshot"))?;
        // Snapshot size approximates the restored state on top of the base
        // hint. The file exists by now; a metadata failure only means we under-
        // charge the extra bytes, never that the load fails.
        let restored = std::fs::metadata(&path)
            .map(|m| m.len() as i64)
            .unwrap_or(0);
        Ok(Self::build(&env, loaded, restored))
    }

    #[napi(factory)]
    /// Restores an instance from snapshot bytes produced by `toBytes`.
    pub fn from_bytes(bytes: &[u8], env: Env) -> Result<Self> {
        let restored = bytes.len() as i64;
        let loaded = litesvm_persistence::from_bytes(bytes)
            .map_err(|e| persistence_error(e, "Failed to load snapshot"))?;
        Ok(Self::build(&env, loaded, restored))
    }

    #[napi]
    /// Saves the full state (accounts, sysvars, feature set, transaction history) to a file.
    pub fn save_to_file(&self, path: String) -> Result<()> {
        litesvm_persistence::save_to_file(&self.0, path)
            .map_err(|e| persistence_error(e, "Failed to save snapshot"))
    }

    #[napi]
    /// Serializes the full state (accounts, sysvars, feature set, transaction history) to bytes.
    pub fn to_bytes(&self) -> Result<Uint8Array> {
        litesvm_persistence::to_bytes(&self.0)
            .map(Uint8Array::from)
            .map_err(|e| persistence_error(e, "Failed to serialize snapshot"))
    }

    #[napi]
    pub fn set_compute_budget(&mut self, budget: &ComputeBudget) {
        self.0.set_compute_budget(budget.0);
    }

    #[napi]
    /// Enables or disables sigverify
    pub fn set_sigverify(&mut self, sigverify: bool) {
        self.0.set_sigverify(sigverify);
    }

    #[napi]
    /// Enables or disables the blockhash check
    pub fn set_blockhash_check(&mut self, check: bool) {
        self.0.set_blockhash_check(check);
    }

    #[napi]
    /// Enables or disables the transaction size check
    pub fn set_transaction_size_check(&mut self, check: bool) {
        self.0.set_transaction_size_check(check);
    }

    #[napi]
    /// Includes the default sysvars
    pub fn set_sysvars(&mut self) {
        self.0.set_sysvars()
    }

    #[napi]
    /// Changes the default builtins
    pub fn set_feature_set(&mut self, feature_set: &FeatureSet) {
        self.0.set_feature_set(feature_set.0.clone());
    }

    #[napi]
    /// Changes the default builtins
    pub fn set_builtins(&mut self) {
        self.0.set_builtins();
    }

    #[napi]
    /// Changes the initial lamports in LiteSVM's airdrop account
    pub fn set_lamports(&mut self, lamports: BigInt) -> Result<()> {
        Ok(self.0.set_lamports(bigint_to_u64(&lamports)?))
    }

    #[napi]
    /// Includes the standard SPL programs
    pub fn set_default_programs(&mut self) {
        self.0.set_default_programs();
    }

    #[napi]
    /// Changes the capacity of the transaction history.
    /// Set this to 0 to disable transaction history and allow duplicate transactions.
    pub fn set_transaction_history(&mut self, capacity: BigInt) -> Result<()> {
        Ok(self.0.set_transaction_history(bigint_to_usize(&capacity)?))
    }

    #[napi]
    pub fn set_log_bytes_limit(&mut self, limit: Option<BigInt>) -> Result<()> {
        Ok(match limit {
            None => self.0.set_log_bytes_limit(None),
            Some(x) => {
                let converted = bigint_to_usize(&x)?;
                self.0.set_log_bytes_limit(Some(converted))
            }
        })
    }

    #[napi]
    pub fn set_precompiles(&mut self) {
        self.0.set_precompiles();
    }

    #[napi]
    /// Returns minimum balance required to make an account with specified data length rent exempt.
    pub fn minimum_balance_for_rent_exemption(&self, data_len: BigInt) -> Result<u64> {
        Ok(self
            .0
            .minimum_balance_for_rent_exemption(bigint_to_usize(&data_len)?))
    }

    #[napi]
    /// Returns all information associated with the account of the provided pubkey.
    pub fn get_account(&self, pubkey: &[u8]) -> Option<Account> {
        self.0.get_account(&convert_pubkey(pubkey)).map(Account)
    }

    #[napi]
    /// Returns all accounts owned by the given program, together with their addresses.
    pub fn get_program_accounts(&self, program_id: &[u8]) -> Vec<AddressAndAccount> {
        self.0
            .get_program_accounts(&convert_pubkey(program_id))
            .into_iter()
            .map(|(address, account)| AddressAndAccount {
                address: Uint8Array::with_data_copied(address.to_bytes()),
                account: Account(account),
            })
            .collect()
    }

    #[napi]
    /// Sets all information associated with the account of the provided pubkey.
    pub fn set_account(&mut self, env: Env, pubkey: &[u8], data: &Account) -> Result<()> {
        self.0
            .set_account(convert_pubkey(pubkey), data.0.clone())
            .map_err(|e| to_js_error(e, "Failed to set account"))?;
        // Account data lives inside the Rust `LiteSVM` and is invisible to V8's
        // own heap accounting; charging it keeps instance churn proportional.
        self.charge(&env, data.0.data.len() as i64);
        Ok(())
    }

    #[napi]
    /// Gets the balance of the provided account pubkey.
    pub fn get_balance(&self, pubkey: &[u8]) -> Option<u64> {
        self.0.get_balance(&convert_pubkey(pubkey))
    }

    #[napi]
    /// Gets the latest blockhash.
    pub fn latest_blockhash(&self) -> String {
        self.0.latest_blockhash().to_string()
    }

    #[napi(ts_return_type = "TransactionMetadata | FailedTransactionMetadata | null")]
    /// Gets a transaction from the transaction history.
    pub fn get_transaction(&self, signature: &[u8]) -> Option<TransactionResult> {
        self.0
            .get_transaction(&Signature::try_from(signature).unwrap())
            .map(|x| convert_transaction_result(x.clone()))
    }

    #[napi(ts_return_type = "TransactionMetadata | FailedTransactionMetadata | null")]
    /// Airdrops the account with the lamports specified.
    pub fn airdrop(&mut self, pubkey: &[u8], lamports: BigInt) -> Result<TransactionResult> {
        Ok(convert_transaction_result(self.0.airdrop(
            &convert_pubkey(pubkey),
            bigint_to_u64(&lamports)?,
        )))
    }

    #[napi]
    /// Adds am SBF program to the test environment from the file specified.
    pub fn add_program_from_file(
        &mut self,
        env: Env,
        program_id: &[u8],
        path: String,
    ) -> Result<()> {
        self.0
            .add_program_from_file(convert_pubkey(program_id), path.clone())
            .map_err(|e| {
                Error::new(
                    Status::GenericFailure,
                    format!("Failed to add program: {e}"),
                )
            })?;
        // SBF bytecode stays alive in the program cache; account for it.
        let program_bytes = std::fs::metadata(&path)
            .map(|m| m.len() as i64)
            .unwrap_or(0);
        self.charge(&env, program_bytes);
        Ok(())
    }

    #[napi]
    /// Adds am SBF program to the test environment.
    pub fn add_program(&mut self, env: Env, program_id: &[u8], program_bytes: &[u8]) -> Result<()> {
        self.0
            .add_program(convert_pubkey(program_id), program_bytes)
            .map_err(|e| {
                Error::new(
                    Status::GenericFailure,
                    format!("Failed to add program: {e}"),
                )
            })?;
        self.charge(&env, program_bytes.len() as i64);
        Ok(())
    }

    #[napi]
    /// Adds an SBF program with the given upgrade authority.
    pub fn add_program_with_upgrade_authority(
        &mut self,
        env: Env,
        program_id: &[u8],
        program_bytes: &[u8],
        upgrade_authority: &[u8],
    ) -> Result<()> {
        self.0
            .add_program_with_upgrade_authority(
                convert_pubkey(program_id),
                program_bytes,
                convert_pubkey(upgrade_authority),
            )
            .map_err(|e| {
                Error::new(
                    Status::GenericFailure,
                    format!("Failed to add program: {e}"),
                )
            })?;
        self.charge(&env, program_bytes.len() as i64);
        Ok(())
    }

    #[napi]
    /// Adds an SBF program with a specific loader.
    pub fn add_program_with_loader(
        &mut self,
        env: Env,
        program_id: &[u8],
        program_bytes: &[u8],
        loader_id: &[u8],
    ) -> Result<()> {
        self.0
            .add_program_with_loader(
                convert_pubkey(program_id),
                program_bytes,
                convert_pubkey(loader_id),
            )
            .map_err(|e| {
                Error::new(
                    Status::GenericFailure,
                    format!("Failed to add program: {e}"),
                )
            })?;
        self.charge(&env, program_bytes.len() as i64);
        Ok(())
    }

    #[napi(ts_return_type = "TransactionMetadata | FailedTransactionMetadata")]
    pub fn send_legacy_transaction(&mut self, tx_bytes: &[u8]) -> TransactionResult {
        let tx: Transaction = deserialize(tx_bytes).unwrap();
        let res = self.0.send_transaction(tx);
        convert_transaction_result(res)
    }

    #[napi(ts_return_type = "TransactionMetadata | FailedTransactionMetadata")]
    pub fn send_versioned_transaction(&mut self, tx_bytes: &[u8]) -> TransactionResult {
        let tx: VersionedTransaction = deserialize(tx_bytes).unwrap();
        let res = self.0.send_transaction(tx);
        convert_transaction_result(res)
    }

    #[napi(ts_return_type = "SimulatedTransactionInfo | FailedTransactionMetadata")]
    pub fn simulate_legacy_transaction(&mut self, tx_bytes: &[u8]) -> SimulateResult {
        let tx: Transaction = deserialize(tx_bytes).unwrap();
        let res = self.0.simulate_transaction(tx);
        convert_sim_result(res)
    }

    #[napi(ts_return_type = "SimulatedTransactionInfo | FailedTransactionMetadata")]
    pub fn simulate_versioned_transaction(&mut self, tx_bytes: &[u8]) -> SimulateResult {
        let tx: VersionedTransaction = deserialize(tx_bytes).unwrap();
        let res = self.0.simulate_transaction(tx);
        convert_sim_result(res)
    }

    #[napi]
    /// Expires the current blockhash
    pub fn expire_blockhash(&mut self) {
        self.0.expire_blockhash()
    }

    #[napi]
    /// Warps the clock to the specified slot
    pub fn warp_to_slot(&mut self, slot: BigInt) -> Result<()> {
        Ok(self.0.warp_to_slot(bigint_to_u64(&slot)?))
    }

    #[napi]
    pub fn get_compute_budget(&self) -> Option<ComputeBudget> {
        self.0.get_compute_budget().map(ComputeBudget)
    }

    #[napi]
    pub fn get_sigverify(&self) -> bool {
        self.0.get_sigverify()
    }

    #[napi]
    pub fn get_clock(&self) -> Clock {
        Clock(self.0.get_sysvar::<ClockOriginal>())
    }

    #[napi]
    pub fn set_clock(&mut self, clock: &Clock) {
        self.0.set_sysvar(&clock.0)
    }

    #[napi]
    pub fn get_rent(&self) -> Rent {
        Rent(self.0.get_sysvar::<RentOriginal>())
    }

    #[napi]
    pub fn set_rent(&mut self, rent: &Rent) {
        self.0.set_sysvar(&rent.0)
    }

    #[napi]
    pub fn get_epoch_rewards(&self) -> EpochRewards {
        EpochRewards(self.0.get_sysvar::<EpochRewardsOriginal>())
    }

    #[napi]
    pub fn set_epoch_rewards(&mut self, rewards: &EpochRewards) {
        self.0.set_sysvar(&rewards.0)
    }

    #[napi]
    pub fn get_epoch_schedule(&self) -> EpochSchedule {
        EpochSchedule(self.0.get_sysvar::<EpochScheduleOriginal>())
    }

    #[napi]
    pub fn set_epoch_schedule(&mut self, schedule: &EpochSchedule) {
        self.0.set_sysvar(&schedule.0)
    }

    #[napi]
    pub fn get_last_restart_slot(&self) -> u64 {
        self.0.get_sysvar::<LastRestartSlot>().last_restart_slot
    }

    #[napi]
    pub fn set_last_restart_slot(&mut self, slot: BigInt) -> Result<()> {
        Ok(self.0.set_sysvar::<LastRestartSlot>(&LastRestartSlot {
            last_restart_slot: bigint_to_u64(&slot)?,
        }))
    }

    #[napi]
    pub fn get_slot_hashes(&self) -> Vec<SlotHash> {
        let fetched = self.0.get_sysvar::<SlotHashes>();
        fetched
            .slot_hashes()
            .iter()
            .map(|x| SlotHash {
                slot: BigInt::from(x.slot),
                hash: x.hash.to_string(),
            })
            .collect()
    }

    #[napi]
    pub fn set_slot_hashes(&mut self, hashes: Vec<SlotHashInput>) -> Result<()> {
        let mut intermediate: Vec<(u64, solana_hash::Hash)> = Vec::with_capacity(hashes.len());
        for h in hashes {
            let converted_hash = try_parse_hash(&h.hash)?;
            intermediate.push((bigint_to_u64(&h.slot)?, converted_hash));
        }
        let converted = SlotHashes::from_iter(intermediate);
        self.0.set_sysvar::<SlotHashes>(&converted);
        Ok(())
    }

    #[napi]
    pub fn get_slot_history(&self) -> SlotHistory {
        SlotHistory(self.0.get_sysvar::<SlotHistoryOriginal>())
    }

    #[napi]
    pub fn set_slot_history(&mut self, history: &SlotHistory) {
        self.0.set_sysvar::<SlotHistoryOriginal>(&history.0)
    }

    #[napi]
    pub fn get_stake_history(&self) -> StakeHistory {
        StakeHistory(self.0.get_sysvar::<StakeHistoryOriginal>())
    }

    #[napi]
    pub fn set_stake_history(&mut self, history: &StakeHistory) {
        self.0.set_sysvar::<StakeHistoryOriginal>(&history.0)
    }

    #[napi]
    pub fn with_native_mints(&mut self) {
        if self
            .0
            .accounts_db()
            .inner
            .contains_key(&native_mint::inline_spl::SPL_TOKEN_PROGRAM_ID)
        {
            native_mint::create_native_mint(&mut self.0);
        }

        if self
            .0
            .accounts_db()
            .inner
            .contains_key(&native_mint::inline_spl::SPL_TOKEN_2022_PROGRAM_ID)
        {
            native_mint::create_native_mint_2022(&mut self.0);
        }
    }
}
