CREATE TABLE IF NOT EXISTS users
(
    id            UUID PRIMARY KEY,
    first_name    TEXT      NOT NULL,
    last_name     TEXT      NOT NULL,
    email         TEXT      NOT NULL,
    phone         TEXT,
    password      TEXT      NOT NULL,
    role          TEXT      NOT NULL DEFAULT 'user',
    auth_provider TEXT,
    created_date  TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_date  TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    deleted_date  TIMESTAMP NULL
);

CREATE UNIQUE INDEX IF NOT EXISTS users_email_active_key
    ON users (email)
    WHERE deleted_date IS NULL;

CREATE UNIQUE INDEX IF NOT EXISTS users_phone_active_key
    ON users (phone)
    WHERE phone IS NOT NULL AND deleted_date IS NULL;

CREATE INDEX IF NOT EXISTS users_role_idx ON users (role);
