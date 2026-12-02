import type { ActionError } from './types';

const STATUS_TEXT: Record<number, string> = {
	400: 'Bad Request',
	401: 'Unauthorized',
	403: 'Forbidden',
	404: 'Not Found',
	409: 'Conflict',
	422: 'Unprocessable Entity',
	500: 'Internal Server Error',
	502: 'Bad Gateway'
};

/** "403 Forbidden — Only admins can create tasks" */
export function describeError(e: ActionError): string {
	const text = STATUS_TEXT[e.status];
	return text ? `${e.status} ${text} — ${e.message}` : e.message;
}

export const STATUS_LABEL = { todo: 'To do', in_progress: 'In progress', done: 'Done' } as const;
export const PRIORITY_LABEL = { low: 'Low', medium: 'Medium', high: 'High' } as const;
