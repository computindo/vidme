import { slugify } from "./utils.js";
import { fetchAlbumVideoIds } from "./api.js";

class GlobalState {
  videos = $state([]);
  folders = $state([]);
  currentRoute = $state("/");
  activeVideoId = $state(null);
  activeFolderId = $state(null);
  activeAlbumId = $state(null);
  activeTagSlug = $state(null);
  virtualView = $state(null); // "portrait", "landscape", "uncategorized"
  searchQuery = $state("");
  page = $state(1);
  isPageMode = $state(false);
  sidebarOpen = $state(
    typeof window !== "undefined"
      ? window.innerWidth >= 1024
        ? localStorage.getItem("vidme_sidebar_collapsed") !== "1"
        : false
      : true
  );
  mobileSearchOpen = $state(false);
  uploadDrawerOpen = $state(false);
  activeUploads = $state([]);
  toasts = $state([]);
  isLoading = $state(false);

  // vidme-confirm-modal (07-12-26): request modal custom aktif + resolver.
  // askConfirm(opts) -> Promise<boolean>; askInput(opts) -> Promise<string|null>.
  // Batal (tombol/Esc/backdrop) selalu resolve false/null — pemanggil tidak
  // pernah hang menunggu.
  confirmRequest = $state(null);
  _confirmResolve = null;
  _confirmBusy = $state(false);

  askConfirm({ title = "Konfirmasi", message = "", confirmLabel = "Hapus", cancelLabel = "Batal", danger = true } = {}) {
    this._confirmBusy = false;
    return new Promise((resolve) => {
      this._confirmResolve = resolve;
      this.confirmRequest = { mode: "confirm", title, message, confirmLabel, cancelLabel, danger };
    });
  }

  askInput({ title = "Input", placeholder = "", initialValue = "", submitLabel = "Simpan", cancelLabel = "Batal" } = {}) {
    this._confirmBusy = false;
    return new Promise((resolve) => {
      this._confirmResolve = resolve;
      this.confirmRequest = { mode: "input", title, placeholder, initialValue, submitLabel, cancelLabel };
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

  // Multi-select mode
  isSelectMode = $state(false);
  selectedIds = $state([]);
  albums = $state([]);
  suggestions = $state([]);

  // Albums: albumId -> array of video ids (members)
  albumMembers = $state({});

  // Derived: Active video object
  activeVideo = $derived(
    this.activeVideoId ? this.videos.find((v) => v.id === this.activeVideoId) || null : null
  );

  // Derived: Active folder object
  activeFolder = $derived(
    this.activeFolderId ? this.folders.find((f) => f.id === this.activeFolderId) || null : null
  );

  // Derived: Active album object
  activeAlbum = $derived(
    this.activeAlbumId ? this.albums.find((a) => a.id === this.activeAlbumId) || null : null
  );

  // Derived: Union of every album's member ids — excluded from browse lists
  albumExcludedIds = $derived.by(() => {
    const ids = new Set();
    for (const vids of Object.values(this.albumMembers)) {
      for (const id of vids) ids.add(id);
    }
    return ids;
  });

  // Base list (non-search browse): all videos minus every album member
  baseVideos = $derived(this.videos.filter((v) => !this.albumExcludedIds.has(v.id)));

  // Derived: Filtered videos based on folder / virtual / search
  filteredVideos = $derived.by(() => {
    // Search always runs over ALL videos (no album exclusion)
    if (this.searchQuery.trim()) {
      const q = this.searchQuery.toLowerCase();
      return this.videos.filter((v) => v.title && v.title.toLowerCase().includes(q));
    }

    let list = this.baseVideos;

    if (this.virtualView === "portrait") {
      return list.filter((v) => v.is_portrait === 1);
    }
    if (this.virtualView === "landscape") {
      return list.filter((v) => v.is_portrait === 0);
    }
    if (this.virtualView === "uncategorized") {
      return list.filter((v) => !v.folder_id);
    }

    if (this.activeFolderId) {
      return list.filter((v) => v.folder_id === this.activeFolderId);
    }

    return list;
  });

  // Derived: Pinned videos for home (album members excluded)
  pinnedVideos = $derived(
    !this.activeFolderId && !this.virtualView && !this.searchQuery
      ? this.videos.filter((v) => v.is_pinned === 1 && !this.albumExcludedIds.has(v.id))
      : []
  );

  // Derived: Recent 10 uploads for Hero Carousel (album members excluded)
  recentVideos = $derived(
    !this.activeFolderId && !this.virtualView && !this.searchQuery
      ? [...this.videos]
          .filter((v) => v.status === "ready" && !this.albumExcludedIds.has(v.id))
          .sort((a, b) => new Date(b.created_at || 0) - new Date(a.created_at || 0))
          .slice(0, 10)
      : []
  );

  toggleSidebar() {
    this.sidebarOpen = !this.sidebarOpen;
    if (typeof window !== "undefined" && window.innerWidth >= 1024) {
      localStorage.setItem("vidme_sidebar_collapsed", this.sidebarOpen ? "0" : "1");
    }
  }

  toggleMobileSearch() {
    this.mobileSearchOpen = !this.mobileSearchOpen;
  }

  toggleSelectMode() {
    this.isSelectMode = !this.isSelectMode;
    if (!this.isSelectMode) {
      this.selectedIds = [];
    }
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

  setAlbumMembers(albumId, videoIds) {
    this.albumMembers = { ...this.albumMembers, [albumId]: videoIds };
  }

  async fetchAllAlbumMemberships() {
    await Promise.all(
      this.albums.map(async (album) => {
        try {
          const vids = await fetchAlbumVideoIds(album.id);
          this.setAlbumMembers(album.id, vids.map((v) => v.id));
        } catch (err) {
          console.error(`Failed to fetch album members for ${album.id}:`, err);
        }
      })
    );
  }

  async ensureAlbumMembers(albumId) {
    if (this.albumMembers[albumId]) return;
    try {
      const vids = await fetchAlbumVideoIds(albumId);
      this.setAlbumMembers(albumId, vids.map((v) => v.id));
    } catch (err) {
      console.error(`Failed to fetch album members for ${albumId}:`, err);
    }
  }

  addToast(message, type = "info", duration = 3000) {
    const id = Math.random().toString(36).slice(2);
    this.toasts.push({ id, message, type });
    setTimeout(() => {
      this.toasts = this.toasts.filter((t) => t.id !== id);
    }, duration);
  }

  navigate(path) {
    if (!this.activeVideoId && path.includes("/v/")) {
      sessionStorage.setItem("vidme-scroll-pos", String(window.scrollY));
    }
    if (window.location.pathname + window.location.search !== path) {
      // vidme-goback (17-12-26): simpan asal in-app di history.state supaya
      // tombol Kembali bisa history.back() sungguhan; tanpa ini tidak ada cara
      // membedakan punya riwayat aplikasi vs deep link.
      window.history.pushState(
        { vidmePrev: window.location.pathname + window.location.search },
        "",
        path
      );
    }
    this.parseCurrentUrl();
  }

  // vidme-goback: kembali ke state sebelumnya bila ada asal in-app, kalau tidak
  // (deep link / tab baru) mendarat di fallback.
  goBack(fallback = "/") {
    if (window.history.state && window.history.state.vidmePrev) {
      window.history.back();
    } else {
      this.navigate(fallback);
    }
  }

  parseCurrentUrl() {
    const path = window.location.pathname;
    const searchParams = new URLSearchParams(window.location.search);
    this.isPageMode = searchParams.has("page");
    const pageParam = parseInt(searchParams.get("page") || "1", 10);
    this.page = pageParam > 0 ? pageParam : 1;

    // Check player URL: /v/:id or /:slug/v/:id or /library/:view/v/:id
    const vMatch = path.match(/(?:\/.*)?\/v\/([^/]+)/);
    if (vMatch) {
      if (!this.activeVideoId) {
        sessionStorage.setItem("vidme-scroll-pos", String(window.scrollY));
      }
      this.activeVideoId = vMatch[1];
      this.currentRoute = "player";
      return;
    }

    const wasPlayer = this.currentRoute === "player";
    this.activeVideoId = null;
    this.activeAlbumId = null;
    this.activeTagSlug = null;
    this.currentRoute = "grid";

    if (wasPlayer) {
      const saved = sessionStorage.getItem("vidme-scroll-pos");
      if (saved) {
        requestAnimationFrame(() => {
          window.scrollTo(0, parseInt(saved, 10));
        });
      }
    }

    // vidme-series-index (08-12-26): route eksplisit /series dan /tags.
    if (path === "/series") {
      this.currentRoute = "seriesIndex";
      this.virtualView = null;
      this.activeFolderId = null;
      return;
    }
    if (path === "/tags") {
      this.currentRoute = "tagIndex";
      this.virtualView = null;
      this.activeFolderId = null;
      return;
    }

    // Check album URL: /album/:slug
    const albumMatch = path.match(/^\/album\/([\w-]+)/);
    if (albumMatch) {
      const found = this.albums.find((a) => slugify(a.name) === albumMatch[1]);
      if (found) {
        this.activeAlbumId = found.id;
        this.currentRoute = "album";
        this.virtualView = null;
        this.activeFolderId = null;
        return;
      }
    }

    // Check tag URL: /tag/:slug
    const tagMatch = path.match(/^\/tag\/([\w-]+)/);
    if (tagMatch) {
      this.activeTagSlug = tagMatch[1];
      this.currentRoute = "tag";
      this.virtualView = null;
      this.activeFolderId = null;
      return;
    }

    // Check library URL: /library/:view
    const libMatch = path.match(/^\/library\/(portrait|landscape|uncategorized)/);
    if (libMatch) {
      this.virtualView = libMatch[1];
      this.activeFolderId = null;
      return;
    }
    this.virtualView = null;

    // Check folder by slug
    const folderSlug = path.replace(/^\/|\/$/g, "");
    if (folderSlug && folderSlug !== "index.html" && folderSlug !== "player.html") {
      const found = this.folders.find((f) => slugify(f.name) === folderSlug);
      if (found) {
        this.activeFolderId = found.id;
        return;
      }
    }

    this.activeFolderId = null;
  }
}

export const appState = new GlobalState();
