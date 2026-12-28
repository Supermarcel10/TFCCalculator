import {GameVersions, RouteParams} from "@/types/gameversions";
import {Mineral, SmeltingOutput} from "@/types";


// Resolved (post-patch) shapes; on disk a version folder holds either
// these files in full or a patch.json against a previous version.
export interface OutputJSON {
	metals : SmeltingOutput[];
	alloys : SmeltingOutput[];
}

export interface MineralsJSON {
	[outputName: string]: Mineral[];
}

export interface IDataReaderService {
	getGameVersionsJSON() : Promise<GameVersions>;
	getOutputsJSON(params : RouteParams) : Promise<OutputJSON>;
	getMineralsJSON(params : RouteParams) : Promise<MineralsJSON>
}
