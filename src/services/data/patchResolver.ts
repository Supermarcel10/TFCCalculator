/**
 * Resolves versioned game data stored as a full base dataset plus
 * per-version patches (see docs/data-versions.md).
 *
 * A version folder either holds full `minerals.json`/`outputs.json`
 * files (a chain base) or a single `patch.json` whose `base` points at
 * the previous version folder. Patches apply removals first, then
 * merge-upserts keyed by entry `name` (fields present in the upsert
 * replace, absent fields are inherited, arrays replace wholesale),
 * then an optional explicit `order` reorders the entries.
 */

export interface EntryPatch {
	upsert?: Array<Record<string, unknown>>;
	remove?: string[];
	order?: string[];
}

export interface VersionPatchOutputs {
	metals?: EntryPatch;
	alloys?: EntryPatch;
}

export interface VersionPatch {
	base: string;
	minerals?: Record<string, EntryPatch>;
	outputs?: VersionPatchOutputs;
}

export interface ResolvedVersionData<Minerals, Outputs> {
	minerals: Minerals;
	outputs: Outputs;
}

/** Loads one JSON file for a version folder; resolves to null when absent. */
export type VersionFileLoader = (folder: string, fileName: string) => Promise<unknown | null>;

export class PatchResolutionError extends Error {
	constructor(message: string) {
		super(message);
		this.name = "PatchResolutionError";
	}
}

function deepClone<T>(value: T): T {
	return JSON.parse(JSON.stringify(value)) as T;
}

function applyEntryPatch<T extends {name: string}>(entries: T[], patch: EntryPatch, context: string): T[] {
	const removals = new Set(patch.remove ?? []);
	let result = entries.filter(entry => !removals.has(entry.name));

	for (const upsert of patch.upsert ?? []) {
		const name = upsert["name"];
		if (typeof name !== "string") {
			throw new PatchResolutionError(`Upsert in ${context} is missing a string 'name'`);
		}
		const index = result.findIndex(entry => entry.name === name);
		if (index >= 0) {
			result[index] = {...result[index], ...upsert} as T;
		} else {
			result.push(upsert as T);
		}
	}

	if (patch.order) {
		const byName = new Map(result.map(entry => [entry.name, entry]));
		const listed = new Set(patch.order);
		if (byName.size !== listed.size || [...byName.keys()].some(name => !listed.has(name))) {
			throw new PatchResolutionError(
				`Order in ${context} does not match the patched entries`
			);
		}
		result = patch.order.map(name => byName.get(name) as T);
	}

	return result;
}

export type MineralsData = Record<string, Array<{name: string}>>;
export interface OutputsData {
	metals: Array<{name: string}>;
	alloys: Array<{name: string}>;
}

export function applyMineralsPatch(
	minerals: MineralsData,
	patch: Record<string, EntryPatch> | undefined,
	context: string
): MineralsData {
	if (!patch) {
		return minerals;
	}
	const result = deepClone(minerals);
	for (const [outputName, section] of Object.entries(patch)) {
		const patched = applyEntryPatch(result[outputName] ?? [], section, `${context} minerals.${outputName}`);
		if (patched.length > 0) {
			result[outputName] = patched;
		} else {
			delete result[outputName];
		}
	}
	return result;
}

export function applyOutputsPatch(
	outputs: OutputsData,
	patch: VersionPatchOutputs | undefined,
	context: string
): OutputsData {
	if (!patch) {
		return outputs;
	}
	const result = deepClone(outputs);
	if (patch.metals) {
		result.metals = applyEntryPatch(result.metals ?? [], patch.metals, `${context} outputs.metals`);
	}
	if (patch.alloys) {
		result.alloys = applyEntryPatch(result.alloys ?? [], patch.alloys, `${context} outputs.alloys`);
	}
	return result;
}

function parsePatch(raw: unknown, folder: string): VersionPatch {
	if (typeof raw !== "object" || raw === null || !("base" in raw) || typeof raw.base !== "string" || raw.base === "") {
		throw new PatchResolutionError(`Invalid patch.json in '${folder}': missing string 'base'`);
	}
	return raw as VersionPatch;
}

export async function resolveVersionData<Minerals, Outputs>(
	loadFile: VersionFileLoader,
	folder: string
): Promise<ResolvedVersionData<Minerals, Outputs>> {
	const seen = new Set<string>();

	async function resolve(currentFolder: string): Promise<ResolvedVersionData<Minerals, Outputs>> {
		if (seen.has(currentFolder)) {
			throw new PatchResolutionError(`Cycle detected in version patch chain at '${currentFolder}'`);
		}
		seen.add(currentFolder);

		const patchRaw = await loadFile(currentFolder, "patch.json");
		if (patchRaw !== null && patchRaw !== undefined) {
			const patch = parsePatch(patchRaw, currentFolder);
			const base = await resolve(patch.base);
			return {
				minerals: applyMineralsPatch(base.minerals as MineralsData, patch.minerals, currentFolder) as Minerals,
				outputs: applyOutputsPatch(base.outputs as OutputsData, patch.outputs, currentFolder) as Outputs
			};
		}

		const minerals = await loadFile(currentFolder, "minerals.json");
		const outputs = await loadFile(currentFolder, "outputs.json");
		if (minerals === null || minerals === undefined || outputs === null || outputs === undefined) {
			throw new PatchResolutionError(
				`No patch.json or complete data files found for version folder '${currentFolder}'`
			);
		}
		return {minerals: minerals as Minerals, outputs: outputs as Outputs};
	}

	return resolve(folder);
}
