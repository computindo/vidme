<script>
  // vidme-v020-aurora: landing + listing server-paginated.
  // appState.videos = halaman aktif, total/page/totalPages dari server; tidak ada
  // filter lokal (q/tag/virtualView sudah diteruskan ke API oleh state).
  import { appState } from '../lib/state.svelte.js';
  import HeroCarousel from './HeroCarousel.svelte';
  import VideoCard from './VideoCard.svelte';
  import AlbumCard from './AlbumCard.svelte';
  import Icon from './Icon.svelte';

  const GRID = 'grid grid-cols-2 gap-4 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5';

  /* ---------- landing ---------- */

  const suggestedList = $derived(appState.suggestions.slice(0, 16));

  /* ---------- listing ---------- */

  const heading = $derived.by(() => {
    if (appState.q) return `Hasil pencarian "${appState.q}"`;
    if (appState.virtualView === 'portrait') return 'Koleksi Portrait';
    if (appState.virtualView === 'landscape') return 'Koleksi Landscape';
    if (appState.virtualView === 'uncategorized') return 'Tanpa Folder';
    if (appState.activeFolder) return appState.activeFolder.name;
    if (appState.activeFolderId) return 'Folder Video';
    return 'Semua Video';
  });

  // vidme-album-substitute: peta video -> album (member pertama yang muncul jadi wakil album).
  const albumIdByVideoId = $derived.by(() => {
    const map = new Map();
    for (const [albumId, ids] of Object.entries(appState.albumMembers)) {
      for (const id of ids || []) {
        if (!map.has(id)) map.set(id, albumId);
      }
    }
    return map;
  });

  // Member pertama album jadi AlbumCard, member berikutnya di-skip.
  // Saat mencari, semua video tampil apa adanya (tanpa substitusi album).
  const gridItems = $derived.by(() => {
    const seenAlbums = new Set();
    const items = [];
    for (const v of appState.visibleVideos) {
      const albumId = appState.q ? null : albumIdByVideoId.get(v.id);
      if (albumId) {
        if (seenAlbums.has(albumId)) continue;
        const album = appState.albums.find((a) => String(a.id) === String(albumId));
        if (album) {
          seenAlbums.add(albumId);
          items.push({ key: `album-${album.id}`, album });
          continue;
        }
      }
      items.push({ key: `video-${v.id}`, video: v });
    }
    return items;
  });

  /* pager: 1 … 4 5 6 … 20 */
  const pagerItems = $derived.by(() => {
    const tp = appState.totalPages;
    const p = appState.page;
    if (tp <= 7) return Array.from({ length: tp }, (_, i) => i + 1);
    const wanted = new Set([1, tp, p]);
    for (const d of [-1, 1]) wanted.add(p + d);
    if (p <= 3) for (const n of [2, 3, 4]) wanted.add(n);
    if (p >= tp - 2) for (const n of [tp - 1, tp - 2, tp - 3]) wanted.add(n);
    const nums = [...wanted].filter((n) => n >= 1 && n <= tp).sort((a, b) => a - b);
    const out = [];
    let prev = 0;
    for (const n of nums) {
      if (prev && n - prev > 1) out.push('ellipsis');
      out.push(n);
      prev = n;
    }
    return out;
  });

  function goPage(p) {
    if (p < 1 || p > appState.totalPages || p === appState.page) return;
    appState.setPage(p);
    if (typeof window !== 'undefined') {
      requestAnimationFrame(() => window.scrollTo({ top: 0 }));
    }
  }
</script>

<div class="mx-auto w-full max-w-7xl px-4 py-6 md:px-8">
  {#if appState.isHomeLanding}
    <div class="mb-8 flex items-end justify-between gap-4">
      <h1
        class="min-w-0 truncate text-2xl font-bold tracking-[-0.03em] text-theme-text md:text-3xl"
      >
        Your Video Collections
      </h1>
      <span class="mono-label shrink-0 text-theme-muted">
        video <span class="font-semibold text-theme-text tabular">{appState.total}</span>
      </span>
    </div>

    {#if appState.pinnedVideos.length > 0}
      <section class="mb-10">
        <h2 class="mb-4 flex items-center gap-2 text-lg font-bold tracking-tight text-theme-text">
          <Icon name="pin" class="h-5 w-5 text-theme-accent-2" />
          <span>Pinned</span>
          <span class="mono-label text-theme-muted">{appState.pinnedVideos.length}</span>
        </h2>
        <div class={GRID}>
          {#each appState.pinnedVideos as video (video.id)}
            <VideoCard {video} />
          {/each}
        </div>
      </section>
    {/if}

    {#if appState.recentVideos.length > 0}
      <section class="mb-12">
        <HeroCarousel />
      </section>
    {/if}

    {#if suggestedList.length > 0}
      <section class="mb-10">
        <h2 class="mb-4 flex items-center gap-2 text-lg font-bold tracking-tight text-theme-text">
          <Icon name="bolt" class="h-5 w-5 text-theme-accent" />
          <span>Suggested</span>
        </h2>
        <div class="suggested-grid {GRID}">
          {#each suggestedList as video (video.id)}
            <VideoCard {video} />
          {/each}
        </div>
      </section>
    {/if}

    <!-- jembatan home -> /?page=1 (listing penuh) -->
    <div class="flex justify-center py-6">
      <button type="button" class="explore-btn" onclick={() => appState.setPage(1)}>
        <svg
          class="svgIcon"
          viewBox="0 0 512 512"
          height="1em"
          xmlns="http://www.w3.org/2000/svg"
          aria-hidden="true"
        >
          <path
            d="M256 512A256 256 0 1 0 256 0a256 256 0 1 0 0 512zm50.7-186.9L162.4 380.6c-19.4 7.5-38.5-11.6-31-31l55.5-144.3c3.3-8.5 9.9-15.1 18.4-18.4l144.3-55.5c19.4-7.5 38.5 11.6 31 31L325.1 306.7c-3.2 8.5-9.9 15.1-18.4 18.4zM288 256a32 32 0 1 0 -64 0 32 32 0 1 0 64 0z"
          ></path>
        </svg>
        <span>Explore</span>
      </button>
    </div>
  {:else}
    <div class="mb-6 flex items-end justify-between gap-4">
      <h1
        class="min-w-0 truncate text-2xl font-bold tracking-[-0.03em] text-theme-text md:text-3xl"
      >
        {heading}
      </h1>
      <span class="mono-label shrink-0 text-theme-muted">
        video <span class="font-semibold text-theme-text tabular">{appState.total}</span>
        {#if appState.totalPages > 1}
          <span class="text-theme-muted"> · hal {appState.page}/{appState.totalPages}</span>
        {/if}
      </span>
    </div>

    {#if gridItems.length === 0}
      <div class="flex flex-col items-center justify-center gap-3 py-24 text-center">
        <Icon name="video-off" class="h-10 w-10 text-theme-muted" />
        <p class="text-base font-medium text-theme-text">
          {appState.q ? 'Tidak ada hasil untuk pencarian ini' : 'Belum ada video di sini'}
        </p>
        {#if appState.q}
          <p class="text-sm text-theme-muted">Coba kata kunci lain.</p>
        {/if}
      </div>
    {:else}
      <div class={GRID}>
        {#each gridItems as item (item.key)}
          {#if item.album}
            <AlbumCard album={item.album} />
          {:else}
            <VideoCard video={item.video} />
          {/if}
        {/each}
      </div>

      {#if appState.totalPages > 1}
        <nav class="mt-10 flex items-center justify-center gap-1.5" aria-label="Halaman daftar video">
          <button
            type="button"
            onclick={() => goPage(appState.page - 1)}
            disabled={appState.page <= 1}
            aria-label="Halaman sebelumnya"
            class="flex h-11 w-11 items-center justify-center rounded-xl border border-theme-border text-theme-muted transition-colors duration-200 hover:bg-theme-card hover:text-theme-text active:scale-[0.97] disabled:pointer-events-none disabled:opacity-40"
          >
            <Icon name="left" class="h-5 w-5" />
          </button>

          {#each pagerItems as item, i (i)}
            {#if item === 'ellipsis'}
              <span
                class="flex h-11 w-8 items-center justify-center text-sm text-theme-muted"
                aria-hidden="true">…</span
              >
            {:else}
              <button
                type="button"
                onclick={() => goPage(item)}
                aria-label={`Halaman ${item}`}
                aria-current={item === appState.page ? 'page' : undefined}
                class="flex h-11 min-w-[2.75rem] items-center justify-center rounded-xl px-2.5 text-sm font-medium transition-[transform,background-color,border-color] duration-200 ease-craft-standard active:scale-[0.97] {item ===
                appState.page
                  ? 'bg-theme-accent text-white'
                  : 'border border-theme-border text-theme-muted hover:bg-theme-card hover:text-theme-text'}"
              >
                {item}
              </button>
            {/if}
          {/each}

          <button
            type="button"
            onclick={() => goPage(appState.page + 1)}
            disabled={appState.page >= appState.totalPages}
            aria-label="Halaman berikutnya"
            class="flex h-11 w-11 items-center justify-center rounded-xl border border-theme-border text-theme-muted transition-colors duration-200 hover:bg-theme-card hover:text-theme-text active:scale-[0.97] disabled:pointer-events-none disabled:opacity-40"
          >
            <Icon name="right" class="h-5 w-5" />
          </button>
        </nav>
      {/if}
    {/if}
  {/if}
</div>
