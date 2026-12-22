import addon = require("internal");
import * as litesvm from "litesvm";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { test } from "node:test";

// Use plain records to keep the compiler from inlining the values.
type Exports = Record<string, Record<string, unknown> | undefined>;
const root = litesvm as unknown as Exports;

test("enums map names to numbers and back at run time", () => {
	for (const [name, member, value] of [
		["InstructionErrorFieldless", "InvalidArgument", 1],
		["SlotHistoryCheck", "Found", 2],
		["TransactionErrorFieldless", "AlreadyProcessed", 6],
	] as const) {
		assert.strictEqual(root[name]?.[member], value, `${name}.${member}`);
		assert.strictEqual(root[name]?.[value], member, `${name}[${value}]`);
	}

	// The addon exports classes, which are functions, and enums, which are objects.
	for (const [name, members] of Object.entries(addon as unknown as Exports)) {
		if (typeof members !== "object") continue;
		for (const [key, value] of Object.entries(members)) {
			assert.strictEqual(String(members[`${value}`]), key, `${name}[${value}]`);
		}
	}
});

test("the addon loads in a program that extends Object.prototype", () => {
	const path = JSON.stringify(require.resolve("internal"));
	const program = `Object.prototype.helper = () => {}; require(${path});`;
	execFileSync(process.execPath, ["-e", program], { stdio: "pipe" });
});
