<script>
  import { appState } from "../lib/state.svelte.js";
  import { pinVideo, deleteVideo } from "../lib/api.js";
  import { fmt, slugify } from "../lib/utils.js";

  let { video, onRemove = null } = $props();

  const isSelected = $derived(appState.selectedIds.includes(video.id));

  const tagChips = $derived(
    video.tags
      ? video.tags.split(",").map((t) => t.trim()).filter(Boolean).slice(0, 3)
      : []
  );

  // vidme-img-fallback-once (16-12-26): error pertama -> thumb sekali;
  // error kedua (thumb juga hilang) -> placeholder + lepas handler,
  // supaya tidak loop request 404 tanpa henti.
  const IMG_PLACEHOLDER =
    "data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";
  function onImgError(e) {
    const t = e.currentTarget ?? e.target;
    if (t.dataset.vidmeFallback) {
      t.onerror = null;
      t.src = IMG_PLACEHOLDER;
      return;
    }
    t.dataset.vidmeFallback = "1";
    t.src = `/thumb/${video.id}`;
  }

  function openTag(e, tag) {
    e.stopPropagation();
    appState.navigate(`/tag/${slugify(tag)}`);
  }

  // vidme-modal (07-12-26): modal custom untuk hapus video dari kartu.
  async function handleDeleteVideo(e) {
    e.stopPropagation();
    const ok = await appState.askConfirm({
      title: `Hapus video "${video.title}"?`,
      message: "Video dan file turunannya akan dihapus permanen.",
      confirmLabel: "Hapus video",
    });
    if (!ok) return;
    appState.setConfirmBusy(true);
    try {
      await deleteVideo(video.id);
    } finally {
      appState.setConfirmBusy(false);
      appState.resolveConfirm(false);
    }
  }

  let hoverTimer = null;
  let showVideoPreview = $state(false);

  function handleMouseEnter() {
    if (appState.isSelectMode) return;
    clearTimeout(hoverTimer);
    hoverTimer = setTimeout(() => {
      if (video.has_microclip === 1) {
        showVideoPreview = true;
      }
    }, 100);
  }

  function handleMouseMove() {
    if (appState.isSelectMode) return;
    const isTouch = typeof window !== "undefined" && (window.matchMedia("(hover: none)").matches || window.innerWidth < 1024);
    if (isTouch || showVideoPreview) return;
    clearTimeout(hoverTimer);
    hoverTimer = setTimeout(() => {
      if (video.has_microclip === 1) {
        showVideoPreview = true;
      }
    }, 100);
  }

  function handleMouseLeave() {
    clearTimeout(hoverTimer);
    showVideoPreview = false;
  }

  function handleCardClick() {
    if (appState.isSelectMode) {
      appState.toggleVideoSelection(video.id);
      return;
    }
    const isTouch = typeof window !== "undefined" && (window.matchMedia("(hover: none)").matches || window.innerWidth < 1024);
    if (isTouch) {
      if (!showVideoPreview && video.has_microclip === 1) {
        showVideoPreview = true;
        return;
      }
    }
    appState.navigate(`/v/${video.id}`);
  }
</script>

<article
  class="group relative flex flex-col overflow-hidden rounded-xl border transition-all duration-200 hover:-translate-y-1 hover:shadow-xl {isSelected ? 'border-indigo-500 ring-2 ring-indigo-500/80 bg-indigo-950/20' : 'border-theme-border bg-theme-surface hover:border-slate-700'}"
  onmouseenter={handleMouseEnter}
  onmousemove={handleMouseMove}
  onmouseleave={handleMouseLeave}
>
  <div
    role="button"
    tabindex="0"
    class="relative w-full cursor-pointer overflow-hidden bg-black aspect-[9/16] flex items-center justify-center"
    onclick={handleCardClick}
    onkeydown={(e) => e.key === "Enter" && handleCardClick()}
  >
    {#if showVideoPreview}
      <video
        src={`/clip/${video.id}`}
        autoplay
        loop
        muted
        playsinline
        class="h-full w-full object-contain"
      ></video>
    {:else}
      <!-- vidme-storyboard-bust (10-12-26): URL berubah saat has_storyboard flip via SSE,
           supaya browser re-request storyboard asli alih-alih macet di thumb hasil 302. -->
      <img
        src={`/storyboard/${video.id}?v=${video.has_storyboard ? 1 : 0}`}
        alt={video.title}
        class="h-full w-full object-contain transition-transform duration-300 group-hover:scale-105"
        onerror={onImgError}
        loading="lazy"
      />
    {/if}

    {#if video.duration}
      <span class="absolute bottom-2 left-2 z-10 rounded bg-black/80 px-2 py-0.5 text-[11px] font-semibold text-white backdrop-blur-sm">
        {fmt(video.duration)}
      </span>
    {/if}

    <!-- Selection Checkbox (Top Left) -->
    {#if appState.isSelectMode}
      <button
        onclick={(e) => {
          e.stopPropagation();
          appState.toggleVideoSelection(video.id);
        }}
        class="absolute left-2 top-2 z-20 flex h-6 w-6 items-center justify-center rounded-full border-2 transition-all shadow-md {isSelected ? 'bg-indigo-600 border-white text-white' : 'bg-black/60 border-slate-400 text-transparent hover:border-white'}"
        title={isSelected ? "Batal pilih" : "Pilih video"}
      >
        <span class="material-symbols text-sm font-bold {isSelected ? 'block' : 'hidden'}">check</span>
      </button>
    {/if}

    <!-- Top Action Buttons on Thumbnail (Hidden in Select Mode) -->
    {#if !appState.isSelectMode}
      <div
        class="absolute right-2 top-2 z-20 flex items-center gap-1.5 transition-opacity duration-200 {video.is_pinned === 1 ? 'opacity-100' : 'opacity-0 group-hover:opacity-100'}"
      >
        <button
          onclick={(e) => {
            e.stopPropagation();
            pinVideo(video.id, video.is_pinned !== 1);
          }}
          class="flex h-7 w-7 items-center justify-center rounded-full backdrop-blur-md transition-all shadow-md {video.is_pinned === 1 ? 'bg-indigo-600 text-white' : 'bg-black/60 text-slate-300 hover:text-white hover:bg-black/80'}"
          title={video.is_pinned === 1 ? "Batalkan Pin" : "Sematkan Video"}
        >
          <span class="material-symbols text-sm">push_pin</span>
        </button>

        <button
          onclick={handleDeleteVideo}
          class="flex h-7 w-7 items-center justify-center rounded-full bg-black/60 text-slate-300 backdrop-blur-md transition-all hover:bg-red-600 hover:text-white shadow-md opacity-0 group-hover:opacity-100"
          title="Hapus Video"
        >
          <span class="material-symbols text-sm">delete</span>
        </button>
      </div>
    {/if}

    <!-- vidme-album-remove-member (17-12-26): tombol keluarkan dari series,
         hanya dirender bila pemilik kartu mengirim prop onRemove. -->
    {#if !appState.isSelectMode && onRemove}
      <button
        onclick={(e) => {
          e.stopPropagation();
          onRemove();
        }}
        class="absolute left-2 top-2 z-20 flex h-7 w-7 items-center justify-center rounded-full bg-black/60 text-slate-200 backdrop-blur-md shadow-md transition-all hover:bg-amber-500 hover:text-white"
        title="Keluarkan dari series"
      >
        <span class="material-symbols text-sm">playlist_remove</span>
      </button>
    {/if}
  </div>

  <div class="flex flex-1 flex-col justify-between p-3">
    <div class="w-full min-w-0">
      <button
        class="text-left cursor-pointer text-sm font-semibold text-slate-100 line-clamp-2 hover:text-indigo-400 w-full break-words"
        onclick={handleCardClick}
      >
        {video.title}
      </button>
      {#if tagChips.length > 0}
        <div class="mt-1 flex flex-wrap gap-1">
          {#each tagChips as tag (tag)}
            <button
              type="button"
              onclick={(e) => openTag(e, tag)}
              class="rounded bg-theme-bg px-1.5 py-0.5 text-[10px] text-slate-400 transition-colors hover:text-indigo-300 cursor-pointer"
              title="Lihat tag #{tag}"
            >
              #{tag}
            </button>
          {/each}
        </div>
      {/if}
      {#if video.created_at}
        <p class="mt-1 text-xs text-slate-500">
          {new Date(video.created_at).toLocaleDateString()}
        </p>
      {/if}
    </div>

    {#if video.status !== "ready"}
      <div class="mt-2 flex items-center gap-1 text-[11px] text-amber-400">
        <span class="material-symbols animate-spin text-sm">progress_activity</span>
        <span>Memproses...</span>
      </div>
    {/if}
  </div>
</article>
