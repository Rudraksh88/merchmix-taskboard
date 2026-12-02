<script lang="ts">
	import { invalidateAll } from '$app/navigation';
	import CircleAlertIcon from '@lucide/svelte/icons/circle-alert';
	import RefreshCwIcon from '@lucide/svelte/icons/refresh-cw';
	import { Badge } from '$lib/components/ui/badge';
	import { Button } from '$lib/components/ui/button';
	import * as Alert from '$lib/components/ui/alert';
	import * as Card from '$lib/components/ui/card';
	import { Skeleton } from '$lib/components/ui/skeleton';
	import CacheBadge from '$lib/components/CacheBadge.svelte';
	import EmptyState from '$lib/components/EmptyState.svelte';
	import TaskTable from '$lib/components/TaskTable.svelte';
	import { describeError } from '$lib/format';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
	let refreshing = $state(false);

	async function refresh() {
		refreshing = true;
		await invalidateAll();
		refreshing = false;
	}
</script>

<svelte:head><title>My tasks · TaskBoard</title></svelte:head>

<div class="grid gap-4">
	<div class="flex items-center gap-2">
		<h1 class="text-2xl font-semibold">My tasks</h1>
		<Button class="ml-auto" variant="outline" size="sm" onclick={refresh} disabled={refreshing}>
			<RefreshCwIcon class={refreshing ? 'animate-spin' : ''} />
			Refresh
		</Button>
	</div>

	{#await data.mine}
		<Skeleton class="h-24 w-full" />
		<div class="grid gap-2" aria-label="Loading tasks">
			{#each Array(3) as _, i (i)}<Skeleton class="h-12 w-full" />{/each}
		</div>
	{:then res}
		{#if !res.ok}
			<Alert.Root variant="destructive">
				<CircleAlertIcon />
				<Alert.Title>Could not load your tasks</Alert.Title>
				<Alert.Description>{describeError({ ...res.error, status: res.status })}</Alert.Description>
			</Alert.Root>
		{:else}
			<Card.Root>
				<Card.Content class="flex-row flex-wrap items-center gap-x-4 gap-y-2">
					<span class="font-medium">{res.data.user.email}</span>
					<Badge variant="outline">{res.data.user.role}</Badge>
					<span class="text-sm text-muted-foreground">
						Total assigned: <strong class="text-foreground">{res.data.summary.total_assigned_tasks}</strong>
					</span>
					<span class="ml-auto"><CacheBadge hit={res.data.cache.hit} /></span>
				</Card.Content>
			</Card.Root>
			{#if res.data.tasks.length === 0}
				<EmptyState title="No tasks assigned to you" description="An admin can assign tasks to you." />
			{:else}
				<TaskTable tasks={res.data.tasks} editableStatus />
			{/if}
		{/if}
	{/await}
</div>
