<script>
  // Modal tambah video ke series (kandidat = appState.videos yang belum member).
  import { appState } from "../../lib/state.svelte.js";
  import { addVideoToAlbum } from "../../lib/api.js";
  import Icon from "../Icon.svelte";

  let { onClose } = $props();

  const album = $derived(appState.activeAlbum);
  const memberIds = $derived(album ? appState.albumMembers[album.id] || [] : []);

  let query = $state("");
  let busyId = $state(null);

  const candidates = $derived.by(() => {
    const q = query.trim().toLowerCase();
    return appState.videos.filter(
      (v) => !memberIds.includes(v.id) && (!q || (v.title || "").toLowerCase().includes(q))
    );
  });

  async function add(video) {
    if (!album || busyId) return;
    busyId = video.id;
    try {
      await addVideoToAlbum(video.id, album.id);
      // anggota album di-cache: buang dulu supaya ensureAlbumMembers memuat ulang
      delete appState.albumMembers[album.id];
      await appState.ensureAlbumMembers(album.id);
      onClose?.();
    } catch (err) {
      appState.addToast(err.message || "Gagal menambah video ke series", "error");
    } finally {
      busyId = null;
    }
  }

  function onKeydown(e) {
    if (e.key === "Escape") onClose?.();
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="fixed inset-0 z-50 flex items-center justify-center p-4">
  <button
    type="button"
    tabindex="-1"
    aria-label="Tutup"
    onclick={() => onClose?.()}
    class="absolute inset-0 cursor-default bg-black/60 backdrop-blur-sm"
  ></button>

  <div
    role="dialog"
    aria-modal="true"
    aria-label="Tambah video ke series"
    tabindex="-1"
    class="modal-panel relative flex max-h-[70vh] w-[min(92vw,560px)] flex-col overflow-hidden rounded-2xl border border-theme-border bg-theme-surface shadow-2xl"
  >
    <div class="flex items-center justify-between gap-3 border-b border-theme-border px-4 py-3">
      <h3 class="min-w-0 truncate text-sm font-bold tracking-tight text-theme-text">
        Tambah Video ke "{album?.name ?? "series"}"
      </h3>
      <button
        type="button"
        onclick={() => onClose?.()}
        aria-label="Tutup"
        class="-mr-2 flex h-11 w-11 shrink-0 items-center justify-center rounded-lg text-theme-muted transition-colors duration-200 hover:bg-theme-card hover:text-theme-text active:scale-[0.97]"
      >
        <Icon name="close" class="h-4 w-4" />
      </button>
    </div>

    <div class="border-b border-theme-border p-2">
      <input
        type="text"
        bind:value={query}
        placeholder="Cari video..."
        aria-label="Cari video"
        class="w-full rounded-lg border border-theme-border bg-theme-bg px-2.5 py-2 text-xs text-theme-text outline-none transition-colors duration-200 placeholder:text-theme-muted focus:border-theme-accent"
      />
    </div>

    <div class="overflow-y-auto p-2">
      {#if candidates.length === 0}
        <p class="p-6 text-center text-sm text-theme-muted">
          {query.trim() ? "Tidak ada video yang cocok" : "Semua video sudah ada di series ini"}
        </p>
      {:else}
        {#each candidates as video (video.id)}
          <button
            type="button"
            onclick={() => add(video)}
            disabled={busyId === video.id}
            class="flex w-full items-center gap-3 rounded-lg px-3 py-2 text-left transition-colors duration-200 hover:bg-theme-card active:scale-[0.99] disabled:opacity-50"
          >
            <img
              src="/thumb/{video.id}"
              alt=""
              class="h-10 w-16 flex-none rounded bg-black object-contain"
              loading="lazy"
            />
            <span class="min-w-0 truncate text-sm text-theme-text">{video.title}</span>
            <Icon
              name={busyId === video.id ? "spinner" : "plus"}
              class="ml-auto h-4 w-4 flex-none text-theme-accent {busyId === video.id
                ? 'animate-spin'
                : ''}"
            />
          </button>
        {/each}
      {/if}
    </div>
  </div>
</div>

<style>
  .modal-panel {
    animation: modal-in 180ms cubic-bezier(0.16, 1, 0.3, 1);
    transform-origin: center;
  }
  @keyframes modal-in {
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
