<script>
  import { appState } from "../lib/state.svelte.js";
  import AlbumCard from "./AlbumCard.svelte";
</script>

<!-- vidme-series-index (08-12-26): halaman index /series — card visual ala AlbumCard. -->
<div class="mx-auto w-full max-w-7xl px-4 py-6 md:px-8">
  <div class="mb-6">
    <h1 class="text-2xl font-bold tracking-tight text-white md:text-3xl">Series</h1>
    <p class="mt-1 text-sm text-slate-400">{appState.albums.length} series</p>
  </div>

  {#if appState.albums.length === 0}
    <div class="flex flex-col items-center justify-center py-24 text-center">
      <span class="material-symbols text-6xl text-slate-600">photo_library</span>
      <p class="mt-4 text-lg font-medium text-slate-300">Belum ada series</p>
    </div>
  {:else}
    <div class="grid grid-cols-2 gap-4 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5">
      {#each appState.albums as album (album.id)}
        <AlbumCard {album} />
      {/each}
    </div>
  {/if}
</div>