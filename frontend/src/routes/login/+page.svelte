<script lang="ts">
	import { applyAction, enhance } from '$app/forms';
	import { toast } from 'svelte-sonner';
	import Loader2Icon from '@lucide/svelte/icons/loader-2';
	import CircleAlertIcon from '@lucide/svelte/icons/circle-alert';
	import { Button } from '$lib/components/ui/button';
	import * as Card from '$lib/components/ui/card';
	import * as Alert from '$lib/components/ui/alert';
	import { Input } from '$lib/components/ui/input';
	import { Label } from '$lib/components/ui/label';
	import * as InputOTP from '$lib/components/ui/input-otp';
	import type { SubmitFunction } from '$app/forms';
	import type { ActionError } from '$lib/types';

	const ACCOUNTS = [
		{ label: 'Admin', email: 'admin@example.com', password: 'AdminPass123!' },
		{ label: 'James Bond (staff)', email: 'jamesbond@example.com', password: 'BondPass007!' }
	];

	let email = $state('');
	let password = $state('');
	let code = $state('');
	let challenge = $state<{ id: string; message: string } | null>(null);
	let error = $state<ActionError | null>(null);
	let pending = $state<'login' | 'verify' | 'mailbox' | 'seed' | null>(null);

	const TITLES: Record<string, string> = {
		invalid_credentials: 'Wrong email or password',
		invalid_code: 'Invalid code',
		challenge_expired: 'Code expired',
		challenge_used: 'Code already used',
		too_many_attempts: 'Too many attempts',
		network_error: 'API unreachable'
	};

	function handler(kind: NonNullable<typeof pending>, onOk: (data: any) => void): SubmitFunction {
		return () => {
			pending = kind;
			error = null;
			return async ({ result }) => {
				pending = null;
				if (result.type === 'success') onOk(result.data);
				else if (result.type === 'failure') error = (result.data as { error: ActionError }).error;
				else await applyAction(result);
			};
		};
	}

	const onLogin = handler('login', (d) => {
		challenge = { id: d.challengeId, message: d.message };
		code = '';
	});
	const onVerify = handler('verify', () => {});
	const onMailbox = handler('mailbox', (d) => {
		code = d.devCode;
		toast.success(`Code filled: ${d.devCode}`);
	});
	const onSeed = handler('seed', (d) => toast.success(`Seeded: ${d.seeded.join(', ')}`));
</script>

<svelte:head><title>Sign in · TaskBoard</title></svelte:head>

<div class="mx-auto grid max-w-md gap-4 pt-6">
	<h1 class="text-center text-2xl font-semibold">TaskBoard</h1>

	{#if error}
		<Alert.Root variant="destructive">
			<CircleAlertIcon />
			<Alert.Title>{TITLES[error.code] ?? 'Something went wrong'}</Alert.Title>
			<Alert.Description>{error.message}</Alert.Description>
		</Alert.Root>
	{/if}

	{#if !challenge}
		<Card.Root>
			<Card.Header>
				<Card.Title>Sign in</Card.Title>
				<Card.Description>Step 1 of 2: email and password.</Card.Description>
			</Card.Header>
			<Card.Content>
				<form method="POST" action="?/login" use:enhance={onLogin} class="grid gap-4">
					<div class="grid gap-2">
						<Label for="email">Email</Label>
						<Input id="email" name="email" type="email" required autocomplete="username" bind:value={email} />
					</div>
					<div class="grid gap-2">
						<Label for="password">Password</Label>
						<Input id="password" name="password" type="password" required autocomplete="current-password" bind:value={password} />
					</div>
					<Button type="submit" disabled={pending === 'login'}>
						{#if pending === 'login'}<Loader2Icon class="animate-spin" />{/if}
						Continue
					</Button>
				</form>
			</Card.Content>
		</Card.Root>
	{:else}
		<Card.Root>
			<Card.Header>
				<Card.Title>Verification code</Card.Title>
				<Card.Description>{challenge.message}</Card.Description>
			</Card.Header>
			<Card.Content>
				<form method="POST" action="?/verify" use:enhance={onVerify} class="grid justify-items-center gap-4">
					<input type="hidden" name="challenge_id" value={challenge.id} />
					<input type="hidden" name="code" value={code} />
					<InputOTP.Root maxlength={6} bind:value={code} aria-label="Six-digit code">
						{#snippet children({ cells })}
							<InputOTP.Group>
								{#each cells as cell (cell)}<InputOTP.Slot {cell} />{/each}
							</InputOTP.Group>
						{/snippet}
					</InputOTP.Root>
					<div class="flex w-full gap-2">
						<Button type="button" variant="outline" onclick={() => { challenge = null; error = null; }}>Back</Button>
						<Button type="submit" class="flex-1" disabled={pending === 'verify' || code.length !== 6}>
							{#if pending === 'verify'}<Loader2Icon class="animate-spin" />{/if}
							Verify and sign in
						</Button>
					</div>
				</form>
			</Card.Content>
		</Card.Root>
	{/if}

	<Card.Root>
		<Card.Header>
			<Card.Title class="text-base">Dev mailbox</Card.Title>
			<Card.Description>Dev-only helpers. Fetches run on the server.</Card.Description>
		</Card.Header>
		<Card.Content class="grid gap-3">
			<div class="flex flex-wrap gap-2">
				{#each ACCOUNTS as a (a.email)}
					<Button type="button" variant="secondary" size="sm" onclick={() => { email = a.email; password = a.password; challenge = null; error = null; }}>
						{a.label}
					</Button>
				{/each}
			</div>
			<div class="flex flex-wrap gap-2">
				<form method="POST" action="?/mailbox" use:enhance={onMailbox}>
					<input type="hidden" name="email" value={email} />
					<Button type="submit" variant="outline" size="sm" disabled={pending === 'mailbox'}>
						{#if pending === 'mailbox'}<Loader2Icon class="animate-spin" />{/if}
						Fetch latest code
					</Button>
				</form>
				<form method="POST" action="?/seed" use:enhance={onSeed}>
					<Button type="submit" variant="outline" size="sm" disabled={pending === 'seed'}>
						{#if pending === 'seed'}<Loader2Icon class="animate-spin" />{/if}
						Seed users
					</Button>
				</form>
			</div>
			{#if code}
				<p class="text-sm text-muted-foreground">Code: <span class="font-mono">{code}</span></p>
			{/if}
		</Card.Content>
	</Card.Root>
</div>
