import { redirect } from '@sveltejs/kit';
import { apiFetch } from '$lib/server/api';
import { failFrom } from '$lib/server/actions';
import { clearSession } from '$lib/server/session';
import type { Task } from '$lib/types';
import type { Actions, PageServerLoad } from './$types';

export const load: PageServerLoad = ({ locals }) => {
	if (!locals.user) redirect(303, '/login');
	redirect(303, locals.user.role === 'admin' ? '/admin' : '/my-tasks');
};

export const actions: Actions = {
	// Shared by the header dialog (every role). The API enforces admin-only.
	createTask: async ({ request, locals }) => {
		if (!locals.token) redirect(303, '/login');
		const fd = await request.formData();
		const description = String(fd.get('description') ?? '').trim();
		const res = await apiFetch<Task>('/tasks', {
			method: 'POST',
			token: locals.token,
			body: {
				title: String(fd.get('title') ?? '').trim(),
				description: description || undefined,
				priority: String(fd.get('priority') ?? 'medium')
			}
		});
		if (!res.ok) return failFrom(res);
		return { task: res.data };
	},
	logout: async ({ cookies }) => {
		clearSession(cookies);
		redirect(303, '/login');
	}
};

