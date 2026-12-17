<script>
  import { onMount, onDestroy } from 'svelte';
  import { appState } from './lib/state.svelte.js';
  import { fetchVideos, fetchFolders, fetchSuggestions, fetchAlbums, initSSE } from './lib/api.js';

  import Navbar from './components/Navbar.svelte';
  import Sidebar from './components/Sidebar.svelte';
  import BottomNav from './components/BottomNav.svelte';
  import SelectBar from './components/SelectBar.svelte';
  import VideoGrid from './components/VideoGrid.svelte';
  import Player from './components/Player.svelte';
  import AlbumPage from './components/AlbumPage.svelte';
  import TagPage from './components/TagPage.svelte';
  import SeriesIndex from './components/SeriesIndex.svelte';
  import TagIndex from './components/TagIndex.svelte';
  import UploadDrawer from './components/UploadDrawer.svelte';
  import ConfirmDialog from './components/ConfirmDialog.svelte';
  import Toast from './components/Toast.svelte';

  let sseSource = null;

  function handlePopState() {
    appState.parseCurrentUrl();
  }

  function handleVisibilityChange() {
    if (typeof document !== 'undefined' && !document.hidden) {
      fetchVideos();
      // vidme-folder-sse (07-12-26): samakan daftar folder juga saat tab kembali fokus.
      fetchFolders();
    }
  }

  onMount(async () => {
    appState.parseCurrentUrl();
    window.addEventListener('popstate', handlePopState);
    if (typeof document !== 'undefined') {
      document.addEventListener('visibilitychange', handleVisibilityChange);
    }
    await Promise.all([fetchVideos(), fetchFolders(), fetchSuggestions()]);
    await fetchAlbums();
    appState.parseCurrentUrl();
    await appState.fetchAllAlbumMemberships();
    sseSource = initSSE();
  });

  onDestroy(() => {
    window.removeEventListener('popstate', handlePopState);
    if (typeof document !== 'undefined') {
      document.removeEventListener('visibilitychange', handleVisibilityChange);
    }
    if (sseSource) sseSource.close();
  });
</script>

<div class="min-h-screen bg-theme-bg text-slate-100 flex flex-col">
  <Navbar />

  <div class="flex flex-1">
    <Sidebar />

    <main
      class="flex-1 transition-all duration-300 pb-20 lg:pb-8 {appState.sidebarOpen ? 'lg:ml-[280px]' : 'ml-0'}"
    >
      {#if appState.isLoading && appState.videos.length === 0}
        <div class="flex h-[calc(100vh-4rem)] items-center justify-center">
          <div class="flex flex-col items-center gap-3">
            <span class="material-symbols animate-spin text-4xl text-indigo-500">progress_activity</span>
            <p class="text-sm font-medium text-theme-muted">Memuat koleksi video...</p>
          </div>
        </div>
      {:else if appState.currentRoute === 'player'}
        <Player />
      {:else if appState.currentRoute === 'album'}
        <AlbumPage />
      {:else if appState.currentRoute === 'tag'}
        <TagPage />
      {:else if appState.currentRoute === 'seriesIndex'}
        <SeriesIndex />
      {:else if appState.currentRoute === 'tagIndex'}
        <TagIndex />
      {:else}
        <VideoGrid />
      {/if}
    </main>
  </div>

  <BottomNav />
  <SelectBar />
  <UploadDrawer />
  <ConfirmDialog />
  <Toast />
</div>
