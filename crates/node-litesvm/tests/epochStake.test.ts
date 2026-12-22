import { LiteSVM } from "litesvm";
import assert from "node:assert/strict";
import { test } from "node:test";
import { generateAddress } from "./util";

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
