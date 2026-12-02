<script lang="ts">
	import { Badge } from '$lib/components/ui/badge';
	import { STATUS_LABEL } from '$lib/format';
	import type { TaskStatus } from '$lib/types';

	let { status }: { status: TaskStatus } = $props();
	const variant = { todo: 'outline', in_progress: 'secondary', done: 'default' } as const;
</script>

<Badge variant={variant[status]}>{STATUS_LABEL[status]}</Badge>
