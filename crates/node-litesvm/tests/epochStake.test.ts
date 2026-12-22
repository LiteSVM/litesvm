import { LiteSVM } from "litesvm";
import assert from "node:assert/strict";
import { test } from "node:test";
import { generateAddress } from "./util";

test("epochStake returns 0 for an unset vote account", async () => {
	const svm = new LiteSVM();
	const voteAccount = await generateAddress();
	assert.strictEqual(svm.epochStake(voteAccount), 0n);
});
