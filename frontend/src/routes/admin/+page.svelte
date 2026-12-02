<script lang="ts">
	import { enhance } from '$app/forms';
	import { toast } from 'svelte-sonner';
	import Loader2Icon from '@lucide/svelte/icons/loader-2';
	import CircleAlertIcon from '@lucide/svelte/icons/circle-alert';
	import ShieldAlertIcon from '@lucide/svelte/icons/shield-alert';
	import { Button } from '$lib/components/ui/button';
	import * as Alert from '$lib/components/ui/alert';
	import * as Select from '$lib/components/ui/select';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import EmptyState from '$lib/components/EmptyState.svelte';
	import TaskTable from '$lib/components/TaskTable.svelte';
	import { describeError } from '$lib/format';
	import type { ActionError } from '$lib/types';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	let selected = $state<string[]>([]);
	let assignee = $state('');
	let pending = $state<'assign' | 'unassign' | null>(null);
	let error = $state<string | null>(null);
</script>

<svelte:head><title>Admin · TaskBoard</title></svelte:head>

{#if data.forbidden}
	<Alert.Root variant="destructive">
		<ShieldAlertIcon />
		<Alert.Title>403 Forbidden</Alert.Title>
		<Alert.Description>This page is for admins only. Your account is staff.</Alert.Description>
	</Alert.Root>
{:else}
	<div class="grid gap-4">
		<h1 class="text-2xl font-semibold">All tasks</h1>

		{#await Promise.all([data.tasks, data.staff])}
			<div class="grid gap-2" aria-label="Loading tasks">
				<Skeleton class="h-9 w-full" />
				{#each Array(4) as _, i (i)}<Skeleton class="h-12 w-full" />{/each}
			</div>
		{:then [tasksRes, staffRes]}
			{#if !tasksRes.ok}
				<Alert.Root variant="destructive">
					<CircleAlertIcon />
					<Alert.Title>Could not load tasks</Alert.Title>
					<Alert.Description>{describeError({ ...tasksRes.error, status: tasksRes.status })}</Alert.Description>
				</Alert.Root>
			{:else}
				{@const staff = staffRes.ok ? staffRes.data.users : []}
				<form
					method="POST"
					action="?/assign"
					class="flex flex-wrap items-center gap-2"
					use:enhance={({ submitter }) => {
						pending = submitter?.hasAttribute('formaction') ? 'unassign' : 'assign';
						error = null;
						return async ({ result, update }) => {
							pending = null;
							if (result.type === 'failure') {
								error = describeError((result.data as { error: ActionError }).error);
								return;
							}
							if (result.type === 'success') {
								const d = result.data as { assigned?: number; assignee?: string; unassigned?: number };
								toast.success(
									d.unassigned !== undefined
										? `Unassigned ${d.unassigned} task(s)`
										: `Assigned ${d.assigned} task(s) to ${d.assignee}`
								);
								selected = [];
							}
							await update({ reset: false });
						};
					}}
				>
					{#each selected as id (id)}<input type="hidden" name="task_ids" value={id} />{/each}
					<span class="text-sm text-muted-foreground">{selected.length} selected</span>
					<Select.Root type="single" name="assignee_email" bind:value={assignee}>
						<Select.Trigger class="w-full sm:w-64" aria-label="Assign selected to">
							{assignee || 'Assign selected to…'}
						</Select.Trigger>
						<Select.Content>
							{#each staff as u (u.id)}
								<Select.Item value={u.email} label={u.email}>{u.full_name} ({u.email})</Select.Item>
							{/each}
						</Select.Content>
					</Select.Root>
					<Button type="submit" disabled={!!pending || !selected.length || !assignee}>
						{#if pending === 'assign'}<Loader2Icon class="animate-spin" />{/if}
						Assign
					</Button>
					<Button type="submit" formaction="?/unassign" variant="outline" disabled={!!pending || !selected.length}>
						{#if pending === 'unassign'}<Loader2Icon class="animate-spin" />{/if}
						Unassign
					</Button>
				</form>
				{#if !staffRes.ok}
					<Alert.Root variant="destructive">
						<CircleAlertIcon />
						<Alert.Title>Could not load staff list</Alert.Title>
						<Alert.Description>{staffRes.error.message}</Alert.Description>
					</Alert.Root>
				{/if}
				{#if error}
					<Alert.Root variant="destructive">
						<CircleAlertIcon />
						<Alert.Title>Assign failed</Alert.Title>
						<Alert.Description>{error}</Alert.Description>
					</Alert.Root>
				{/if}

				{#if tasksRes.data.tasks.length === 0}
					<EmptyState title="No tasks yet" description="Use “New task” in the header to create one." />
				{:else}
					<TaskTable tasks={tasksRes.data.tasks} selectable bind:selected />
				{/if}
			{/if}
		{/await}
	</div>
{/if}
