# AGENTS.md

Guide for contributors and coding agents working in this repository.

## Layout

- `src/` — Rust backend (Axum 0.7, sqlx/SQLite, tokio)
- `web/` — Svelte 5 + Vite + Tailwind SPA (built to `web/dist`, served by the backend)
- `docker/` — `docker-compose.yml` deployment template (`Dockerfile` lives at the repo root)
- `tests/` — integration tests

## Ground rules

1. Read the code before changing it; do not guess paths, flags or endpoints.
2. Keep the shared contracts stable: request/response shapes, `ApiError`
   (`{ "error", "code" }`), pagination (`{ items, total, limit, offset }`).
3. Do not widen the public surface unintentionally. Reading is public; every
   mutation requires an authenticated session and is checked for ownership.
4. No secrets in git. Configure through environment variables (see
   `.env.template`).
5. Database changes go through `src/db/migrations.rs` and `PRAGMA user_version`.
   Migrations are additive and idempotent.
6. Run before opening a PR:
   - `cargo fmt --check`
   - `cargo clippy --all-targets -- -D warnings`
   - `cargo test`
   - `cd web && npm run build`
7. Do not introduce new dependencies without updating `Cargo.toml` and
   `Cargo.lock` together.
8. Public repository hygiene: commit messages and code comments describe the
   change, not the tooling that produced it.
9. External processes (`ffmpeg`, `ffprobe`) must be invoked with a timeout,
   `kill_on_drop`, and an explicit protocol whitelist; never pass untrusted
   paths without `--`.

## Useful commands

```bash
cargo check
cargo test
cargo fmt
cargo clippy --all-targets -- -D warnings
cd web && npm ci && npm run build
docker build -t vidme:local .
```
