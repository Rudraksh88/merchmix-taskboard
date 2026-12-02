<script lang="ts">
	import { enhance } from '$app/forms';
	import { toast } from 'svelte-sonner';
	import Loader2Icon from '@lucide/svelte/icons/loader-2';
	import CircleAlertIcon from '@lucide/svelte/icons/circle-alert';
	import { Button } from '$lib/components/ui/button';
	import { Input } from '$lib/components/ui/input';
	import { Label } from '$lib/components/ui/label';
	import { Textarea } from '$lib/components/ui/textarea';
	import * as Alert from '$lib/components/ui/alert';
	import * as Select from '$lib/components/ui/select';
	import { describeError, PRIORITY_LABEL } from '$lib/format';
	import { PRIORITIES, type ActionError, type TaskPriority } from '$lib/types';

	let { onsuccess }: { onsuccess?: () => void } = $props();

	let pending = $state(false);
	let error = $state<string | null>(null);
	let priority = $state<TaskPriority>('medium');
</script>

<form
	method="POST"
	action="/?/createTask"
	class="grid gap-4"
	use:enhance={() => {
		pending = true;
		error = null;
		return async ({ result, update }) => {
			pending = false;
			if (result.type === 'failure') {
				error = describeError((result.data as { error: ActionError }).error);
				return;
			}
			if (result.type === 'success') {
				toast.success('Task created');
				priority = 'medium';
				onsuccess?.();
			}
			await update();
		};
	}}
>
	{#if error}
		<Alert.Root variant="destructive">
			<CircleAlertIcon />
			<Alert.Title>Could not create task</Alert.Title>
			<Alert.Description>{error}</Alert.Description>
		</Alert.Root>
	{/if}
	<div class="grid gap-2">
		<Label for="tf-title">Title</Label>
		<Input id="tf-title" name="title" required maxlength={200} placeholder="Write release notes" />
	</div>
	<div class="grid gap-2">
		<Label for="tf-desc">Description</Label>
		<Textarea id="tf-desc" name="description" rows={3} placeholder="Optional" />
	</div>
	<div class="grid gap-2">
		<Label for="tf-priority">Priority</Label>
		<Select.Root type="single" name="priority" bind:value={priority}>
			<Select.Trigger id="tf-priority" class="w-full">{PRIORITY_LABEL[priority]}</Select.Trigger>
			<Select.Content>
				{#each PRIORITIES as p (p)}
					<Select.Item value={p} label={PRIORITY_LABEL[p]}>{PRIORITY_LABEL[p]}</Select.Item>
				{/each}
			</Select.Content>
		</Select.Root>
	</div>
	<Button type="submit" disabled={pending}>
		{#if pending}<Loader2Icon class="animate-spin" />{/if}
		Create task
	</Button>
</form>
