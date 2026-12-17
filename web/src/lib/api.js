import { appState } from './state.svelte.js';
import { slugify } from './utils.js';

export async function fetchVideos() {
  try {
    appState.isLoading = true;
    // Backend now answers with the Page envelope { items, total, limit, offset };
    // ask for the max page size so the current UI still sees the whole collection.
    const res = await fetch('/api/videos?limit=500&offset=0');
    if (res.ok) {
      const data = await res.json();
      appState.videos = Array.isArray(data) ? data : data.items || [];
    }
  } catch (err) {
    appState.addToast(`Gagal memuat video: ${err.message}`, 'error');
  } finally {
    appState.isLoading = false;
  }
}

export async function fetchFolders() {
  try {
    const res = await fetch('/api/folders');
    if (res.ok) {
      appState.folders = await res.json();
      appState.parseCurrentUrl();
    }
  } catch (err) {
    console.error('Failed to fetch folders:', err);
  }
}

export async function pinVideo(id, isPinned) {
  try {
    const res = await fetch(`/api/videos/${id}/pin`, {
      method: 'PATCH',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ is_pinned: isPinned }),
    });
    if (res.ok) {
      const updated = await res.json();
      updateVideoInState(updated);
      appState.addToast(isPinned ? 'Video disematkan' : 'Sematkan dibatalkan', 'success');
    }
  } catch (err) {
    appState.addToast(`Gagal pin video: ${err.message}`, 'error');
  }
}

export async function deleteVideo(id) {
  try {
    const res = await fetch(`/api/videos/${id}`, { method: 'DELETE' });
    if (res.ok) {
      appState.videos = appState.videos.filter((v) => v.id !== id);
      appState.addToast('Video berhasil dihapus', 'success');
      if (appState.activeVideoId === id) {
        appState.navigate('/');
      }
    }
  } catch (err) {
    appState.addToast(`Gagal menghapus video: ${err.message}`, 'error');
  }
}

export async function updateVideoTitle(id, title) {
  try {
    const res = await fetch(`/api/videos/${id}`, {
      method: 'PATCH',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ title }),
    });
    if (res.ok) {
      const updated = await res.json();
      updateVideoInState(updated);
      appState.addToast('Judul berhasil diubah', 'success');
    }
  } catch (err) {
    appState.addToast(`Gagal mengubah judul: ${err.message}`, 'error');
  }
}

export function updateVideoInState(video) {
  const idx = appState.videos.findIndex((v) => v.id === video.id);
  if (idx !== -1) {
    const copy = [...appState.videos];
    copy[idx] = { ...copy[idx], ...video };
    appState.videos = copy;
  } else {
    appState.videos = [video, ...appState.videos];
  }
}

export async function deleteFolder(id) {
  try {
    const res = await fetch(`/api/folders/${id}`, { method: 'DELETE' });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    // vidme-folder-delete (07-12-26): samakan state dari server supaya efek
    // backend (video folder_id=NULL, subfolder naik ke parent) ikut terlihat.
    await fetchFolders();
    await fetchVideos();
    if (appState.activeFolderId === id) {
      appState.navigate('/');
    }
    appState.addToast('Folder dihapus', 'success');
    return true;
  } catch (err) {
    appState.addToast(`Gagal menghapus folder: ${err.message}`, 'error');
    return false;
  }
}

// vidme-folder-action-menu (16-12-26): rename folder via PATCH yang
// sudah ada di backend (routes/mod.rs PATCH /api/folders/:id).
export async function renameFolder(id, name) {
  try {
    const wasActive = appState.activeFolderId === id;
    const res = await fetch(`/api/folders/${id}`, {
      method: 'PATCH',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ name }),
    });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    await fetchFolders();
    if (wasActive) {
      appState.navigate(`/${slugify(name)}`);
    }
    appState.addToast('Folder diganti nama', 'success');
    return true;
  } catch (err) {
    appState.addToast(`Gagal mengganti nama folder: ${err.message}`, 'error');
    return false;
  }
}

export function initSSE() {
  const es = new EventSource('/api/events');

  es.onmessage = (e) => {
    try {
      const data = JSON.parse(e.data);
      if (data.type === 'video' && data.video) {
        updateVideoInState(data.video);
      } else if (data.type === 'video:deleted' && data.id) {
        appState.videos = appState.videos.filter((v) => v.id !== data.id);
      } else if (
        (data.type === 'folder:created' || data.type === 'folder:updated' || data.type === 'folder:deleted') &&
        data.id
      ) {
        // vidme-folder-sse (07-12-26): folder berubah di tab lain / WebDAV.
        // Refetch daftar folder (tree + video_count) — murah dan selalu benar.
        const wasActive = appState.activeFolderId === data.id;
        fetchFolders().then(() => {
          if (data.type === 'folder:deleted' && wasActive) {
            appState.navigate('/');
          }
        });
        if (data.type === 'folder:deleted') {
          // Video di folder terhapus jadi folder_id=NULL di backend.
          fetchVideos();
        }
      }
    } catch (err) {
      console.error('SSE message parse error:', err);
    }
  };

  es.onerror = () => {
    // EventSource auto-reconnects
  };

  return es;
}

export async function fetchSuggestions() {
  try {
    const res = await fetch('/api/suggestions');
    if (res.ok) {
      appState.suggestions = await res.json();
    }
  } catch (err) {
    console.error('Failed to fetch suggestions:', err);
  }
}

export async function bulkDeleteVideos(ids) {
  if (!ids || ids.length === 0) return { ok: 0, failed: 0 };
  // vidme-bulk-delete-jujur (07-12-26): cek res.ok per video. Yang gagal tetap
  // tampil + tetap terpilih; toast di SelectBar menghitung sukses/gagal.
  const results = await Promise.allSettled(
    ids.map(async (id) => {
      const res = await fetch(`/api/videos/${id}`, { method: 'DELETE' });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      return id;
    })
  );
  const deletedIds = new Set();
  let failed = 0;
  results.forEach((r) => {
    if (r.status === 'fulfilled') deletedIds.add(r.value);
    else failed += 1;
  });
  const ok = deletedIds.size;
  if (ok > 0) {
    appState.videos = appState.videos.filter((v) => !deletedIds.has(v.id));
  }
  appState.selectedIds = appState.selectedIds.filter((id) => !deletedIds.has(id));
  if (failed === 0) {
    appState.isSelectMode = false;
    appState.addToast(`${ok} video berhasil dihapus`, 'success');
  } else if (ok === 0) {
    appState.addToast(`Semua ${ids.length} video gagal dihapus`, 'error', 5000);
  }
  // Partial (0 < ok < total): toast jujur dibuat pemanggil (SelectBar) —
  // `N terhapus, M gagal`. Di sini sengaja tidak toast sukses penuh.
  return { ok, failed };
}

export async function bulkPinVideos(ids, isPinned) {
  if (!ids || ids.length === 0) return;
  try {
    await Promise.all(
      ids.map((id) =>
        fetch(`/api/videos/${id}/pin`, {
          method: 'PATCH',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ is_pinned: isPinned }),
        })
      )
    );
    appState.videos = appState.videos.map((v) =>
      ids.includes(v.id) ? { ...v, is_pinned: isPinned ? 1 : 0 } : v
    );
    appState.selectedIds = [];
    appState.isSelectMode = false;
    appState.addToast(`${ids.length} video ${isPinned ? 'disematkan' : 'batal disematkan'}`, 'success');
  } catch (err) {
    appState.addToast(`Gagal pin video: ${err.message}`, 'error');
  }
}

export async function fetchAlbums() {
  try {
    const res = await fetch('/api/albums');
    if (res.ok) {
      appState.albums = await res.json();
      appState.parseCurrentUrl();
    }
  } catch (err) {
    console.error('Failed to fetch albums:', err);
  }
}

export async function fetchAlbumVideoIds(albumId) {
  const res = await fetch(`/api/albums/${albumId}/videos?limit=500&offset=0`);
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  const data = await res.json();
  // Tolerate both shapes: paginated Page { items } and the legacy plain array.
  return Array.isArray(data) ? data : data.items || [];
}

export async function createAlbum(name, opts = {}) {
  try {
    const res = await fetch('/api/albums', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ name, ...opts }),
    });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const album = await res.json();
    appState.albums = [...appState.albums, album];
    appState.addToast('Album dibuat', 'success');
    return album;
  } catch (err) {
    appState.addToast(`Gagal membuat album: ${err.message}`, 'error');
    return null;
  }
}

export async function updateAlbum(id, payload) {
  try {
    const res = await fetch(`/api/albums/${id}`, {
      method: 'PATCH',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const album = await res.json();
    appState.albums = appState.albums.map((a) => (a.id === id ? album : a));
    appState.addToast('Album diperbarui', 'success');
    return album;
  } catch (err) {
    appState.addToast(`Gagal memperbarui album: ${err.message}`, 'error');
    return null;
  }
}

export async function deleteAlbum(id) {
  try {
    const res = await fetch(`/api/albums/${id}`, { method: 'DELETE' });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    appState.albums = appState.albums.filter((a) => a.id !== id);
    const { [id]: _, ...members } = appState.albumMembers;
    appState.albumMembers = members;
    appState.addToast('Album dihapus (video tetap aman)', 'success');
    return true;
  } catch (err) {
    appState.addToast(`Gagal menghapus album: ${err.message}`, 'error');
    return false;
  }
}

export async function uploadAlbumCover(albumId, file) {
  try {
    const form = new FormData();
    form.append('file', file);
    const res = await fetch(`/api/albums/${albumId}/cover`, { method: 'POST', body: form });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const album = await res.json();
    appState.albums = appState.albums.map((a) => (a.id === albumId ? album : a));
    appState.addToast('Cover album diunggah', 'success');
    return album;
  } catch (err) {
    appState.addToast(`Gagal unggah cover: ${err.message}`, 'error');
    return null;
  }
}

export async function setAlbumCoverVideo(albumId, videoId) {
  return updateAlbum(albumId, { cover_video_id: videoId });
}

export async function addVideoToAlbum(videoId, albumId) {
  await bulkAddToAlbum([videoId], albumId);
}

export async function removeVideoFromAlbum(videoId, albumId) {
  await bulkRemoveFromAlbum([videoId], albumId);
}

export async function setVideoTags(id, tags) {
  const norm = String(tags || '')
    .split(',')
    .map((t) => t.trim().toLowerCase())
    .filter(Boolean)
    .join(',');
  try {
    const res = await fetch(`/api/videos/${id}`, {
      method: 'PATCH',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ tags: norm }),
    });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const updated = await res.json();
    updateVideoInState(updated);
    appState.addToast('Tag disimpan', 'success');
    return updated;
  } catch (err) {
    appState.addToast(`Gagal set tag: ${err.message}`, 'error');
    return null;
  }
}

export async function bulkSetTags(ids, tags) {
  if (!ids || ids.length === 0) return;
  const norm = tags.toLowerCase();
  try {
    await Promise.all(
      ids.map((id) =>
        fetch(`/api/videos/${id}`, {
          method: 'PATCH',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ tags: norm }),
        })
      )
    );
    appState.videos = appState.videos.map((v) => (ids.includes(v.id) ? { ...v, tags: norm } : v));
    appState.selectedIds = [];
    appState.isSelectMode = false;
    appState.addToast(`Tag disimpan untuk ${ids.length} video`, 'success');
  } catch (err) {
    appState.addToast(`Gagal set tag: ${err.message}`, 'error');
  }
}

export async function bulkAddToAlbum(ids, albumId) {
  if (!ids || ids.length === 0) return;
  try {
    const res = await fetch(`/api/albums/${albumId}/videos`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ video_ids: ids }),
    });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    appState.selectedIds = [];
    appState.isSelectMode = false;
    appState.addToast(`${ids.length} video ditambahkan ke album`, 'success');
    await appState.fetchAllAlbumMemberships();
  } catch (err) {
    appState.addToast(`Gagal menambahkan ke album: ${err.message}`, 'error');
  }
}

export async function bulkRemoveFromAlbum(ids, albumId) {
  if (!ids || ids.length === 0) return;
  try {
    const res = await fetch(`/api/albums/${albumId}/videos`, {
      method: 'DELETE',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ video_ids: ids }),
    });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    appState.addToast(`${ids.length} video dihapus dari album`, 'success');
    await appState.fetchAllAlbumMemberships();
  } catch (err) {
    appState.addToast(`Gagal menghapus dari album: ${err.message}`, 'error');
  }
}

export async function bulkMoveFolder(ids, folderId) {
  if (!ids || ids.length === 0) return;
  try {
    const responses = await Promise.all(
      ids.map((id) =>
        fetch(`/api/videos/${id}`, {
          method: 'PATCH',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ folder_id: folderId }),
        })
      )
    );
    const failed = responses.filter((r) => !r.ok);
    if (failed.length > 0) {
      appState.addToast(`Gagal memindahkan folder: ${failed.length}/${ids.length} video gagal (HTTP ${failed[0].status})`, 'error');
      return;
    }
    appState.videos = appState.videos.map((v) => (ids.includes(v.id) ? { ...v, folder_id: folderId } : v));
    appState.selectedIds = [];
    appState.isSelectMode = false;
    if (folderId) {
      const folder = appState.folders.find((f) => f.id === folderId);
      appState.addToast(`${ids.length} video dipindahkan ke "${folder ? folder.name : 'folder tujuan'}"`, 'success');
    } else {
      appState.addToast(`${ids.length} video dikeluarkan dari folder`, 'success');
    }
  } catch (err) {
    appState.addToast(`Gagal memindahkan folder: ${err.message}`, 'error');
  }
}
