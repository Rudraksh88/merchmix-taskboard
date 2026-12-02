<script lang="ts">
	import { enhance } from '$app/forms';
	import { page } from '$app/state';
	import LogOutIcon from '@lucide/svelte/icons/log-out';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import Loader2Icon from '@lucide/svelte/icons/loader-2';
	import { Badge } from '$lib/components/ui/badge';
	import { Button } from '$lib/components/ui/button';
	import * as Dialog from '$lib/components/ui/dialog';
	import TaskForm from './TaskForm.svelte';
	import type { User } from '$lib/types';

	let { user }: { user: User } = $props();
	let open = $state(false);
	let loggingOut = $state(false);

	const links = $derived([
		...(user.role === 'admin' ? [{ href: '/admin', label: 'Admin' }] : []),
		{ href: '/my-tasks', label: 'My tasks' }
	]);
</script>

<header class="border-b">
	<div class="mx-auto flex max-w-5xl flex-wrap items-center gap-x-4 gap-y-2 px-4 py-3">
		<a href="/" class="text-lg font-semibold">TaskBoard</a>
		<nav class="flex gap-1">
			{#each links as l (l.href)}
				<Button
					href={l.href}
					variant={page.url.pathname.startsWith(l.href) ? 'secondary' : 'ghost'}
					size="sm">{l.label}</Button
				>
			{/each}
		</nav>
		<div class="ml-auto flex flex-wrap items-center gap-2">
			<Dialog.Root bind:open>
				<Dialog.Trigger>
					{#snippet child({ props })}
						<Button {...props} size="sm"><PlusIcon />New task</Button>
					{/snippet}
				</Dialog.Trigger>
				<Dialog.Content>
					<Dialog.Header>
						<Dialog.Title>New task</Dialog.Title>
						<Dialog.Description>Add a task to the board.</Dialog.Description>
					</Dialog.Header>
					<TaskForm onsuccess={() => (open = false)} />
				</Dialog.Content>
			</Dialog.Root>
			<Badge variant="outline" class="max-w-48 truncate">{user.email} · {user.role}</Badge>
			<form
				method="POST"
				action="/?/logout"
				use:enhance={() => {
					loggingOut = true;
					return async ({ update }) => {
						await update();
						loggingOut = false;
					};
				}}
			>
				<Button type="submit" variant="outline" size="sm" disabled={loggingOut}>
					{#if loggingOut}<Loader2Icon class="animate-spin" />{:else}<LogOutIcon />{/if}
					Logout
				</Button>
			</form>
		</div>
	</div>
</header>
