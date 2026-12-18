<script>
  import { onDestroy } from "svelte";
  import { appState } from "../lib/state.svelte.js";
  import Icon from "./Icon.svelte";
  import PlayerInfo from "./PlayerInfo.svelte";
  import "vidstack/player";
  import "vidstack/player/ui";
  import "vidstack/player/layouts/default";
  import "vidstack/player/styles/default/theme.css";
  import "vidstack/player/styles/default/layouts/audio.css";
  import "vidstack/player/styles/default/layouts/video.css";

  // vidme-v020-theater: player jadi modal overlay (teater) yang hanya hidup
  // saat appState.playerOpen. Deep-link /v/:id sudah di-fetch state.openVideo;
  // selama activeVideo belum tiba, tampil skeleton.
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

  // Esc menutup teater; input di dalam (judul/tag) menangani Esc sendiri dan
  // menghentikan propagasi.
  $effect(() => {
    if (!appState.playerOpen) return;
    const onKey = (e) => {
      if (e.key !== "Escape") return;
      const t = e.target;
      if (t instanceof HTMLElement && (t.tagName === "INPUT" || t.tagName === "TEXTAREA")) return;
      e.preventDefault();
      appState.closeVideo();
    };
    // Capture di window: Vidstack mendengarkan keydown di document (keyTarget),
    // capture-bubble window berjalan lebih awal sehingga Esc tetap sampai.
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  });

  $effect(() => {
    if (video && playerEl) playerEl.playsInline = true;
  });

  $effect(() => {
    if (typeof document === "undefined") return;
    document.title = appState.playerOpen && video?.title ? `${video.title} — VidMe` : "VidMe";
  });

  onDestroy(() => {
    if (typeof document !== "undefined") document.title = "VidMe";
    clearTimeout(holdTimer);
  });
</script>

{#if appState.playerOpen}
  <div class="theater fixed inset-0 z-[80] overflow-y-auto bg-[var(--scrim)] backdrop-blur-[18px]">
    <button
      type="button"
      tabindex="-1"
      aria-label="Tutup pemutar"
      class="fixed inset-0 z-0 h-full w-full cursor-default"
      onclick={() => appState.closeVideo()}
    ></button>

    <div class="pointer-events-none relative z-10 mx-auto flex min-h-full w-full max-w-5xl flex-col gap-4 px-4 py-4 md:py-8">
      <div class="pointer-events-auto flex items-center justify-end">
        <button
          type="button"
          aria-label="Tutup"
          onclick={() => appState.closeVideo()}
          class="flex h-11 w-11 items-center justify-center rounded-full border border-theme-border bg-theme-card text-theme-text transition-colors hover:bg-theme-surface active:scale-[0.97]"
        >
          <Icon name="close" class="h-5 w-5" />
        </button>
      </div>

      {#if video}
        <!-- vidme-no-contextmenu (17-12-26): menu klik-kanan / callout tahan
             bawaan browser dimatikan untuk seluruh area player. -->
        {#key appState.activeVideoId}
          <div
            bind:this={wrapperEl}
            id="player-wrapper"
            role="region"
            aria-label="Pemutar video"
            class="pointer-events-auto relative aspect-video w-full max-w-5xl overflow-hidden rounded-2xl border border-theme-border bg-black shadow-2xl select-none"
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
              title={video.title || ""}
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
                <Icon name="fast-forward" class="h-4 w-4" />
              </div>
            {/if}
          </div>
        {/key}

        <div class="pointer-events-auto">
          <PlayerInfo />
        </div>
      {:else}
        <div class="pointer-events-auto flex aspect-video w-full max-w-5xl flex-col items-center justify-center gap-3 rounded-2xl border border-theme-border bg-theme-surface">
          <Icon name="spinner" class="h-6 w-6 animate-spin text-theme-muted" />
          <p class="text-sm font-medium text-theme-muted">Memuat video…</p>
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  /* vidme-no-contextmenu (17-12-26): matikan menu klik-kanan / callout tahan
     bawaan browser di area player. <video> dan poster dibuat oleh elemen
     Vidstack (bukan markup Svelte), jadi pakai :global. */
  #player-wrapper {
    -webkit-touch-callout: none;
    animation: theater-in 220ms cubic-bezier(0.4, 0, 0.1, 1);
  }

  #player-wrapper :global(video),
  #player-wrapper :global(img) {
    -webkit-touch-callout: none;
    -webkit-user-select: none;
    user-select: none;
    -webkit-user-drag: none;
  }

  .theater {
    animation: theater-fade 180ms cubic-bezier(0.4, 0, 0.1, 1);
  }

  @keyframes theater-fade {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }

  @keyframes theater-in {
    from {
      opacity: 0;
      transform: scale(0.95);
    }
    to {
      opacity: 1;
      transform: scale(1);
    }
  }
</style>
