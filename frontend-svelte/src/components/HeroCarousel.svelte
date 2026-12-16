<script>
  import { appState } from "../lib/state.svelte.js";

  let currentIndex = $state(0);
  const slides = $derived(appState.recentVideos);
  let previewVideoId = $state(null);
  let hoverTimeout = null;

  // vidme-img-fallback-once (16-12-26): error pertama -> thumb sekali;
  // error kedua (thumb juga hilang) -> placeholder + lepas handler,
  // supaya tidak loop request 404 tanpa henti.
  const IMG_PLACEHOLDER =
    "data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";
  function onImgError(e, id) {
    const t = e.currentTarget ?? e.target;
    if (t.dataset.vidmeFallback) {
      t.onerror = null;
      t.src = IMG_PLACEHOLDER;
      return;
    }
    t.dataset.vidmeFallback = "1";
    t.src = `/thumb/${id}`;
  }

  function nextSlide() {
    if (slides.length === 0) return;
    clearTimeout(hoverTimeout);
    previewVideoId = null;
    currentIndex = (currentIndex + 1) % slides.length;
  }

  function prevSlide() {
    if (slides.length === 0) return;
    clearTimeout(hoverTimeout);
    previewVideoId = null;
    currentIndex = (currentIndex - 1 + slides.length) % slides.length;
  }

  function goToSlide(idx) {
    clearTimeout(hoverTimeout);
    previewVideoId = null;
    currentIndex = idx;
  }

  function handleMouseEnter() {
    clearTimeout(hoverTimeout);
    hoverTimeout = setTimeout(() => {
      if (slides[currentIndex]?.has_microclip === 1) {
        previewVideoId = slides[currentIndex].id;
      }
    }, 100);
  }

  function handleMouseMove() {
    const isTouch = typeof window !== "undefined" && (window.matchMedia("(hover: none)").matches || window.innerWidth < 1024);
    if (isTouch) return;
    if (previewVideoId === slides[currentIndex]?.id) return;
    clearTimeout(hoverTimeout);
    hoverTimeout = setTimeout(() => {
      if (slides[currentIndex]?.has_microclip === 1) {
        previewVideoId = slides[currentIndex].id;
      }
    }, 100);
  }

  function handleMouseLeave() {
    clearTimeout(hoverTimeout);
    previewVideoId = null;
  }

  function handleSlideClick(slide) {
    const isTouch = typeof window !== "undefined" && (window.matchMedia("(hover: none)").matches || window.innerWidth < 1024);
    if (isTouch) {
      if (previewVideoId !== slide.id && slide.has_microclip === 1) {
        previewVideoId = slide.id;
        return;
      }
    }
    appState.navigate(`/v/${slide.id}`);
  }

  let touchStartX = 0;
  let touchStartY = 0;

  function handleTouchStart(e) {
    if (e.touches && e.touches.length > 0) {
      touchStartX = e.touches[0].clientX;
      touchStartY = e.touches[0].clientY;
    }
  }

  function handleTouchEnd(e) {
    if (e.changedTouches && e.changedTouches.length > 0) {
      const deltaX = e.changedTouches[0].clientX - touchStartX;
      const deltaY = e.changedTouches[0].clientY - touchStartY;
      if (Math.abs(deltaX) > 40 && Math.abs(deltaX) > Math.abs(deltaY)) {
        if (deltaX < 0) {
          nextSlide();
        } else {
          prevSlide();
        }
      }
    }
  }
</script>

{#if slides.length > 0}
  <div
    role="region"
    aria-label="Recent uploads carousel"
    class="relative mx-auto my-4 w-full max-w-5xl px-0 sm:px-4"
    ontouchstart={handleTouchStart}
    ontouchend={handleTouchEnd}
  >
    <div
      class="relative overflow-hidden rounded-xl sm:rounded-2xl border border-theme-border bg-theme-surface shadow-2xl"
      onmouseenter={handleMouseEnter}
      onmousemove={handleMouseMove}
      onmouseleave={handleMouseLeave}
    >
      <div class="relative aspect-[4/3] sm:aspect-video w-full overflow-hidden bg-black">
        {#each slides as slide, idx (slide.id)}
          <div
            class="absolute inset-0 transition-opacity duration-500 ease-in-out {idx === currentIndex ? 'opacity-100 z-10' : 'opacity-0 z-0 pointer-events-none'}"
          >
            {#if previewVideoId === slide.id}
              <video
                src={`/clip/${slide.id}`}
                autoplay
                loop
                muted
                playsinline
                class="absolute inset-0 h-full w-full object-cover bg-black z-0"
              ></video>
            {:else}
              <!-- vidme-storyboard-bust (10-12-26): URL berubah saat has_storyboard flip via SSE,
                   supaya browser re-request storyboard asli alih-alih macet di thumb hasil 302. -->
              <img
                src={`/storyboard/${slide.id}?v=${slide.has_storyboard ? 1 : 0}`}
                alt={slide.title}
                class="h-full w-full object-cover"
                onerror={(e) => onImgError(e, slide.id)}
              />
            {/if}

            <div
              role="button"
              tabindex="0"
              class="absolute inset-0 flex flex-col justify-end bg-gradient-to-t from-black/90 via-black/30 to-transparent p-4 sm:p-6 text-white cursor-pointer z-10"
              onclick={() => handleSlideClick(slide)}
              onkeydown={(e) => e.key === "Enter" && handleSlideClick(slide)}
            >
              <h2 class="mt-2 text-lg sm:text-2xl md:text-3xl font-bold tracking-tight text-white line-clamp-2">
                {slide.title}
              </h2>
              <p class="mt-1 text-xs text-slate-300 md:text-sm">
                Diproses &bull; {slide.is_portrait ? "Portrait" : "Landscape"}
              </p>
            </div>
          </div>
        {/each}

        <div class="absolute right-4 top-4 z-20 rounded-full bg-black/60 px-3 py-1 text-xs font-medium text-white backdrop-blur-md">
          {currentIndex + 1} / {slides.length}
        </div>

        <button
          onclick={prevSlide}
          class="absolute left-4 top-1/2 z-20 flex h-10 w-10 -translate-y-1/2 items-center justify-center rounded-full bg-black/50 text-white backdrop-blur-md transition-all hover:bg-black/80 hover:scale-110 active:scale-95"
          aria-label="Previous Slide"
        >
          <span class="material-symbols">chevron_left</span>
        </button>

        <button
          onclick={nextSlide}
          class="absolute right-4 top-1/2 z-20 flex h-10 w-10 -translate-y-1/2 items-center justify-center rounded-full bg-black/50 text-white backdrop-blur-md transition-all hover:bg-black/80 hover:scale-110 active:scale-95"
          aria-label="Next Slide"
        >
          <span class="material-symbols">chevron_right</span>
        </button>

        <div class="absolute bottom-4 left-1/2 z-20 flex -translate-x-1/2 items-center gap-1.5">
          {#each slides as _, idx}
            <button
              onclick={() => goToSlide(idx)}
              class="h-2 rounded-full transition-all {idx === currentIndex ? 'w-6 bg-indigo-500' : 'w-2 bg-white/40 hover:bg-white/70'}"
              aria-label={`Go to slide ${idx + 1}`}
            ></button>
          {/each}
        </div>
      </div>
    </div>
  </div>
{/if}
