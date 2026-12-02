<script lang="ts">
	import { Badge } from '$lib/components/ui/badge';
	import { PRIORITY_LABEL } from '$lib/format';
	import type { TaskPriority } from '$lib/types';

	let { priority }: { priority: TaskPriority } = $props();
	const variant = { low: 'outline', medium: 'secondary', high: 'destructive' } as const;
</script>

<Badge variant={variant[priority]}>{PRIORITY_LABEL[priority]}</Badge>
