<script>
  import { appState } from "../lib/state.svelte.js";
  import { slugify } from "../lib/utils.js";

  // vidme-tag-index (08-12-26): daftar tag + jumlah video, derive dari videos.tags.
  const tagList = $derived.by(() => {
    const counts = new Map();
    for (const v of appState.videos) {
      if (!v.tags) continue;
      for (const raw of v.tags.split(",")) {
        const t = raw.trim();
        if (!t) continue;
        counts.set(t, (counts.get(t) || 0) + 1);
      }
    }
    return Array.from(counts.entries())
      .map(([name, count]) => ({ name, count, slug: slugify(name) }))
      .sort((a, b) => b.count - a.count || a.name.localeCompare(b.name));
  });
</script>

<div class="mx-auto w-full max-w-7xl px-4 py-6 md:px-8">
  <div class="mb-6">
    <h1 class="text-2xl font-bold tracking-tight text-white md:text-3xl">Tags</h1>
    <p class="mt-1 text-sm text-slate-400">{tagList.length} tag</p>
  </div>

  {#if tagList.length === 0}
    <div class="flex flex-col items-center justify-center py-24 text-center">
      <span class="material-symbols text-6xl text-slate-600">sell</span>
      <p class="mt-4 text-lg font-medium text-slate-300">Belum ada tag</p>
    </div>
  {:else}
    <div class="grid grid-cols-2 gap-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5">
      {#each tagList as tag (tag.slug)}
        <button
          onclick={() => appState.navigate(`/tag/${tag.slug}`)}
          class="rounded-lg border border-theme-border bg-theme-card px-3 py-3 text-left transition-colors hover:border-indigo-500/60 hover:bg-slate-800 cursor-pointer"
        >
          <p class="truncate text-sm font-medium text-slate-200">#{tag.name}</p>
          <p class="text-[11px] text-slate-500">{tag.count} video</p>
        </button>
      {/each}
    </div>
  {/if}
</div>