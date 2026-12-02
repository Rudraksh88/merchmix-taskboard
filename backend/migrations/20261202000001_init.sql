-- Core schema for TaskBoard.

CREATE TYPE user_role AS ENUM ('admin', 'staff');
CREATE TYPE task_status AS ENUM ('todo', 'in_progress', 'done');
-- Declared low -> high so ORDER BY priority DESC yields high, medium, low.
CREATE TYPE task_priority AS ENUM ('low', 'medium', 'high');

CREATE TABLE users (
    id              UUID PRIMARY KEY,
    full_name       TEXT        NOT NULL,
    email           TEXT        NOT NULL UNIQUE,
    hashed_password TEXT        NOT NULL,
    role            user_role   NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT users_email_lowercase CHECK (email = lower(email))
);

CREATE TABLE tasks (
    id             UUID PRIMARY KEY,
    title          TEXT          NOT NULL CHECK (char_length(title) BETWEEN 1 AND 200),
    description    TEXT,
    status         task_status   NOT NULL DEFAULT 'todo',
    priority       task_priority NOT NULL DEFAULT 'medium',
    created_by_id  UUID          NOT NULL REFERENCES users (id),
    assigned_to_id UUID          REFERENCES users (id) ON DELETE SET NULL,
    created_at     TIMESTAMPTZ   NOT NULL DEFAULT now(),
    updated_at     TIMESTAMPTZ   NOT NULL DEFAULT now()
);

CREATE INDEX tasks_assigned_to_id_idx ON tasks (assigned_to_id);

-- One row per login attempt that passed the password check.
-- The 6-digit code is never stored: code_hash is HMAC-SHA256(secret, challenge_id || code).
CREATE TABLE login_challenges (
    id          UUID PRIMARY KEY,
    user_id     UUID        NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    code_hash   TEXT        NOT NULL,
    attempts    INTEGER     NOT NULL DEFAULT 0,
    expires_at  TIMESTAMPTZ NOT NULL,
    consumed_at TIMESTAMPTZ,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX login_challenges_user_id_idx ON login_challenges (user_id);

-- Development outbox: what a real mail provider would have delivered.
CREATE TABLE email_logs (
    id         UUID PRIMARY KEY,
    recipient  TEXT        NOT NULL,
    subject    TEXT        NOT NULL,
    body       TEXT        NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp()
);

CREATE INDEX email_logs_recipient_created_at_idx ON email_logs (recipient, created_at DESC);
