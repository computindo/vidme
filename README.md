<a href="https://github.com/computindo/vidme"><img src="web/public/icons/icon-192.png" alt="Vidme logo" title="vidme" align="right" height="60px" /></a>

# Vidme

[![Last Release](https://img.shields.io/github/v/release/computindo/vidme?logo=github&label=latest&style=flat-square)](https://github.com/computindo/vidme/releases)
[![Build](https://img.shields.io/github/actions/workflow/status/computindo/vidme/docker-build.yml?branch=main&logo=github&style=flat-square)](https://github.com/computindo/vidme/actions/workflows/docker-build.yml)

Vidme is a self-hosted video library and streaming server. It gives you your own private YouTube — browse, stream and upload your collection from any browser or phone.

**Note**: The `dev` branch may be in an unstable or even broken state during development. Please use [releases](https://github.com/computindo/vidme/releases) instead of the `dev` branch in order to get a stable set of builds.

## Features

- **Resumable TUS uploads** — adaptive chunk size (4 MB → 8 MB, picked from the speed of the last chunk), idempotent POST so an interrupted upload resumes in place, server-authoritative offset, **H.264 codec gate** on both client and server
- **FFmpeg pipeline** — `+faststart` remux, 2×2 **storyboard** (four frames at 0/25/50/75%), animated **hover microclip** (`.clip.mp4`, `libx264`), thumbnail; progress over SSE (`/api/events`)
- **WebDAV ingestion** (`/webdav/*`) — Basic Auth `PUT` from any client (CX File Explorer and friends), inbox watcher auto-import, **title+size dedup** (an identical retry no longer adds a duplicate row), `.folderid` sidecar picks the target folder
- **Library browsing** — folders, series, tags, search, pagination, hero carousel of recent uploads
- **Player** — Vidstack-based player with Vidme gestures: hold to play at 2×, double-click a side to seek 10 s
- **PWA** — installable web app (`manifest.webmanifest`, 192/512 + maskable icons)
- **Suggested deck** — a rotating set of suggestions, a new turn every 3 hours
- **Downloads** — single video and bulk ZIP download
- **SQLite (sqlx)** — WAL mode, migrations on startup
- **Single container** — one small Alpine image with a static FFmpeg build bundled

## Installation

Vidme ships as a container image on the GitHub Container Registry: `ghcr.io/computindo/vidme`.

### Docker

```bash
docker run -d --name vidme \
  -p 4100:4100 \
  -v vidme-data:/storage \
  -e ADMIN_USER=admin \
  -e ADMIN_PASS=change-me \
  -e CORS_ALLOWED_ORIGINS=http://localhost:4100 \
  ghcr.io/computindo/vidme:latest
```

Or with the compose file in this repository (copy `.env.template` to `.env` first):

```bash
docker compose -f docker/docker-compose.yml up -d
```

Then open `http://localhost:4100`.

**Note**: create an admin account on first boot via `ADMIN_USER` / `ADMIN_PASS` (a
fresh database without these variables warns and refuses writes). Uploads and
WebDAV require login; WebDAV clients authenticate with a personal WebDAV token
created from the web UI — there is no shared static password.

### Build from source

```bash
# frontend
cd web && npm ci && npm run build

# backend
cd .. && cargo build --release
./target/release/vidme-backend   # expects STORAGE_PATH to exist
```

Inside the container the frontend is served from `/app/frontend` (see `resolve_frontend_path()` in `main.rs`). The image also bundles the `reprobe` maintenance binary.

## Configuration

| Variable | Default | Description |
|---|---|---|
| `PORT` | `4100` | Listen port |
| `STORAGE_PATH` | `/storage` | Database, media, `tus-chunks/` and `webdav-inbox/` |
| `ADMIN_USER` | — | Bootstrap admin username (only used while the users table is empty) |
| `ADMIN_PASS` | — | Bootstrap admin password (only used while the users table is empty) |
| `CORS_ALLOWED_ORIGINS` | — | Comma-separated allowed browser origins |
| `SESSION_TTL_HOURS` | `24` | Session lifetime |
| `TRUST_DEVICE_DAYS` | `90` | Sliding lifetime for trusted-device sessions |
| `RUST_LOG` | `vidme_backend=info,tower_http=info` | Log filter (set in the image) |

## API

| Route | Description |
|---|---|
| `GET /api/videos`, `GET /api/videos/:id` | Library listing and a single video |
| `PATCH /api/videos/:id`, `DELETE /api/videos/:id`, `PATCH /api/videos/:id/pin` | Edit title/tags/folder, delete, pin |
| `GET /api/suggestions` | Rotating suggested deck |
| `GET/POST /api/folders`, `PATCH/DELETE /api/folders/:id` | Folders |
| `GET/POST /api/albums`, `GET/PATCH/DELETE /api/albums/:id` | Series (stored as albums) |
| `GET/POST/DELETE /api/albums/:id/videos`, `POST /api/albums/:id/cover` | Series membership and cover |
| `POST /api/upload/tus`, `GET/HEAD/PATCH/DELETE /api/upload/tus/:id` | Resumable TUS upload |
| `ANY /webdav/*path` | WebDAV: `OPTIONS`, `PROPFIND`, `GET`, `PUT`, `DELETE`, `MKCOL` |
| `GET /stream/:id`, `/thumb/:id`, `/storyboard/:id`, `/clip/:id`, `/cover-image/:albumId` | Media and artwork |
| `GET /download/:id`, `POST /api/videos/bulk-download` | Single and bulk downloads |
| `GET /api/events` | SSE realtime events |

## Development

### Project layout

- `src/` — Rust backend (Axum): `main.rs`, `routes/`, `db/`, `media/`, `config.rs`
- `web/` — Svelte 5 + Vite + Tailwind SPA; built to `web/dist` and served by the backend
- `docker/` — `docker-compose.yml`; the multi-stage `Dockerfile` lives at the repo root
- `tests/` — integration tests

### Branches and releases

`main` is the stable line: every push to `main` builds the `:latest` image, and annotated release tags `vX.Y.Z` build the matching `:<tag>` image. `dev` is the integration branch; pushes to `dev` build `:dev` for review. Merges from `dev` into `main` are merge commits.

## License

MIT — see [LICENSE](LICENSE).
