<script>
  import { appState } from "../lib/state.svelte.js";
  import { auth } from "../lib/auth.svelte.js";
  import {
    bulkDeleteVideos,
    bulkPinVideos,
    bulkSetTags,
    bulkAddToAlbum,
    bulkMoveFolder,
    createAlbum,
  } from "../lib/api.js";
  import Icon from "./Icon.svelte";

  const selectedCount = $derived(appState.selectedIds.length);
  const visibleIds = $derived(appState.visibleVideos.map((v) => v.id));
  const allSelected = $derived(appState.isAllVisibleSelected(visibleIds));

  let actionsOpen = $state(false);
  let showTagInput = $state(false);
  let tagInput = $state("");
  // vidme-select-search (17-12-26): kotak cari daftar Series di panel Aksi.
  let seriesQuery = $state("");
  let panelEl = $state(null);
  let tagInputEl = $state(null);

  const filteredAlbums = $derived.by(() => {
    const q = seriesQuery.trim().toLowerCase();
    if (!q) return appState.albums;
    return appState.albums.filter((a) => (a.name || "").toLowerCase().includes(q));
  });

  // Muat album saat select mode aktif
  $effect(() => {
    if (appState.isSelectMode) appState.loadAlbums();
  });

  // Klik di luar panel = tutup
  $effect(() => {
    if (!actionsOpen) return;
    const onDocClick = (e) => {
      if (panelEl && !panelEl.contains(e.target)) closePanel();
    };
    document.addEventListener("click", onDocClick);
    return () => document.removeEventListener("click", onDocClick);
  });

  $effect(() => {
    if (showTagInput) tagInputEl?.focus();
  });

  function handleSelectAll() {
    appState.selectAllVisible(visibleIds);
  }

  function closePanel() {
    actionsOpen = false;
    showTagInput = false;
    seriesQuery = "";
  }

  function togglePanel() {
    actionsOpen = !actionsOpen;
    showTagInput = false;
  }

  function close(toggle) {
    closePanel();
    if (toggle) appState.toggleSelectMode();
  }

  // bulk* sekarang balikin {ok, failed} — toast jujur, lalu muat ulang daftar.
  async function reportLabel(res, okLabel) {
    if (res && res.failed > 0) {
      appState.addToast(`${res.ok} berhasil, ${res.failed} gagal`, "error", 5000);
    } else if (okLabel) {
      appState.addToast(okLabel, "success");
    }
    await appState.loadVideos();
  }

  async function refreshMembers(albumId) {
    delete appState.albumMembers[albumId];
    await appState.ensureAlbumMembers(albumId);
  }

  async function submitTag() {
    const tags = tagInput.trim();
    if (!tags) return;
    const ids = appState.selectedIds;
    closePanel();
    tagInput = "";
    try {
      await reportLabel(await bulkSetTags(ids, tags), "Tag diperbarui");
    } catch (err) {
      appState.addToast(err.message || "Gagal set tag", "error");
    }
  }

  async function handleCreateAlbum() {
    const name = await appState.askInput({
      title: "Buat series baru",
      placeholder: "Nama series",
      submitLabel: "Buat",
    });
    if (!name) return;
    const ids = appState.selectedIds;
    closePanel();
    try {
      const album = await createAlbum(name.trim());
      await appState.loadAlbums();
      if (album?.id) {
        await bulkAddToAlbum(ids, album.id);
        await refreshMembers(album.id);
        appState.addToast(`${ids.length} video masuk ke series "${name.trim()}"`, "success");
        await appState.loadVideos();
      }
    } catch (err) {
      appState.addToast(`Gagal membuat series: ${err.message}`, "error", 5000);
    }
  }

  async function handleAddToAlbum(albumId) {
    const ids = appState.selectedIds;
    closePanel();
    try {
      await bulkAddToAlbum(ids, albumId);
      await refreshMembers(albumId);
      appState.addToast(`${ids.length} video masuk ke series`, "success");
      await appState.loadVideos();
    } catch (err) {
      appState.addToast(err.message || "Gagal memasukkan ke series", "error", 5000);
    }
  }

  async function handleMoveFolder(folderId) {
    const ids = appState.selectedIds;
    closePanel();
    try {
      await reportLabel(await bulkMoveFolder(ids, folderId), "Folder dipindah");
    } catch (err) {
      appState.addToast(err.message || "Gagal memindah folder", "error");
    }
  }

  async function handlePin(isPinned) {
    if (selectedCount === 0) return;
    const ids = appState.selectedIds;
    closePanel();
    try {
      await reportLabel(await bulkPinVideos(ids, isPinned), isPinned ? "Dipin" : "Unpin selesai");
    } catch (err) {
      appState.addToast(err.message || "Gagal mengubah pin", "error");
    }
  }

  async function handleDelete() {
    if (selectedCount === 0) return;
    const count = selectedCount;
    const ok = await appState.askConfirm({
      title: "Hapus video terpilih",
      message: `Hapus ${count} video terpilih? Tindakan ini tidak dapat dibatalkan.`,
      confirmLabel: "Hapus",
    });
    if (!ok) return;
    closePanel();
    const ids = appState.selectedIds;
    appState.setConfirmBusy(true);
    try {
      const result = await bulkDeleteVideos(ids);
      if (result && result.failed > 0) {
        appState.addToast(`${result.ok} terhapus, ${result.failed} gagal`, "error", 5000);
      } else {
        appState.addToast(`${result?.ok ?? count} terhapus`, "success");
      }
      appState.clearSelection();
    } catch (err) {
      appState.addToast(err.message || "Gagal menghapus video", "error", 5000);
    } finally {
      appState.setConfirmBusy(false);
      appState.resolveConfirm(false);
      await appState.loadVideos();
    }
  }
</script>

{#if appState.isSelectMode && auth.canWrite}
  <div
    class="fixed inset-x-0 bottom-0 z-50 flex items-center justify-between gap-3 border-t border-theme-border bg-theme-surface px-4 py-3 shadow-2xl sm:px-8"
  >
    <div class="flex min-w-0 items-center gap-2 sm:gap-3">
      <span
        class="mono-label flex h-9 items-center rounded-lg border border-theme-border bg-theme-card px-3 text-theme-accent"
      >
        {selectedCount} dipilih
      </span>

      <button
        type="button"
        onclick={handleSelectAll}
        class="flex h-9 items-center rounded-lg border border-theme-border bg-theme-card px-3 text-xs font-medium text-theme-text transition-colors duration-200 hover:border-theme-accent active:scale-[0.97]"
      >
        {allSelected ? "Batal Pilih Semua" : "Pilih Semua"}
      </button>

      <button
        type="button"
        onclick={() => close(true)}
        class="h-9 rounded-lg px-3 text-xs font-medium text-theme-muted transition-colors duration-200 hover:text-theme-text active:scale-[0.97]"
      >
        Batal
      </button>
    </div>

    <div class="relative" bind:this={panelEl}>
      <button
        type="button"
        onclick={togglePanel}
        disabled={selectedCount === 0}
        title="Aksi massal"
        aria-expanded={actionsOpen}
        class="flex h-11 items-center gap-1.5 rounded-xl bg-theme-accent px-4 text-xs font-semibold text-white transition-colors duration-200 hover:bg-theme-accent-hover active:scale-[0.97] disabled:opacity-40"
      >
        <Icon name="bolt" class="h-4 w-4" />
        <span class="hidden sm:inline">Aksi</span>
        <Icon name={actionsOpen ? "collapse" : "expand"} class="h-4 w-4" />
      </button>

      {#if actionsOpen}
        <div
          class="panel absolute bottom-full right-0 mb-2 w-64 overflow-hidden rounded-xl border border-theme-border bg-theme-surface shadow-2xl"
        >
          {#if showTagInput}
            <div class="border-b border-theme-border p-2">
              <input
                bind:this={tagInputEl}
                bind:value={tagInput}
                onkeydown={(e) => {
                  if (e.key === "Enter") submitTag();
                  if (e.key === "Escape") showTagInput = false;
                }}
                placeholder="mis. journey,trip"
                aria-label="Tag untuk video terpilih"
                class="w-full rounded-lg border border-theme-border bg-theme-bg px-2.5 py-1.5 text-xs text-theme-text outline-none transition-colors duration-200 placeholder:text-theme-muted focus:border-theme-accent"
              />
            </div>
          {/if}

          <button type="button" onclick={() => (showTagInput = !showTagInput)} class="menu-item">
            <Icon name="tag" class="h-4 w-4" />
            <span>Set Tag</span>
          </button>

          <!-- vidme-select-search (17-12-26): kotak cari khusus daftar Series. -->
          <div class="px-2 pb-1 pt-2">
            <input
              type="text"
              bind:value={seriesQuery}
              placeholder="Cari series..."
              aria-label="Cari series"
              class="w-full rounded-lg border border-theme-border bg-theme-bg px-2.5 py-1.5 text-xs text-theme-text outline-none transition-colors duration-200 placeholder:text-theme-muted focus:border-theme-accent"
            />
          </div>
          <div class="mono-label px-3 pb-1 pt-1 text-theme-muted">Masukkan Series</div>
          <div class="max-h-32 overflow-y-auto">
            {#each filteredAlbums as album (album.id)}
              <button type="button" onclick={() => handleAddToAlbum(album.id)} class="menu-item">
                <Icon name="playlist" class="h-4 w-4" />
                <span class="truncate">{album.name}</span>
              </button>
            {/each}
            {#if filteredAlbums.length === 0}
              <p class="px-3 py-2 text-xs text-theme-muted">Series tidak ditemukan</p>
            {/if}
          </div>
          <button type="button" onclick={handleCreateAlbum} class="menu-item">
            <Icon name="plus" class="h-4 w-4 text-theme-accent" />
            <span class="text-theme-accent">Buat series baru</span>
          </button>

          <div class="mono-label mt-1 border-t border-theme-border px-3 pb-1 pt-2 text-theme-muted">
            Pindah Folder
          </div>
          <div class="max-h-32 overflow-y-auto">
            <button type="button" onclick={() => handleMoveFolder(null)} class="menu-item">
              <Icon name="folder-off" class="h-4 w-4" />
              <span>Tanpa folder</span>
            </button>
            {#each appState.folders as folder (folder.id)}
              <button type="button" onclick={() => handleMoveFolder(folder.id)} class="menu-item">
                <Icon name="folder" class="h-4 w-4" />
                <span class="truncate">{folder.name}</span>
              </button>
            {/each}
          </div>

          <div class="mt-1 border-t border-theme-border">
            <button type="button" onclick={() => handlePin(true)} class="menu-item">
              <Icon name="pin" class="h-4 w-4" />
              <span>Pin</span>
            </button>
            <button type="button" onclick={() => handlePin(false)} class="menu-item">
              <Icon name="pin-off" class="h-4 w-4" />
              <span>Unpin</span>
            </button>
            <button type="button" onclick={handleDelete} class="menu-item menu-danger">
              <Icon name="trash" class="h-4 w-4" />
              <span>Hapus</span>
            </button>
          </div>
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .menu-item {
    display: flex;
    width: 100%;
    align-items: center;
    gap: 0.5rem;
    padding: 0.5rem 0.75rem;
    font-size: 0.75rem;
    color: var(--color-text);
    text-align: left;
    transition-property: background-color, color;
    transition-duration: 0.15s;
    transition-timing-function: cubic-bezier(0.4, 0, 0.1, 1);
  }
  .menu-item:hover {
    background-color: var(--color-card);
  }
  .menu-item:active {
    transform: scale(0.97);
  }
  .menu-danger {
    color: var(--color-danger);
  }
  .menu-danger:hover {
    background-color: var(--color-card);
  }
  .panel {
    animation: panel-in 160ms cubic-bezier(0.16, 1, 0.3, 1);
    transform-origin: bottom right;
  }
  @keyframes panel-in {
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
