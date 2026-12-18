<script>
  // vidme-v020-aurora: index /series — semua album (appState.albums).
  import { appState } from '../lib/state.svelte.js';
  import AlbumCard from './AlbumCard.svelte';
  import Icon from './Icon.svelte';
</script>

<div class="mx-auto w-full max-w-7xl px-4 py-6 md:px-8">
  <div class="mb-6 flex items-end justify-between gap-4">
    <div class="min-w-0">
      <h1 class="text-2xl font-bold tracking-[-0.03em] text-theme-text md:text-3xl">Series</h1>
      <p class="mt-1 text-sm text-theme-muted">Album koleksi video</p>
    </div>
    <span class="mono-label shrink-0 text-theme-muted">
      series <span class="font-semibold text-theme-text tabular">{appState.albums.length}</span>
    </span>
  </div>

  {#if appState.albums.length === 0}
    <div class="flex flex-col items-center justify-center gap-3 py-24 text-center">
      <Icon name="layers" class="h-10 w-10 text-theme-muted" />
      <p class="text-base font-medium text-theme-text">Belum ada series</p>
    </div>
  {:else}
    <div class="grid grid-cols-2 gap-4 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5">
      {#each appState.albums as album (album.id)}
        <AlbumCard {album} />
      {/each}
    </div>
  {/if}
</div>
