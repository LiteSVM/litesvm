---
prev: /
next: /api/
---
# Tutorial

## Deploying programs

Most of the time we want to do more than just mess around with token transfers - 
we want to test our own programs.

::: tip
If you want to pull a Solana program from mainnet or devnet, use the `solana program dump` command from the Solana CLI.
:::

To add a compiled program to our tests we can use the `addProgramFromFile` method.

Here's an example using a [simple program](https://github.com/solana-labs/solana-program-library/tree/bd216c8103cd8eb9f5f32e742973e7afb52f3b81/examples/rust/logging)
from the Solana Program Library that just does some logging:

<<< @/../tests/splLogging.test.ts

## Time travel

Many programs rely on the `Clock` sysvar: for example, a mint that doesn't become available until after
a certain time. With `litesvm` you can dynamically overwrite the `Clock` sysvar using `svm.setClock()`.
Here's an example using a program that panics if `clock.unix_timestamp` is greater than 100
(which is on January 1st 1970):

<<< @/../tests/clock.test.ts

See also: `svm.warpToSlot()`, which lets you jump to a future slot.

## Epoch stake

Programs can read the stake of a vote account, and the total stake of the
cluster, with the `sol_get_epoch_stake` syscall. Both are 0 by default.
Use `svm.setEpochStake()` to set one vote account's stake, or
`svm.setEpochStakes()` to replace them all. The total is kept up to date, and
a stake of 0 removes the vote account. Either method throws if the total would
overflow a u64. Read the values back with `svm.epochStake()` and
`svm.epochTotalStake()`:

```ts
svm.setEpochStake(voteAccount, 1_000n);
// Replaces every stake set so far, including voteAccount.
svm.setEpochStakes([
	{ voteAccount: voteA, stake: 1_000n },
	{ voteAccount: voteB, stake: 2_500n },
]);
svm.epochStake(voteB); // 2500n
svm.epochTotalStake(); // 3500n
```

## Writing arbitrary accounts

LiteSVM lets you write any account data you want, regardless of
whether the account state would even be possible.

Here's an example where we give an account a bunch of USDC,
even though we don't have the USDC mint keypair. This is
convenient for testing because it means we don't have to
work with fake USDC in our tests:

<<< @/../tests/usdcMint.test.ts

### Copying Accounts from a live environment

If you want to copy accounts from mainnet or devnet, you can use the `solana account` command in the Solana CLI to save account data to a file.

Or, if you want to pull live data every time you test, you can do this with a few lines of code. Here's a simple example that pulls account data from devnet
and passes it to LiteSVM:

<<< @/../no-ci-tests/copyAccounts.test.ts

## Snapshots

Setting up an environment (deploying programs, minting tokens, seeding accounts)
can dominate the runtime of a test suite. `toBytes` and `saveToFile` capture the
full state of a `LiteSVM` instance, including accounts, sysvars, the feature set
and the transaction history, and `fromBytes` and `loadFromFile` restore that
state into a fresh instance:

<<< @/../tests/snapshot.test.ts

Snapshots use the same format as the `litesvm-persistence` Rust crate, so a
file written from Rust can be loaded from JavaScript and vice versa.

## Other features

Other things you can do with `litesvm` include:

* Changing the max compute units and other compute budget behaviour using the `withComputeBudget` method.
* Disable transaction signature checking using `svm.withSigverify(false)`.
* Find previous transactions using the `getTransaction` method.

## When should I use `solana-test-validator`?

While `litesvm` is faster and more convenient, it is also less like a real RPC node.
So `solana-test-validator` is still useful when you need to call RPC methods that LiteSVM
doesn't support, or when you want to test something that depends on real-life validator behaviour
rather than just testing your program and client code.

In general though I would recommend using `litesvm` wherever possible, as it will make your life
much easier.

## Supported platforms

`litesvm` is supported on Linux x64 and MacOS targets. If you find a platform that is not supported
but which can run the `litesvm` Rust crate, please open an issue.
