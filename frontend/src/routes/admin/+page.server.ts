import { redirect } from '@sveltejs/kit';
import { apiFetch } from '$lib/server/api';
import { failFrom } from '$lib/server/actions';
import type { Task, User } from '$lib/types';
import type { Actions, PageServerLoad } from './$types';

export const load: PageServerLoad = ({ locals }) => {
	if (!locals.user) redirect(303, '/login');
	if (locals.user.role !== 'admin') return { forbidden: true as const };
	const token = locals.token;
	// Not awaited: streamed so the page can show skeletons.
	return {
		forbidden: false as const,
		tasks: apiFetch<{ tasks: Task[] }>('/tasks', { token }),
		staff: apiFetch<{ users: User[] }>('/users?role=staff', { token })
	};
};

export const actions: Actions = {
	assign: async ({ request, locals }) => {
		if (!locals.token) redirect(303, '/login');
		const fd = await request.formData();
		const ids = fd.getAll('task_ids').map(String);
		const assignee = String(fd.get('assignee_email') ?? '');
		const res = await apiFetch<{ assignee: User; tasks: Task[] }>('/tasks/assign', {
			method: 'POST',
			token: locals.token,
			body: { task_ids: ids, assignee_email: assignee }
		});
		if (!res.ok) return failFrom(res);
		return { assigned: res.data.tasks.length, assignee: res.data.assignee.email };
	},
	unassign: async ({ request, locals }) => {
		if (!locals.token) redirect(303, '/login');
		const fd = await request.formData();
		const ids = fd.getAll('task_ids').map(String);
		const res = await apiFetch<{ tasks: Task[] }>('/tasks/unassign', {
			method: 'POST',
			token: locals.token,
			body: { task_ids: ids }
		});
		if (!res.ok) return failFrom(res);
		return { unassigned: res.data.tasks.length };
	}
};
