import { afterEach, describe, expect, it, vi } from 'vitest';

vi.mock('$app/env/private', () => ({ API_BASE_URL: 'http://api.test' }));

import { apiFetch } from './api';

const json = (body: unknown, status = 200) =>
	new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } });

afterEach(() => vi.unstubAllGlobals());

describe('apiFetch', () => {
	it('returns data on success', async () => {
		const f = vi.fn().mockResolvedValue(json({ status: 'ok' }));
		vi.stubGlobal('fetch', f);
		const r = await apiFetch<{ status: string }>('/health');
		expect(r).toEqual({ ok: true, status: 200, data: { status: 'ok' } });
		expect(f.mock.calls[0][0]).toBe('http://api.test/health');
	});

	it('maps API error body to code + message + status', async () => {
		vi.stubGlobal(
			'fetch',
			vi
				.fn()
				.mockResolvedValue(
					json({ error: { code: 'forbidden', message: 'Only admins can create tasks' } }, 403)
				)
		);
		const r = await apiFetch('/tasks', { method: 'POST', body: { title: 'x' } });
		expect(r).toEqual({
			ok: false,
			status: 403,
			error: { code: 'forbidden', message: 'Only admins can create tasks' }
		});
	});

	it('returns a network_error result when fetch throws', async () => {
		vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new TypeError('fetch failed')));
		const r = await apiFetch('/health');
		expect(r.ok).toBe(false);
		if (!r.ok) {
			expect(r.status).toBe(0);
			expect(r.error.code).toBe('network_error');
		}
	});

	it('attaches the bearer token and JSON body', async () => {
		const f = vi.fn().mockResolvedValue(json({}));
		vi.stubGlobal('fetch', f);
		await apiFetch('/tasks', { method: 'POST', token: 'abc', body: { title: 't' } });
		const init = f.mock.calls[0][1];
		expect(init.headers.Authorization).toBe('Bearer abc');
		expect(init.headers['Content-Type']).toBe('application/json');
		expect(init.body).toBe('{"title":"t"}');
		expect(init.method).toBe('POST');
	});
});
