CREATE TABLE IF NOT EXISTS sessions
(
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    uuid    UUID NOT NULL,
    CONSTRAINT sessions_pkey PRIMARY KEY (user_id, uuid)
);
