<script lang="ts">
	import * as Table from '$lib/components/ui/table';
	import { Checkbox } from '$lib/components/ui/checkbox';
	import PriorityBadge from './PriorityBadge.svelte';
	import StatusBadge from './StatusBadge.svelte';
	import StatusSelect from './StatusSelect.svelte';
	import type { Task } from '$lib/types';

	let {
		tasks,
		selectable = false,
		selected = $bindable([]),
		editableStatus = false
	}: {
		tasks: Task[];
		selectable?: boolean;
		selected?: string[];
		editableStatus?: boolean;
	} = $props();

	const allChecked = $derived(tasks.length > 0 && selected.length === tasks.length);

	function toggle(id: string, on: boolean) {
		selected = on ? [...selected, id] : selected.filter((x) => x !== id);
	}
</script>

<div class="rounded-lg border">
	<Table.Root>
		<Table.Header>
			<Table.Row>
				{#if selectable}
					<Table.Head class="w-10">
						<Checkbox
							aria-label="Select all"
							checked={allChecked}
							onCheckedChange={(on) => (selected = on ? tasks.map((t) => t.id) : [])}
						/>
					</Table.Head>
				{/if}
				<Table.Head>Title</Table.Head>
				<Table.Head>Status</Table.Head>
				<Table.Head>Priority</Table.Head>
				<Table.Head>Assignee</Table.Head>
			</Table.Row>
		</Table.Header>
		<Table.Body>
			{#each tasks as task (task.id)}
				<Table.Row data-state={selected.includes(task.id) ? 'selected' : undefined}>
					{#if selectable}
						<Table.Cell>
							<Checkbox
								aria-label="Select {task.title}"
								checked={selected.includes(task.id)}
								onCheckedChange={(on) => toggle(task.id, !!on)}
							/>
						</Table.Cell>
					{/if}
					<Table.Cell class="max-w-64 whitespace-normal">
						<div class="font-medium">{task.title}</div>
						{#if task.description}
							<div class="text-xs text-muted-foreground">{task.description}</div>
						{/if}
					</Table.Cell>
					<Table.Cell>
						{#if editableStatus}<StatusSelect {task} />{:else}<StatusBadge status={task.status} />{/if}
					</Table.Cell>
					<Table.Cell><PriorityBadge priority={task.priority} /></Table.Cell>
					<Table.Cell class="text-muted-foreground">{task.assigned_to ?? 'Unassigned'}</Table.Cell>
				</Table.Row>
			{/each}
		</Table.Body>
	</Table.Root>
</div>
