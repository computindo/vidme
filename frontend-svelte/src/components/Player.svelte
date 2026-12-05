<script>
  import { onMount, onDestroy } from "svelte";
  import { appState } from "../lib/state.svelte.js";
  import { updateVideoTitle, setVideoTags } from "../lib/api.js";
  import { fmt, slugify } from "../lib/utils.js";

  const SKIP_S = 5;

  const video = $derived(appState.activeVideo);

  let videoEl = $state(null);
  let isPlaying = $state(false);
  let currentTime = $state(0);
  let duration = $state(0);
  let volume = $state(1);
  let isMuted = $state(false);
  let isFullscreen = $state(false);
  let showControls = $state(true);
  let controlsTimeout = null;

  let isHolding2x = $state(false);
  let holdTimer = null;
  let wasHolding = false;
  let previousRate = 1.0;

  let isScrubbing = $state(false);
  let wasPlayingBeforeScrub = false;
  let skipFeedback = $state(null);
  let feedbackTimer = null;

  let isEditingTitle = $state(false);
  let editedTitle = $state("");

  let tagInput = $state("");

  // vidme-player-ui (05-12-26): CSS/UI only — engine tetap <video> native.
  // State kontrol baru ala jellyfin-web: buffering, tooltip seek, flash tengah,
  // speed menu, volume slider (state `volume` sebelumnya tak terpakai).
  const SKIP_BIG = 10;
  let isBuffering = $state(false);
  let hoverTime = $state(null);
  let hoverLeftPct = $state(0);
  let showSpeedMenu = $state(false);
  let playbackRate = $state(1.0);
  let centerFlash = $state(null); // 'play' | 'pause'
  let centerFlashTimer = null;
  let isPip = $state(false);
  let bufferedEnd = $state(0);

  const SPEEDS = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];

  function setPlaybackRate(rate) {
    if (!videoEl) return;
    playbackRate = rate;
    if (!isHolding2x) videoEl.playbackRate = rate;
    showSpeedMenu = false;
    resetControlsTimeout();
  }

  function setVolume(v) {
    if (!videoEl) return;
    volume = Math.max(0, Math.min(1, v));
    videoEl.volume = volume;
    if (volume > 0) {
      videoEl.muted = false;
      isMuted = false;
    }
  }

  function showCenterFlash(kind) {
    clearTimeout(centerFlashTimer);
    centerFlash = kind;
    centerFlashTimer = setTimeout(() => (centerFlash = null), 450);
  }

  function togglePip() {
    if (!videoEl) return;
    if (document.pictureInPictureElement) {
      document.exitPictureInPicture().catch(() => {});
      isPip = false;
    } else if (videoEl.requestPictureInPicture) {
      videoEl.requestPictureInPicture().then(() => (isPip = true)).catch(() => {});
    }
    resetControlsTimeout();
  }

  function handleProgress() {
    if (!videoEl || videoEl.buffered.length === 0) return;
    bufferedEnd = videoEl.buffered.end(videoEl.buffered.length - 1);
  }

  function handleScrubberHover(e) {
    const rect = e.currentTarget.getBoundingClientRect();
    const pos = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
    hoverTime = pos * (duration || 0);
    hoverLeftPct = pos * 100;
  }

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

  function togglePlay() {
    if (!videoEl) return;
    if (wasHolding) {
      wasHolding = false;
      return;
    }
    if (videoEl.paused) {
      videoEl.play().catch(() => {});
      showCenterFlash("play");
    } else {
      videoEl.pause();
      showCenterFlash("pause");
    }
    resetControlsTimeout();
  }

  function handleTimeUpdate() {
    if (!videoEl || isScrubbing) return;
    currentTime = videoEl.currentTime;
    duration = videoEl.duration || 0;
  }

  function handleScrubberPointerDown(e) {
    if (!videoEl) return;
    isScrubbing = true;
    wasPlayingBeforeScrub = !videoEl.paused;
    if (wasPlayingBeforeScrub) videoEl.pause();
    e.currentTarget.setPointerCapture(e.pointerId);
    seekFromPointer(e);
  }

  function handleScrubberPointerMove(e) {
    if (!isScrubbing) return;
    seekFromPointer(e);
  }

  function handleScrubberPointerUp(e) {
    if (!isScrubbing) return;
    seekFromPointer(e);
    isScrubbing = false;
    try {
      e.currentTarget.releasePointerCapture(e.pointerId);
    } catch (_) {}
    if (wasPlayingBeforeScrub && videoEl) {
      videoEl.play().catch(() => {});
    }
  }

  function seekFromPointer(e) {
    const rect = e.currentTarget.getBoundingClientRect();
    const pos = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
    const targetTime = pos * (duration || 0);
    currentTime = targetTime;
    if (videoEl) {
      videoEl.currentTime = targetTime;
    }
  }

  // vidme-player-ui (05-12-26): klik/tap 1x di surface = toggle play/pause ala
  // jellyfin-web (dulu cuma menampilkan kontrol). Dblclick zona kiri/kanan
  // tetap seek (sekarang 10s), hold tengah tetap 2x (fitur Vidme).
  function handleSurfaceClick(e) {
    e?.stopPropagation?.();
    togglePlay();
  }

  function showSkipFeedback(text, side) {
    clearTimeout(feedbackTimer);
    skipFeedback = { text, side };
    feedbackTimer = setTimeout(() => {
      skipFeedback = null;
    }, 700);
  }

  function toggleMute() {
    if (!videoEl) return;
    videoEl.muted = !videoEl.muted;
    isMuted = videoEl.muted;
  }

  function toggleFullscreen() {
    const wrap = document.getElementById("player-wrapper");
    if (!document.fullscreenElement) {
      wrap?.requestFullscreen?.();
      isFullscreen = true;
    } else {
      document.exitFullscreen?.();
      isFullscreen = false;
    }
  }

  function skipTime(seconds) {
    if (!videoEl) return;
    videoEl.currentTime = Math.max(0, Math.min(videoEl.duration || 0, videoEl.currentTime + seconds));
  }

  function handlePointerDown(e) {
    if (e.button !== 0 && e.pointerType === "mouse") return;
    wasHolding = false;
    clearTimeout(holdTimer);
    holdTimer = setTimeout(() => {
      if (videoEl && !videoEl.paused) {
        previousRate = videoEl.playbackRate;
        videoEl.playbackRate = 2.0;
        isHolding2x = true;
        wasHolding = true;
      }
    }, 250);
  }

  function handlePointerUp() {
    clearTimeout(holdTimer);
    if (isHolding2x && videoEl) {
      videoEl.playbackRate = previousRate || 1.0;
      isHolding2x = false;
    }
  }

  function resetControlsTimeout() {
    showControls = true;
    clearTimeout(controlsTimeout);
    controlsTimeout = setTimeout(() => {
      if (isPlaying) {
        showControls = false;
      }
    }, 3000);
  }

  function handleKeyDown(e) {
    if (isEditingTitle) return;

    switch (e.key.toLowerCase()) {
      case " ":
      case "k":
        e.preventDefault();
        togglePlay();
        break;
      case "arrowleft":
        e.preventDefault();
        skipTime(-SKIP_S);
        break;
      case "arrowright":
        e.preventDefault();
        skipTime(SKIP_S);
        break;
      case "j":
        e.preventDefault();
        skipTime(-SKIP_S);
        break;
      case "l":
        e.preventDefault();
        skipTime(SKIP_S);
        break;
      case "arrowup":
        e.preventDefault();
        setVolume(volume + 0.1);
        break;
      case "arrowdown":
        e.preventDefault();
        setVolume(volume - 0.1);
        break;
      case "m":
        e.preventDefault();
        toggleMute();
        break;
      case "f":
        e.preventDefault();
        toggleFullscreen();
        break;
      case "escape":
        if (isFullscreen) toggleFullscreen();
        break;
    }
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
      if (typeof document !== "undefined" && video.title) {
        document.title = `${video.title} — VidMe`;
      }
    }
  });

  onMount(() => {
    window.addEventListener("keydown", handleKeyDown);
  });

  onDestroy(() => {
    if (typeof document !== "undefined") {
      document.title = "VidMe";
    }
    window.removeEventListener("keydown", handleKeyDown);
    clearTimeout(holdTimer);
    clearTimeout(controlsTimeout);
    clearTimeout(feedbackTimer);
    clearTimeout(centerFlashTimer);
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
    id="player-wrapper"
    role="region"
    aria-label="Video Player Container"
    class="relative aspect-video w-full overflow-hidden rounded-2xl border border-theme-border bg-black shadow-2xl select-none"
    onmousemove={resetControlsTimeout}
    onmouseleave={() => {
      handlePointerUp();
      if (isPlaying) showControls = false;
    }}
    onpointerdown={handlePointerDown}
    onpointerup={handlePointerUp}
    onpointercancel={handlePointerUp}
  >
    <video
      bind:this={videoEl}
      src={`/stream/${appState.activeVideoId}`}
      class="h-full w-full object-contain cursor-pointer"
      playsinline
      onplay={() => (isPlaying = true)}
      onpause={() => (isPlaying = false)}
      ontimeupdate={handleTimeUpdate}
      onwaiting={() => (isBuffering = true)}
      onseeking={() => (isBuffering = true)}
      onplaying={() => (isBuffering = false)}
      oncanplay={() => (isBuffering = false)}
      onprogress={handleProgress}
      onclick={resetControlsTimeout}
    ></video>

    {#if isHolding2x}
      <div class="pointer-events-none absolute left-1/2 top-12 z-30 flex -translate-x-1/2 items-center gap-2 rounded-full bg-black/80 px-4 py-1.5 text-sm font-bold tracking-wider text-amber-300 shadow-lg backdrop-blur-md animate-pulse">
        <span>2x</span>
        <span class="material-symbols text-base">fast_forward</span>
      </div>
    {/if}

    {#if skipFeedback}
      <div class="pointer-events-none absolute top-1/2 z-30 flex -translate-y-1/2 items-center gap-2 rounded-full bg-black/80 px-4 py-2 text-sm font-bold text-white shadow-lg backdrop-blur-md animate-ping {skipFeedback.side === 'left' ? 'left-12' : 'right-12'}">
        <span>{skipFeedback.text}</span>
      </div>
    {/if}

    {#if isBuffering}
      <div class="pointer-events-none absolute inset-0 z-30 flex items-center justify-center">
        <span class="material-symbols animate-spin text-5xl text-white/90 drop-shadow">progress_activity</span>
      </div>
    {/if}

    {#if centerFlash}
      <div class="pointer-events-none absolute inset-0 z-30 flex items-center justify-center">
        <div class="flex h-20 w-20 items-center justify-center rounded-full bg-black/60 text-white backdrop-blur-sm shadow-lg animate-ping">
          <span class="material-symbols text-5xl">{centerFlash === 'play' ? 'play_arrow' : 'pause'}</span>
        </div>
      </div>
    {/if}

    <div
      class="absolute inset-0 flex flex-col justify-between bg-gradient-to-t from-black/85 via-transparent to-black/50 p-4 transition-opacity duration-300 {showControls || !isPlaying ? 'opacity-100 z-20 pointer-events-auto' : 'opacity-0 pointer-events-none'}"
    >
      <div class="flex items-center gap-3">
        <button onclick={handleGoBack} class="flex h-9 w-9 shrink-0 items-center justify-center rounded-full text-white hover:bg-white/10" title="Kembali">
          <span class="material-symbols text-2xl">arrow_back</span>
        </button>
        <h1 class="text-base font-semibold text-white drop-shadow md:text-lg line-clamp-1">
          {video?.title || "Video Player"}
        </h1>
      </div>

      <!-- Surface: klik 1x = toggle play/pause; dblclick kiri/kanan = seek 10s;
           hold tengah >250ms = 2x (fitur Vidme dipertahankan). -->
      <div class="flex-1 w-full flex items-stretch pointer-events-auto">
        <!-- Zona Kiri: Mundur 10s saat klik 2x -->
        <div
          role="button"
          tabindex="0"
          aria-label="Mundur 10 detik (klik 2x)"
          class="w-[30%] cursor-pointer flex items-center justify-start select-none"
          onclick={handleSurfaceClick}
          ondblclick={(e) => {
            e.stopPropagation();
            skipTime(-SKIP_BIG);
            showSkipFeedback("-10s", "left");
          }}
          onkeydown={(e) => (e.key === " " || e.key === "Enter") && togglePlay()}
        ></div>

        <!-- Zona Tengah: klik 1x = play/pause -->
        <div
          role="button"
          tabindex="0"
          aria-label="Putar atau jeda"
          class="flex-1 cursor-pointer flex items-center justify-center select-none"
          onclick={handleSurfaceClick}
          onkeydown={(e) => (e.key === " " || e.key === "Enter") && togglePlay()}
        >
          {#if !isPlaying}
            <div class="flex h-16 w-16 items-center justify-center rounded-full bg-black/60 text-white backdrop-blur-sm transition-transform hover:scale-110 shadow-lg">
              <span class="material-symbols text-4xl">play_arrow</span>
            </div>
          {/if}
        </div>

        <!-- Zona Kanan: Maju 10s saat klik 2x -->
        <div
          role="button"
          tabindex="0"
          aria-label="Maju 10 detik (klik 2x)"
          class="w-[30%] cursor-pointer flex items-center justify-end select-none"
          onclick={handleSurfaceClick}
          ondblclick={(e) => {
            e.stopPropagation();
            skipTime(SKIP_BIG);
            showSkipFeedback("+10s", "right");
          }}
          onkeydown={(e) => (e.key === " " || e.key === "Enter") && togglePlay()}
        ></div>
      </div>

      <div class="flex flex-col gap-2 pointer-events-auto">
        <div
          role="slider"
          tabindex="0"
          aria-label="Timeline Scrubber"
          aria-valuemin="0"
          aria-valuemax={duration || 100}
          aria-valuenow={currentTime || 0}
          class="group/timeline relative flex h-5 w-full cursor-pointer items-center touch-none"
          onpointerdown={handleScrubberPointerDown}
          onpointermove={(e) => { handleScrubberPointerMove(e); handleScrubberHover(e); }}
          onpointerup={handleScrubberPointerUp}
          onpointercancel={handleScrubberPointerUp}
          onpointerenter={handleScrubberHover}
          onpointerleave={() => (hoverTime = null)}
          onkeydown={(e) => {
            if (e.key === "ArrowLeft") skipTime(-SKIP_S);
            if (e.key === "ArrowRight") skipTime(SKIP_S);
          }}
        >
          <div class="relative h-1 w-full rounded-full bg-white/20 transition-all group-hover/timeline:h-1.5">
            {#if duration}
              <div
                class="absolute inset-y-0 left-0 rounded-full bg-white/35"
                style={`width: ${(bufferedEnd / duration) * 100}%`}
              ></div>
            {/if}
            <div
              class="h-full rounded-full bg-indigo-500"
              style={`width: ${duration ? (currentTime / duration) * 100 : 0}%`}
            ></div>
            <div
              class="absolute top-1/2 h-3.5 w-3.5 -translate-x-1/2 -translate-y-1/2 rounded-full bg-white shadow opacity-0 transition-opacity group-hover/timeline:opacity-100 {isScrubbing ? '!opacity-100' : ''}"
              style={`left: ${duration ? (currentTime / duration) * 100 : 0}%`}
            ></div>
          </div>
          {#if hoverTime !== null}
            <div
              class="pointer-events-none absolute -top-8 -translate-x-1/2 rounded-md bg-black/85 px-2 py-0.5 text-[11px] font-medium text-white whitespace-nowrap"
              style={`left: ${hoverLeftPct}%`}
            >
              {fmt(hoverTime)}
            </div>
          {/if}
        </div>

        <div class="flex items-center justify-between text-white">
          <div class="flex items-center gap-3">
            <button onclick={togglePlay} class="flex items-center justify-center text-white hover:text-indigo-400" title={isPlaying ? "Pause" : "Play"}>
              <span class="material-symbols text-2xl">
                {isPlaying ? "pause" : "play_arrow"}
              </span>
            </button>

            <button onclick={() => skipTime(-SKIP_S)} class="flex items-center justify-center text-white/80 hover:text-white" title="Mundur 5s (J)">
              <span class="material-symbols text-xl">replay_5</span>
            </button>

            <button onclick={() => skipTime(SKIP_S)} class="flex items-center justify-center text-white/80 hover:text-white" title="Maju 5s (L)">
              <span class="material-symbols text-xl">forward_5</span>
            </button>

            <div class="group/volume flex items-center gap-1.5">
              <button onclick={toggleMute} class="flex items-center justify-center text-white hover:text-indigo-400" title={isMuted ? "Unmute (M)" : "Mute (M)"}>
                <span class="material-symbols text-xl">
                  {isMuted || volume === 0 ? "volume_off" : volume < 0.5 ? "volume_down" : "volume_up"}
                </span>
              </button>
              <input
                type="range"
                min="0"
                max="1"
                step="0.02"
                value={isMuted ? 0 : volume}
                oninput={(e) => setVolume(parseFloat(e.currentTarget.value))}
                class="w-0 opacity-0 transition-all duration-300 group-hover/volume:w-20 group-hover/volume:opacity-100 accent-indigo-500 cursor-pointer"
                aria-label="Volume"
              />
            </div>
          </div>

          <div class="flex items-center gap-3">
            <span class="text-xs font-medium text-slate-300">
              {fmt(currentTime)} / {fmt(duration)}
            </span>

            <a
              href={`/download/${appState.activeVideoId}`}
              class="flex items-center justify-center text-white/80 hover:text-white"
              title="Download Video"
            >
              <span class="material-symbols text-xl">download</span>
            </a>

            <div class="relative">
              <button onclick={() => (showSpeedMenu = !showSpeedMenu)} class="flex items-center justify-center text-white/80 hover:text-white" title="Kecepatan putar">
                <span class="material-symbols text-xl">speed</span>
              </button>
              {#if showSpeedMenu}
                <div class="absolute bottom-full right-0 mb-2 w-32 overflow-hidden rounded-xl border border-white/10 bg-black/90 py-1 shadow-xl backdrop-blur-md">
                  {#each SPEEDS as s (s)}
                    <button
                      onclick={() => setPlaybackRate(s)}
                      class="flex w-full items-center justify-between px-3 py-1.5 text-xs text-white/85 hover:bg-white/10 {playbackRate === s ? 'text-indigo-300 font-semibold' : ''}"
                    >
                      <span>{s}×</span>
                      {#if playbackRate === s}<span class="material-symbols text-sm">check</span>{/if}
                    </button>
                  {/each}
                </div>
              {/if}
            </div>

            <button onclick={togglePip} class="flex items-center justify-center text-white/80 hover:text-white" title="Picture-in-picture">
              <span class="material-symbols text-xl">{isPip ? 'picture_in_picture_alt' : 'picture_in_picture'}</span>
            </button>

            <button onclick={toggleFullscreen} class="flex items-center justify-center text-white hover:text-indigo-400" title="Fullscreen (F)">
              <span class="material-symbols text-xl">
                {isFullscreen ? "fullscreen_exit" : "fullscreen"}
              </span>
            </button>
          </div>
        </div>
      </div>
    </div>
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
