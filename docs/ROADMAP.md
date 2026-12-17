# Roadmap

Working notes on what comes after the current release. Everything here is a
plan, not a commitment.

## Near term

- **Pause / resume UI for TUS uploads** — the backend tracks uploads in SQLite
  and supports resuming via `HEAD` offset; the web uploader still needs an
  explicit pause/resume control and a clear per-file state display.
- **Client app** — a first-party native client (desktop/mobile) using the
  bearer-token transport. Public read endpoints stay unchanged; the client will
  add its own download/caching layer.
- **Uploader dashboard** — per-user view of own uploads with storage usage.

## Mid term

- **Third role** — extend the role model beyond `admin` and `uploader` (e.g. a
  read-only shared account and/or a viewer role with private libraries). The
  `users.role` column is stored as extensible text so new roles can be added
  without a schema rewrite.
- **Per-user libraries** — optional private collections alongside the public
  library.
- **Upload sessions across devices** — trusted device management page in the web
  UI.

## Longer term

- Subtitles and multi-audio tracks.
- Smart collections / saved filters.
- Storage quotas per user.
- Webhook / API tokens for automation.
