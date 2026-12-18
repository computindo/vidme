<script>
  // vidme-v020-aurora: hero carousel "recent uploads" (appState.recentVideos).
  // Hover = preview klip 100ms; klik = theater modal (openVideo).
  import { appState } from '../lib/state.svelte.js';
  import Icon from './Icon.svelte';

  const slides = $derived(appState.recentVideos);

  let currentIndex = $state(0);
  let previewVideoId = $state(null);
  let hoverTimeout = null;

  /* indeks aman walau daftar menyusut (SSE hapus video) */
  const activeIndex = $derived(slides.length ? Math.min(currentIndex, slides.length - 1) : 0);
  const activeSlide = $derived(slides[activeIndex] || null);

  // vidme-img-fallback-once: error pertama -> /thumb sekali; error kedua -> placeholder.
  const IMG_PLACEHOLDER =
    'data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7';
  function onImgError(e, id) {
    const t = e.currentTarget ?? e.target;
    if (t.dataset.vidmeFallback) {
      t.onerror = null;
      t.src = IMG_PLACEHOLDER;
      return;
    }
    t.dataset.vidmeFallback = '1';
    t.src = `/thumb/${id}`;
  }

  const isTouchDevice = () =>
    typeof window !== 'undefined' &&
    (window.matchMedia('(hover: none)').matches || window.innerWidth < 1024);

  function goToSlide(idx) {
    clearTimeout(hoverTimeout);
    previewVideoId = null;
    currentIndex = idx;
  }

  function nextSlide() {
    if (slides.length === 0) return;
    goToSlide((activeIndex + 1) % slides.length);
  }

  function prevSlide() {
    if (slides.length === 0) return;
    goToSlide((activeIndex - 1 + slides.length) % slides.length);
  }

  function handleMouseEnter() {
    if (isTouchDevice()) return;
    clearTimeout(hoverTimeout);
    hoverTimeout = setTimeout(() => {
      if (activeSlide?.has_microclip === 1) previewVideoId = activeSlide.id;
    }, 100);
  }

  function handleMouseMove() {
    if (isTouchDevice()) return;
    if (previewVideoId === activeSlide?.id) return;
    clearTimeout(hoverTimeout);
    hoverTimeout = setTimeout(() => {
      if (activeSlide?.has_microclip === 1) previewVideoId = activeSlide.id;
    }, 100);
  }

  function handleMouseLeave() {
    clearTimeout(hoverTimeout);
    previewVideoId = null;
  }

  function handleSlideClick(slide) {
    if (isTouchDevice() && previewVideoId !== slide.id && slide.has_microclip === 1) {
      previewVideoId = slide.id;
      return;
    }
    appState.openVideo(slide.id);
  }

  let touchStartX = 0;
  let touchStartY = 0;

  function handleTouchStart(e) {
    if (e.touches?.length) {
      touchStartX = e.touches[0].clientX;
      touchStartY = e.touches[0].clientY;
    }
  }

  function handleTouchEnd(e) {
    if (!e.changedTouches?.length) return;
    const dx = e.changedTouches[0].clientX - touchStartX;
    const dy = e.changedTouches[0].clientY - touchStartY;
    if (Math.abs(dx) > 40 && Math.abs(dx) > Math.abs(dy)) {
      if (dx < 0) nextSlide();
      else prevSlide();
    }
  }
</script>

{#if slides.length > 0}
  <div
    role="region"
    aria-label="Unggahan terbaru"
    class="relative w-full"
    ontouchstart={handleTouchStart}
    ontouchend={handleTouchEnd}
  >
    <div
      role="group"
      class="relative overflow-hidden rounded-3xl border border-theme-border bg-theme-surface shadow-2xl"
      onmouseenter={handleMouseEnter}
      onmousemove={handleMouseMove}
      onmouseleave={handleMouseLeave}
    >
      <div class="relative aspect-[4/3] w-full overflow-hidden bg-black sm:aspect-video">
        {#each slides as slide, idx (slide.id)}
          <div
            class="absolute inset-0 transition-[opacity] duration-500 ease-craft-standard {idx ===
            activeIndex
              ? 'z-10 opacity-100'
              : 'pointer-events-none z-0 opacity-0'}"
          >
            {#if previewVideoId === slide.id}
              <video
                src={`/clip/${slide.id}`}
                autoplay
                loop
                muted
                playsinline
                class="absolute inset-0 z-0 h-full w-full bg-black object-cover"
              ></video>
            {:else}
              <!-- vidme-storyboard-bust: URL ikut has_storyboard (SSE) -->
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
              class="absolute inset-0 z-10 flex cursor-pointer flex-col justify-end bg-gradient-to-t from-black/90 via-black/35 to-transparent p-4 text-white sm:p-6"
              onclick={() => handleSlideClick(slide)}
              onkeydown={(e) => {
                if (e.key === 'Enter' || e.key === ' ') {
                  e.preventDefault();
                  handleSlideClick(slide);
                }
              }}
            >
              <h2
                class="line-clamp-2 text-lg font-bold tracking-[-0.03em] text-white sm:text-2xl md:text-3xl"
              >
                {slide.title}
              </h2>
              <p class="mono-label mt-1.5 text-white">
                {slide.is_portrait ? 'Portrait' : 'Landscape'}
              </p>
            </div>
          </div>
        {/each}

        <span
          class="absolute right-4 top-4 z-20 rounded-full bg-black/60 px-3 py-1 font-mono text-xs font-medium text-white backdrop-blur-md tabular"
        >
          {activeIndex + 1} / {slides.length}
        </span>

        {#if slides.length > 1}
          <button
            type="button"
            onclick={prevSlide}
            aria-label="Slide sebelumnya"
            class="absolute left-3 top-1/2 z-20 flex h-11 w-11 -translate-y-1/2 items-center justify-center rounded-full bg-black/50 text-white backdrop-blur-md transition-[transform,background-color] duration-200 ease-craft-standard hover:bg-black/80 active:scale-[0.97]"
          >
            <Icon name="left" class="h-5 w-5" />
          </button>

          <button
            type="button"
            onclick={nextSlide}
            aria-label="Slide berikutnya"
            class="absolute right-3 top-1/2 z-20 flex h-11 w-11 -translate-y-1/2 items-center justify-center rounded-full bg-black/50 text-white backdrop-blur-md transition-[transform,background-color] duration-200 ease-craft-standard hover:bg-black/80 active:scale-[0.97]"
          >
            <Icon name="right" class="h-5 w-5" />
          </button>

          <div
            class="absolute bottom-4 left-1/2 z-20 flex -translate-x-1/2 items-center gap-1.5"
          >
            {#each slides as _, idx (idx)}
              <button
                type="button"
                onclick={() => goToSlide(idx)}
                aria-label={`Ke slide ${idx + 1}`}
                aria-current={idx === activeIndex}
                class="h-2 rounded-full transition-[width,background-color] duration-200 ease-craft-standard {idx ===
                activeIndex
                  ? 'w-6 bg-theme-accent'
                  : 'w-2 bg-white hover:bg-white'}"
              ></button>
            {/each}
          </div>
        {/if}
      </div>
    </div>
  </div>
{/if}
