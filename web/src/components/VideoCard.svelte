<script>
  // vidme-v020-aurora: kartu video. Klik = theater modal (openVideo), pin/hapus
  // hanya untuk yang berhak (auth.canEdit + canWrite). Semua data dari appState/auth.
  import { appState } from '../lib/state.svelte.js';
  import { auth } from '../lib/auth.svelte.js';
  import { pinVideo, deleteVideo } from '../lib/api.js';
  import { fmt, slugify } from '../lib/utils.js';
  import Icon from './Icon.svelte';

  let { video, onRemove = null } = $props();

  const isSelected = $derived(appState.selectedIds.includes(video.id));
  const isPinned = $derived(video.is_pinned === 1);
  const canManage = $derived(auth.canWrite && auth.canEdit(video));

  const tagChips = $derived(
    video.tags
      ? video.tags
          .split(',')
          .map((t) => t.trim())
          .filter(Boolean)
          .slice(0, 3)
      : []
  );

  // vidme-img-fallback-once: error pertama -> /thumb sekali; error kedua ->
  // placeholder + lepas handler supaya tidak loop 404.
  const IMG_PLACEHOLDER =
    'data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7';
  function onImgError(e) {
    const t = e.currentTarget ?? e.target;
    if (t.dataset.vidmeFallback) {
      t.onerror = null;
      t.src = IMG_PLACEHOLDER;
      return;
    }
    t.dataset.vidmeFallback = '1';
    t.src = `/thumb/${video.id}`;
  }

  function openTag(e, tag) {
    e.stopPropagation();
    appState.navigate(`/tag/${slugify(tag)}`);
  }

  async function handlePin(e) {
    e.stopPropagation();
    const next = !isPinned;
    try {
      await pinVideo(video.id, next);
      appState.addToast(next ? 'Video disematkan' : 'Pin dilepas', 'success');
      appState.loadVideos();
    } catch (err) {
      appState.addToast(err?.message || 'Gagal menyematkan video', 'error');
    }
  }

  async function handleDelete(e) {
    e.stopPropagation();
    const ok = await appState.askConfirm({
      title: `Hapus video "${video.title}"?`,
      message: 'Video dan file turunannya akan dihapus permanen.',
      confirmLabel: 'Hapus video',
    });
    if (!ok) return;
    appState.setConfirmBusy(true);
    try {
      await deleteVideo(video.id);
      appState.addToast('Video dihapus', 'success');
      await appState.loadVideos();
    } catch (err) {
      appState.addToast(err?.message || 'Gagal menghapus video', 'error');
    } finally {
      appState.setConfirmBusy(false);
    }
  }

  /* hover preview klip: 100ms, hanya perangkat hover, bukan di select mode */
  let hoverTimer = null;
  let showPreview = $state(false);
  const isTouchDevice = () =>
    typeof window !== 'undefined' &&
    (window.matchMedia('(hover: none)').matches || window.innerWidth < 1024);

  function handleMouseEnter() {
    if (appState.isSelectMode || video.has_microclip !== 1) return;
    clearTimeout(hoverTimer);
    hoverTimer = setTimeout(() => {
      showPreview = true;
    }, 100);
  }

  function handleMouseLeave() {
    clearTimeout(hoverTimer);
    showPreview = false;
  }

  function handleCardClick() {
    if (appState.isSelectMode) {
      appState.toggleVideoSelection(video.id);
      return;
    }
    if (isTouchDevice() && !showPreview && video.has_microclip === 1) {
      showPreview = true;
      return;
    }
    appState.openVideo(video.id);
  }
</script>

<article
  class="group relative flex flex-col overflow-hidden rounded-2xl border bg-theme-card backdrop-blur-sm transition-[transform,border-color,box-shadow] duration-200 ease-craft-standard hover:-translate-y-1 hover:border-theme-accent hover:shadow-xl {isSelected
    ? 'border-theme-accent ring-2 ring-theme-accent'
    : 'border-theme-border'}"
  onmouseenter={handleMouseEnter}
  onmouseleave={handleMouseLeave}
>
  <div
    role="button"
    tabindex="0"
    aria-label={video.title || 'Buka video'}
    class="relative flex aspect-[9/16] w-full cursor-pointer items-center justify-center overflow-hidden bg-black"
    onclick={handleCardClick}
    onkeydown={(e) => {
      if (e.key === 'Enter' || e.key === ' ') {
        e.preventDefault();
        handleCardClick();
      }
    }}
  >
    {#if showPreview}
      <video
        src={`/clip/${video.id}`}
        autoplay
        loop
        muted
        playsinline
        class="h-full w-full object-contain"
      ></video>
    {:else}
      <!-- vidme-storyboard-bust: URL ikut has_storyboard (SSE) supaya browser re-request storyboard asli -->
      <img
        src={`/storyboard/${video.id}?v=${video.has_storyboard ? 1 : 0}`}
        alt={video.title}
        class="h-full w-full object-contain transition-transform duration-300 ease-craft-out group-hover:scale-105"
        onerror={onImgError}
        loading="lazy"
      />
    {/if}

    {#if video.duration}
      <span
        class="absolute bottom-2 left-2 z-10 rounded-md bg-black/70 px-1.5 py-0.5 font-mono text-[11px] font-medium text-white backdrop-blur-sm tabular"
      >
        {fmt(video.duration)}
      </span>
    {/if}

    <!-- pilih (mode pilih) -->
    {#if appState.isSelectMode}
      <button
        type="button"
        onclick={(e) => {
          e.stopPropagation();
          appState.toggleVideoSelection(video.id);
        }}
        aria-label={isSelected ? 'Batal pilih' : 'Pilih video'}
        aria-pressed={isSelected}
        class="absolute left-2 top-2 z-20 flex h-11 w-11 items-center justify-center rounded-full transition-colors duration-200 active:scale-[0.97] {isSelected
          ? 'bg-theme-accent text-white'
          : 'bg-black/60 text-white hover:bg-black/80'}"
      >
        {#if isSelected}
          <Icon name="check" class="h-5 w-5" />
        {/if}
      </button>
    {/if}

    <!-- aksi kartu: hanya pemilik video / admin -->
    {#if !appState.isSelectMode && canManage}
      <div
        class="absolute right-1.5 top-1.5 z-20 flex items-center gap-0.5 transition-opacity duration-200 {isPinned
          ? 'opacity-100'
          : 'opacity-0 group-hover:opacity-100 focus-within:opacity-100'}"
      >
        <button
          type="button"
          onclick={handlePin}
          aria-label={isPinned ? 'Lepas pin' : 'Sematkan video'}
          aria-pressed={isPinned}
          class="flex h-11 w-11 items-center justify-center rounded-full backdrop-blur-md transition-colors duration-200 active:scale-[0.97] {isPinned
            ? 'bg-theme-accent text-white'
            : 'bg-black/60 text-white hover:bg-black/80'}"
        >
          <Icon name={isPinned ? 'pin' : 'pin-off'} class="h-4 w-4" />
        </button>
        <button
          type="button"
          onclick={handleDelete}
          aria-label="Hapus video"
          class="flex h-11 w-11 items-center justify-center rounded-full bg-black/60 text-white backdrop-blur-md transition-colors duration-200 hover:bg-theme-danger active:scale-[0.97]"
        >
          <Icon name="trash" class="h-4 w-4" />
        </button>
      </div>
    {/if}

    <!-- keluarkan dari series: hanya bila pemilik kartu kirim prop onRemove -->
    {#if !appState.isSelectMode && onRemove}
      <button
        type="button"
        onclick={(e) => {
          e.stopPropagation();
          onRemove();
        }}
        aria-label="Keluarkan dari series"
        class="absolute left-1.5 top-1.5 z-20 flex h-11 w-11 items-center justify-center rounded-full bg-black/60 text-white backdrop-blur-md transition-colors duration-200 hover:bg-theme-accent active:scale-[0.97]"
      >
        <Icon name="playlist-remove" class="h-4 w-4" />
      </button>
    {/if}
  </div>

  <div class="flex flex-1 flex-col justify-between gap-2 p-3">
    <div class="w-full min-w-0">
      <button
        type="button"
        class="w-full cursor-pointer break-words text-left text-sm font-semibold leading-snug text-theme-text line-clamp-2 transition-colors duration-200 hover:text-theme-accent-2"
        onclick={handleCardClick}
      >
        {video.title}
      </button>

      {#if tagChips.length > 0}
        <div class="mt-1.5 flex flex-wrap gap-1">
          {#each tagChips as tag (tag)}
            <button
              type="button"
              onclick={(e) => openTag(e, tag)}
              class="max-w-full cursor-pointer truncate rounded-full border border-theme-border px-2 py-0.5 text-[11px] text-theme-muted transition-colors duration-200 hover:border-theme-accent hover:text-theme-accent"
              title={`Lihat tag #${tag}`}
            >
              #{tag}
            </button>
          {/each}
        </div>
      {/if}

      {#if video.created_at}
        <p class="mono-label mt-1.5 text-theme-muted">
          {new Date(video.created_at).toLocaleDateString('id-ID', {
            day: '2-digit',
            month: 'short',
            year: 'numeric',
          })}
        </p>
      {/if}
    </div>

    {#if video.status !== 'ready'}
      <div class="flex items-center gap-1.5 text-[11px] font-medium text-theme-acid">
        <Icon name="spinner" class="h-3.5 w-3.5 animate-spin" />
        <span>Memproses…</span>
      </div>
    {/if}
  </div>
</article>
