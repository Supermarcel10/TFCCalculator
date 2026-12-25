import {
	PatchResolutionError,
	VersionFileLoader,
	resolveVersionData
} from "@/services/data/patchResolver";
import {DataReaderService} from "@/services/data/dataReaderService";


type FileMap = Record<string, Record<string, unknown>>;

function loaderFor(files: FileMap): VersionFileLoader {
	return async (folder, fileName) => {
		const value = files[folder]?.[fileName];
		return value === undefined ? null : JSON.parse(JSON.stringify(value));
	};
}

const baseFiles: FileMap = {
	"v1": {
		"minerals.json": {
			tin: [
				{name: "Tiny Pile of Cassiterite Dust", yield: 32, uses: ["vessel", "crucible"]},
				{name: "Cassiterite Dust", yield: 288, uses: ["vessel", "crucible"]}
			]
		},
		"outputs.json": {
			metals: [{name: "tin"}],
			alloys: [{name: "invar", components: [{mineral: "nickel", min: 60, max: 70}, {mineral: "iron", min: 30, max: 40}]}]
		}
	},
	"v2": {
		"patch.json": {
			base: "v1",
			minerals: {
				tin: {upsert: [{name: "Cassiterite Dust", yield: 144}]}
			},
			outputs: {
				alloys: {upsert: [{name: "invar", components: [{mineral: "nickel", min: 30, max: 40}, {mineral: "iron", min: 60, max: 70}]}]}
			}
		}
	},
	"v3": {
		"patch.json": {
			base: "v2",
			minerals: {
				tin: {remove: ["Tiny Pile of Cassiterite Dust"]},
				electrum: {upsert: [{name: "Tiny Pile of Electrum Dust", yield: 16, uses: ["vessel", "crucible"]}]}
			},
			outputs: {
				alloys: {upsert: [{name: "electrum", components: [{mineral: "silver", min: 45, max: 55}, {mineral: "gold", min: 45, max: 55}]}]}
			}
		}
	}
};

describe("resolveVersionData", () => {
	it("returns a base version unchanged", async () => {
		const resolved = await resolveVersionData(loaderFor(baseFiles), "v1");

		expect(resolved.minerals).toEqual(baseFiles["v1"]["minerals.json"]);
		expect(resolved.outputs).toEqual(baseFiles["v1"]["outputs.json"]);
	});

	it("merges upsert fields and inherits the rest", async () => {
		const resolved = await resolveVersionData<Record<string, Array<Record<string, unknown>>>, never>(loaderFor(baseFiles), "v2");
		const tin = resolved.minerals["tin"];

		expect(tin).toHaveLength(2);
		expect(tin[1]).toEqual({name: "Cassiterite Dust", yield: 144, uses: ["vessel", "crucible"]});
	});

	it("applies removals and creates new groups", async () => {
		const resolved = await resolveVersionData<Record<string, Array<Record<string, unknown>>>, {alloys: Array<{name: string}>}>(loaderFor(baseFiles), "v3");

		expect(resolved.minerals["tin"]).toEqual([
			{name: "Cassiterite Dust", yield: 144, uses: ["vessel", "crucible"]}
		]);
		expect(resolved.minerals["electrum"]).toEqual([
			{name: "Tiny Pile of Electrum Dust", yield: 16, uses: ["vessel", "crucible"]}
		]);
		expect(resolved.outputs.alloys.map(a => a.name)).toContain("electrum");
	});

	it("reorders entries when order is given", async () => {
		const files: FileMap = {
			...baseFiles,
			"v4": {
				"patch.json": {
					base: "v2",
					minerals: {tin: {order: ["Cassiterite Dust", "Tiny Pile of Cassiterite Dust"]}}
				}
			}
		};
		const resolved = await resolveVersionData<Record<string, Array<{name: string}>>, never>(loaderFor(files), "v4");

		expect(resolved.minerals["tin"].map(m => m.name)).toEqual([
			"Cassiterite Dust",
			"Tiny Pile of Cassiterite Dust"
		]);
	});

	it("rejects a patch chain cycle", async () => {
		const files: FileMap = {
			"a": {"patch.json": {base: "b"}},
			"b": {"patch.json": {base: "a"}}
		};

		await expect(resolveVersionData(loaderFor(files), "a")).rejects.toBeInstanceOf(PatchResolutionError);
	});

	it("rejects a missing version folder", async () => {
		await expect(resolveVersionData(loaderFor(baseFiles), "missing")).rejects.toBeInstanceOf(PatchResolutionError);
	});

	it("rejects a patch without a base", async () => {
		const files: FileMap = {"a": {"patch.json": {minerals: {}}}};

		await expect(resolveVersionData(loaderFor(files), "a")).rejects.toBeInstanceOf(PatchResolutionError);
	});

	it("rejects an order that does not match the entries", async () => {
		const files: FileMap = {
			...baseFiles,
			"v4": {
				"patch.json": {
					base: "v1",
					minerals: {tin: {order: ["Cassiterite Dust"]}}
				}
			}
		};

		await expect(resolveVersionData(loaderFor(files), "v4")).rejects.toBeInstanceOf(PatchResolutionError);
	});
});

describe("DataReaderService with real patched data", () => {
	const reader = new DataReaderService();
	const params = (version: string) => ({type: "modpack", id: "terrafirmagreg", version});

	it("resolves cassiterite dust yields across the 0.7.19 patch", async () => {
		const before = await reader.getMineralsJSON(params("1.20.x_0.7.x"));
		const after = await reader.getMineralsJSON(params("1.20.x_0.7.19"));

		expect(before["tin"].find(m => m.name === "Cassiterite Dust")?.yield).toBe(288);
		expect(after["tin"].find(m => m.name === "Cassiterite Dust")?.yield).toBe(144);
	});

	it("resolves the newest patched version end to end", async () => {
		const minerals = await reader.getMineralsJSON(params("1.20.x_0.13.20+"));
		const outputs = await reader.getOutputsJSON(params("1.20.x_0.13.20+"));

		expect(minerals["iron"].some(m => m.name === "Raw Vanadium Magnetite")).toBe(true);
		expect(minerals["aluminium_silicate"].find(m => m.name === "Mica Dust")?.yield).toBe(57);
		expect(outputs.alloys.some(a => a.name === "electrum")).toBe(true);
	});
});
