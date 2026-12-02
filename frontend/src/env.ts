import { defineEnvVars } from '@sveltejs/kit/env';

export const variables = defineEnvVars({
	API_BASE_URL: {
		schema: (value) => (value ? value.replace(/\/+$/, '') : 'http://localhost:8080')
	}
});
