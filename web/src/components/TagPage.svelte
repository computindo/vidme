<script>
  // vidme-v020-aurora: halaman /tag/:slug. Filter tag sudah dikerjakan server
  // (appState.tagFilter dari URL -> loadVideos), jadi di sini cukup render.
  import { appState } from '../lib/state.svelte.js';
  import { slugify } from '../lib/utils.js';
  import VideoCard from './VideoCard.svelte';
  import Icon from './Icon.svelte';

  const tagName = $derived.by(() => {
    const slug = appState.activeTagSlug || '';
    const hit = appState.tags.find((t) => slugify(t.tag) === slug);
    return hit ? hit.tag : slug.replace(/-/g, ' ');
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
  <div class="mb-6 flex items-end justify-between gap-4">
    <div class="min-w-0">
      <h1 class="truncate text-2xl font-bold tracking-[-0.03em] text-theme-text md:text-3xl">
        <span class="text-theme-accent-2">#</span>{tagName}
      </h1>
      <p class="mono-label mt-1.5 text-theme-muted">Tag</p>
    </div>
    <span class="mono-label shrink-0 text-theme-muted">
      video <span class="font-semibold text-theme-text tabular">{appState.total}</span>
      {#if appState.totalPages > 1}
        <span> · hal {appState.page}/{appState.totalPages}</span>
      {/if}
    </span>
  </div>

  {#if appState.videos.length === 0}
    <div class="flex flex-col items-center justify-center gap-3 py-24 text-center">
      <Icon name="tag" class="h-10 w-10 text-theme-muted" />
      <p class="text-base font-medium text-theme-text">Tidak ada video dengan tag ini</p>
    </div>
  {:else}
    <div class="grid grid-cols-2 gap-4 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5">
      {#each appState.videos as video (video.id)}
        <VideoCard {video} />
      {/each}
    </div>

    {#if appState.totalPages > 1}
      <nav class="mt-10 flex items-center justify-center gap-3" aria-label="Halaman daftar tag">
        <button
          type="button"
          onclick={() => goPage(appState.page - 1)}
          disabled={appState.page <= 1}
          aria-label="Halaman sebelumnya"
          class="flex h-11 w-11 items-center justify-center rounded-xl border border-theme-border text-theme-muted transition-colors duration-200 hover:bg-theme-card hover:text-theme-text active:scale-[0.97] disabled:pointer-events-none disabled:opacity-40"
        >
          <Icon name="left" class="h-5 w-5" />
        </button>
        <span class="mono-label text-theme-muted tabular">
          {appState.page} / {appState.totalPages}
        </span>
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
</div>
