# Contributing to Vidme

Thanks for taking the time to contribute.

## Development setup

Requirements:

- Rust (stable) with `rustfmt` and `clippy`
- Node.js 22+ and npm
- `ffmpeg` / `ffprobe` on `PATH` for media features

```bash
# backend
cargo check
cargo test

# frontend
cd web && npm ci && npm run build

# run locally
cp .env.template .env        # set ADMIN_USER / ADMIN_PASS
cargo run --bin vidme-backend
```

Tests live in `tests/` and run against a temporary SQLite database; keep new
tests there (do not add inline test modules that depend on panics or unwraps
inside request handlers).

## Before opening a pull request

- `cargo fmt --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test`
- `cd web && npm run build`

## Branches

- Target the `dev` branch with new work; `main` is the stable line and is only
  updated from `dev`.
- Keep commits small and descriptive. Use the project author identity when you
  commit; do not include unrelated formatting churn.

## Database changes

Add a new numbered migration step in `src/db/migrations.rs` (guarded with
`PRAGMA user_version`) instead of ad-hoc `ALTER TABLE` calls. Migrations must be
idempotent and additive so existing databases upgrade in place.

## Reporting security issues

See [SECURITY.md](SECURITY.md).
