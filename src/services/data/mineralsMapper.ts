import {RouteParams} from "@/types/gameversions";
import {Mineral, SmeltingOutput, SmeltingOutputType} from "@/types";
import {DataServiceError} from "@/services/data/dataServiceError";
import {IDataReaderService} from "@/services/data/abstract/IDataReaderService";
import {capitaliseFirstLetterOfEachWord, replaceUnderscoreWithSpace} from "@/functions/utils";


export async function getMineralsForOutput(
		dataReaderService : IDataReaderService,
		params : RouteParams,
		output : SmeltingOutput,
		constants : Record<string, number>
) : Promise<Map<string, Mineral[]>> {
	const minerals = await dataReaderService.getMineralsJSON(params);
	const isAlloy = output.type == SmeltingOutputType.ALLOY;
	const combinedMinerals = new Map<string, Mineral[]>();
	const missingMinerals : string[] = [];

	// For metals, use the output name directly
	// For alloys, iterate through components
	const mineralNames = isAlloy
		? output.components.map(component => component.mineral.toLowerCase())
		: [output.name.toLowerCase()];

	// Collect missing minerals
	for (const mineralName of mineralNames) {
		const foundMinerals = minerals[mineralName];
		if (!foundMinerals) {
			missingMinerals.push(mineralName);
			continue;
		}

		// Supply produces mineral for FE compliance
		const mineralsWithProduces = foundMinerals.map(mineral => ({
			...mineral,
			produces : mineralName
		}));
		combinedMinerals.set(mineralName, mineralsWithProduces);
	}

	// Warn on missing minerals
	if (missingMinerals.length > 0) {
		const message = isAlloy
			? `No minerals found for alloy ${output.name} with missing components: ${missingMinerals.join(', ')}`
			: `No minerals found for metal ${output.name}`;

		console.warn(message);
	}

	// Add default minerals based on constants
	for (const mineralName of mineralNames) {
		const mineralDefaults = await getMineralDefaults(dataReaderService, params, mineralName);
		const defaultMinerals: Mineral[] = [];

		for (const defaultName of mineralDefaults) {
			const defaultYield = constants[defaultName];
			if (defaultYield !== undefined) {
				const name = replaceUnderscoreWithSpace(mineralName);

				defaultMinerals.push({
					name: capitaliseFirstLetterOfEachWord(`${name} ${defaultName}`),
					produces: mineralName,
					yield: defaultYield
				});
			}
		}

		// Add default minerals to existing minerals
		const existingMinerals = combinedMinerals.get(mineralName) || [];
		combinedMinerals.set(mineralName, [...existingMinerals, ...defaultMinerals]);
	}

	// Error on no minerals at all for component
	for (const mineral in missingMinerals) {
		if (combinedMinerals.get(mineral)?.length == 0) {
			const errorMessage = isAlloy
				? `No minerals found for alloy ${output.name} with missing components: ${missingMinerals.join(', ')}`
				: `No minerals found for metal ${output.name}`;

			throw new DataServiceError(404, errorMessage);
		}
	}

	return combinedMinerals;
}

async function getMineralDefaults(
		dataReaderService : IDataReaderService,
		params : RouteParams,
		mineralName : string
) : Promise<string[]> {
	const outputs = await dataReaderService.getOutputsJSON(params);

	// Check in metals
	const metal = outputs
			.metals
			?.find(m => m.name.toLowerCase() === mineralName.toLowerCase());
	if (metal?.default) {
		return metal.default;
	}

	// Check in alloys
	const alloy = outputs
			.alloys
			?.find(a => a.name.toLowerCase() === mineralName.toLowerCase());
	if (alloy?.default) {
		return alloy.default;
	}

	return [];
}
