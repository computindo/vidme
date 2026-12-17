<script>
  import { onDestroy } from "svelte";
  import { appState } from "../lib/state.svelte.js";
  import { updateVideoTitle, setVideoTags } from "../lib/api.js";
  import { fmt, slugify } from "../lib/utils.js";
  import "vidstack/player";
  import "vidstack/player/ui";
  import "vidstack/player/layouts/default";
  import "vidstack/player/styles/default/theme.css";
  import "vidstack/player/styles/default/layouts/audio.css";
  import "vidstack/player/styles/default/layouts/video.css";

  const video = $derived(appState.activeVideo);

  let playerEl = $state(null);
  let wrapperEl = $state(null);

  // vidme-player-demo (17-12-26): player disamakan dengan demo Vidstack
  // (<media-player> viewType/streamType/logLevel/crossOrigin/playsInline +
  // <media-provider> berisi <media-poster> + <source> + <media-video-layout>).
  // Lapisan kustom yang menabrak gesture layout (penahan event seek, dblclick
  // kustom, variabel suppress) dibuang; tersisa hanya gesture khas
  // Vidme: tahan >250ms saat bermain = 2x selama ditahan.
  let isHolding2x = $state(false);
  let holdTimer = null;
  let baseRate = 1;
  let holdActive = false;
  let suppressGestureUntil = 0;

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

  // Pointerdown di atas kontrol (bar bawah: tombol, slider waktu, volume,
  // settings) tidak boleh memulai hitungan tahan 2x.
  function isControlPath(e) {
    const path = typeof e.composedPath === "function" ? e.composedPath() : [];
    return path.some((n) => n instanceof Element && n.localName === "media-controls");
  }

  function handlePointerDown(e) {
    if (e.button !== 0 && e.pointerType === "mouse") return;
    if (isControlPath(e)) return;
    clearTimeout(holdTimer);
    holdActive = false;
    holdTimer = setTimeout(() => {
      if (!playerEl || playerEl.paused) return;
      const rate = playerEl.playbackRate;
      baseRate = rate === 2 ? 1 : rate || 1;
      playerEl.playbackRate = 2;
      isHolding2x = true;
      holdActive = true;
    }, 250);
  }

  // Pelepasan tahan selalu ditangkap di window (capture) — berada di atas
  // listener capture document milik time slider Vidstack yang memanggil
  // stopImmediatePropagation saat drag, jadi tidak bisa disetop dari sana.
  function releaseHold() {
    clearTimeout(holdTimer);
    if (holdActive) {
      if (playerEl) playerEl.playbackRate = baseRate || 1;
      isHolding2x = false;
      holdActive = false;
      suppressGestureUntil = Date.now() + 400;
    }
  }

  // Setelah tahan 2x dilepas, gesture pointerup/touchend layout (toggle paused)
  // jangan ikut jalan — cukup sekali di jendela suppressGestureUntil.
  function handlePointerUpCapture(e) {
    clearTimeout(holdTimer);
    if (Date.now() < suppressGestureUntil) {
      e.stopPropagation();
      e.preventDefault();
    }
  }

  function handleTouchEndCapture(e) {
    if (Date.now() < suppressGestureUntil) {
      e.stopPropagation();
      e.preventDefault();
    }
  }

  function handleGoBack() {
    appState.goBack("/");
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

  // Pengaman: pointer lepas di mana pun (di luar player / window blur / drag
  // keluar) wajib memulihkan kecepatan.
  $effect(() => {
    const onUp = () => releaseHold();
    window.addEventListener("pointerup", onUp, true);
    window.addEventListener("pointercancel", onUp, true);
    window.addEventListener("blur", onUp);
    return () => {
      window.removeEventListener("pointerup", onUp, true);
      window.removeEventListener("pointercancel", onUp, true);
      window.removeEventListener("blur", onUp);
    };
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

  <!-- vidme-no-contextmenu (17-12-26): menu klik-kanan / callout tahan bawaan
       browser dimatikan untuk seluruh area player (video, poster, kontrol). -->
  <div
    bind:this={wrapperEl}
    id="player-wrapper"
    role="region"
    aria-label="Video Player Container"
    class="relative aspect-video w-full overflow-hidden rounded-2xl border border-theme-border bg-black shadow-2xl select-none"
    onpointerdown={handlePointerDown}
    onpointerupcapture={handlePointerUpCapture}
    onpointercancel={handlePointerUpCapture}
    ontouchendcapture={handleTouchEndCapture}
    oncontextmenu={(e) => e.preventDefault()}
  >
    <media-player
      bind:this={playerEl}
      class="h-full w-full"
      viewType="video"
      streamType="on-demand"
      logLevel="warn"
      crossOrigin
      playsInline
      keyTarget="document"
      title={video?.title || ""}
      poster={`/storyboard/${appState.activeVideoId}`}
    >
      <media-provider>
        <media-poster class="vds-poster"></media-poster>
        <source src={`/stream/${appState.activeVideoId}`} type="video/mp4" />
      </media-provider>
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

<style>
  /* vidme-no-contextmenu (17-12-26): matikan menu klik-kanan / callout tahan
     bawaan browser di area player. <video> dan poster dibuat oleh elemen
     Vidstack (bukan markup Svelte), jadi pakai :global. */
  #player-wrapper {
    -webkit-touch-callout: none;
  }

  #player-wrapper :global(video),
  #player-wrapper :global(img) {
    -webkit-touch-callout: none;
    -webkit-user-select: none;
    user-select: none;
    -webkit-user-drag: none;
  }
</style>
