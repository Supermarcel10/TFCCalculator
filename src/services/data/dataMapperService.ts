import {RouteParams, VersionType} from "@/types/gameversions";
import {SmeltingOutput, SmeltingOutputType} from "@/types";
import {DataServiceError} from "@/services/data/dataServiceError";
import {IDataReaderService} from "@/services/data/abstract/IDataReaderService";
import {AvailableOutputsResponse, IDataMapperService, OutputDataResponse} from "@/services/data/abstract/IDataMapperService";
import {getMineralsForOutput} from "@/services/data/mineralsMapper";


export class DataMapperService implements IDataMapperService {
	private readonly dataReaderService : IDataReaderService;

	constructor(dataReaderService : IDataReaderService) {
		this.dataReaderService = dataReaderService;
	}

	async getAvailableOutputs(params : RouteParams) : Promise<AvailableOutputsResponse> {
		const rawData = await this.dataReaderService.getOutputsJSON(params);

		return [
			...rawData.metals
			          .filter(metal => metal.producible !== false)
			          .map(metal => ({
				          name : metal.name,
				          type : SmeltingOutputType.METAL
			          })),
			...rawData.alloys
			          .filter(alloy => alloy.producible !== false)
			          .map(alloy => ({
				          name : alloy.name,
				          type : SmeltingOutputType.ALLOY
			          }))
		];
	}

	async getOutputData(params: RouteParams, outputName: string): Promise<OutputDataResponse> {
		const rawOutputData = await this.dataReaderService.getOutputsJSON(params);

		const lowerOutputName = outputName.toLowerCase();
		const constants = await this.retrieveConstants(params);

		if (!constants) {
			throw new DataServiceError(
				404,
				`Failed to find constants for version!`
			);
		}

		// Try to find in metals
		const metal = rawOutputData.metals
			.filter(m => m.producible !== false)
			.find(m => m.name.toLowerCase() === lowerOutputName);
		if (metal) {
			const smeltingOutput: SmeltingOutput = {
				name: metal.name,
				components: [
					{
						mineral: metal.name,
						min: 100,
						max: 100
					}
				],
				producible: metal.producible ?? true,
				type: SmeltingOutputType.METAL,
				default: metal.default
			};

			return {
				components: smeltingOutput.components,
				minerals: await getMineralsForOutput(this.dataReaderService, params, smeltingOutput, constants)
			};
		}

		// Try to find in alloys
		const alloy = rawOutputData.alloys
			.filter(a => a.producible !== false)
			.find(a => a.name.toLowerCase() === lowerOutputName);
		if (alloy) {
			const smeltingOutput: SmeltingOutput = {
				name: alloy.name,
				components: alloy.components ?? [],
				producible: alloy.producible ?? true,
				type: SmeltingOutputType.ALLOY,
				default: alloy.default
			};

			return {
				components: smeltingOutput.components,
				minerals: await getMineralsForOutput(this.dataReaderService, params, smeltingOutput, constants)
			};
		}

		throw new DataServiceError(
			404,
			`Output ${outputName} not found!`
		);
	}

	private async retrieveConstants(
			params : RouteParams,
	) : Promise<Record<string, number> | null> {
		const rawGameVersionData = await this.dataReaderService.getGameVersionsJSON();

		const versionsSplit = params.version.split("_", 2);
		const versionType = params.type as VersionType;

		const resource = rawGameVersionData[versionType]
				.filter(r => r.supported)
				.filter(r => r.id == params.id)
				.filter(r => r.gameVersion == versionsSplit[0])
				.find(r => r.version == versionsSplit[1]);

		if (!resource?.constants) {
			return null;
		}

		return resource.constants;
	}
}
