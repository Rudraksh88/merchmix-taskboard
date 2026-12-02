<script lang="ts">
	import './layout.css';
	import favicon from '#lib/assets/favicon.svg';
	import { navigating } from '$app/state';
	import { Toaster } from '$lib/components/ui/sonner';
	import AppHeader from '$lib/components/AppHeader.svelte';
	import type { LayoutProps } from './$types';

	let { data, children }: LayoutProps = $props();
</script>

<svelte:head>
	<title>TaskBoard</title>
	<link rel="icon" href={favicon} />
</svelte:head>

<div class="min-h-screen bg-background text-foreground">
	{#if data.user}<AppHeader user={data.user} />{/if}
	<main class="mx-auto max-w-5xl px-4 py-6" aria-busy={!!navigating.to}>
		{@render children()}
	</main>
</div>
<Toaster richColors position="top-right" />
