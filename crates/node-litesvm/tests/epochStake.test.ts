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
