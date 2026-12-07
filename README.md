# Vidme 🎬

Self-hosted video streaming, cataloging, and automated processing service.
Backend **Rust (Axum)** + frontend **Svelte 5 SPA**, SQLite embedded, FFmpeg pipeline.

> Arsip rewrite: implementasi Node.js lama ada di [`computindo/vidme-archive`](https://github.com/computindo/vidme-archive) (read-only). Repo ini adalah versi Rust.

---

## 📁 Project Structure

```text
vidme/
├── backend-rust/                 # Axum server (:4100)
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs               # Router + SPA fallback + static root
│       ├── config.rs             # Env: PORT, STORAGE_PATH, WEBDAV_*
│       ├── state.rs              # AppState (pool, SSE, worker, in-flight TUS)
│       ├── db/                   # sqlx SQLite: videos, folders, albums
│       ├── media/                # probe (ffprobe), ffmpeg worker, inbox watcher
│       └── routes/               # REST + TUS + WebDAV handlers
├── frontend-svelte/              # Svelte 5 + Vite + Tailwind
│   ├── index.html
│   ├── public/                   # PWA manifest + icons
│   ├── dist/                     # Build output (disajikan server)
│   └── src/
│       ├── App.svelte
│       ├── components/           # Player, VideoGrid, UploadDrawer, ...
│       └── lib/                  # api.js, tus.js, chunkPolicy.js, state
├── docker/
│   ├── Dockerfile                # Multi-stage Rust + frontend image
│   └── docker-compose.yml
└── README.md
```

---

## 🌟 Key Features

- **Svelte 5 SPA** — hero carousel recent uploads, grid katalog, album & tag pages, PWA installable (`manifest.webmanifest`, icons 192/512/maskable).
- **Resumable TUS upload** (`/api/upload/tus`) — chunk adaptif 4MB → 8MB berdasarkan kecepatan chunk terakhir (hysteresis 0.9–1.0 MB/s, `chunkPolicy.js`), POST idempotent (resume upload in-flight), offset otoritas di server, codec gate H.264 di client **dan** server.
- **FFmpeg pipeline** — fast-start remux `-c copy`, storyboard grid, microclip hover preview (`.clip.webm` libsvtav1), thumbnail; status jalan via SSE (`/api/events`).
- **WebDAV ingestion** (`/webdav/*`, Basic Auth) — PUT dari client mana pun (CX File Explorer dll), watcher inbox impor otomatis, **dedup title+size** (retry identik tak lagi jadi baris ganda), sidecar `.folderid` untuk target folder.
- **SQLite (sqlx)** — WAL, migrasi saat start, template DB di storage path.

---

## ⚙️ Configuration (env)

| Var | Default | Keterangan |
|---|---|---|
| `PORT` | `4100` | Listen port |
| `STORAGE_PATH` | `/storage` | DB + media + `tus-chunks/` + `webdav-inbox/` |
| `WEBDAV_USER` | `vidme` | Basic Auth user — **ganti di produksi** |
| `WEBDAV_PASS` | `vidme123` | Basic Auth pass — **ganti di produksi** |

---

## 🚀 Deployment

### Docker (disarankan)

Image terbit ke GHCR dari CI: `ghcr.io/computindo/vidme`.

```bash
docker compose -f docker/docker-compose.yml up -d
```

Akses: `http://localhost:4100`.

### Build lokal

```bash
# frontend
cd frontend-svelte && npm ci && npm run build

# backend
cd ../backend-rust && cargo build --release
./target/release/vidme-backend   # butuh STORAGE_PATH terisi
```

Di dalam container frontend disajikan dari `/app/frontend` (lihat `resolve_frontend_path()` di `main.rs`).

---

## 🔌 API utama

| Route | Keterangan |
|---|---|
| `GET /api/videos`, `/api/videos/:id` | Katalog |
| `PATCH /api/videos/:id`, `/pin` | Edit judul/tag/folder, pin |
| `GET/POST /api/folders`, `/api/albums` | Folder & album |
| `POST /api/upload/tus` + `HEAD/PATCH/DELETE /api/upload/tus/:id` | TUS resumable |
| `ANY /webdav/*path` | WebDAV (PROPFIND/GET/PUT/DELETE/MKCOL) |
| `GET /stream/:id`, `/thumb/:id`, `/storyboard/:id`, `/clip/:id` | Media |
| `GET /api/events` | SSE realtime |

Branch: `main` = rilis stabil (tag `vX.Y.Z` → image `:latest` + `:vX.Y.Z`), `dev` = integrasi (:4100 review). Merge `dev→main` wajib merge-commit; tag menunjuk merge commit.
