# AI usage

## Tools

- **Claude Code** (Anthropic CLI agent). One orchestrating session ran on **Claude Opus 5.5**. It delegated two bounded jobs to **Claude Sonnet 5.5** sub-agents.
- **Playwright (playwright-core) on local Chrome**, driven by the agent, ran the UI flow end to end and captured the screenshots in `docs/screenshots/`.

## How the work was split

| Part | Produced by | How it was checked |
| --- | --- | --- |
| API contract (`docs/api-contract.md`), architecture, crate choices | Opus session | Frontend and tests were built against the contract |
| Rust backend: `src/`, migrations, `tests/common/mod.rs`, `tests/workflow.rs` | Opus session | `cargo build`, `cargo clippy -D warnings`, unit tests, the 11-step `scripts/validate.sh` against a live server with Redis |
| SvelteKit frontend (`frontend/`) | Sonnet sub-agent, from a written brief and the contract | `pnpm check`, `pnpm test`, `pnpm build`, then the orchestrator reviewed the BFF code and drove the real UI against the live API |
| Endpoint integration tests (`tests/auth.rs`, `tasks.rs`, `cache.rs`, `system.rs`) | Sonnet sub-agent, from a written brief | Orchestrator spot-reviewed the assertions; full `cargo test` passed (72 tests) |
| README, CI workflow, docker-compose, validation script | Opus session | Script run against the live API; CI not yet run on GitHub |

## Corrections made while reviewing AI output

- **Kit 3 scaffold.** shadcn-svelte's CLI rejected the SvelteKit 3 scaffold because no `$lib` path alias existed. The frontend agent stopped as instructed. After approval it added the alias to `tsconfig.json` and the Kit `alias` option.
- **Card layout.** On the My tasks page the summary card rendered as a centered column. The shadcn `Card.Content` base class has `flex-col`, and the page's `flex-wrap` does not override flex direction. Fixed by adding `flex-row`.
- **Clippy.** `clippy::large_enum_variant` fired on the cache enum, because a Redis `ConnectionManager` is about 240 bytes. Fixed by boxing that variant.
- **Banner border.** The top border of the startup and dev-mail boxes was one column short. Fixed the width arithmetic.
- **Validation script.** `scripts/validate.sh` failed under `set -u`: a `local` array expanded a variable declared in the same statement. Split into two statements.

## Requirements I added after the first version

- **`POST /tasks/unassign`.** While testing I assigned 4 tasks instead of 3 and had no way to undo it. I asked for an unassign endpoint (admin only, all or nothing, invalidates the previous assignees' caches) plus an **Unassign** button on the Admin screen. The agent implemented it with 6 new tests. The requirement is logged in the README under "Requirements beyond the spec".

## Manually changed by me

<!-- Fill this in yourself before submitting: what you rewrote, renamed, restructured or decided differently from the AI output, and why. -->

- _TODO_

## What I can explain

Be ready to walk through each of these:
- the 2FA flow: HMAC code storage, attempt reservation before comparison, single-use consumption
- the extractor-based auth and the role checks
- cache keys, invalidation on assign, update and reassign, and the remaining race window
- the error envelope
- the BFF cookie model
- how `#[sqlx::test]` isolates each test
