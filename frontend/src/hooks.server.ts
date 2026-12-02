import type { Handle } from '@sveltejs/kit/hooks';
import { apiFetch } from '$lib/server/api';
import { clearSession, getToken } from '$lib/server/session';
import type { User } from '$lib/types';

export const handle: Handle = async ({ event, resolve }) => {
	event.locals.user = null;
	event.locals.token = null;

	const token = getToken(event.cookies);
	if (token) {
		const me = await apiFetch<User>('/auth/me', { token });
		if (me.ok) {
			event.locals.user = me.data;
			event.locals.token = token;
		} else if (me.status === 401) {
			clearSession(event.cookies);
		}
	}
	return resolve(event);
};
