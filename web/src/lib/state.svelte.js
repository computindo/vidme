// vidme-v020-state: satu sumber kebenaran UI. Listing sekarang dari server
// (envelope {items,total,limit,offset}); filter q/tag/orientation/uncategorized/
// folder diteruskan ke API, bukan disaring lokal (kecuali peta album).
import { slugify } from './utils.js';
import {
  apiFetch,
  setErrorNotifier,
  fetchVideosPage,
  fetchVideo,
  fetchTags,
  fetchFolders,
  fetchAlbums,
  fetchSuggestions,
  fetchAlbumVideoIds,
} from './api.js';

export const PAGE_LIMIT = 24;

class GlobalState {
  /* listing */
  videos = $state([]);
  total = $state(0);
  page = $state(1);
  pageMode = $state(false);
  isLoading = $state(false);
  pinnedVideos = $state([]);
  recentVideos = $state([]);
  suggestions = $state([]);
  tags = $state([]);
  folders = $state([]);
  albums = $state([]);
  albumMembers = $state({});

  /* filters */
  q = $state('');
  tagFilter = $state(null);
  virtualView = $state(null); // "portrait" | "landscape" | "uncategorized"
  activeFolderId = $state(null);
  activeAlbumId = $state(null);
  activeTagSlug = $state(null);

  /* routes / player overlay */
  currentRoute = $state('grid');
  activeVideoId = $state(null);
  activeVideo = $state(null);
  playerOpen = $state(false);
  _lastBrowsePath = '/';

  /* ui */
  sidebarOpen = $state(
    typeof window !== 'undefined'
      ? window.innerWidth >= 1024
        ? localStorage.getItem('vidme_sidebar_collapsed') !== '1'
        : false
      : true
  );
  mobileSearchOpen = $state(false);
  uploadDrawerOpen = $state(false);
  settingsOpen = $state(false);
  activeUploads = $state([]);
  toasts = $state([]);

  /* select mode */
  isSelectMode = $state(false);
  selectedIds = $state([]);

  /* confirm dialog */
  confirmRequest = $state(null);
  _confirmResolve = null;
  _confirmBusy = $state(false);

  activeFolder = $derived(
    this.activeFolderId ? this.folders.find((f) => f.id === this.activeFolderId) || null : null
  );
  activeAlbum = $derived(
    this.activeAlbumId ? this.albums.find((a) => a.id === this.activeAlbumId) || null : null
  );
  albumExcludedIds = $derived.by(() => {
    const ids = new Set();
    for (const vids of Object.values(this.albumMembers)) {
      for (const id of vids) ids.add(id);
    }
    return ids;
  });
  /** Page items to render. Album members are NOT stripped here: the grid swaps
   *  the first member for an AlbumCard and skips the rest (substitution), so
   *  members still never appear as individual cards in browse. Search shows all. */
  visibleVideos = $derived(this.videos);
  totalPages = $derived(Math.max(1, Math.ceil(this.total / PAGE_LIMIT)));
  isHomeLanding = $derived(
    !this.q && !this.tagFilter && !this.virtualView && !this.activeFolderId && !this.pageMode && !this.tagFilter
  );

  /* ---------- loaders ---------- */

  _listParams() {
    const params = { limit: PAGE_LIMIT, offset: (this.page - 1) * PAGE_LIMIT };
    if (this.q) params.q = this.q;
    if (this.tagFilter) params.tag = this.tagFilter;
    if (this.virtualView === 'portrait') params.orientation = 'portrait';
    if (this.virtualView === 'landscape') params.orientation = 'landscape';
    if (this.virtualView === 'uncategorized') params.uncategorized = true;
    if (this.activeFolderId) params.folderId = this.activeFolderId;
    return params;
  }

  async loadVideos() {
    this.isLoading = true;
    try {
      const res = await fetchVideosPage(this._listParams());
      this.videos = res.items || [];
      this.total = res.total ?? this.videos.length;
      const maxPage = Math.max(1, Math.ceil(this.total / PAGE_LIMIT));
      if (this.page > maxPage) {
        this.page = maxPage;
        return this.loadVideos();
      }
      if (this.isHomeLanding) {
        const [pinned, recent] = await Promise.all([
          fetchVideosPage({ limit: PAGE_LIMIT, pinned: true }),
          fetchVideosPage({ limit: 10, sort: 'recent' }),
        ]);
        this.pinnedVideos = (pinned.items || []).filter((v) => !this.albumExcludedIds.has(v.id));
        this.recentVideos = (recent.items || []).filter((v) => !this.albumExcludedIds.has(v.id));
      }
    } catch (err) {
      if (err?.status !== 401) this.addToast(err.message || 'Gagal memuat video', 'error');
    } finally {
      this.isLoading = false;
    }
  }

  async loadFolders() {
    try {
      this.folders = await fetchFolders();
    } catch {
      /* biarkan daftar lama */
    }
  }

  async loadAlbums() {
    try {
      this.albums = await fetchAlbums();
    } catch {
      /* biarkan daftar lama */
    }
  }

  async loadTags() {
    try {
      this.tags = await fetchTags();
    } catch {
      /* daftar tag kosong sampai muat berikutnya */
    }
  }

  async loadSuggestions() {
    try {
      this.suggestions = await fetchSuggestions();
    } catch {
      this.suggestions = [];
    }
  }

  async fetchAllAlbumMemberships() {
    await Promise.all(
      this.albums.map(async (album) => {
        try {
          this.setAlbumMembers(album.id, await fetchAlbumVideoIds(album.id));
        } catch {
          /* album gagal dimuat: anggap tanpa anggota */
        }
      })
    );
  }

  async ensureAlbumMembers(albumId) {
    if (this.albumMembers[albumId]) return;
    try {
      this.setAlbumMembers(albumId, await fetchAlbumVideoIds(albumId));
    } catch {
      /* biarkan kosong */
    }
  }

  setAlbumMembers(albumId, videoIds) {
    this.albumMembers = { ...this.albumMembers, [albumId]: videoIds };
  }

  /* ---------- filters ---------- */

  setQuery(next) {
    this.q = String(next || '').trim();
    this.page = 1;
    this.pageMode = false;
    if (typeof window !== 'undefined' && window.location.search.includes('page=')) {
      window.history.replaceState(window.history.state, '', window.location.pathname);
    }
    this.loadVideos();
  }

  setTag(tag) {
    this.tagFilter = tag || null;
    this.activeTagSlug = tag || null;
    this.page = 1;
    this.pageMode = false;
    this.loadVideos();
  }

  setFolder(id) {
    this.activeFolderId = id || null;
    this.virtualView = null;
    this.tagFilter = null;
    this.activeTagSlug = null;
    this.q = '';
    this.page = 1;
    this.pageMode = false;
    this.loadVideos();
  }

  setVirtualView(view) {
    this.virtualView = view || null;
    this.activeFolderId = null;
    this.page = 1;
    this.pageMode = false;
    this.loadVideos();
  }

  setPage(p) {
    const next = Math.min(Math.max(1, p), this.totalPages);
    this.page = next;
    this.pageMode = true;
    const base = (typeof window !== 'undefined' ? window.location.pathname : '/').replace(/\/$/, '') || '/';
    const target = base === '/' ? `/?page=${next}` : `${base}?page=${next}`;
    this.navigate(target, { keepPage: true });
  }

  /* ---------- routing ---------- */

  navigate(path, { keepPage = false } = {}) {
    if (typeof window === 'undefined') return;
    if (!this.playerOpen && !path.includes('/v/')) {
      sessionStorage.setItem('vidme-scroll-pos', String(window.scrollY));
    }
    if (keepPage) {
      window.history.pushState(window.history.state, '', path);
    } else if (window.location.pathname + window.location.search !== path) {
      window.history.pushState(
        { vidmePrev: window.location.pathname + window.location.search },
        '',
        path
      );
    }
    this.parseCurrentUrl();
  }

  goBack(fallback = '/') {
    if (window.history.state && window.history.state.vidmePrev) {
      window.history.back();
    } else {
      this.navigate(fallback);
    }
  }

  parseCurrentUrl() {
    const path = window.location.pathname;
    const searchParams = new URLSearchParams(window.location.search);
    this.pageMode = searchParams.has('page');
    if (this.pageMode) {
      const n = parseInt(searchParams.get('page') || '1', 10);
      this.page = n > 0 ? n : 1;
    } else {
      this.page = 1;
    }

    // player overlay: /v/:id, /:slug/v/:id, /library/:view/v/:id
    const vMatch = path.match(/\/v\/([^/]+)/);
    if (vMatch) {
      this.openVideo(vMatch[1], { push: false });
      this.currentRoute = 'grid';
      return;
    }
    this.playerOpen = false;
    this.activeVideoId = null;
    this.activeVideo = null;

    this.activeAlbumId = null;
    this.activeTagSlug = null;
    this.tagFilter = null;
    this.currentRoute = 'grid';

    if (path === '/series') {
      this.currentRoute = 'seriesIndex';
      this.virtualView = null;
      this.activeFolderId = null;
      return;
    }
    if (path === '/tags') {
      this.currentRoute = 'tagIndex';
      this.virtualView = null;
      this.activeFolderId = null;
      return;
    }

    const albumMatch = path.match(/^\/album\/([\w-]+)/);
    if (albumMatch) {
      const found = this.albums.find((a) => slugify(a.name) === albumMatch[1]);
      if (found) {
        this.activeAlbumId = found.id;
        this.currentRoute = 'album';
        this.virtualView = null;
        this.activeFolderId = null;
        return;
      }
    }

    const tagMatch = path.match(/^\/tag\/([\w-]+)/);
    if (tagMatch) {
      this.activeTagSlug = tagMatch[1];
      this.tagFilter = tagMatch[1];
      this.currentRoute = 'tag';
      this.virtualView = null;
      this.activeFolderId = null;
      return;
    }

    const libMatch = path.match(/^\/library\/(portrait|landscape|uncategorized)/);
    if (libMatch) {
      this.virtualView = libMatch[1];
      this.activeFolderId = null;
      return;
    }
    this.virtualView = null;

    const folderSlug = path.replace(/^\/|$/g, '');
    if (folderSlug && folderSlug !== 'index.html' && folderSlug !== 'player.html') {
      const found = this.folders.find((f) => slugify(f.name) === folderSlug);
      if (found) {
        this.activeFolderId = found.id;
        return;
      }
    }
    this.activeFolderId = null;
  }

  /* ---------- player overlay ---------- */

  async openVideo(id, { push = true } = {}) {
    if (!id) return;
    const fromList = this.videos.find((v) => v.id === id) || null;
    this.activeVideoId = id;
    this.activeVideo = fromList;
    this.playerOpen = true;
    if (typeof window !== 'undefined' && push) {
      this._lastBrowsePath = window.location.pathname + window.location.search;
      if (!this._lastBrowsePath.includes('/v/')) {
        window.history.pushState(
          { vidmePrev: this._lastBrowsePath },
          '',
          `/v/${id}`
        );
      }
    }
    if (!fromList) {
      try {
        const fresh = await fetchVideo(id);
        if (this.activeVideoId === id) this.activeVideo = fresh;
      } catch (err) {
        if (err?.status !== 401) this.addToast(err.message || 'Video tidak ditemukan', 'error');
      }
    }
  }

  closeVideo() {
    this.playerOpen = false;
    this.activeVideoId = null;
    this.activeVideo = null;
    if (typeof window !== 'undefined' && /\/v\//.test(window.location.pathname)) {
      if (window.history.state && window.history.state.vidmePrev) {
        window.history.back();
      } else {
        window.history.replaceState(null, '', this._lastBrowsePath || '/');
      }
    }
  }

  updateVideoInState(video) {
    const idx = this.videos.findIndex((v) => v.id === video.id);
    if (idx !== -1) {
      const copy = [...this.videos];
      copy[idx] = { ...copy[idx], ...video };
      this.videos = copy;
    }
    if (this.activeVideo && this.activeVideo.id === video.id) {
      this.activeVideo = { ...this.activeVideo, ...video };
    }
  }

  /* ---------- SSE ---------- */

  initSSE() {
    const es = new EventSource('/api/events');
    es.onmessage = (e) => {
      try {
        const data = JSON.parse(e.data);
        if (data.type === 'video' && data.video) {
          this.updateVideoInState(data.video);
        } else if (data.type === 'video:deleted' && data.id) {
          this.videos = this.videos.filter((v) => v.id !== data.id);
          this.total = Math.max(0, this.total - 1);
          if (this.activeVideoId === data.id) this.closeVideo();
        } else if (
          (data.type === 'folder:created' || data.type === 'folder:updated' || data.type === 'folder:deleted') &&
          data.id
        ) {
          const wasActive = this.activeFolderId === data.id;
          this.loadFolders().then(() => {
            if (data.type === 'folder:deleted' && wasActive) this.navigate('/');
          });
          if (data.type === 'folder:deleted') this.loadVideos();
        }
      } catch {
        /* payload bukan JSON: abaikan */
      }
    };
    es.onerror = () => {
      /* EventSource auto-reconnect */
    };
    return es;
  }

  /* ---------- ui ---------- */

  toggleSidebar() {
    this.sidebarOpen = !this.sidebarOpen;
    if (typeof window !== 'undefined' && window.innerWidth >= 1024) {
      localStorage.setItem('vidme_sidebar_collapsed', this.sidebarOpen ? '0' : '1');
    }
  }

  toggleMobileSearch() {
    this.mobileSearchOpen = !this.mobileSearchOpen;
  }

  toggleSelectMode() {
    this.isSelectMode = !this.isSelectMode;
    if (!this.isSelectMode) this.selectedIds = [];
  }

  toggleVideoSelection(id) {
    if (this.selectedIds.includes(id)) {
      this.selectedIds = this.selectedIds.filter((x) => x !== id);
    } else {
      this.selectedIds = [...this.selectedIds, id];
    }
  }

  selectAllVisible(ids) {
    if (this.isAllVisibleSelected(ids)) {
      this.selectedIds = this.selectedIds.filter((x) => !ids.includes(x));
    } else {
      this.selectedIds = [...new Set([...this.selectedIds, ...ids])];
    }
  }

  isAllVisibleSelected(ids) {
    return ids.length > 0 && ids.every((id) => this.selectedIds.includes(id));
  }

  clearSelection() {
    this.selectedIds = [];
  }

  askConfirm({
    title = 'Konfirmasi',
    message = '',
    confirmLabel = 'Hapus',
    cancelLabel = 'Batal',
    danger = true,
  } = {}) {
    this._confirmBusy = false;
    return new Promise((resolve) => {
      this._confirmResolve = resolve;
      this.confirmRequest = { mode: 'confirm', title, message, confirmLabel, cancelLabel, danger };
    });
  }

  askInput({
    title = 'Input',
    placeholder = '',
    initialValue = '',
    submitLabel = 'Simpan',
    cancelLabel = 'Batal',
  } = {}) {
    this._confirmBusy = false;
    return new Promise((resolve) => {
      this._confirmResolve = resolve;
      this.confirmRequest = { mode: 'input', title, placeholder, initialValue, submitLabel, cancelLabel };
    });
  }

  resolveConfirm(value) {
    const resolve = this._confirmResolve;
    this._confirmResolve = null;
    this.confirmRequest = null;
    this._confirmBusy = false;
    if (resolve) resolve(value);
  }

  setConfirmBusy(busy) {
    this._confirmBusy = busy;
  }

  addToast(message, type = 'info', duration = 3500) {
    const id = Math.random().toString(36).slice(2);
    this.toasts = [...this.toasts, { id, message, type }];
    setTimeout(() => {
      this.toasts = this.toasts.filter((t) => t.id !== id);
    }, duration);
  }
}

export const appState = new GlobalState();

setErrorNotifier((err) => {
  appState.addToast(err.message || 'Akses ditolak', 'error', 5000);
});
