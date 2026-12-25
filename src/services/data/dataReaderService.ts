import {GameVersions, RouteParams} from "@/types/gameversions";
import path from "path";
import {promises as fs} from "fs";
import {Mineral, SmeltingOutput} from "@/types";
import {DataServiceError} from "@/services/data/dataMapperService";
import {PatchResolutionError, ResolvedVersionData, resolveVersionData} from "@/services/data/patchResolver";


// Resolved (post-patch) shapes; on disk a version folder holds either
// these files in full or a patch.json against a previous version.
interface OutputJSON {
	metals : SmeltingOutput[];
	alloys : SmeltingOutput[];
}

interface MineralsJSON {
	[outputName: string]: Mineral[];
}

export interface IDataReaderService {
	getGameVersionsJSON() : Promise<GameVersions>;
	getOutputsJSON(params : RouteParams) : Promise<OutputJSON>;
	getMineralsJSON(params : RouteParams) : Promise<MineralsJSON>
}

export class DataReaderService implements IDataReaderService {
	private static readonly MAIN_PATH = path.join(process.cwd(), "src", "data");
	private static readonly READ_OPTIONS = "utf-8";

	private static readonly GAME_VERSIONS_FILE_NAME : string = "gameversions.json";

	// Resolved version data is immutable for the process lifetime; callers
	// receive a deep clone so they cannot mutate the cached copy.
	private static readonly resolvedCache = new Map<string, Promise<ResolvedVersionData<MineralsJSON, OutputJSON>>>();


	async getGameVersionsJSON() : Promise<GameVersions> {
		const filePath = path.join(
				DataReaderService.MAIN_PATH,
				DataReaderService.GAME_VERSIONS_FILE_NAME
		);

		return this.safeReadJSON<GameVersions>(
      filePath,
      "Game version data"
		);
	}

	async getOutputsJSON(params : RouteParams) : Promise<OutputJSON> {
		const resolved = await this.resolveVersionData(params);
		return DataReaderService.deepClone(resolved.outputs);
	}

	async getMineralsJSON(params : RouteParams) : Promise<MineralsJSON> {
		const resolved = await this.resolveVersionData(params);
		return DataReaderService.deepClone(resolved.minerals);
	}

	private resolveVersionData(params : RouteParams) : Promise<ResolvedVersionData<MineralsJSON, OutputJSON>> {
		const cacheKey = `${params.type}/${params.id}/${params.version}`;
		const cached = DataReaderService.resolvedCache.get(cacheKey);
		if (cached) {
			return cached;
		}

		const promise = resolveVersionData<MineralsJSON, OutputJSON>(
			(folder, fileName) => this.loadVersionFile(params, folder, fileName),
			params.version
		).catch(error => {
			DataReaderService.resolvedCache.delete(cacheKey);
			if (error instanceof PatchResolutionError) {
				throw new DataServiceError(
					500,
					`Failed to resolve version data for ${cacheKey}: ${error.message}`,
					error
				);
			}
			throw error;
		});
		DataReaderService.resolvedCache.set(cacheKey, promise);
		return promise;
	}

	private async loadVersionFile(params : RouteParams, folder : string, fileName : string) : Promise<unknown | null> {
		const filePath = path.join(
			DataReaderService.MAIN_PATH,
			params.type,
			params.id,
			folder,
			fileName
		);
		try {
			return await this.safeReadJSON<unknown>(
				filePath,
				`Version data file ${filePath}`
			);
		} catch (error) {
			if (error instanceof DataServiceError && error.status === 404) {
				return null;
			}
			throw error;
		}
	}

	private static deepClone<T>(value : T) : T {
		return JSON.parse(JSON.stringify(value)) as T;
	}

	private async safeReadJSON<T>(
			filePath : string,
			context : string,
	) : Promise<T> {
		try {
      return await fs.readFile(filePath, DataReaderService.READ_OPTIONS).then(JSON.parse);
		} catch (error) {
			// Not found FS error
			if (error && typeof error === "object" && "code" in error && error.code === "ENOENT") {
				throw new DataServiceError(
						404,
						`${context} not found`,
						error
				);
			}

			// JSON syntax
			if (error instanceof SyntaxError) {
				throw new DataServiceError(
						500,
						`Invalid JSON in ${context.toLowerCase()}`,
						error
				);
			}

			// Misc
			throw new DataServiceError(
					500,
					`Failed to read ${context.toLowerCase()}`,
					error
			);
		}
	}
}
