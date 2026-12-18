<script>
  // vidme-v020-aurora: shell identik VideoCard (frame aspect-[9/16] + judul line-clamp-2)
  // supaya album tidak belang di grid.
  import { appState } from '../lib/state.svelte.js';
  import { slugify } from '../lib/utils.js';
  import Icon from './Icon.svelte';

  let { album } = $props();

  let stage = $state(0); // 0 = /cover-image, 1 = storyboard, 2 = thumb, 3 = kosong

  const src = $derived(
    stage === 0
      ? `/cover-image/${album.id}?v=${album.cover_image ? encodeURIComponent(album.cover_image) : '0'}`
      : album.cover_video_id
        ? stage === 1
          ? `/storyboard/${album.cover_video_id}`
          : `/thumb/${album.cover_video_id}`
        : null
  );

  function handleError() {
    stage = Math.min(3, stage + 1);
  }

  function open() {
    appState.navigate(`/album/${slugify(album.name)}`);
  }
</script>

<article
  class="group relative flex flex-col overflow-hidden rounded-2xl border border-theme-border bg-theme-card backdrop-blur-sm transition-[transform,border-color,box-shadow] duration-200 ease-craft-standard hover:-translate-y-1 hover:border-theme-accent hover:shadow-xl"
>
  <div
    role="button"
    tabindex="0"
    aria-label={album.name || 'Buka series'}
    class="relative flex aspect-[9/16] w-full cursor-pointer items-center justify-center overflow-hidden bg-black"
    onclick={open}
    onkeydown={(e) => {
      if (e.key === 'Enter' || e.key === ' ') {
        e.preventDefault();
        open();
      }
    }}
  >
    {#if src && stage < 3}
      <img
        {src}
        alt={album.name}
        class="h-full w-full object-cover transition-transform duration-300 ease-craft-out group-hover:scale-105"
        onerror={handleError}
        loading="lazy"
      />
    {:else}
      <div class="flex h-full w-full items-center justify-center bg-theme-bg">
        <Icon name="layers" class="h-10 w-10 text-theme-muted" />
      </div>
    {/if}

    <span
      class="absolute bottom-2 left-2 z-10 flex items-center gap-1 rounded-md bg-black/70 px-1.5 py-0.5 font-mono text-[11px] font-medium text-white backdrop-blur-sm tabular"
    >
      <Icon name="layers" class="h-3.5 w-3.5" />
      {album.video_count ?? 0} video
    </span>
  </div>

  <div class="flex flex-1 flex-col justify-between p-3">
    <div class="w-full min-w-0">
      <button
        type="button"
        class="w-full cursor-pointer break-words text-left text-sm font-semibold leading-snug text-theme-text line-clamp-2 transition-colors duration-200 hover:text-theme-accent-2"
        onclick={open}
      >
        {album.name}
      </button>
      <p class="mono-label mt-1.5 text-theme-muted">Series</p>
    </div>
  </div>
</article>
