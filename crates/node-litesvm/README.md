<div align="center">
    <img src="https://raw.githubusercontent.com/litesvm/litesvm/master/logo.jpeg" width="50%" height="50%">
</div>

---

# LiteSVM (NodeJS)

This is the NodeJS wrapper for [LiteSVM](https://github.com/LiteSVM/litesvm). It brings best-in-class Solana testing
to NodeJS, giving you a powerful, fast and ergonomic way to test Solana programs in TS/JS.

For a standard testing workflow, LiteSVM offers an experience superior to `solana-test-validator` (slow, unwieldy)
and `bankrun` (reasonably fast and powerful, but inherits a lot of warts from `solana-program-test`).

## Minimal example

This example just transfers lamports from Alice to Bob without loading
any programs of our own. It uses the [Node.js test runner](https://nodejs.org/api/test.html).

```ts
import { test } from "node:test";
import assert from "node:assert/strict";
import { FailedTransactionMetadata, LiteSVM } from "litesvm";
import { getTransferSolInstruction } from "@solana-program/system";
import {
	appendTransactionMessageInstruction,
	createTransactionMessage,
	generateKeyPairSigner,
	lamports,
	pipe,
	setTransactionMessageFeePayerSigner,
	setTransactionMessageLifetimeUsingBlockhash,
	signTransactionMessageWithSigners,
} from "@solana/kit";

test("it transfers SOL from one wallet to another", async () => {
	// Given a payer with 2 SOL and a recipient with 0 SOL.
	const svm = new LiteSVM();
	const payer = await generateKeyPairSigner();
	const recipient = await generateKeyPairSigner();
	svm.airdrop(payer.address, lamports(2_000_000_000n));

	// When we send 1 SOL from the payer to the recipient.
	const instruction = getTransferSolInstruction({
		source: payer,
		destination: recipient.address,
		amount: lamports(1_000_000_000n),
	});
	const transaction = await pipe(
		createTransactionMessage({ version: 0 }),
		(tx) => setTransactionMessageFeePayerSigner(payer, tx),
		(tx) => svm.setTransactionMessageLifetimeUsingLatestBlockhash(tx),
		(tx) => appendTransactionMessageInstruction(instruction, tx),
		(tx) => signTransactionMessageWithSigners(tx),
	);

	const result = svm.sendTransaction(transaction);
	if (result instanceof FailedTransactionMetadata) {
		throw new Error(`Transaction failed: ${result.err()}`);
	}

	// Then we expect the accounts to have the correct balances.
  const payerBalance = svm.getBalance(payer.address);

  assert.strictEqual(
		svm.getBalance(recipient.address),
    lamports(1_000_000_000n),
  );
  assert(payerBalance !== null);
  assert(payerBalance < lamports(1_000_000_000n));
});
```

Note: by default the `LiteSVM` instance includes some core programs such as
the System Program and SPL Token.

## Installation

```
yarn add litesvm
```

## Register tracing

The npm binaries include register tracing by default. To write traces for
coverage tools such as `sbpf-coverage`, set `SBF_TRACE_DIR` before running tests:

```sh
SBF_TRACE_DIR="$PWD/traces" yarn test
```

SBPF 0.27 records every instruction in memory even when `SBF_TRACE_DIR` is
unset. To avoid that overhead, build the addon from source with Rust and Yarn:

```sh
cd crates/node-litesvm
yarn install --immutable
yarn build --no-default-features
```

Use the locally built addon instead of the npm binary. This build warns once
if `SBF_TRACE_DIR` is set. Run `yarn build` to restore tracing.

## Contributing

Make sure you have Yarn and the Rust toolchain installed.

Then run `yarn` to install deps, run `yarn build` to build the binary and `yarn test` to run the tests.
