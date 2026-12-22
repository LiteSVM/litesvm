import {
	Address,
	generateKeyPairSigner,
	getAddressCodec,
	getU64Encoder,
	lamports,
} from "@solana/kit";
import {
	FailedTransactionMetadata,
	LiteSVM,
	TransactionMetadata,
} from "litesvm";
import assert from "node:assert/strict";
import { test } from "node:test";
import {
	generateAddress,
	getSignedTransaction,
	LAMPORTS_PER_SOL,
} from "./util";

test("epochStake returns 0 for an unset vote account", async () => {
	const svm = new LiteSVM();
	const voteAccount = await generateAddress();
	assert.strictEqual(svm.epochStake(voteAccount), 0n);
});

test("setEpochStake sets, overwrites and removes a stake", async () => {
	const svm = new LiteSVM();
	const voteAccount = await generateAddress();
	svm.setEpochStake(voteAccount, 500n);
	assert.strictEqual(svm.epochStake(voteAccount), 500n);
	svm.setEpochStake(voteAccount, 200n);
	assert.strictEqual(svm.epochStake(voteAccount), 200n);
	svm.setEpochStake(voteAccount, 0n);
	assert.strictEqual(svm.epochStake(voteAccount), 0n);
});

test("setEpochStake throws when the total stake overflows", async () => {
	const svm = new LiteSVM();
	const [first, second] = await Promise.all([
		generateAddress(),
		generateAddress(),
	]);
	svm.setEpochStake(first, 2n ** 64n - 1n);
	assert.throws(
		() => svm.setEpochStake(second, 1n),
		/Failed to set epoch stake: Epoch stake arithmetic overflow/,
	);
	assert.strictEqual(svm.epochStake(second), 0n);
});

test("setEpochStakes replaces stakes, keeps the last duplicate and drops zeros", async () => {
	const svm = new LiteSVM();
	const [old, a, b] = await Promise.all([
		generateAddress(),
		generateAddress(),
		generateAddress(),
	]);
	svm.setEpochStake(old, 100n);
	svm.setEpochStakes([
		{ voteAccount: a, stake: 1n },
		{ voteAccount: a, stake: 7n },
		{ voteAccount: b, stake: 5n },
		{ voteAccount: b, stake: 0n },
	]);
	assert.strictEqual(svm.epochStake(old), 0n);
	assert.strictEqual(svm.epochStake(a), 7n);
	assert.strictEqual(svm.epochStake(b), 0n);
});

test("setEpochStakes throws on overflow and keeps the previous stakes", async () => {
	const svm = new LiteSVM();
	const [a, b] = await Promise.all([generateAddress(), generateAddress()]);
	svm.setEpochStake(a, 3n);
	assert.throws(
		() =>
			svm.setEpochStakes([
				{ voteAccount: a, stake: 2n ** 64n - 1n },
				{ voteAccount: b, stake: 1n },
			]),
		/Failed to set epoch stakes: Epoch stake arithmetic overflow/,
	);
	assert.strictEqual(svm.epochStake(a), 3n);
	assert.strictEqual(svm.epochStake(b), 0n);
});

test("a program reads the stakes through sol_get_epoch_stake", async () => {
	const [payer, programAddress, a, b] = await Promise.all([
		generateKeyPairSigner(),
		generateAddress(),
		generateAddress(),
		generateAddress(),
	]);
	const svm = new LiteSVM();
	svm.airdrop(payer.address, lamports(LAMPORTS_PER_SOL));
	svm.addProgramFromFile(
		programAddress,
		"program_bytes/test_program_epoch_stake.so",
	);
	svm.setEpochStakes([
		{ voteAccount: a, stake: 1_000n },
		{ voteAccount: b, stake: 2_500n },
	]);
	// The program asserts the vote and total stakes passed in its data.
	const expect = (voteStake: bigint, totalStake: bigint) =>
		getSignedTransaction(svm, payer, [
			{
				programAddress,
				data: new Uint8Array([
					...getAddressCodec().encode(a),
					...getU64Encoder().encode(voteStake),
					...getU64Encoder().encode(totalStake),
				]),
			},
		]);
	const ok = svm.sendTransaction(await expect(1_000n, 3_500n));
	assert.ok(ok instanceof TransactionMetadata);
	const wrongVote = svm.sendTransaction(await expect(999n, 3_500n));
	assert.ok(wrongVote instanceof FailedTransactionMetadata);
	const wrongTotal = svm.sendTransaction(await expect(1_000n, 3_499n));
	assert.ok(wrongTotal instanceof FailedTransactionMetadata);
});

test("epochTotalStake is 0 on a fresh VM", () => {
	const svm = new LiteSVM();
	assert.strictEqual(svm.epochTotalStake(), 0n);
});

test("epochTotalStake follows setEpochStake and overwrites", async () => {
	const svm = new LiteSVM();
	const [a, b] = await Promise.all([generateAddress(), generateAddress()]);
	svm.setEpochStake(a, 1_000n);
	svm.setEpochStake(b, 2_500n);
	assert.strictEqual(svm.epochTotalStake(), 3_500n);
	svm.setEpochStake(a, 250n);
	assert.strictEqual(svm.epochTotalStake(), 2_750n);
});

test("setting a stake to zero removes it from the total", async () => {
	const svm = new LiteSVM();
	const [a, b] = await Promise.all([generateAddress(), generateAddress()]);
	svm.setEpochStake(a, 1_000n);
	svm.setEpochStake(b, 2_000n);
	svm.setEpochStake(a, 0n);
	assert.strictEqual(svm.epochStake(a), 0n);
	assert.strictEqual(svm.epochStake(b), 2_000n);
	assert.strictEqual(svm.epochTotalStake(), 2_000n);
});

test("setEpochStakes replaces the total with the new sum", async () => {
	const svm = new LiteSVM();
	const [old, a, b] = await Promise.all([
		generateAddress(),
		generateAddress(),
		generateAddress(),
	]);
	svm.setEpochStake(old, 9_000n);
	svm.setEpochStakes([
		{ voteAccount: a, stake: 100n },
		{ voteAccount: b, stake: 250n },
	]);
	assert.strictEqual(svm.epochStake(old), 0n);
	assert.strictEqual(svm.epochTotalStake(), 350n);
});

test("a max u64 stake works, one more lamport on another account throws", async () => {
	const svm = new LiteSVM();
	const [a, b] = await Promise.all([generateAddress(), generateAddress()]);
	const max = 2n ** 64n - 1n;
	svm.setEpochStake(a, max);
	assert.strictEqual(svm.epochStake(a), max);
	assert.strictEqual(svm.epochTotalStake(), max);
	assert.throws(
		() => svm.setEpochStake(b, 1n),
		/Epoch stake arithmetic overflow/,
	);
	assert.strictEqual(svm.epochTotalStake(), max);
});

test("epoch stakes round trip near the u64 limit without precision loss", async () => {
	const svm = new LiteSVM();
	const voteAccount = await generateAddress();
	for (const stake of [2n ** 53n + 1n, 2n ** 64n - 2n, 2n ** 64n - 1n]) {
		svm.setEpochStake(voteAccount, stake);
		assert.strictEqual(svm.epochStake(voteAccount), stake);
		assert.strictEqual(svm.epochTotalStake(), stake);
	}
});

test("invalid epoch stake input throws the same errors as other methods", async () => {
	const svm = new LiteSVM();
	const voteAccount = await generateAddress();
	const badAddress = "not-an-address" as Address;
	assert.throws(
		() => svm.epochStake(badAddress),
		/Expected base58-encoded address/,
	);
	assert.throws(
		() => svm.setEpochStake(badAddress, 1n),
		/Expected base58-encoded address/,
	);
	assert.throws(
		() => svm.setEpochStake(voteAccount, -1n),
		/Cannot convert negative bigint to u64/,
	);
	assert.throws(
		() => svm.setEpochStake(voteAccount, 2n ** 64n),
		/Bigint too large for u64/,
	);
	assert.throws(
		() => svm.setEpochStakes([{ voteAccount, stake: -1n }]),
		/Cannot convert negative bigint to u64/,
	);
});

test("epochStake returns exactly what was set for each vote account", async () => {
	const svm = new LiteSVM();
	const [a, b, c, unset] = await Promise.all([
		generateAddress(),
		generateAddress(),
		generateAddress(),
		generateAddress(),
	]);
	svm.setEpochStakes([
		{ voteAccount: a, stake: 11n },
		{ voteAccount: b, stake: 22n },
	]);
	svm.setEpochStake(c, 33n);
	assert.deepStrictEqual(
		[a, b, c, unset].map((v) => svm.epochStake(v)),
		[11n, 22n, 33n, 0n],
	);
	assert.strictEqual(svm.epochTotalStake(), 66n);
});
