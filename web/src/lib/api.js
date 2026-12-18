// vidme-v020-api: satu pintu request. Semua error backend `{ error, code }` dibaca,
// 401 -> handler global (logout + buka modal login), 403 -> notifier toast.
// Tidak mengimpor state/auth supaya tidak ada circular import; keduanya mendaftar
// lewat setUnauthorizedHandler() / setErrorNotifier().

export class ApiError extends Error {
  constructor(status, code, message) {
    super(message || `HTTP ${status}`);
    this.name = 'ApiError';
    this.status = status;
    this.code = code || null;
  }
}

let _onUnauthorized = null;
let _notifyError = null;

export function setUnauthorizedHandler(fn) {
  _onUnauthorized = fn;
}

export function setErrorNotifier(fn) {
  _notifyError = fn;
}

export async function apiFetch(path, { method = 'GET', body, headers, signal, skipAuthHandler = false } = {}) {
  const init = { method, signal, credentials: 'same-origin', headers: { ...(headers || {}) } };
  if (body instanceof FormData) {
    init.body = body;
  } else if (body !== undefined && body !== null) {
    init.headers['Content-Type'] = 'application/json';
    init.body = typeof body === 'string' ? body : JSON.stringify(body);
  }

  let res;
  try {
    res = await fetch(path, init);
  } catch (err) {
    if (err && err.name === 'AbortError') throw err;
    throw new ApiError(0, 'network', 'Tidak bisa menghubungi server');
  }

  if (res.status === 204) return null;

  const ct = res.headers.get('content-type') || '';
  let data = null;
  if (ct.includes('json')) {
    data = await res.json().catch(() => null);
  } else {
    data = await res.text().catch(() => '');
  }

  if (!res.ok) {
    const code = data && typeof data === 'object' ? data.code : null;
    const message = data && typeof data === 'object' ? data.error : null;
    const err = new ApiError(res.status, code, message);
    // skipAuthHandler: probe sesi (bootstrap /me) tidak boleh membuka modal login.
    if (res.status === 401 && !skipAuthHandler && _onUnauthorized) _onUnauthorized(err);
    if (res.status === 403 && _notifyError) _notifyError(err);
    throw err;
  }
  return data;
}

function qs(params) {
  const sp = new URLSearchParams();
  for (const [key, value] of Object.entries(params)) {
    if (value === undefined || value === null || value === '' || value === false) continue;
    sp.set(key, value === true ? '1' : String(value));
  }
  const s = sp.toString();
  return s ? `?${s}` : '';
}

/* ---------- reads ---------- */

export function fetchVideosPage({
  limit = 24,
  offset = 0,
  q,
  folderId,
  pinned,
  sort,
  tag,
  orientation,
  uncategorized,
} = {}) {
  return apiFetch(
    `/api/videos${qs({ limit, offset, q, folder_id: folderId, pinned, sort, tag, orientation, uncategorized })}`
  );
}

export function fetchVideo(id) {
  return apiFetch(`/api/videos/${encodeURIComponent(id)}`);
}

export function fetchTags() {
  return apiFetch('/api/tags');
}

export function fetchFolders() {
  return apiFetch('/api/folders');
}

export function fetchAlbums() {
  return apiFetch('/api/albums');
}

export function fetchSuggestions() {
  return apiFetch('/api/suggestions');
}

export async function fetchAlbumVideoIds(albumId) {
  const data = await apiFetch(`/api/albums/${albumId}/videos?limit=500&offset=0`);
  const items = Array.isArray(data) ? data : (data?.items ?? []);
  return items.map((v) => v.id);
}

/* ---------- video mutations ---------- */

export function updateVideo(id, payload) {
  return apiFetch(`/api/videos/${id}`, { method: 'PATCH', body: payload });
}

export function updateVideoTitle(id, title) {
  return updateVideo(id, { title });
}

export function setVideoTags(id, tags) {
  const norm = String(tags || '')
    .split(',')
    .map((t) => t.trim().toLowerCase())
    .filter(Boolean)
    .join(',');
  return updateVideo(id, { tags: norm });
}

export function pinVideo(id, isPinned) {
  return apiFetch(`/api/videos/${id}/pin`, { method: 'PATCH', body: { is_pinned: isPinned } });
}

export function deleteVideo(id) {
  return apiFetch(`/api/videos/${id}`, { method: 'DELETE' });
}

export async function bulkDeleteVideos(ids) {
  const results = await Promise.allSettled(ids.map((id) => deleteVideo(id)));
  const ok = results.filter((r) => r.status === 'fulfilled').length;
  return { ok, failed: ids.length - ok };
}

export async function bulkPinVideos(ids, isPinned) {
  const results = await Promise.allSettled(ids.map((id) => pinVideo(id, isPinned)));
  const ok = results.filter((r) => r.status === 'fulfilled').length;
  return { ok, failed: ids.length - ok };
}

export async function bulkSetTags(ids, tags) {
  const norm = String(tags || '')
    .split(',')
    .map((t) => t.trim().toLowerCase())
    .filter(Boolean)
    .join(',');
  const results = await Promise.allSettled(ids.map((id) => updateVideo(id, { tags: norm })));
  const ok = results.filter((r) => r.status === 'fulfilled').length;
  return { ok, failed: ids.length - ok };
}

export async function bulkMoveFolder(ids, folderId) {
  const results = await Promise.allSettled(
    ids.map((id) => updateVideo(id, { folder_id: folderId }))
  );
  const ok = results.filter((r) => r.status === 'fulfilled').length;
  return { ok, failed: ids.length - ok };
}

/* ---------- folders ---------- */

export function createFolder(name, parentId = null) {
  return apiFetch('/api/folders', { method: 'POST', body: { name, parent_id: parentId } });
}

export function renameFolder(id, name) {
  return apiFetch(`/api/folders/${id}`, { method: 'PATCH', body: { name } });
}

export function deleteFolder(id) {
  return apiFetch(`/api/folders/${id}`, { method: 'DELETE' });
}

/* ---------- albums ---------- */

export function createAlbum(name, opts = {}) {
  return apiFetch('/api/albums', { method: 'POST', body: { name, ...opts } });
}

export function updateAlbum(id, payload) {
  return apiFetch(`/api/albums/${id}`, { method: 'PATCH', body: payload });
}

export function deleteAlbum(id) {
  return apiFetch(`/api/albums/${id}`, { method: 'DELETE' });
}

export function uploadAlbumCover(albumId, file) {
  const form = new FormData();
  form.append('file', file);
  return apiFetch(`/api/albums/${albumId}/cover`, { method: 'POST', body: form });
}

export function setAlbumCoverVideo(albumId, videoId) {
  return updateAlbum(albumId, { cover_video_id: videoId });
}

export function bulkAddToAlbum(ids, albumId) {
  return apiFetch(`/api/albums/${albumId}/videos`, { method: 'POST', body: { video_ids: ids } });
}

export function bulkRemoveFromAlbum(ids, albumId) {
  return apiFetch(`/api/albums/${albumId}/videos`, { method: 'DELETE', body: { video_ids: ids } });
}

export const addVideoToAlbum = (videoId, albumId) => bulkAddToAlbum([videoId], albumId);
export const removeVideoFromAlbum = (videoId, albumId) => bulkRemoveFromAlbum([videoId], albumId);

/* ---------- auth ---------- */

export function login(username, password, trustDevice = false) {
  return apiFetch('/api/auth/login', {
    method: 'POST',
    body: { username, password, trust_device: !!trustDevice },
  });
}

export function logout() {
  return apiFetch('/api/auth/logout', { method: 'POST' });
}

export function fetchMe() {
  return apiFetch('/api/auth/me', { skipAuthHandler: true });
}

export function listSessions() {
  return apiFetch('/api/auth/sessions');
}

export function revokeSession(id) {
  return apiFetch(`/api/auth/sessions/${id}`, { method: 'DELETE' });
}

export function listWebdavTokens() {
  return apiFetch('/api/auth/webdav-tokens');
}

export function createWebdavToken(name) {
  return apiFetch('/api/auth/webdav-tokens', { method: 'POST', body: { name } });
}

export function revokeWebdavToken(id) {
  return apiFetch(`/api/auth/webdav-tokens/${id}`, { method: 'DELETE' });
}

/* ---------- admin users ---------- */

export function listUsers() {
  return apiFetch('/api/admin/users');
}

export function createUser(username, password, role = 'uploader') {
  return apiFetch('/api/admin/users', { method: 'POST', body: { username, password, role } });
}

export function updateUser(id, payload) {
  return apiFetch(`/api/admin/users/${id}`, { method: 'PATCH', body: payload });
}

export function deleteUser(id) {
  return apiFetch(`/api/admin/users/${id}`, { method: 'DELETE' });
}
