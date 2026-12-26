import {
	Address,
	address,
	assertAccountExists,
	getAddressDecoder,
	getAddressEncoder,
	getProgramDerivedAddress,
} from "@solana/kit";
import { LiteSVM } from "litesvm";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { generateAddress } from "./util";

const UPGRADEABLE_LOADER = address(
	"BPFLoaderUpgradeab1e11111111111111111111111",
);

async function getUpgradeAuthority(
	svm: LiteSVM,
	programAddress: Address,
): Promise<Address | null> {
	const [programDataAddress] = await getProgramDerivedAddress({
		programAddress: UPGRADEABLE_LOADER,
		seeds: [getAddressEncoder().encode(programAddress)],
	});
	const programData = svm.getAccount(programDataAddress);
	assertAccountExists(programData);
	// Layout: u32 state, u64 slot, u8 option tag, 32 byte authority.
	return programData.data[12] === 1
		? getAddressDecoder().decode(programData.data, 13)
		: null;
}

test("add program with upgrade authority", async () => {
	// Given two program addresses and an upgrade authority.
	const [upgradeableProgram, immutableProgram, authority] = await Promise.all([
		generateAddress(),
		generateAddress(),
		generateAddress(),
	]);
	const programBytes = readFileSync("program_bytes/counter.so");
	const svm = new LiteSVM();

	// When we add one program with the authority and one without.
	svm.addProgramWithUpgradeAuthority(
		upgradeableProgram,
		programBytes,
		authority,
	);
	svm.addProgram(immutableProgram, programBytes);

	// Then only the first program has an upgrade authority.
	assert.strictEqual(
		await getUpgradeAuthority(svm, upgradeableProgram),
		authority,
	);
	assert.strictEqual(await getUpgradeAuthority(svm, immutableProgram), null);
});
