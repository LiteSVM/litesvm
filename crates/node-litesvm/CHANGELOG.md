# LiteSVM (NodeJS) Changelog

## [1.7.0](https://github.com/LiteSVM/litesvm/compare/node-v1.6.6...node-v1.7.0) (2026-12-31)


### Features

* reject oversized transactions by default in Rust LiteSVM::new() ([#491](https://github.com/LiteSVM/litesvm/issues/491)) ([d50aa58](https://github.com/LiteSVM/litesvm/commit/d50aa5895dd1daa5f4b935221cf8b6c381f3ba2a))
* update to Agave 4.5.2 ([#486](https://github.com/LiteSVM/litesvm/issues/486)) ([0aea58d](https://github.com/LiteSVM/litesvm/commit/0aea58d7fc714d051f131ea20ebef63783a7a107))

## [1.6.6](https://github.com/LiteSVM/litesvm/compare/node-v1.6.5...node-v1.6.6) (2026-12-28)


### Bug Fixes

* call non-executable program accounts as Agave does ([#500](https://github.com/LiteSVM/litesvm/issues/500)) ([5bb2a83](https://github.com/LiteSVM/litesvm/commit/5bb2a83b27b913163609e61605c595d9d10e8e98))
* keep accounts unchanged when add_program fails ([#503](https://github.com/LiteSVM/litesvm/issues/503)) ([aa65f75](https://github.com/LiteSVM/litesvm/commit/aa65f75791ce65b0a542774bfdde796c2f9aedb2))
* make repeated airdrops succeed ([#501](https://github.com/LiteSVM/litesvm/issues/501)) ([0109b26](https://github.com/LiteSVM/litesvm/commit/0109b26b57f37fddccc867e3c8d0858048dbb082))
* **node:** make enum members available at run time ([#497](https://github.com/LiteSVM/litesvm/issues/497)) ([c714de4](https://github.com/LiteSVM/litesvm/commit/c714de464b1ca82593d10a8c57f0d7d93a686671))


### Performance

* make transaction history eviction amortized O(1) ([#504](https://github.com/LiteSVM/litesvm/issues/504)) ([0fde38c](https://github.com/LiteSVM/litesvm/commit/0fde38c6e4e73732c3479f17c3d9483181f5574f))

## [1.6.5] - 2026-12-22

### Changed

- Upgrade the Rust backend to LiteSVM 0.18.5, including the updated mainnet feature set as of 2026-12-13, which activates `disable_sbpf_v0_v1_v2_deployment` and raises the default slot to `479952000`. As on mainnet, transactions that use the upgradeable loader to deploy a program built for SBPF v0, v1 or v2, upgrade to one, or remove its upgrade authority now fail with `InvalidAccountData`. `addProgram` and `addProgramFromFile` still accept older programs ([#488](https://github.com/LiteSVM/litesvm/pull/488)).

### Fixed

- Keep the most recent transactions when `withTransactionHistory` lowers the history capacity. It used to keep the oldest ones, so a transaction just sent could be sent again instead of failing with `AlreadyProcessed` ([#485](https://github.com/LiteSVM/litesvm/pull/485)).

## [1.6.4] - 2026-12-10

### Changed

- Upgrade the Rust backend to LiteSVM 0.18.4, including the updated mainnet feature set as of 2026-12-09 (lowering default mainnet rent from 5080 to 2575 lamports per byte and raising the default slot to `479520000`; tests with hard-coded rent amounts should use `getRent().minimumBalance(...)`) ([#475](https://github.com/LiteSVM/litesvm/pull/475), [#478](https://github.com/LiteSVM/litesvm/pull/478), [#481](https://github.com/LiteSVM/litesvm/pull/481)).
- Align `engines.node` to `>= 20.18.0` (matching `@solana/kit`) and regenerate the N-API JS/TS bindings with `@napi-rs/cli` 3.11.1.

### Fixed

- Fail with `ProgramAccountNotFound` instead of `InvalidProgramForExecution` when a transaction calls a program that does not exist, matching Agave ([#477](https://github.com/LiteSVM/litesvm/pull/477)).
- Upgrade `@solana/kit` to `^8.6.0` (resolving the `ws` high-severity advisory by moving `ws` from `8.21.0` to `8.23.1`) and refresh vulnerable transitive development dependencies ([#479](https://github.com/LiteSVM/litesvm/pull/479)).
- Fail calls to a closed loader-v3 program with `InstructionErrorFieldless.UnsupportedProgramId` instead of continuing to execute or panicking, and treat programs whose programdata account is missing, not owned by loader-v3, or not `ProgramData` as closed in `setAccount` and snapshot restore ([#482](https://github.com/LiteSVM/litesvm/pull/482)).

## [1.6.3] - 2026-12-01

### Changed

- Upgrade the Rust backend to LiteSVM 0.18.3, including the updated mainnet feature set ([#471](https://github.com/LiteSVM/litesvm/pull/471)).

### Fixed

- Omit ANSI color codes from `prettyLogs()` when `NO_COLOR` is nonempty ([#470](https://github.com/LiteSVM/litesvm/pull/470)).
- Report native LiteSVM instance memory to V8 so garbage collection can reclaim unused instances sooner ([#444](https://github.com/LiteSVM/litesvm/pull/444)).
- Keep deactivated address lookup tables usable during their cooldown when `warpToSlot` advances the clock ([#463](https://github.com/LiteSVM/litesvm/pull/463)).
- Avoid a panic when an invoked program’s loader account is missing ([#468](https://github.com/LiteSVM/litesvm/pull/468)).
- Charge fees and record transactions that fail to load accounts after fee-payer validation ([#469](https://github.com/LiteSVM/litesvm/pull/469)). Failed durable nonce transactions advance the nonce ([#459](https://github.com/LiteSVM/litesvm/pull/459)), and failed transactions that drain the fee payer remove its account ([#460](https://github.com/LiteSVM/litesvm/pull/460)).
- Honor the configured transaction history capacity ([#441](https://github.com/LiteSVM/litesvm/pull/441)) and preserve unrelated entries when resending a transaction with signature verification disabled ([#472](https://github.com/LiteSVM/litesvm/pull/472)).

## [1.6.2] - 2026-11-04

### Changed

- Upgrade the Rust backend to LiteSVM 0.18.2, including refreshed Cargo dependencies.
- Bump Agave crates to 4.3.2 [(#449)](https://github.com/LiteSVM/litesvm/pull/449).
- Update the bundled mainnet feature set to match Solana mainnet-beta as of 2026-10-26 [(#445)](https://github.com/LiteSVM/litesvm/pull/445).
- Reduce unnecessary cloning and allocations in transaction execution and account handling [(#448)](https://github.com/LiteSVM/litesvm/pull/448).

### Fixed

- Constrain Agave dependencies to 4.3.x so fresh builds do not resolve incompatible 4.4 APIs [(#456)](https://github.com/LiteSVM/litesvm/pull/456).
- Use the latest blockhash in durable nonce instructions, preventing a nonce from advancing more than once per blockhash [(#443)](https://github.com/LiteSVM/litesvm/pull/443).
- Return `InvalidProgramForExecution` instead of panicking when a transaction calls a program deleted through `setAccount` [(#454)](https://github.com/LiteSVM/litesvm/pull/454).
- Evict a program from the program cache when `setAccount` replaces it with a non-executable account, preventing CPI from running the old program [(#454)](https://github.com/LiteSVM/litesvm/pull/454).
- Make the `StakeHistoryEntry` `activating` and `deactivating` setters write their own fields. Both used to overwrite `effective` and leave the field being set unchanged [(#438)](https://github.com/LiteSVM/litesvm/pull/438).

## [1.6.1] - 2026-10-19

### Changed

- Update the bundled mainnet feature set to match Solana mainnet-beta as of 2026-10-15 [(#435)](https://github.com/LiteSVM/litesvm/pull/435).

### Fixed

- Keep the sysvar cache unchanged when `setAccount` rejects invalid sysvar data, preventing a panic in the next transaction [(#436)](https://github.com/LiteSVM/litesvm/pull/436).

## [1.6.0] - 2026-10-09

### Changed

- Apply the active rent feature gates to the default `Rent` sysvar, yielding 5080 lamports per byte with the mainnet feature set [(#431)](https://github.com/LiteSVM/litesvm/pull/431).

### Fixed

- Count upgradeable (loader-v3) programdata toward the loaded accounts data size, so transactions with a tight `setTransactionMessageLoadedAccountsDataSizeLimit` can now fail with `MaxLoadedAccountsDataSizeExceeded` [(#428)](https://github.com/LiteSVM/litesvm/pull/428).

## [1.5.0] - 2026-09-28

### Added

- Add `toBytes`, `fromBytes`, `saveToFile` and `loadFromFile` to snapshot the full LiteSVM state and restore it into a new instance, backed by the `litesvm-persistence` crate [(#420)](https://github.com/LiteSVM/litesvm/pull/420).

### Changed

- Bump to Agave 4.3 [(#425)](https://github.com/LiteSVM/litesvm/pull/425).

## [1.4.1] - 2026-08-25

### Fixed

- Route version 1 transactions through the native bindings in `sendTransaction` and `simulateTransaction`. The runtime gained V1 transaction support in v1.4.0, but the JavaScript wrapper still rejected them with `Unsupported transaction version: 1`.

## [1.4.0] - 2026-08-24

### Changed

- Bump to Agave 4.2 and support V1 transactions [(#399)](https://github.com/LiteSVM/litesvm/pull/399).
- Bump `napi` to 3.12 [(#408)](https://github.com/LiteSVM/litesvm/pull/408).

### Removed

- Remove the `bigModularExponentiationBaseCost` and `bigModularExponentiationCostDivisor` compute budget accessors, which no longer exist upstream [(#399)](https://github.com/LiteSVM/litesvm/pull/399).

### Fixed

- Allow `setSlotHashes` to accept plain JavaScript objects [(#400)](https://github.com/LiteSVM/litesvm/pull/400).
- Build the published binaries with the `register-tracing` feature enabled by default, so setting `SBF_TRACE_DIR` now produces SBPF register traces instead of being silently ignored. Previously this only worked for Rust consumers who opted into the feature, leaving tools such as `sbpf-coverage` reporting 0% coverage for anyone driving LiteSVM from JavaScript [(#397)](https://github.com/LiteSVM/litesvm/pull/397).
- Clear x87 FPU state after transaction execution [(#398)](https://github.com/LiteSVM/litesvm/pull/398).

## [1.3.0] - 2026-07-13

### Added

- Add `LiteSVM.getProgramAccounts` to return all accounts owned by a given program, together with their addresses [(#370)](https://github.com/LiteSVM/litesvm/pull/370).
- Expose activation slots on active feature metadata in the Node bindings [(#378)](https://github.com/LiteSVM/litesvm/pull/378).

### Changed

- Bump to Agave 4.1 [(#373)](https://github.com/LiteSVM/litesvm/pull/373).
- Use `wincode` for sysvar serialization in the native bindings [(#376)](https://github.com/LiteSVM/litesvm/pull/376).

## [1.2.1] - 2026-07-01

### Fixed

- Align the native binding version checks with the litesvm `v0.13.1`.

## [1.2.0] - 2026-06-19

### Added

- Add `sbpf-debugger` feature exposing GDB remote stub and trace filtering [(#354)](https://github.com/LiteSVM/litesvm/pull/354).

### Changed

- Bump to Agave 4.0 [(#322)](https://github.com/LiteSVM/litesvm/pull/322).
- Update Solana JS dependencies (`@solana/kit`, `@solana-program/system`, `@solana-program/token`).

### Fixed

- Fix the balance null check in the minimal README example [(#348)](https://github.com/LiteSVM/litesvm/pull/348).

## [1.1.0] - 2026-05-20

### Changed

- Refresh the Node wrapper documentation and README [(#328)](https://github.com/LiteSVM/litesvm/pull/328).

### Fixed

- Replace an `unwrap` with proper error handling for owner addresses [(#323)](https://github.com/LiteSVM/litesvm/pull/323).

## [1.0.0] - 2026-03-30

### Changed

- Make `node-litesvm` compatible with the JS Client Kit [(#258)](https://github.com/LiteSVM/litesvm/pull/258)
- Update Node package dependencies [(#313)](https://github.com/LiteSVM/litesvm/pull/313)

## [0.6.0] - 2026-03-02

### Added

- Add `FeatureSet` activate/deactivate helpers to Node bindings [(#289)](https://github.com/LiteSVM/litesvm/pull/289)
- Add `addProgramWithLoader` method to `node-litesvm`

## [0.5.0] - 2026-01-16

### Added

- Add `withNativeMints` in `node-litesvm` [(#252)](https://github.com/LiteSVM/litesvm/pull/252)

### Changed

- Bump Solana dependencies to v3.1 [(#246)](https://github.com/LiteSVM/litesvm/pull/246)
- Register tracing support on top of Solana 3.1 [(#261)](https://github.com/LiteSVM/litesvm/pull/261)
- Replace `solana-pubkey` with `solana-address` [(#280)](https://github.com/LiteSVM/litesvm/pull/280)

## [0.4.0] - 2025-11-29

### Added

- Add aarch64-unknown-linux-gnu as a node-litesvm target [(#251)](https://github.com/LiteSVM/litesvm/pull/251)

### Changed

- Update Solana dependencies to 3.0 [(#223)](https://github.com/LiteSVM/litesvm/pull/223)
- Put precompiles behind feature flag [(#232)](https://github.com/LiteSVM/litesvm/pull/232)

### Fixed

- Fix dependencies [(#247)](https://github.com/LiteSVM/litesvm/pull/247)

## [0.3.3] - 2025-08-31

### Fixed

- Release fixes

## [0.3.2] - 2025-08-31

### Fixed

- Fix yarn js build command [(#210)](https://github.com/LiteSVM/litesvm/pull/210)

## [0.3.1] - 2025-08-28

### Fixed

- Fix npm release [(#209)](https://github.com/LiteSVM/litesvm/pull/209)

## [0.3.0] - 2025-08-28

### Added

- Add `prettyLogs` to node TransactionMetadata [(#147)](https://github.com/LiteSVM/litesvm/pull/147)

### Changed

- Update Solana to 2.3 [(#194)](https://github.com/LiteSVM/litesvm/pull/194)
- Refactor function signatures for node-litesvm
- Consolidate feature set management [(#142)](https://github.com/LiteSVM/litesvm/pull/142)
- Bump JS dependencies [(#184)](https://github.com/LiteSVM/litesvm/pull/184)
- Refactor `add_program` methods to accept program_id as `impl Into<Pubkey>` for improved flexibility [(#183)](https://github.com/LiteSVM/litesvm/pull/183)
- Make `add_program` return an error if the program is invalid [(#187)](https://github.com/LiteSVM/litesvm/pull/187)
- Update dependencies [(#182)](https://github.com/LiteSVM/litesvm/pull/182)

### Fixed

- Fix the documentation for Node [(#191)](https://github.com/LiteSVM/litesvm/pull/191)

## [0.2.0] - 2025-02-20

### Changed

- Upgraded Solana deps to 2.2 [(#138)](https://github.com/LiteSVM/litesvm/pull/138)

### Added

- Added missing functionality to `EpochSchedule` [(#123)](https://github.com/LiteSVM/litesvm/pull/123)

### Fixed

- Fixed skipping sigverify [(#135)](https://github.com/LiteSVM/litesvm/pull/135)

## [0.1.0] - 2025-01-21

First release!
