import { redirect } from '@sveltejs/kit';
import { apiFetch } from '$lib/server/api';
import { failFrom } from '$lib/server/actions';
import type { MyTasks, Task } from '$lib/types';
import type { Actions, PageServerLoad } from './$types';

export const load: PageServerLoad = ({ locals }) => {
	if (!locals.user) redirect(303, '/login');
	// Not awaited: streamed so the page can show skeletons.
	return { mine: apiFetch<MyTasks>('/tasks/view-my-tasks', { token: locals.token }) };
};

export const actions: Actions = {
	setStatus: async ({ request, locals }) => {
		if (!locals.token) redirect(303, '/login');
		const fd = await request.formData();
		const res = await apiFetch<Task>(`/tasks/${encodeURIComponent(String(fd.get('id')))}`, {
			method: 'PATCH',
			token: locals.token,
			body: { status: String(fd.get('status')) }
		});
		if (!res.ok) return failFrom(res);
		return { task: res.data };
	}
};
