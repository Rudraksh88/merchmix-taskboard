# TaskBoard frontend

SvelteKit (Svelte 5) + Tailwind v4 + shadcn-svelte. Browser only talks to SvelteKit; the server calls the Rust API.

```sh
pnpm install
cp .env.example .env   # API_BASE_URL, default http://localhost:8080
pnpm dev               # http://localhost:5173
```

Sign in with a seeded account (login page has "Seed users", quick-fill and a dev mailbox for the 2FA code).

```sh
pnpm check   # svelte-check
pnpm test    # vitest
pnpm build
```
