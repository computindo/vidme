# Architecture

## Overview

Vidme is a single-binary self-hosted video library:

```
Browser / native client / WebDAV client
        │
        ▼
Rust backend (Axum) ── SQLite (sqlx, WAL) + filesystem storage
        │
        ├── ffmpeg / ffprobe (media pipeline, background worker)
        ├── WebDAV inbox watcher (auto import)
        └── Svelte 5 SPA (web/dist, served as static files)
```

## Components

| Path | Responsibility |
|---|---|
| `src/main.rs` | Bootstrap: config, logging, migrations, background workers, router, listeners |
| `src/routes/` | HTTP handlers: videos, folders, albums, stream, download, TUS upload, WebDAV, events, auth, admin |
| `src/auth/` | Password hashing (Argon2id), sessions, trusted devices, WebDAV tokens, middleware, rate limiting |
| `src/db/` | Pool init, versioned migrations, queries per entity, models |
| `src/media/` | Probe (ffprobe), transcode/storyboard/microclip (ffmpeg), worker queue, inbox watcher |
| `src/error.rs` | Shared `ApiError` (`{ "error", "code" }`) response contract |
| `src/logging.rs` | Rolling daily log files with retention |
| `web/` | Svelte 5 SPA (build output `web/dist` embeds into the image at `/app/frontend`) |

## Storage layout (`STORAGE_PATH`)

```
vidme.sqlite            SQLite database (WAL mode)
original/               raw uploads
transcoded/             H.264 MP4 ready for streaming
thumbnails/             poster, storyboard, microclip files
covers/                 album covers (relative paths stored in DB)
staging/                in-progress transcode outputs
tus-chunks/             resumable upload chunks
webdav-inbox/           WebDAV upload inbox (+ .quarantine/)
logs/                   rolling daily logs
```

## Access model

Public read, private write.

- Public GETs: library listing and metadata, `/stream/:id`, `/thumb/:id`,
  `/storyboard/:id`, `/clip/:id`, `/cover-image/:albumId`, `/download/:id`,
  bulk download (rate limited), suggestions, `/api/events`.
- Private: all mutations, all `/api/upload/tus*`, and the full `/webdav/*` tree.
- Auth transports: `HttpOnly; Secure; SameSite=Lax` session cookie (web) and
  `Authorization: Bearer <token>` (native clients). Trusted devices extend
  session lifetime (sliding). WebDAV uses Basic Auth with per-user WebDAV
  tokens (hashed at rest).
- Roles: `admin` (manage users, revoke sessions, full control) and `uploader`
  (upload and manage own videos).

## Media pipeline

1. Upload arrives via TUS (`tus_uploads` state table, per-upload lock) or WebDAV
   (atomic write, stability check, probe, quarantine on failure).
2. A background worker probes with ffprobe (strict H.264 gate), then builds a
   faststart MP4, poster, 2×2 storyboard and an animated microclip.
3. Status changes are broadcast over SSE (`/api/events`).

## Database

Versioned with `PRAGMA user_version`. Baseline creates the full schema (all
columns used by the models), the auth tables (`users`, `sessions`,
`webdav_tokens`), `tus_uploads`, and indexes on the hot paths. Migrations are
additive and idempotent so existing databases upgrade in place.

## Configuration

See `.env.template`. Key variables: `PORT`, `STORAGE_PATH`, `ADMIN_USER`,
`ADMIN_PASS`, `CORS_ALLOWED_ORIGINS`, `SESSION_TTL_HOURS`, `TRUST_DEVICE_DAYS`.
