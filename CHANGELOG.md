# Changelog

## [0.19.0](https://github.com/LiteSVM/litesvm/compare/v0.18.6...v0.19.0) (2026-12-31)


### Features

* reject oversized transactions by default in Rust LiteSVM::new() ([#491](https://github.com/LiteSVM/litesvm/issues/491)) ([d50aa58](https://github.com/LiteSVM/litesvm/commit/d50aa5895dd1daa5f4b935221cf8b6c381f3ba2a))
* update to Agave 4.5.2 ([#486](https://github.com/LiteSVM/litesvm/issues/486)) ([0aea58d](https://github.com/LiteSVM/litesvm/commit/0aea58d7fc714d051f131ea20ebef63783a7a107))

## [0.18.6](https://github.com/LiteSVM/litesvm/compare/v0.18.5...v0.18.6) (2026-12-28)


### Bug Fixes

* call non-executable program accounts as Agave does ([#500](https://github.com/LiteSVM/litesvm/issues/500)) ([5bb2a83](https://github.com/LiteSVM/litesvm/commit/5bb2a83b27b913163609e61605c595d9d10e8e98))
* keep accounts unchanged when add_program fails ([#503](https://github.com/LiteSVM/litesvm/issues/503)) ([aa65f75](https://github.com/LiteSVM/litesvm/commit/aa65f75791ce65b0a542774bfdde796c2f9aedb2))
* **loader:** fund the program account with its own rent ([#510](https://github.com/LiteSVM/litesvm/issues/510)) ([2fd0138](https://github.com/LiteSVM/litesvm/commit/2fd01388223aa88c61851ddbd2d9649ce358632f))
* make repeated airdrops succeed ([#501](https://github.com/LiteSVM/litesvm/issues/501)) ([0109b26](https://github.com/LiteSVM/litesvm/commit/0109b26b57f37fddccc867e3c8d0858048dbb082))


### Performance

* make transaction history eviction amortized O(1) ([#504](https://github.com/LiteSVM/litesvm/issues/504)) ([0fde38c](https://github.com/LiteSVM/litesvm/commit/0fde38c6e4e73732c3479f17c3d9483181f5574f))

## [0.18.5] - 2026-12-22

### Changed

- Update the bundled mainnet feature set to match Solana mainnet-beta as of 2026-12-13, activating `disable_sbpf_v0_v1_v2_deployment` and raising the default slot to `479952000`. As on mainnet, the upgradeable loader now fails with `InvalidAccountData` when deploying a program built for SBPF v0, v1 or v2, upgrading to one, or removing its upgrade authority, so `litesvm-loader::deploy_upgradeable_program` needs a program built with `cargo build-sbf --arch v3`. `add_program` still accepts older programs, and programs already loaded still run. To keep deploying older programs, deactivate the feature with `with_feature_set` ([#488](https://github.com/LiteSVM/litesvm/pull/488)).
- Relax `solana-address` to accept versions below 2.11 (was below 2.9) and `solana-hash` to accept 4.7.x (was 4.6.x only), so LiteSVM can be used alongside crates that need `solana-address` 2.9 or `solana-hash` 4.7 ([#492](https://github.com/LiteSVM/litesvm/pull/492)).
- List secp256r1 (P-256) among the precompiles loaded by the `precompiles` feature in the crate documentation ([#487](https://github.com/LiteSVM/litesvm/pull/487)).

### Fixed

- Keep the most recent transactions when `with_transaction_history` lowers the history capacity. It used to keep the oldest ones, so a transaction just sent could be sent again instead of failing with `AlreadyProcessed` ([#485](https://github.com/LiteSVM/litesvm/pull/485)).

## [0.18.4] - 2026-12-10

### Changed

- Update the bundled mainnet feature set to match Solana mainnet-beta as of 2026-12-09, activating `direct_account_pointers_in_program_input`, `enable_sha512_syscall`, and `set_lamports_per_byte_to_2575` (lowering default mainnet rent from 5080 to 2575 lamports per byte and raising the default slot to `479520000`; tests with hard-coded rent amounts should use `minimum_balance_for_rent_exemption`) ([#475](https://github.com/LiteSVM/litesvm/pull/475), [#478](https://github.com/LiteSVM/litesvm/pull/478), [#481](https://github.com/LiteSVM/litesvm/pull/481)).

### Fixed

- Fail with `ProgramAccountNotFound` when a transaction calls a program account that does not exist, as Agave does. It used to fail with `InvalidProgramForExecution`, the error for an account that exists but is not an executable program with a valid loader ([#477](https://github.com/LiteSVM/litesvm/pull/477)).
- Resolve actionable Rust dependency advisories by updating `serde_json` to 1.0.157, updating `solana-secp256k1-program` to 3.1.1 and relaxing `solana-signature` to accept 3.6.x (removing vulnerable `crypto-bigint` 0.5.5), replacing yanked `pin-project-lite` 0.2.17, and lowering the workspace `serde` requirement off yanked 1.0.229 ([#479](https://github.com/LiteSVM/litesvm/pull/479)).
- Make `set_epoch_stakes` keep the last stake of a vote account listed more than once, and remove it on a stake of `0`, as `set_epoch_stake` does. A repeated vote account used to be counted once per entry in the total stake but only once in its own stake, so `sol_get_epoch_stake` returned a total larger than the sum of the vote stakes ([#476](https://github.com/LiteSVM/litesvm/pull/476)).
- Fail calls to a closed loader-v3 program with `InstructionError::UnsupportedProgramId`, as Agave does. The program used to keep running when its address sorted before its programdata address, and `send_transaction` panicked when the programdata address sorted first and the closing transaction also refunded the programdata account. `set_account` on a program and snapshot restore also load the program as closed when its programdata is not owned by loader-v3 or is not `ProgramData` ([#482](https://github.com/LiteSVM/litesvm/pull/482)).

## [0.18.3] - 2026-12-01

### Changed

- Update the bundled mainnet feature set to match Solana mainnet-beta as of 2026-11-30 ([#471](https://github.com/LiteSVM/litesvm/pull/471)).

### Fixed

- Allow LiteSVM and Pinocchio 0.12 to resolve in the same Cargo project by accepting `solana-address` 2.8.x ([#473](https://github.com/LiteSVM/litesvm/pull/473)).
- Charge the fee of a transaction that fails while loading its accounts after the fee payer is validated (`InvalidProgramForExecution`, `MaxLoadedAccountsDataSizeExceeded`), record it in the history and advance its durable nonce, as Agave commits it fees-only. It used to be dropped, so it could be sent again and its nonce reused ([#469](https://github.com/LiteSVM/litesvm/pull/469)).
- Honor the configured transaction history capacity independently of its backing allocation, including after resizing, re-enabling, and snapshot restoration ([#441](https://github.com/LiteSVM/litesvm/pull/441)).
- Keep every transaction history entry when a transaction is re-sent with sigverify disabled. The re-send used to evict the oldest unrelated entry, so a full history shrank below its configured capacity ([#472](https://github.com/LiteSVM/litesvm/pull/472)).
- Check a program's owner against the list of loaders, as Agave does, instead of loading the loader account. A transaction used to panic when the loader account was missing ([#468](https://github.com/LiteSVM/litesvm/pull/468)).
- Advance the durable nonce when a durable nonce transaction fails during execution ([#459](https://github.com/LiteSVM/litesvm/pull/459)).
- Remove a failed transaction’s fee payer account when the fee drains its balance to zero ([#460](https://github.com/LiteSVM/litesvm/pull/460)).
- Advance the slot hashes on forward warps so address lookup tables resolve throughout their 512-slot deactivation cooldown ([#463](https://github.com/LiteSVM/litesvm/pull/463)).
- Honor a nonempty `NO_COLOR` setting in pretty transaction logs ([#470](https://github.com/LiteSVM/litesvm/pull/470)).

## [0.18.2] - 2026-11-04

### Changed

- Bump Agave crates and the CI CLI to 4.3.2 ([#449](https://github.com/LiteSVM/litesvm/pull/449)).
- Update the bundled mainnet feature set to match Solana mainnet-beta as of 2026-10-26 ([#445](https://github.com/LiteSVM/litesvm/pull/445)).
- Reduce unnecessary cloning and allocations in transaction execution and account handling ([#448](https://github.com/LiteSVM/litesvm/pull/448)).

### Fixed

- Constrain Agave dependencies to 4.3.x so fresh builds do not resolve incompatible 4.4 APIs ([#456](https://github.com/LiteSVM/litesvm/pull/456)).
- Size accounts created by `litesvm-token::CreateAccount` for the extensions required by their Token-2022 mint ([#442](https://github.com/LiteSVM/litesvm/pull/442)).
- Use the latest blockhash in durable nonce instructions, not the transaction's recent blockhash. A nonce used to advance more than once per blockhash ([#443](https://github.com/LiteSVM/litesvm/pull/443)).
- Sign `litesvm-loader::set_upgrade_authority` with the current authority. It used to panic with `NotEnoughSigners` when the payer was not the current authority ([#446](https://github.com/LiteSVM/litesvm/pull/446)).
- Keep the variant of a builtin `ProgramError` when converting it to `FailedTransactionMetadata`. Every builtin error used to become `Custom(0)` ([#450](https://github.com/LiteSVM/litesvm/pull/450)).
- Let `litesvm-token::FreezeAccount` and `ThawAccount` target any token account with `account()`. They used to target only the associated token account of the freeze authority ([#453](https://github.com/LiteSVM/litesvm/pull/453)).
- Fail with `InvalidProgramForExecution` when a transaction calls a program that `set_account` deleted. It used to panic while the program was still in the program cache ([#454](https://github.com/LiteSVM/litesvm/pull/454)).
- Evict a program from the program cache when `set_account` replaces it with a non-executable account. A CPI into it used to run the old program ([#454](https://github.com/LiteSVM/litesvm/pull/454)).

## [0.18.1] - 2026-10-19

### Changed

- Update the bundled mainnet feature set to match Solana mainnet-beta as of 2026-10-15 ([#435](https://github.com/LiteSVM/litesvm/pull/435)).

### Fixed

- Keep the sysvar cache unchanged when `LiteSVM::set_account` rejects invalid sysvar data. The rejected write used to drop that sysvar from the cache, so the next transaction panicked ([#436](https://github.com/LiteSVM/litesvm/pull/436)).
- Return an error instead of panicking from `litesvm_token::get_spl_account` (and the `*Checked` token helpers that read the mint through it) when the account data is shorter than the requested state ([#433](https://github.com/LiteSVM/litesvm/pull/433)).

## [0.18.0] - 2026-10-09

### Added

- `TransactionMetadata::loaded_accounts_data_size`: the loaded accounts data size the transaction was metered at, as SIMD-0186 counts it. Code that builds `TransactionMetadata` with a struct literal needs to set it. Persistence snapshots do not store it, so restored history reports 0 ([#428](https://github.com/LiteSVM/litesvm/pull/428)).

### Changed

- Apply the SIMD-0437 `set_lamports_per_byte_to_*` feature gates (and the SIMD-0438 reset) to the `Rent` sysvar, so the default feature set now yields 5080 lamports per byte like mainnet ([#431](https://github.com/LiteSVM/litesvm/pull/431)).
- Raise the minimum supported Rust version from 1.89.0 to 1.97.1 and update dependency bounds for Agave 4.3 compatibility ([#429](https://github.com/LiteSVM/litesvm/pull/429)).

### Fixed

- Count the programdata of loader-v3 programs toward the loaded accounts data size, once per transaction, as Agave does ([#428](https://github.com/LiteSVM/litesvm/pull/428)).

## [0.17.0] - 2026-09-28

### Added

- Support the `relax_post_exec_min_balance_check` feature, relaxing the post-execution rent check when it is active ([#415](https://github.com/LiteSVM/litesvm/pull/415)).

### Changed

- Bump to Agave 4.3 ([#425](https://github.com/LiteSVM/litesvm/pull/425)).
- Make `serde` an optional dependency of `litesvm`, only pulled in by the `serde` feature, and drop unused dependencies across the workspace crates ([#417](https://github.com/LiteSVM/litesvm/pull/417)).

### Removed

- Remove the `internal-test` feature and the `LiteSVM::get_feature_set` method it gated ([#416](https://github.com/LiteSVM/litesvm/pull/416)).

### Fixed

- Update the bundled mainnet feature set to match Solana mainnet-beta as of 2026-09-15 ([#415](https://github.com/LiteSVM/litesvm/pull/415), [#423](https://github.com/LiteSVM/litesvm/pull/423)).

## [0.16.0] - 2026-08-24

### Added

- Support V1 transactions, with compute budget and prioritization data taken from the transaction config instead of only from compute budget instructions ([#399](https://github.com/LiteSVM/litesvm/pull/399)).

### Changed

- Bump to Agave 4.2 ([#399](https://github.com/LiteSVM/litesvm/pull/399)).
- Bump the Agave crates to 4.2.1 and tilde-pin `solana-svm-transaction` to the 4.2 line, so it can no longer drift ahead of the rest of the Agave graph ([#408](https://github.com/LiteSVM/litesvm/pull/408)).
- Cut redundant work out of the transaction path: the rent sysvar is read from the sysvar cache instead of being deserialized, pre-transaction rent states are captured during account loading instead of re-read afterwards, and transaction history is only cloned when history is enabled ([#407](https://github.com/LiteSVM/litesvm/pull/407)).

### Fixed

- Preserve configured epoch stakes across persistence snapshot round trips ([#403](https://github.com/LiteSVM/litesvm/pull/403)).
- Preserve readability of V1 persistence snapshots after the Solana 4.2 wire-format change ([#403](https://github.com/LiteSVM/litesvm/pull/403)).
- Align the rent epoch when loading transaction accounts ([#402](https://github.com/LiteSVM/litesvm/pull/402)).
- Return an error when the loaded account data size exceeds the transaction allowance ([#399](https://github.com/LiteSVM/litesvm/pull/399)).
- Clear x87 FPU state after transaction execution ([#398](https://github.com/LiteSVM/litesvm/pull/398)).
- Update the bundled mainnet feature set to match Solana mainnet-beta as of 2026-08-24 ([#405](https://github.com/LiteSVM/litesvm/pull/405)).

## [0.15.2] - 2026-07-31

### Changed

- Don't clone the account store when writing the clock sysvar, so `set_sysvar::<Clock>()` no longer costs O(number of accounts) ([#391](https://github.com/LiteSVM/litesvm/pull/391)).

### Fixed

- Update the bundled mainnet feature set to match Solana mainnet-beta as of 2026-07-29 ([#393](https://github.com/LiteSVM/litesvm/pull/393)).

## [0.15.1] - 2026-07-27

### Fixed

- Update activation slots for the bundled mainnet feature set to match Solana mainnet-beta as of 2026-07-27 ([#385](https://github.com/LiteSVM/litesvm/pull/385), [#389](https://github.com/LiteSVM/litesvm/pull/389)).
- Pin the Solana crates that must stay in lockstep with Agave to tilde requirements, so a semver-compatible upgrade of one can no longer break the build ([#388](https://github.com/LiteSVM/litesvm/pull/388)).

## [0.15.0] - 2026-07-22

### Added

- Add `LiteSVM::{set_epoch_stake, set_epoch_stakes, epoch_total_stake, epoch_stake}` so tests can configure values returned by the `sol_get_epoch_stake` syscall (previously always `0`). The per-vote map is the source of truth; the cluster total is maintained as its checked sum (overwrites adjust the total, overflow returns `LiteSVMError::EpochStakeOverflow`) ([#383](https://github.com/LiteSVM/litesvm/pull/383)).

### Fixed

- Validate account locks even when sigverify is disabled, so transactions with duplicate or too many account locks are rejected consistently ([#381](https://github.com/LiteSVM/litesvm/pull/381)).

## [0.14.0] - 2026-07-13

### Added

- Add the `litesvm-cpi-tree` crate for parsing and rendering Solana transaction logs as a CPI call tree ([#349](https://github.com/LiteSVM/litesvm/pull/349)).
- Add activation slots to the active feature set metadata ([#378](https://github.com/LiteSVM/litesvm/pull/378)).
- Add `LiteSVM::get_program_accounts` to return all accounts owned by a given program, together with their addresses ([#370](https://github.com/LiteSVM/litesvm/pull/370)).

### Changed

- Bump to Agave 4.1 ([#373](https://github.com/LiteSVM/litesvm/pull/373)).
- Replace the bundled SPL Memo v3 program with SPL Memo v4 ([#375](https://github.com/LiteSVM/litesvm/pull/375)).
- Use `wincode` for sysvar serialization ([#376](https://github.com/LiteSVM/litesvm/pull/376)).

### Fixed

- Only run the rent check on successful transactions, so a failed transaction keeps its original error instead of `InsufficientFundsForRent` ([#371](https://github.com/LiteSVM/litesvm/pull/371)).

## [0.13.1] - 2026-07-01

### Fixed

- Update the bundled mainnet feature set to match Solana mainnet-beta as of 2026-06-30 ([#367](https://github.com/LiteSVM/litesvm/pull/367)).
- Relax workspace and persistence dependency constraints for better compatibility ([#368](https://github.com/LiteSVM/litesvm/pull/368)).
- Loosen `solana-address` version constraint ([#363](https://github.com/LiteSVM/litesvm/pull/363)).

## [0.13.0] - 2026-06-19

### Added

- Add SBPF debugger support with GDB remote stub and trace filtering ([#354](https://github.com/LiteSVM/litesvm/pull/354)).
- Add a script to update mainnet features ([#357](https://github.com/LiteSVM/litesvm/pull/357)).

### Changed

- Bump to Agave 4.0 ([#322](https://github.com/LiteSVM/litesvm/pull/322)).
- Update mainnet feature set ([#353](https://github.com/LiteSVM/litesvm/pull/353)).
- Update SPL token to version 2022-11.0.0 ([#358](https://github.com/LiteSVM/litesvm/pull/358)).
- Allow pre-release version for node ([#356](https://github.com/LiteSVM/litesvm/pull/356)).

### Fixed

- Add missing mainnet features ([#355](https://github.com/LiteSVM/litesvm/pull/355)).
- Fix stake program panics and failures ([#346](https://github.com/LiteSVM/litesvm/pull/346)).
- Update outdated mainnet features date ([#339](https://github.com/LiteSVM/litesvm/pull/339)).

## [0.12.0] - 2026-05-13

### Added

- Add mainnet feature set support in `LiteSVM` ([#327](https://github.com/LiteSVM/litesvm/pull/327)).
- Add the `litesvm-persistence` crate for saving and loading LiteSVM state snapshots ([#319](https://github.com/LiteSVM/litesvm/pull/319)).
- Include the `p-token` feature ([#336](https://github.com/LiteSVM/litesvm/pull/336)).

### Changed

- Refresh LiteSVM documentation and README with additional usage information ([#328](https://github.com/LiteSVM/litesvm/pull/328)).

### Fixed

- Use the native loader id when adding builtins ([#334](https://github.com/LiteSVM/litesvm/pull/334)).
- Remove the config program from the default program set ([#331](https://github.com/LiteSVM/litesvm/pull/331)).

## [0.11.0] - 2026-03-30

### Added

- Add feature gate account support ([#308](https://github.com/LiteSVM/litesvm/pull/308)).
- Add custom syscall registration ([#309](https://github.com/LiteSVM/litesvm/pull/309)).

### Fixed

- Align rent checks and assertions with Solana behavior ([#304](https://github.com/LiteSVM/litesvm/pull/304)).
- Update `rent.exemption_threshold` based on feature gating ([#307](https://github.com/LiteSVM/litesvm/pull/307)).
- Load the `p-token` binary instead of `spl-token` when the feature gate is enabled ([#310](https://github.com/LiteSVM/litesvm/pull/310)).
- Treat upgradeable v3 programs without program data as `Closed` ([#311](https://github.com/LiteSVM/litesvm/pull/311)).
- Update transaction account lock limits based on the active feature set ([#312](https://github.com/LiteSVM/litesvm/pull/312)).

## [0.10.0] - 2026-02-26

### Added

- Add register trace disassembly dumps when `SBF_TRACE_DISASSEMBLE` is set ([#296](https://github.com/LiteSVM/litesvm/pull/296)).

### Changed

- Load register-tracing ELF bytes from accounts instead of walking directories ([#278](https://github.com/LiteSVM/litesvm/pull/278)).
- Sync dependencies with mainnet ([#294](https://github.com/LiteSVM/litesvm/pull/294)).
- Document the `SBF_TRACE_DISASSEMBLE` environment variable in docs ([#298](https://github.com/LiteSVM/litesvm/pull/298)).

### Fixed

- Fix CUs discrepancy ([#299](https://github.com/LiteSVM/litesvm/pull/299)).
- Avoid double-loading trusted default programs ([#295](https://github.com/LiteSVM/litesvm/pull/295)).
- Validate account locks when sanitizing transactions ([#293](https://github.com/LiteSVM/litesvm/pull/293)).
- Disable debugging for runtime v2 by default ([#292](https://github.com/LiteSVM/litesvm/pull/292)).
- Use `ComputeBudget::to_cost` in `InvokeContext` instead of defaults ([#288](https://github.com/LiteSVM/litesvm/pull/288)).

## [0.9.1] - 2026-01-15

### Changed

- Replace `solana-pubkey` dependency with `solana-address` ([#280](https://github.com/LiteSVM/litesvm/pull/280)).

## [0.9.0] - 2026-01-05

### Changed

- Bump Solana dependencies to v3.1 ([#246](https://github.com/LiteSVM/litesvm/pull/246)).
- Update `spl_token_2022` to version 10.0.0 ([#271](https://github.com/LiteSVM/litesvm/pull/271)).
- Use `AccountSharedData` instead of `Account` ([#254](https://github.com/LiteSVM/litesvm/pull/254)).

### Added

- Introduce invocation inspect callback feature for pre/post transaction callbacks ([#259](https://github.com/LiteSVM/litesvm/pull/259)).
- Add `register-tracing` feature for tracing transaction execution ([#261](https://github.com/LiteSVM/litesvm/pull/261)).
- Add `fee` field to `TransactionMetadata` ([#264](https://github.com/LiteSVM/litesvm/pull/264)).

### Fixed

- Charge priority fees to fee payer ([#264](https://github.com/LiteSVM/litesvm/pull/264)).
- Fix compute budget initialization by incorporating feature set checks ([#267](https://github.com/LiteSVM/litesvm/pull/267)).
- Respect reserved sysvar accounts during sanitization ([#255](https://github.com/LiteSVM/litesvm/pull/255)).
- Disable history check if sigverify is disabled ([#253](https://github.com/LiteSVM/litesvm/pull/253)).
- Restore `Send` and `Sync` traits on `LiteSVM` struct ([#266](https://github.com/LiteSVM/litesvm/pull/266)).

## [0.8.2] - 2025-11-19

### Fixed

- Fix dependencies so the workspace continues to build against Solana 3.0 patch releases
  ([#247](https://github.com/LiteSVM/litesvm/pull/247)).

## [0.8.1] - 2025-10-03

### Removed

- Remove vote-program dep ([#226](https://github.com/LiteSVM/litesvm/pull/226)).

## [0.8.0] - 2025-09-26

### Changed

- Update Solana dependencies to 3.0 ([#223](https://github.com/LiteSVM/litesvm/pull/223)).

### Removed

- Remove program-test benchmarks and related code ([#224](https://github.com/LiteSVM/litesvm/pull/224)).

### Added

- Add pubkey_signer test ([#222](https://github.com/LiteSVM/litesvm/pull/222)).

## [0.7.1] - 2025-09-17

### Fixed

- Fix zero lamport accounts set with `set_accounts` ([#218](https://github.com/LiteSVM/litesvm/pull/218)).

## [0.7.0] - 2025-08-27

### Added

- Allow access to the internal accounts db ([#205](https://github.com/LiteSVM/litesvm/pull/205)).
- Update token crate to support native mint functionality ([#200](https://github.com/LiteSVM/litesvm/pull/200)).
- Feature to use hashbrown crate instead of std::collections ([#203](https://github.com/LiteSVM/litesvm/pull/203)).

### Changed

- Update Solana crates to 2.3 ([#194](https://github.com/LiteSVM/litesvm/pull/194)).
- Refactor `add_program` methods to accept program_id as `impl Into<Pubkey>` for improved flexibility ([#183](https://github.com/LiteSVM/litesvm/pull/183)).
- Make `add_program` return an error if the program is invalid ([#187](https://github.com/LiteSVM/litesvm/pull/187)).

### Fixed

- Cleanup 0 lamport accounts ([#204](https://github.com/LiteSVM/litesvm/pull/204)).
- Fix the documentation for Node ([#191](https://github.com/LiteSVM/litesvm/pull/191)).

## [0.6.1] - 2025-03-31

### Fixed

- Remove needless clone ([#161](https://github.com/LiteSVM/litesvm/pull/161)).
- Disable runtime environment v1 debug features ([#162](https://github.com/LiteSVM/litesvm/pull/162)).
- Fix transaction history truncation ([#163](https://github.com/LiteSVM/litesvm/pull/163)).
- Constrain `solana-program-runtime` to >=2.2,<=2.2.4 ([#165](https://github.com/LiteSVM/litesvm/pull/165)).

## [0.6.0] - 2025-02-26

### Added

- Add `pretty_logs` method to `TransactionMetadata` ([#134](https://github.com/LiteSVM/litesvm/pull/134)).
- Add error logging when loading a program ([#141](https://github.com/LiteSVM/litesvm/pull/141)).

### Changed

- Upgrade Solana crates to 2.2.0 ([#138](https://github.com/LiteSVM/litesvm/pull/138)).
- Consolidate feature set management into a `with_feature_set` method and remove the `feature_set` param from `with_builtins` and `with_precompiles` ([#142](https://github.com/LiteSVM/litesvm/pull/142)).
- Update builtins and downgrade `spl-token-2022` to `v5.0.2` to match mainnet version ([#130](https://github.com/LiteSVM/litesvm/pull/130)).

## [0.5.0] - 2025-01-23

### Added

- Add PartialEq for some types ([#126](https://github.com/LiteSVM/litesvm/pull/126)).

### Changed

- Make the LiteSVM struct thread-safe ([#127](https://github.com/LiteSVM/litesvm/pull/127)).

### Fixed

- Fix Solana dependencies ([#119](https://github.com/LiteSVM/litesvm/pull/119)).

## [0.4.0] - 2024-12-30

### Changed

- Bump Solana crates to 2.1 ([#96](https://github.com/LiteSVM/litesvm/pull/96)).

### Added

- Add `LiteSVM::with_precompiles` ([#102](https://github.com/LiteSVM/litesvm/pull/102)).

### Fixed

- Fix account executable in the `add_builtin` method ([#110](https://github.com/LiteSVM/litesvm/pull/110)).

## [0.3.0] - 2024-10-12

### Added

- Make log_bytes_limit configurable ([#96](https://github.com/LiteSVM/litesvm/pull/96)).

### Changed

- Include `post_accounts` in `simulate_transaction` output ([#97](https://github.com/LiteSVM/litesvm/pull/97)).

## [0.2.1] - 2024-09-27

### Changed

- Change `owner` from Keypair to Pubkey in `create_ata` and `create_ata_idempotent` helpers ([#90](https://github.com/LiteSVM/litesvm/pull/90)).

## [0.2.0] - 2024-09-11

### Added

- Add helpers for token ([#73](https://github.com/LiteSVM/litesvm/pull/73)).
- Add helpers for bpf_loader ([#73](https://github.com/LiteSVM/litesvm/pull/73)).
- Add stake, config and vote programs ([#57](https://github.com/LiteSVM/litesvm/pull/57)).
- Implement blockhash and durable nonce checks ([#61](https://github.com/LiteSVM/litesvm/pull/61)).
- Add `error.rs` and new `LiteSVMError` type ([#62](https://github.com/LiteSVM/litesvm/pull/62)).
- Add more logging for users to make debugging errors easier ([#62](https://github.com/LiteSVM/litesvm/pull/62)).
- Add `inner_instructions` to `TransactionMetadata` ([#75](https://github.com/LiteSVM/litesvm/pull/75)).
- Add feature-flagged `serde` traits to `TransactionMetadata` ([#77](https://github.com/LiteSVM/litesvm/pull/77)).

### Changed

- Accept both legacy and versioned tx in `simulate_transaction` ([#58](https://github.com/LiteSVM/litesvm/pull/58)).
- Move `InvalidSysvarDataError` to `error.rs` ([#62](https://github.com/LiteSVM/litesvm/pull/62)).
- Change `set_account` to return `Result<(), LiteSVMError>` ([#62](https://github.com/LiteSVM/litesvm/pull/62)).
- Replace `&mut self` with `&self` in `simulate_transaction`. ([#64](https://github.com/LiteSVM/litesvm/pull/64)).
- Remove `set_compute_budget` as it duplicates `with_compute_budget`. ([#68](https://github.com/LiteSVM/litesvm/pull/68)).
- Remove `set_upgrade_authority` and `deploy_upgradeable_program` ([#69](https://github.com/LiteSVM/litesvm/pull/69)).
- Change `with_builtins` to take a feature_set argument `Option<FeatureSet>` ([#81](https://github.com/LiteSVM/litesvm/pull/81)).

## [0.1.0] - 2024-04-02

### Added

- Initial release.

[0.18.5]: https://github.com/LiteSVM/litesvm/compare/v0.18.4...v0.18.5
[0.18.4]: https://github.com/LiteSVM/litesvm/compare/v0.18.3...v0.18.4
[0.18.3]: https://github.com/LiteSVM/litesvm/compare/v0.18.2...v0.18.3
[0.18.2]: https://github.com/LiteSVM/litesvm/compare/v0.18.1...v0.18.2
[0.18.1]: https://github.com/LiteSVM/litesvm/compare/v0.18.0...v0.18.1
[0.18.0]: https://github.com/LiteSVM/litesvm/compare/v0.17.0...v0.18.0
[0.17.0]: https://github.com/LiteSVM/litesvm/compare/v0.16.0...v0.17.0
[0.16.0]: https://github.com/LiteSVM/litesvm/compare/v0.15.2...v0.16.0
[0.15.2]: https://github.com/LiteSVM/litesvm/compare/v0.15.1...v0.15.2
[0.15.1]: https://github.com/LiteSVM/litesvm/compare/v0.15.0...v0.15.1
[0.15.0]: https://github.com/LiteSVM/litesvm/compare/v0.14.0...v0.15.0
[0.14.0]: https://github.com/LiteSVM/litesvm/compare/v0.13.1...v0.14.0
[0.13.1]: https://github.com/LiteSVM/litesvm/compare/v0.13.0...v0.13.1
[0.13.0]: https://github.com/LiteSVM/litesvm/compare/v0.12.0...v0.13.0
[0.12.0]: https://github.com/LiteSVM/litesvm/compare/v0.11.0...v0.12.0
[0.11.0]: https://github.com/LiteSVM/litesvm/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/LiteSVM/litesvm/compare/v0.9.1...v0.10.0
[0.9.1]: https://github.com/LiteSVM/litesvm/compare/v0.9.0...v0.9.1
[0.9.0]: https://github.com/LiteSVM/litesvm/compare/v0.8.2...v0.9.0
[0.8.2]: https://github.com/LiteSVM/litesvm/compare/v0.8.1...v0.8.2
[0.8.1]: https://github.com/LiteSVM/litesvm/compare/v0.8.0...v0.8.1
[0.8.0]: https://github.com/LiteSVM/litesvm/compare/v0.7.1...v0.8.0
[0.7.1]: https://github.com/LiteSVM/litesvm/compare/v0.7.0...v0.7.1
[0.7.0]: https://github.com/LiteSVM/litesvm/compare/v0.6.1...v0.7.0
[0.6.1]: https://github.com/LiteSVM/litesvm/compare/v0.6.0...v0.6.1
[0.6.0]: https://github.com/LiteSVM/litesvm/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/LiteSVM/litesvm/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/LiteSVM/litesvm/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/LiteSVM/litesvm/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/LiteSVM/litesvm/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/LiteSVM/litesvm/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/LiteSVM/litesvm/releases/tag/v0.1.0
