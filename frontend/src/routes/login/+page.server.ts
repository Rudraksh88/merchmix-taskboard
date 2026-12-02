import { redirect } from '@sveltejs/kit';
import { apiFetch } from '$lib/server/api';
import { failFrom } from '$lib/server/actions';
import { setSession } from '$lib/server/session';
import type { User } from '$lib/types';
import type { Actions, PageServerLoad } from './$types';

export const load: PageServerLoad = ({ locals }) => {
	if (locals.user) redirect(303, locals.user.role === 'admin' ? '/admin' : '/my-tasks');
};

export const actions: Actions = {
	login: async ({ request }) => {
		const fd = await request.formData();
		const email = String(fd.get('email') ?? '').trim();
		const password = String(fd.get('password') ?? '');
		const res = await apiFetch<{ login_challenge_id: string; message: string }>('/auth/login', {
			method: 'POST',
			body: { email, password }
		});
		if (!res.ok) return failFrom(res);
		return { challengeId: res.data.login_challenge_id, email, message: res.data.message };
	},

	verify: async ({ request, cookies }) => {
		const fd = await request.formData();
		const res = await apiFetch<{ access_token: string; expires_in: number; user: User }>(
			'/auth/verify-2fa',
			{
				method: 'POST',
				body: {
					login_challenge_id: String(fd.get('challenge_id') ?? ''),
					code: String(fd.get('code') ?? '')
				}
			}
		);
		if (!res.ok) return failFrom(res);
		setSession(cookies, res.data.access_token, res.data.expires_in);
		redirect(303, res.data.user.role === 'admin' ? '/admin' : '/my-tasks');
	},

	mailbox: async ({ request }) => {
		const email = String((await request.formData()).get('email') ?? '').trim();
		const q = email ? `?email=${encodeURIComponent(email)}` : '';
		const res = await apiFetch<{ code: string; subject: string }>(`/dev/email-logs/latest${q}`);
		if (!res.ok) return failFrom(res);
		return { devCode: res.data.code, devSubject: res.data.subject };
	},

	seed: async () => {
		const res = await apiFetch<{ users: { email: string; created: boolean }[] }>('/seed/users', {
			method: 'POST'
		});
		if (!res.ok) return failFrom(res);
		return { seeded: res.data.users.map((u) => `${u.email}${u.created ? ' (created)' : ''}`) };
	}
};

