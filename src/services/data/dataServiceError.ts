export class DataServiceError extends Error {
	constructor(
			public readonly status: number,
			message: string,
			public readonly originalError?: unknown
	) {
		super(message);
		this.name = 'DataServiceError';
	}
}
