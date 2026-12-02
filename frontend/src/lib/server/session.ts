import type { Cookies } from '@sveltejs/kit';

const COOKIE = 'tb_session';

export function getToken(cookies: Cookies): string | null {
	return cookies.get(COOKIE) ?? null;
}

export function setSession(cookies: Cookies, token: string, expiresIn: number) {
	cookies.set(COOKIE, token, {
		path: '/',
		httpOnly: true,
		sameSite: 'lax',
		maxAge: expiresIn
	});
}

export function clearSession(cookies: Cookies) {
	cookies.delete(COOKIE, { path: '/' });
}
