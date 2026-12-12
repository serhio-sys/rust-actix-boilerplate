# Rust Actix + Diesel with PostgreSQL Boilerplate

A layered backend boilerplate built with **Rust**, **Actix Web**, **Diesel** and **PostgreSQL**, mirroring the module layout of the sibling Go/Gin boilerplate (`go-gin-boilerplate`).

Includes JWT authentication backed by database sessions, email-or-phone login, Google OAuth, user CRUD with soft deletes, OpenAPI/Swagger docs, UUIDv7 primary keys, a WebSocket hub, and an email queue with a dedicated worker.

## Stack

- Actix Web 4 (+ `actix-ws`)
- Diesel 2 + r2d2 connection pool
- PostgreSQL
- RabbitMQ via `lapin`
- SMTP via `lettre`, templates via `handlebars`
- JWT (`jsonwebtoken`) + database-backed sessions
- `bcrypt` password hashing
- `utoipa` + Swagger UI
- UUIDv7 identifiers (`Uuid::now_v7()`)

## Requirements

- Rust stable and a C compiler (`xcode-select --install` on macOS, `build-essential` on Debian/Ubuntu)
- A running PostgreSQL server (for example `brew install postgresql@16` or Postgres.app)
- RabbitMQ (only needed for the mail queue/worker)

Diesel's `libpq` is compiled from source (`pq-sys` `bundled_without_openssl`), so no system PostgreSQL client library is needed. This build has no PostgreSQL TLS support: the connection URL uses `sslmode=disable`. Switch to system `libpq` with OpenSSL if the database requires encrypted connections.

## Quick Start

1. Create a PostgreSQL database and copy the environment file (the bundled client works with the default local PostgreSQL port):

   ```sh
   cp .env.example .env
   ```

   Fill in `DATABASE_*` and `JWT_SECRET` (required). `RABBITMQ_URL` is optional: without it the API still runs and `POST /api/mail/send` returns `503`.

2. Start the API:

   ```sh
   cargo run --bin server
   ```

3. Open Swagger UI: <http://localhost:8080/swagger-ui/>  
   Raw OpenAPI document: <http://localhost:8080/api-docs/openapi.json>

### Mail worker

The worker consumes `email_queue` and sends templated mail over SMTP:

```sh
MAIL_HOST=smtp.example.com \
MAIL_PORT=587 \
MAIL_USERNAME=user \
MAIL_PASSWORD=secret \
MAIL_FROM_EMAIL=noreply@example.com \
MAIL_FROM_NAME="My App" \
MAIL_TEMPLATES_DIR=templates \
RABBITMQ_URL=amqp://admin:secretpassword@localhost:5672/ \
cargo run --bin worker
```

### Docker

```sh
cd .docker/env
cp .app.env.example .app.env
cp .db.env.example .db.env
cp .rabbit.env.example .rabbit.env
cp .worker.env.example .worker.env
cd ../..
docker compose -f .docker/docker-compose.yaml up --build
```

Compose starts the API, worker, PostgreSQL and RabbitMQ (management UI on <http://localhost:15672>).

## Endpoints

| Method | Path                     | Auth | Description              |
| ------ | ------------------------ | ---- | ------------------------ |
| POST   | `/api/auth/register`     | —    | Register and receive JWT |
| POST   | `/api/auth/login`        | —    | Login with email or phone |
| POST   | `/api/auth/logout`       | JWT  | Revoke current session   |
| GET    | `/api/auth/oauth?authProvider=google` | — | Get Google login URL |
| POST   | `/api/auth/google/login?code=&state=` | — | Google OAuth callback |
| GET    | `/api/users`             | JWT  | List active users        |
| GET    | `/api/users/me`          | JWT  | Current user             |
| PATCH  | `/api/users/me`          | JWT  | Update current user      |
| DELETE | `/api/users/me`          | JWT  | Soft-delete current user |
| GET    | `/api/admin/users`       | Admin | List users              |
| POST   | `/api/admin/users`       | Admin | Create a user           |
| GET    | `/api/admin/users/{id}`  | Admin | Get a user              |
| PATCH  | `/api/admin/users/{id}`  | Admin | Update a user/role      |
| DELETE | `/api/admin/users/{id}`  | Admin | Soft-delete a user      |
| POST   | `/api/mail/send?email=`  | JWT  | Queue a welcome email    |
| GET    | `/ws?token=<JWT>`        | JWT  | WebSocket connection     |
| GET    | `/health`                | —    | Health check             |
| GET    | `/swagger-ui/`           | —    | Swagger UI               |
| GET    | `/api-docs/openapi.json` | —    | OpenAPI document         |

Authenticated HTTP requests use `Authorization: Bearer <token>`.

Login accepts an email or a phone in `identify`:

```json
{"identify": "user@example.com", "password": "secret"}
{"identify": "+380501112233", "password": "secret"}
```

`email` is accepted as an alias for `identify`.

### Default admin

On startup the server ensures at least one admin exists:

- If no active admin is found, it creates one from `ADMIN_EMAIL` and `ADMIN_PASSWORD`.
- If that email already belongs to a regular user, that user is promoted to admin.
- Defaults are `admin@example.com` / `admin-password`; a warning is logged. Change both before deploying.

Roles are `user` and `admin`. Only admins can use the `/api/admin/*` endpoints.

## WebSocket

Connect with the JWT as a query parameter:

```text
ws://localhost:8080/ws?token=<JWT>
```

Browsers cannot set an `Authorization` header on the WebSocket handshake, so the JWT is passed as a query parameter.

Client messages:

```json
{"action": "subscribe", "topic": "example_topic"}
{"action": "unsubscribe", "topic": "example_topic"}
```

Server messages:

```json
{"topic": "example_topic", "event": "example_event", "data": {}}
```

The hub (`websocket/manager.rs`) exposes `publish_to_user` and `publish_to_users` so business code can push events. The demo accepts only `example_topic`; invalid actions/topics get an `error` event.

## Mail Queue

```text
Controller → RabbitMQ (email_queue) → worker → SMTP
```

- `POST /api/mail/send?email=...` publishes an `EmailJob` (`models/queue.rs`) with the `welcome.html` template.
- The worker renders the Handlebars template from `templates/` and sends it over SMTP.
- Malformed jobs are nacked without requeue; SMTP failures are requeued.
- If RabbitMQ is not configured or unreachable at startup, the API keeps running with the queue disabled.

## Google OAuth

Set the Google credentials in `.env`:

```sh
APP_GOOGLE_CLIENT_ID=...
APP_GOOGLE_CLIENT_SECRET=...
APP_GOOGLE_CALLBACK_URL=http://localhost:3000/auth/google/callback
```

Flow:

1. `GET /api/auth/oauth?authProvider=google` returns a Google consent URL with a signed, 10-minute `state`.
2. Redirect the user to that URL. Google redirects back to your callback (a frontend route); the frontend extracts `code` and `state`.
3. `POST /api/auth/google/login?code=<code>&state=<state>` validates the state, exchanges the code, fetches the Google profile, and returns a JWT.
   - New Google users are created with a random password, role `user`, and `auth_provider = google`.
   - Existing users with the same Google email are reused.

If the three `APP_GOOGLE_*` variables are missing, the endpoints return `503`.

## Project Architecture

```text
Client
   │
   ▼
HTTP Layer (routes, controllers, middleware)
   │
   ▼
Service Layer (business logic)
   │
   ▼
Repository Layer (Diesel queries)
   │
   ▼
PostgreSQL
```

Background email work:

```text
Service/Controller → Queue (RabbitMQ) → Worker → SMTP
```

### `app/`

Application entry points, dependency wiring and the HTTP layer.

- `cmd/server/main.rs` — API bootstrap: logger, storage directory, container, HTTP server.
- `cmd/worker/main.rs` — worker bootstrap: config, mail service, RabbitMQ consumer.
- `container.rs` — connection pool, embedded migrations, repositories, services, controllers, queue and WebSocket manager.
- `worker/email.rs` — email consumer: parse, render/send, ack/nack.
- `migrations/` — Diesel migrations, embedded into the binary at compile time.
- `http/routes.rs` + `http/routes/` — route registration (`auth`, `user`, `admin`, `mail`, `/ws`, health, Swagger).
- `http/controller.rs` + `http/controller/` — request parsing, validation and responses.
- `http/middleware/auth_middleware.rs` — Bearer JWT (HTTP) and `?token=` (WebSocket) authentication.
- `http/requests.rs` — payload validation helper.
- `http/server.rs` — CORS, logging, JSON limits and server startup.

### `config/`

Environment configuration loaded once into statics: `CONFIGURATION` for the API and `WORKER_CONFIGURATION` for the worker.

### `models/`

Domain and API types: `User`, `Session`, Diesel schema, request/response DTOs, email jobs and WebSocket messages.

### `repositories/`

Data access layer. `UserRepository` and `SessionRepository` wrap Diesel queries and share an r2d2 pool. No business logic lives here.

### `services/`

Business logic: registration/login/logout, Google OAuth, session checks, profile updates, soft deletes, password hashing and SMTP mail rendering.

### `queue/`

RabbitMQ connection, `email_queue` declaration, publish and consume helpers.

### `websocket/`

Connection manager, per-user subscriptions and the Actix WebSocket session loop.

### `shared/`

Cross-cutting HTTP helpers, currently the `ErrorResponse` shape used by every endpoint.

### `templates/`

Handlebars email templates. `welcome.html` is used by the demo mail endpoint.

### Not ported

Built-in HTTPS certificates. Terminate TLS at a reverse proxy instead.

## Request Flow

```text
Route → Middleware (JWT + session) → Controller → Service → Repository → PostgreSQL
```

## Schema and database resets

Migrations are consolidated: `app/migrations` creates the final schema directly. Edit the existing migration files instead of stacking new ones.

`CREATE_DROP_MODE=true` makes the server drop `users`, `sessions` and the Diesel migration history, re-run migrations, and seed a demo user (`john@example.com` / `john`) before creating the admin. It is destructive; use it on local databases only and set it back to `false` afterwards.

All user IDs and session identifiers are UUIDv7 values generated in Rust before insert. The `users.id` column is `UUID PRIMARY KEY`.

## Development

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Migrations live in `app/migrations` (configured in `diesel.toml`). The Diesel `schema.rs` is generated into `models/schema.rs`. To rebuild a local database after editing a migration, run once with `CREATE_DROP_MODE=true`.
