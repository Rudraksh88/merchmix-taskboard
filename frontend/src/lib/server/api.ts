import { API_BASE_URL } from '$app/env/private';
import type { ApiResult } from '$lib/types';

export interface ApiOptions {
	method?: 'GET' | 'POST' | 'PATCH';
	body?: unknown;
	token?: string | null;
}

/** The only place that talks to the Rust API. Never throws. */
export async function apiFetch<T>(path: string, opts: ApiOptions = {}): Promise<ApiResult<T>> {
	const base = API_BASE_URL;
	const headers: Record<string, string> = { Accept: 'application/json' };
	if (opts.body !== undefined) headers['Content-Type'] = 'application/json';
	if (opts.token) headers['Authorization'] = `Bearer ${opts.token}`;

	let res: Response;
	try {
		res = await fetch(base + path, {
			method: opts.method ?? 'GET',
			headers,
			body: opts.body !== undefined ? JSON.stringify(opts.body) : undefined
		});
	} catch {
		return {
			ok: false,
			status: 0,
			error: { code: 'network_error', message: 'Cannot reach the API. Is the backend running?' }
		};
	}

	let json: any = null;
	try {
		json = await res.json();
	} catch {
		/* empty or non-JSON body */
	}

	if (res.ok) return { ok: true, status: res.status, data: json as T };

	const err = json?.error;
	return {
		ok: false,
		status: res.status,
		error: {
			code: typeof err?.code === 'string' ? err.code : 'unknown_error',
			message: typeof err?.message === 'string' ? err.message : `Request failed (${res.status})`
		}
	};
}
