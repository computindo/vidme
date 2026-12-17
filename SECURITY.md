# Security Policy

## Reporting a vulnerability

Please report security issues privately by opening a
[security advisory](https://github.com/computindo/vidme/security/advisories/new)
or by emailing the maintainer listed on the GitHub profile. Do not open a public
issue for vulnerabilities.

Include: affected version or commit, steps to reproduce, and impact. You can
expect an initial response within 7 days.

## Access model (Public Read / Private Write)

- **Public (no login):** reading the library — video list and metadata, stream,
  thumbnails, storyboards, clips, album covers, single download, bulk download
  (rate limited), suggestions and the event stream.
- **Private (login required):** every mutation — create/edit/delete videos,
  folders, albums, covers, pin, tags, all TUS upload endpoints, and the full
  WebDAV tree (read and write).
- Sessions use an `HttpOnly; Secure; SameSite=Lax` cookie for browsers and
  `Authorization: Bearer <token>` for native clients. Long-lived trusted devices
  are opt-in per login.
- WebDAV uses Basic Auth where the password is a personal WebDAV token. Tokens
  are stored hashed (SHA-256) and can be revoked at any time.
- Passwords are stored as Argon2id hashes. Login and bulk download are rate
  limited.

## Deployment notes

- Configure `ADMIN_USER` / `ADMIN_PASS` before first boot on a fresh database.
  The bootstrap credentials are only used while the users table is empty.
- Set `CORS_ALLOWED_ORIGINS` to the exact origins that serve the web app.
- Terminate TLS in front of the server and keep the storage directory private.
- Run a recent release image; see the release notes for security fixes.
