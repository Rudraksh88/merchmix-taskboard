<script lang="ts">
	import InboxIcon from '@lucide/svelte/icons/inbox';

	let { title, description }: { title: string; description?: string } = $props();
</script>

<div class="flex flex-col items-center gap-2 rounded-lg border border-dashed p-10 text-center">
	<InboxIcon class="size-8 text-muted-foreground" />
	<p class="font-medium">{title}</p>
	{#if description}<p class="text-sm text-muted-foreground">{description}</p>{/if}
</div>
