export type Role = 'admin' | 'staff';
export type TaskStatus = 'todo' | 'in_progress' | 'done';
export type TaskPriority = 'low' | 'medium' | 'high';

export interface User {
	id: string;
	full_name: string;
	email: string;
	role: Role;
	created_at: string;
	updated_at: string;
}

export interface Task {
	id: string;
	title: string;
	description: string | null;
	status: TaskStatus;
	priority: TaskPriority;
	created_by: string;
	assigned_to: string | null;
	created_at: string;
	updated_at: string;
}

export interface MyTasks {
	user: { email: string; role: Role };
	tasks: Task[];
	summary: { total_assigned_tasks: number };
	cache: { hit: boolean };
}

export interface ApiError {
	code: string;
	message: string;
}

export type ApiResult<T> =
	| { ok: true; status: number; data: T }
	| { ok: false; status: number; error: ApiError };

/** Error payload returned by form actions via `fail()`. */
export interface ActionError extends ApiError {
	status: number;
}

export const STATUSES: TaskStatus[] = ['todo', 'in_progress', 'done'];
export const PRIORITIES: TaskPriority[] = ['low', 'medium', 'high'];
