import { generateKeyPairSigner, lamports } from "@solana/kit";
import {
	InstructionErrorFieldless,
	TransactionErrorFieldless,
	TransactionErrorInstructionError,
} from "internal";
import { FailedTransactionMetadata, LiteSVM } from "litesvm";
import assert from "node:assert/strict";
import { test } from "node:test";
import {
	generateAddress,
	getGreetInstruction,
	getSignedTransaction,
	LAMPORTS_PER_SOL,
	setComputeUnitLimit,
	setHelloWorldAccount,
	setHelloWorldProgram,
} from "./util";

test("missing fee payer", async () => {
	const svm = new LiteSVM();
	const payer = await generateKeyPairSigner();
	const transaction = await getSignedTransaction(svm, payer, [
		{ data: new Uint8Array([0]), programAddress: await generateAddress() },
	]);
	const result = svm.sendTransaction(transaction);
	assert.ok(result instanceof FailedTransactionMetadata);
	assert.strictEqual(
		result.err(),
		TransactionErrorFieldless.InvalidAccountForFee,
	);
});

test("compute limit", async () => {
	// Given the following addresses and signers.
	const [payer, programAddress, greetedAddress] = await Promise.all([
		generateKeyPairSigner(),
		generateAddress(),
		generateAddress(),
	]);

	// And a LiteSVM client with a CU limit set to 10.
	const svm = new LiteSVM();
	svm.airdrop(payer.address, lamports(LAMPORTS_PER_SOL));
	setComputeUnitLimit(svm, 10n);
	setHelloWorldProgram(svm, programAddress);
	setHelloWorldAccount(svm, greetedAddress, programAddress);

	// When we send a greet instruction which uses more than 10 compute units.
	const transaction = await getSignedTransaction(svm, payer, [
		getGreetInstruction(greetedAddress, programAddress),
	]);
	const result = svm.sendTransaction(transaction);

	// Then we expect it to fail.
	assert.ok(result instanceof FailedTransactionMetadata);
	const error = result.err();
	assert.ok(error instanceof TransactionErrorInstructionError);
	assert.strictEqual(
		error.err(),
		InstructionErrorFieldless.ProgramFailedToComplete,
	);
});
