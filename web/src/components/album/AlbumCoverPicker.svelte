<script>
  // Pilih thumbnail video member sebagai cover series.
  import { appState } from "../../lib/state.svelte.js";
  import { setAlbumCoverVideo } from "../../lib/api.js";
  import Icon from "../Icon.svelte";

  let { onClose } = $props();

  let busyId = $state(null);

  const album = $derived(appState.activeAlbum);
  const memberIds = $derived(album ? appState.albumMembers[album.id] || [] : []);
  const memberVideos = $derived(
    memberIds.map((id) => appState.videos.find((v) => v.id === id)).filter(Boolean)
  );

  async function pick(video) {
    if (!album || busyId) return;
    busyId = video.id;
    try {
      await setAlbumCoverVideo(album.id, video.id);
      await appState.loadAlbums();
      appState.addToast("Cover series diperbarui", "success");
      onClose?.();
    } catch (err) {
      appState.addToast(err.message || "Gagal mengganti cover", "error");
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
    aria-label="Pilih cover dari video member"
    tabindex="-1"
    class="modal-panel relative flex max-h-[70vh] w-[min(92vw,560px)] flex-col overflow-hidden rounded-2xl border border-theme-border bg-theme-surface shadow-2xl"
  >
    <div class="flex items-center justify-between gap-3 border-b border-theme-border px-4 py-3">
      <h3 class="min-w-0 truncate text-sm font-bold tracking-tight text-theme-text">
        Pilih cover dari video member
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

    <div class="overflow-y-auto p-2">
      {#if memberVideos.length === 0}
        <p class="p-6 text-center text-sm text-theme-muted">Series masih kosong</p>
      {:else}
        {#each memberVideos as video (video.id)}
          <button
            type="button"
            onclick={() => pick(video)}
            disabled={busyId === video.id}
            aria-current={album?.cover_video_id === video.id}
            class="flex w-full items-center gap-3 rounded-lg px-3 py-2 text-left transition-colors duration-200 hover:bg-theme-card active:scale-[0.99] disabled:opacity-50"
          >
            <img
              src="/thumb/{video.id}"
              alt=""
              class="h-10 w-16 flex-none rounded bg-black object-contain {album?.cover_video_id ===
              video.id
                ? 'ring-2 ring-theme-accent'
                : ''}"
              loading="lazy"
            />
            <span class="min-w-0 truncate text-sm text-theme-text">{video.title}</span>
            {#if album?.cover_video_id === video.id}
              <Icon name="check-circle" class="ml-auto h-4 w-4 flex-none text-theme-accent" />
              <span class="sr-only">Cover saat ini</span>
            {:else if busyId === video.id}
              <Icon name="spinner" class="ml-auto h-4 w-4 flex-none animate-spin text-theme-accent" />
            {/if}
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
