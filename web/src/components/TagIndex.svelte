<script>
  // vidme-v020-aurora: index /tags — daftar tag dari server (appState.tags = [{tag,count}]).
  import { appState } from '../lib/state.svelte.js';
  import { slugify } from '../lib/utils.js';
  import Icon from './Icon.svelte';

  const tagList = $derived(
    [...appState.tags].sort((a, b) => (b.count || 0) - (a.count || 0) || a.tag.localeCompare(b.tag))
  );
</script>

<div class="mx-auto w-full max-w-7xl px-4 py-6 md:px-8">
  <div class="mb-6 flex items-end justify-between gap-4">
    <div class="min-w-0">
      <h1 class="text-2xl font-bold tracking-[-0.03em] text-theme-text md:text-3xl">Tags</h1>
      <p class="mt-1 text-sm text-theme-muted">Jelajahi video lewat tag</p>
    </div>
    <span class="mono-label shrink-0 text-theme-muted">
      tag <span class="font-semibold text-theme-text tabular">{tagList.length}</span>
    </span>
  </div>

  {#if tagList.length === 0}
    <div class="flex flex-col items-center justify-center gap-3 py-24 text-center">
      <Icon name="tag" class="h-10 w-10 text-theme-muted" />
      <p class="text-base font-medium text-theme-text">Belum ada tag</p>
    </div>
  {:else}
    <div class="grid grid-cols-2 gap-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5">
      {#each tagList as item (item.tag)}
        <button
          type="button"
          onclick={() => appState.navigate(`/tag/${slugify(item.tag)}`)}
          class="flex min-h-11 cursor-pointer flex-col items-start gap-0.5 rounded-xl border border-theme-border bg-theme-card px-3 py-2.5 text-left backdrop-blur-sm transition-[transform,background-color,border-color] duration-200 ease-craft-standard hover:border-theme-accent hover:bg-theme-surface active:scale-[0.97]"
        >
          <span class="w-full truncate text-sm font-medium text-theme-text">#{item.tag}</span>
          <span class="mono-label text-theme-muted tabular">{item.count} video</span>
        </button>
      {/each}
    </div>
  {/if}
</div>
