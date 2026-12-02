import { fail } from '@sveltejs/kit';
import type { ApiResult } from '$lib/types';

/** Turn a failed ApiResult into a SvelteKit `fail()` carrying status + code + message. */
export function failFrom(res: Extract<ApiResult<unknown>, { ok: false }>) {
	const status = res.status >= 400 && res.status <= 599 ? res.status : 502;
	return fail(status, { error: { ...res.error, status: res.status || 502 } });
}
