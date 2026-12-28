import {RouteParams} from "@/types/gameversions";
import {Mineral, SmeltingComponent, SmeltingOutputType} from "@/types";


export interface AvailableOutput {
	name : string;
	type : SmeltingOutputType;
}

export type AvailableOutputsResponse = AvailableOutput[];

export interface OutputDataResponse {
	components : SmeltingComponent[];
	minerals : Map<string, Mineral[]>;
}

export interface IDataMapperService {
	getAvailableOutputs(params : RouteParams) : Promise<AvailableOutputsResponse>
	getOutputData(params : RouteParams, outputName : string) : Promise<OutputDataResponse>
}
