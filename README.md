# TaskBoard

A small full-stack task manager: a **Rust (Axum + SQLx + Postgres)** API with email-based two-factor login, JWT auth, role-based permissions and a per-user Redis cache, plus a **SvelteKit + shadcn-svelte** frontend that consumes it.

| Login: step 2 (emailed code) | Admin: create + assign |
| --- | --- |
| ![2FA](docs/screenshots/01-login-2fa.png) | ![Admin](docs/screenshots/02-admin.png) |
| **Staff: my tasks (cache HIT)** | **Staff blocked from creating (403)** |
| ![My tasks](docs/screenshots/03-my-tasks.png) | ![403](docs/screenshots/04-staff-forbidden.png) |

API request log (the server's terminal output during `scripts/validate.sh`):

![API request log](docs/screenshots/05-api-request-log.png)

---

## Contents

- [Stack](#stack)
- [Quick start](#quick-start)
- [Validation workflow](#validation-workflow)
- [Final `GET /tasks/view-my-tasks` response](#final-get-tasksview-my-tasks-response)
- [Tests](#tests)
- [Architecture](#architecture)
- [Design decisions](#design-decisions)
- [Configuration](#configuration)
- [Requirements beyond the spec](#requirements-beyond-the-spec)
- [Known limitations](#known-limitations)

## Stack

| Layer | Choice |
| --- | --- |
| API | Rust 2021, Axum 0.8, Tokio, Serde |
| Data | PostgreSQL via SQLx 0.8 (runtime-checked queries, embedded migrations) |
| Auth | Argon2id passwords, HMAC-SHA256 one-time codes, HS256 JWT (`jsonwebtoken`) |
| Cache | Redis (`redis` + `ConnectionManager`), in-memory fallback |
| Docs | OpenAPI 3 via `utoipa`, Swagger UI at `/docs` |
| Logging | `tracing` + a custom colored, column-aligned request log (or JSON) |
| Frontend | SvelteKit 3 (Svelte 5 runes), Tailwind v4, shadcn-svelte, server-side BFF |
| Tests | `cargo test` (unit + `#[sqlx::test]` integration), Vitest |

## Quick start

Prerequisites: Rust stable (1.80+), Node 22+ with pnpm, and Postgres + Redis (Docker Compose provided).

```sh
# 1. Infrastructure (Postgres on :5432, Redis on :6379)
docker compose up -d

# 2. Backend (http://localhost:8080, Swagger at /docs)
cd backend
cp .env.example .env            # then set JWT_SECRET and OTP_SECRET: openssl rand -hex 32
cargo run                        # applies migrations on startup

# 3. Frontend (http://localhost:5173), in another terminal
cd frontend
cp .env.example .env            # API_BASE_URL=http://localhost:8080
pnpm install
pnpm dev
```

### Migrations

Migrations live in `backend/migrations/` and are embedded with `sqlx::migrate!`, so `cargo run` applies them automatically. To run them by hand with sqlx-cli:

```sh
cargo install sqlx-cli --no-default-features --features postgres,rustls
cd backend
sqlx database create
sqlx migrate run
```

### Seed

```sh
curl -X POST http://localhost:8080/seed/users
```

or click **Seed users** on the login page. This is idempotent.

| User | Email | Password | Role |
| --- | --- | --- | --- |
| Admin | `admin@example.com` | `AdminPass123!` | admin |
| James Bond | `jamesbond@example.com` | `BondPass007!` | staff |

## Validation workflow

### Automated (curl + jq)

```sh
scripts/validate.sh            # optional arg: API base URL
```

The script resets dev data, then runs all 11 steps, asserting each status code and the final `cache.hit` sequence. It prints the final response and James Bond's token.

### Manual (curl)

```sh
API=http://localhost:8080
curl -X POST $API/dev/reset                                   # optional clean slate
curl -X POST $API/seed/users                                  # 1

curl -X POST $API/auth/login -H 'Content-Type: application/json' \
  -d '{"email":"admin@example.com","password":"AdminPass123!"}' # 2 -> login_challenge_id, no JWT
curl "$API/dev/email-logs/latest?email=admin@example.com"    # 3 -> "code"
curl -X POST $API/auth/verify-2fa -H 'Content-Type: application/json' \
  -d '{"login_challenge_id":"<id>","code":"<code>"}'          # 4 -> access_token
ADMIN=<access_token>

for p in high medium low medium low; do                       # 5
  curl -X POST $API/tasks -H "Authorization: Bearer $ADMIN" -H 'Content-Type: application/json' \
    -d "{\"title\":\"Task ($p)\",\"priority\":\"$p\"}"; done

curl -X POST $API/tasks/assign -H "Authorization: Bearer $ADMIN" -H 'Content-Type: application/json' \
  -d '{"task_ids":["<id1>","<id2>","<id3>"],"assignee_email":"jamesbond@example.com"}'   # 6

# 7-8: repeat steps 2-4 with jamesbond@example.com / BondPass007!  ->  BOND=<access_token>

curl -i -X POST $API/tasks -H "Authorization: Bearer $BOND" -H 'Content-Type: application/json' \
  -d '{"title":"Go rogue"}'                                   # 9 -> 403 Forbidden
curl $API/tasks/view-my-tasks -H "Authorization: Bearer $BOND"   # 10 -> 3 tasks, cache.hit=false
curl $API/tasks/view-my-tasks -H "Authorization: Bearer $BOND"   # 11 -> cache.hit=true
```

Swagger UI (`http://localhost:8080/docs`) covers the same flow: run login and verify there, then click **Authorize** and paste the token.

### Frontend

1. Open `http://localhost:5173`, click **Seed users**, then **Admin**, then **Continue**.
2. In the *Dev mailbox* card, click **Fetch latest code**, then **Verify and sign in**.
3. On **Admin**, use **New task** five times. Tick three rows, pick James Bond in *Assign selected to*, then click **Assign**.
4. Log out. Sign in as **James Bond (staff)** the same way. You land on **My tasks**, which shows 3 tasks and *Cache MISS*. Click **Refresh** and it shows *Cache HIT*.
5. Click **New task** and submit. The dialog shows "403 Forbidden — Only admins can create tasks", returned by the API.

If you assign the wrong tasks while testing, tick them on **Admin** and click **Unassign**, or call `POST /tasks/unassign`. For a clean run with exactly 5 tasks, `POST /dev/reset` first; `scripts/validate.sh` does this.

## Final `GET /tasks/view-my-tasks` response

Second call as James Bond, captured from `scripts/validate.sh`:

```json
{
  "user": {
    "email": "jamesbond@example.com",
    "role": "staff"
  },
  "tasks": [
    {
      "id": "31344a31-2c41-483e-ba81-6dd92d4082d7",
      "title": "Recover the stolen Lektor decryptor",
      "description": null,
      "status": "todo",
      "priority": "high",
      "created_by": "admin@example.com",
      "assigned_to": "jamesbond@example.com",
      "created_at": "2026-12-02T10:26:04.707812Z",
      "updated_at": "2026-12-02T10:26:04.816717Z"
    },
    {
      "id": "d9346c83-629a-44eb-9fc6-467213e21c0a",
      "title": "Surveil Le Chiffre at Casino Royale",
      "description": null,
      "status": "todo",
      "priority": "medium",
      "created_by": "admin@example.com",
      "assigned_to": "jamesbond@example.com",
      "created_at": "2026-12-02T10:26:04.731606Z",
      "updated_at": "2026-12-02T10:26:04.816717Z"
    },
    {
      "id": "f7f7df4e-b06f-4bcc-a786-223567745fd9",
      "title": "File expense report for the Aston Martin",
      "description": null,
      "status": "todo",
      "priority": "low",
      "created_by": "admin@example.com",
      "assigned_to": "jamesbond@example.com",
      "created_at": "2026-12-02T10:26:04.754003Z",
      "updated_at": "2026-12-02T10:26:04.816717Z"
    }
  ],
  "summary": {
    "total_assigned_tasks": 3
  },
  "cache": {
    "hit": true
  }
}
```

## Tests

```sh
cd backend && cargo test       # needs DATABASE_URL pointing at a Postgres server where the user can CREATE DATABASE
cd frontend && pnpm test       # Vitest (BFF API client)
```

Each `#[sqlx::test]` creates a fresh, migrated database, then drives the real router in-process through `tower::ServiceExt::oneshot`, so no port is bound and tests run in parallel. The harness lives in `backend/tests/common/mod.rs`.

| Suite | Tests | Covers |
| --- | ---: | --- |
| unit (`src/**`) | 20 | password hashing, OTP generate/hash/verify, JWT issue/verify/expiry, cache TTL + invalidation, input validation, log formatting |
| `tests/workflow.rs` | 1 | the full 11-step validation flow |
| `tests/auth.rs` | 17 | seed idempotency + Argon2id storage; login creates a challenge and returns no JWT, stores only the code hash; wrong password and unknown email give the same 401; correct, wrong, reused, expired and cross-challenge codes; lockout after 5 wrong codes; `/auth/me` with missing, garbage and tampered tokens |
| `tests/tasks.rs` | 24 | create (defaults, validation, staff 403 even with a bad body); list; all-or-nothing assign and unassign (404s, empty ids, staff 403, idempotent unassign); PATCH rules for admin and staff; `/users` filter |
| `tests/cache.rs` | 9 | MISS then HIT plus `x-cache` header; per-user isolation; invalidation on assign, unassign, PATCH and reassign (both users); dev reset |
| `tests/system.rs` | 7 | health, JSON 404, dev routes hidden when disabled, email log filter, OpenAPI doc, `x-request-id` |

CI (`.github/workflows/ci.yml`) runs `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test` against a Postgres service, then `pnpm check`, `pnpm test` and `pnpm build`.

## Architecture

```
backend/
  migrations/                 schema: users, tasks, login_challenges, email_logs (+ Postgres enums)
  src/
    main.rs                   config -> tracing -> pool + migrations -> cache -> serve
    app.rs                    router assembly: routes, Swagger, CORS, request logger
    routes/                   thin HTTP handlers (+ utoipa annotations)
    services/                 business rules: auth (2FA), tasks (RBAC, assign, cache), seed, validate
    db/                       SQL per table; functions accept any executor (pool or transaction)
    auth/                     password (Argon2id), otp (HMAC codes), jwt, AuthUser extractor
    cache.rs                  Redis or in-memory per-user cache
    email.rs                  dev mail outbox (email_logs row + console box)
    logging.rs                colored request table, startup banner, JSON mode
    models.rs / dto.rs        DB rows vs wire types (no hashes ever serialized)
    error.rs / extract.rs     one error enum -> {"error":{code,message}}; JSON/Path/Query rejections mapped
  tests/                      integration tests + shared harness
frontend/
  src/lib/server/api.ts       the only module that calls the Rust API (typed result union, never throws)
  src/lib/server/session.ts   httpOnly cookie holding the JWT
  src/hooks.server.ts         resolves locals.user via GET /auth/me
  src/routes/                 login (2 steps + dev mailbox), admin, my-tasks, actions
  src/lib/components/         TaskTable, TaskForm, badges, EmptyState, AppHeader (+ shadcn ui/)
scripts/validate.sh           end-to-end curl validation
docs/api-contract.md          endpoint contract
```

Request flow: Browser → SvelteKit server (form actions and `load`) → `apiFetch` with `Authorization: Bearer <jwt>` → Axum → service → SQLx / Redis.

## Design decisions

**Two-factor login**
- `POST /auth/login` verifies the Argon2id hash on the blocking thread pool. It runs a dummy verify for unknown emails, so timing does not reveal which accounts exist. It never returns a JWT.
- The 6-digit code comes from the OS CSPRNG. Only `HMAC-SHA256(OTP_SECRET, challenge_id || code)` is stored. A plain SHA-256 of a 6-digit code could be brute-forced offline in milliseconds; keying it with a server secret and binding it to the challenge id prevents that.
- The challenge row and the outbox email are written in one transaction. The console "delivery" happens after commit.
- Verification is race-safe:
  - An attempt is reserved atomically (`attempts < max`) **before** the code is compared, so parallel guesses share the 5-attempt budget.
  - Consumption is a single conditional `UPDATE … WHERE consumed_at IS NULL AND expires_at > now`, so exactly one request can use a code.
- Rejections carry distinct codes: `invalid_code`, `challenge_expired`, `challenge_used`, `too_many_attempts`.

**Authorization**
- `AuthUser` is an Axum extractor that validates signature, algorithm, issuer and expiry.
- Role checks live in the service layer. Handlers for admin-only writes check the role *before* parsing the body, so staff always get `403`, never `422`.

**Caching**
- The cache key is `taskboard:my-tasks:{user_id}`, with a TTL (default 300 s) and the JSON snapshot `{user, tasks, summary}`.
- `cache.hit` and the `x-cache` header report the source.
- Assigning tasks invalidates the new assignee **and** every previous assignee. Unassigning invalidates every previous assignee. A PATCH invalidates the task's assignee. Dev reset clears all entries.
- Cache errors are logged and treated as misses, so a Redis outage degrades performance but not correctness.

**Errors**
- Every failure, including malformed JSON, a bad UUID in the path, or an unknown route, returns `{"error":{"code","message"}}`.
- Internal and DB errors are logged server-side and returned as a generic `internal_error`.

**Frontend (BFF)**
- The JWT lives in an httpOnly, SameSite=Lax cookie, so browser JavaScript never sees it.
- All API calls happen in SvelteKit server code, which also avoids CORS.
- Forms use progressive enhancement (`use:enhance`) with pending spinners.
- Lists stream from `load` with skeletons, and error and empty states are explicit.

**Logging**
- Each request prints one aligned, colored row: method, path, status, latency, cache HIT/MISS, user and request id.
- Error rows get a `└─ code: message` line underneath.
- `LOG_FORMAT=json` switches to structured events. `NO_COLOR` is honored.

## Configuration

See `backend/.env.example` and `frontend/.env.example`.

| Variable | Default | Purpose |
| --- | --- | --- |
| `DATABASE_URL` | required | Postgres URL |
| `JWT_SECRET`, `OTP_SECRET` | required | distinct, at least 32 chars each |
| `APP_ADDR` | `127.0.0.1:8080` | bind address |
| `JWT_TTL_SECS` | `3600` | token lifetime |
| `OTP_TTL_SECS` / `OTP_MAX_ATTEMPTS` | `300` / `5` | code lifetime and wrong-guess budget |
| `REDIS_URL` | unset = in-memory | cache backend |
| `CACHE_TTL_SECS` | `300` | cache entry lifetime |
| `DEV_ROUTES` | `false` | mounts `/seed/users`, `/dev/reset`, `/dev/email-logs/latest` |
| `CORS_ORIGINS` | `http://localhost:5173` | allowed browser origins |
| `LOG_FORMAT` | `pretty` | `pretty` or `json` |
| `API_BASE_URL` (frontend) | `http://localhost:8080` | where the BFF reaches the API |

## Requirements beyond the spec

Endpoints added on top of the assignment's required API, and why.

| Date | Endpoint | Requirement | Reason |
| --- | --- | --- | --- |
| 2026-12-02 | `POST /tasks/unassign` (admin) | Admins can clear the assignee of selected tasks, all or nothing. The staff caller gets `403`, unknown ids `404`, and every affected user's task cache is invalidated. Exposed in the UI as **Unassign** on the Admin screen. | While testing, 4 tasks were assigned instead of 3, and there was no way to undo an assignment short of resetting all data. |
| 2026-12-02 | `GET /tasks`, `GET /users?role=staff` (admin) | List all tasks and staff users. | The admin screen needs them to pick tasks and an assignee. |
| 2026-12-02 | `PATCH /tasks/{id}` | Admin edits any field; staff change only the status of their own tasks. | The spec requires cache invalidation "when tasks are assigned or updated", so an update path has to exist. |
| 2026-12-02 | `GET /auth/me`, `POST /dev/reset`, `GET /health` | Session lookup, dev data reset, liveness. | Frontend session handling, repeatable validation runs, ops. |

## Known limitations

- **In-memory cache fallback.** Without `REDIS_URL` (or if Redis is unreachable at startup) the cache is per process: it is lost on restart and not shared across instances.
- **Cache race window.** A read that misses can, in a narrow race, write a snapshot that predates a concurrent assignment. The TTL bounds how long that stale snapshot can live; versioned keys would close the gap.
- **JWTs are stateless.** There is no revocation or refresh token. A role change applies when the current token expires.
- **Dev outbox.** The `email_logs` table stores the email body, including the code, exactly as a mail provider's outbox would. The authentication tables store only the HMAC. The table and its endpoint exist only for local development (`DEV_ROUTES`).
- **No rate limiting.** Login and verify are not rate-limited per IP. The per-challenge attempt cap is the only brute-force guard.
