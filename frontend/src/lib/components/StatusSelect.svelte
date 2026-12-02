<script lang="ts">
	import { enhance } from '$app/forms';
	import { toast } from 'svelte-sonner';
	import * as Select from '$lib/components/ui/select';
	import { describeError, STATUS_LABEL } from '$lib/format';
	import { STATUSES, type ActionError, type Task, type TaskStatus } from '$lib/types';

	let { task }: { task: Task } = $props();
	let value = $derived<TaskStatus>(task.status);
	let pending = $state(false);
	let form: HTMLFormElement;
</script>

<form
	bind:this={form}
	method="POST"
	action="/my-tasks?/setStatus"
	use:enhance={() => {
		pending = true;
		return async ({ result, update }) => {
			pending = false;
			if (result.type === 'success') toast.success('Status updated');
			else if (result.type === 'failure') {
				toast.error(describeError((result.data as { error: ActionError }).error));
				value = task.status;
			}
			await update({ reset: false });
		};
	}}
>
	<input type="hidden" name="id" value={task.id} />
	<input type="hidden" name="status" {value} />
	<Select.Root
		type="single"
		{value}
		disabled={pending}
		onValueChange={(v) => {
			value = v as TaskStatus;
			// wait a tick so the hidden input carries the new value
			queueMicrotask(() => form.requestSubmit());
		}}
	>
		<Select.Trigger class="w-36" aria-label="Status for {task.title}">
			{STATUS_LABEL[value]}
		</Select.Trigger>
		<Select.Content>
			{#each STATUSES as s (s)}
				<Select.Item value={s} label={STATUS_LABEL[s]}>{STATUS_LABEL[s]}</Select.Item>
			{/each}
		</Select.Content>
	</Select.Root>
</form>
