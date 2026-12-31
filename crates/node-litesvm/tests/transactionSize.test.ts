import { getTransferSolInstruction } from "@solana-program/system";
import { AccountRole, generateKeyPairSigner, lamports } from "@solana/kit";
import {
	FailedTransactionMetadata,
	LiteSVM,
	TransactionErrorFieldless,
} from "litesvm";
import assert from "node:assert/strict";
import { test } from "node:test";
import {
	generateAddress,
	getSignedTransaction,
	LAMPORTS_PER_SOL,
} from "./util";

test("transaction size check", async () => {
	// Given a transfer padded with enough accounts to exceed 1232 bytes.
	const payer = await generateKeyPairSigner();
	const svm = new LiteSVM();
	svm.airdrop(payer.address, lamports(LAMPORTS_PER_SOL));
	const transfer = getTransferSolInstruction({
		source: payer,
		destination: await generateAddress(),
		amount: 1_000_000n,
	});
	const padding = await Promise.all(
		Array.from({ length: 40 }, async () => ({
			address: await generateAddress(),
			role: AccountRole.READONLY,
		})),
	);
	const transaction = await getSignedTransaction(svm, payer, [
		{ ...transfer, accounts: [...transfer.accounts, ...padding] },
	]);
	const simulationError = (client: LiteSVM) => {
		const result = client.simulateTransaction(transaction);
		return result instanceof FailedTransactionMetadata ? result.err() : null;
	};

	// Then it is accepted by default, and rejected once the check is enabled.
	assert.strictEqual(simulationError(svm), null);
	svm.withTransactionSizeCheck(true);
	assert.strictEqual(
		simulationError(svm),
		TransactionErrorFieldless.SanitizeFailure,
	);
	const sent = svm.sendTransaction(transaction);
	assert.ok(sent instanceof FailedTransactionMetadata);
	assert.strictEqual(sent.err(), TransactionErrorFieldless.SanitizeFailure);

	// And a restored snapshot keeps the check, which can then be disabled.
	const restored = LiteSVM.fromBytes(svm.toBytes());
	assert.strictEqual(
		simulationError(restored),
		TransactionErrorFieldless.SanitizeFailure,
	);
	restored.withTransactionSizeCheck(false);
	assert.strictEqual(simulationError(restored), null);
});
