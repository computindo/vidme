<script>
  import { onDestroy } from "svelte";
  import { appState } from "../lib/state.svelte.js";
  import { updateVideoTitle, setVideoTags } from "../lib/api.js";
  import { fmt, slugify } from "../lib/utils.js";
  import "vidstack/player";
  import "vidstack/player/ui";
  import "vidstack/player/layouts/default";
  import "vidstack/player/styles/default/theme.css";
  import "vidstack/player/styles/default/layouts/video.css";

  const video = $derived(appState.activeVideo);

  let playerEl = $state(null);
  let wrapperEl = $state(null);

  let isHolding2x = $state(false);
  let holdTimer = null;
  let wasHolding = false;
  let previousRate = 1.0;

  let isEditingTitle = $state(false);
  let editedTitle = $state("");

  let tagInput = $state("");

  function saveTags() {
    if (!video) return;
    const norm = tagInput.split(",").map((t) => t.trim()).filter(Boolean).join(",");
    const current = (video.tags || "").split(",").map((t) => t.trim()).filter(Boolean).join(",");
    if (norm !== current) {
      setVideoTags(video.id, norm);
    }
  }

  const videoTagChips = $derived(
    video?.tags
      ? video.tags.split(",").map((t) => t.trim()).filter(Boolean).slice(0, 5)
      : []
  );

  // vidme-vidstack-player (16-12-26): inti player memakai Vidstack
  // (<media-player> + Default Layout); backend tetap Rust murni dan sumber
  // tetap /stream/:id. Klik permukaan, keyboard, scrubber, volume, dan
  // fullscreen adalah perilaku bawaan Vidstack. Gesture khas Vidme
  // dipertahankan sebagai lapisan di atas elemen player: tahan >250ms
  // saat bermain = kecepatan 2x selama ditahan. Double-click seek kanan/kiri
  // ditangani handleDblClick; seek bawaan gesture Vidstack dimatikan pada
  // jendela double-click (lihat $effect media-seek-request di bawah).
  function handlePointerDown(e) {
    if (e.button !== 0 && e.pointerType === "mouse") return;
    // Klik kedua cepat berturut-turut = kandidat double-click: persenjatai
    // penekanan seek bawaan Vidstack supaya seek hanya terjadi sekali
    // lewat handleDblClick.
    const now = Date.now();
    if (now - lastPointerDownAt < 450) {
      suppressSeekUntil = now + 800;
    }
    lastPointerDownAt = now;
    wasHolding = false;
    clearTimeout(holdTimer);
    holdTimer = setTimeout(() => {
      if (playerEl && !playerEl.paused) {
        previousRate = playerEl.playbackRate;
        playerEl.playbackRate = 2.0;
        isHolding2x = true;
        wasHolding = true;
      }
    }, 250);
  }

  let suppressClickUntil = 0;
  let lastPointerDownAt = 0;
  let suppressSeekUntil = 0;

  function handlePointerUpCapture(e) {
    clearTimeout(holdTimer);
    if (isHolding2x && playerEl) {
      playerEl.playbackRate = previousRate || 1.0;
      isHolding2x = false;
      // Vidstack menoggle play/pause pada pointerup gesture-nya — hentikan
      // di capture phase supaya pelepasan sesudah hold 2x tidak ikut pause.
      suppressClickUntil = Date.now() + 800;
      e.stopPropagation();
      e.preventDefault();
    }
    wasHolding = false;
  }

  function handleClickCapture(e) {
    if (Date.now() < suppressClickUntil) {
      e.stopPropagation();
      e.preventDefault();
    }
  }

  function handleDblClick(e) {
    if (!playerEl) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const pos = (e.clientX - rect.left) / rect.width;
    const delta = pos < 0.35 ? -10 : pos > 0.65 ? 10 : 0;
    if (!delta) return;
    const dur = playerEl.duration || Infinity;
    playerEl.currentTime = Math.max(0, Math.min(dur, (playerEl.currentTime || 0) + delta));
  }

  function handleGoBack() {
    if (window.history.length > 1) {
      window.history.back();
    } else {
      appState.navigate("/");
    }
  }

  function saveTitle() {
    if (video && editedTitle.trim() && editedTitle !== video.title) {
      updateVideoTitle(video.id, editedTitle.trim());
    }
    isEditingTitle = false;
  }

  $effect(() => {
    if (video) {
      editedTitle = video.title;
      tagInput = video.tags || "";
      if (playerEl) playerEl.playsInline = true;
      if (typeof document !== "undefined" && video.title) {
        document.title = `${video.title} — VidMe`;
      }
    }
  });

  // Seek bawaan gesture Vidstack (media-seek-request) dimatikan khusus
  // pada jendela double-click supaya seek hanya terjadi sekali lewat
  // handleDblClick. Ditangkap di capture phase wrapper sebelum handler
  // internal player meneruskannya ke provider.
  $effect(() => {
    const w = wrapperEl;
    if (!w) return;
    const onSeekRequest = (e) => {
      if (Date.now() < suppressSeekUntil) {
        e.stopPropagation();
      }
    };
    w.addEventListener("media-seek-request", onSeekRequest, true);
    return () => w.removeEventListener("media-seek-request", onSeekRequest, true);
  });

  onDestroy(() => {
    if (typeof document !== "undefined") {
      document.title = "VidMe";
    }
    clearTimeout(holdTimer);
  });
</script>

<div class="mx-auto flex w-full max-w-6xl flex-col px-4 py-4 md:px-8">
  <div class="mb-4 flex items-center justify-between">
    <button
      onclick={handleGoBack}
      class="flex items-center gap-2 rounded-lg border border-theme-border bg-theme-surface px-3 py-1.5 text-sm font-medium text-slate-200 transition-colors hover:bg-theme-card"
    >
      <span class="material-symbols text-lg">arrow_back</span>
      <span>Kembali</span>
    </button>
  </div>

  <div
    bind:this={wrapperEl}
    id="player-wrapper"
    role="region"
    aria-label="Video Player Container"
    class="relative aspect-video w-full overflow-hidden rounded-2xl border border-theme-border bg-black shadow-2xl select-none"
    onpointerdown={handlePointerDown}
    onpointerupcapture={handlePointerUpCapture}
    onpointercancel={handlePointerUpCapture}
    onclickcapture={handleClickCapture}
    ondblclick={handleDblClick}
  >
    <media-player
      bind:this={playerEl}
      class="h-full w-full"
      src={`/stream/${appState.activeVideoId}`}
      poster={`/storyboard/${appState.activeVideoId}`}
      title={video?.title || ""}
      playsInline
    >
      <media-provider></media-provider>
      <media-video-layout></media-video-layout>
    </media-player>

    {#if isHolding2x}
      <div class="pointer-events-none absolute left-1/2 top-12 z-30 flex -translate-x-1/2 items-center gap-2 rounded-full bg-black/80 px-4 py-1.5 text-sm font-bold tracking-wider text-amber-300 shadow-lg backdrop-blur-md animate-pulse">
        <span>2x</span>
        <span class="material-symbols text-base">fast_forward</span>
      </div>
    {/if}
  </div>

  <div class="mt-6 rounded-2xl border border-theme-border bg-theme-surface p-6 shadow-sm">
    {#if isEditingTitle}
      <div class="flex items-center gap-2">
        <input
          type="text"
          bind:value={editedTitle}
          onkeydown={(e) => {
            if (e.key === "Enter") saveTitle();
            if (e.key === "Escape") isEditingTitle = false;
          }}
          onblur={saveTitle}
          class="flex-1 rounded-lg border border-indigo-500 bg-theme-bg px-3 py-1.5 text-2xl font-bold text-white focus:outline-none"
          autofocus
        />
        <button
          onclick={saveTitle}
          class="rounded-lg bg-indigo-600 px-4 py-2 text-xs font-semibold text-white hover:bg-indigo-500 cursor-pointer"
        >
          Simpan
        </button>
      </div>
    {:else}
      <div class="flex items-center gap-2 group/title">
        <button
          type="button"
          onclick={() => (isEditingTitle = true)}
          class="text-left text-2xl font-bold tracking-tight text-white md:text-3xl cursor-pointer hover:text-indigo-300 transition-colors"
          title="Klik untuk ubah judul"
        >
          {video?.title || "Untitled Video"}
        </button>
        <button
          type="button"
          onclick={() => (isEditingTitle = true)}
          class="rounded p-1 text-slate-500 hover:text-indigo-300 opacity-0 group-hover/title:opacity-100 transition-opacity cursor-pointer"
          title="Ubah judul"
        >
          <span class="material-symbols text-lg">edit</span>
        </button>
      </div>
    {/if}

    <div class="mt-4 flex flex-wrap items-center gap-4 text-sm text-theme-muted">
      <span>Durasi: {fmt(video?.duration)}</span>
      <span>&bull;</span>
      <span>Ukuran: {video?.size_bytes ? (video.size_bytes / 1024 / 1024).toFixed(1) + " MB" : "-"}</span>
      <span>&bull;</span>
      <span>Orientasi: {video?.is_portrait ? "Portrait" : "Landscape"}</span>
    </div>

    <!-- Tag editor -->
    <div class="mt-4 border-t border-theme-border pt-4">
      {#if videoTagChips.length > 0}
        <div class="mb-2 flex flex-wrap gap-1.5">
          {#each videoTagChips as tag (tag)}
            <button
              type="button"
              onclick={() => appState.navigate(`/tag/${slugify(tag)}`)}
              class="rounded bg-theme-bg px-2 py-0.5 text-[11px] text-slate-400 transition-colors hover:text-indigo-300 cursor-pointer"
              title="Lihat tag #{tag}"
            >
              #{tag}
            </button>
          {/each}
        </div>
      {/if}
      <div class="flex items-center gap-2">
        <span class="material-symbols text-base text-slate-500">sell</span>
        <input
          type="text"
          bind:value={tagInput}
          placeholder="Tag dipisah koma, mis. journey,trip"
          onkeydown={(e) => e.key === "Enter" && saveTags()}
          class="flex-1 rounded-lg border border-theme-border bg-theme-bg px-3 py-1.5 text-sm text-slate-100 placeholder:text-slate-600 focus:border-indigo-500 focus:outline-none"
        />
        <button
          type="button"
          onclick={saveTags}
          class="rounded-lg bg-indigo-600 px-4 py-1.5 text-xs font-semibold text-white hover:bg-indigo-500 cursor-pointer"
        >
          Simpan Tag
        </button>
      </div>
    </div>
  </div>
</div>
