<script>
  import { onMount, onDestroy } from "svelte";
  import { appState } from "./lib/state.svelte.js";
  import { auth } from "./lib/auth.svelte.js";
  import { initTheme } from "./lib/theme.svelte.js";

  import Icon from "./components/Icon.svelte";
  import Navbar from "./components/Navbar.svelte";
  import Sidebar from "./components/Sidebar.svelte";
  import BottomNav from "./components/BottomNav.svelte";
  import SelectBar from "./components/SelectBar.svelte";
  import VideoGrid from "./components/VideoGrid.svelte";
  import Player from "./components/Player.svelte";
  import AlbumPage from "./components/AlbumPage.svelte";
  import TagPage from "./components/TagPage.svelte";
  import SeriesIndex from "./components/SeriesIndex.svelte";
  import TagIndex from "./components/TagIndex.svelte";
  import UploadDrawer from "./components/UploadDrawer.svelte";
  import ConfirmDialog from "./components/ConfirmDialog.svelte";
  import AuthModal from "./components/AuthModal.svelte";
  import SettingsModal from "./components/SettingsModal.svelte";
  import Toast from "./components/Toast.svelte";

  let sseSource = null;

  function handlePopState() {
    appState.parseCurrentUrl();
  }

  function handleVisibilityChange() {
    if (typeof document !== "undefined" && !document.hidden) {
      appState.loadVideos();
      // vidme-folder-sse: samakan daftar folder juga saat tab kembali fokus.
      appState.loadFolders();
    }
  }

  onMount(async () => {
    initTheme();
    window.addEventListener("popstate", handlePopState);
    if (typeof document !== "undefined") {
      document.addEventListener("visibilitychange", handleVisibilityChange);
    }
    await auth.bootstrap();
    await Promise.all([
      appState.loadVideos(),
      appState.loadFolders(),
      appState.loadTags(),
      appState.loadAlbums(),
      appState.loadSuggestions(),
    ]);
    appState.parseCurrentUrl();
    await appState.loadVideos();
    await appState.fetchAllAlbumMemberships();
    sseSource = appState.initSSE();
  });

  onDestroy(() => {
    window.removeEventListener("popstate", handlePopState);
    if (typeof document !== "undefined") {
      document.removeEventListener("visibilitychange", handleVisibilityChange);
    }
    if (sseSource) sseSource.close();
  });
</script>

<div class="flex min-h-screen flex-col bg-theme-bg text-theme-text">
  <Navbar />

  <div class="flex flex-1">
    <Sidebar />

    <main
      class="min-w-0 flex-1 pb-24 transition-[margin] duration-300 ease-craft-standard lg:pb-10 {appState.sidebarOpen
        ? 'lg:ml-[280px]'
        : 'ml-0'}"
    >
      {#if appState.currentRoute === "album"}
        <AlbumPage />
      {:else if appState.currentRoute === "tag"}
        <TagPage />
      {:else if appState.currentRoute === "seriesIndex"}
        <SeriesIndex />
      {:else if appState.currentRoute === "tagIndex"}
        <TagIndex />
      {:else if appState.isLoading && appState.videos.length === 0}
        <div class="flex h-[calc(100vh-4rem)] items-center justify-center">
          <div class="flex flex-col items-center gap-3">
            <Icon name="spinner" class="h-8 w-8 animate-spin text-theme-accent-2" />
            <p class="text-sm font-medium text-theme-muted">Memuat koleksi video...</p>
          </div>
        </div>
      {:else}
        <VideoGrid />
      {/if}
    </main>
  </div>

  <BottomNav />
  <SelectBar />
  <UploadDrawer />
  <ConfirmDialog />

  {#if appState.playerOpen}
    <Player />
  {/if}
  {#if auth.loginOpen}
    <AuthModal />
  {/if}
  {#if appState.settingsOpen}
    <SettingsModal />
  {/if}

  <Toast />
</div>
