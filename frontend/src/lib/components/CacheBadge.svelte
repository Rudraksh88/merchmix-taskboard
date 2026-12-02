<script lang="ts">
	import { Badge } from '$lib/components/ui/badge';

	let { hit }: { hit: boolean } = $props();
</script>

<Badge variant={hit ? 'default' : 'outline'} title="Per-user task cache on the API">
	Cache {hit ? 'HIT' : 'MISS'}
</Badge>
