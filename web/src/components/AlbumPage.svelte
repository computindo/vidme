<script>
  import { appState } from "../lib/state.svelte.js";
  import { auth } from "../lib/auth.svelte.js";
  import {
    updateAlbum,
    deleteAlbum,
    uploadAlbumCover,
    removeVideoFromAlbum,
  } from "../lib/api.js";
  import VideoCard from "./VideoCard.svelte";
  import Icon from "./Icon.svelte";
  import AlbumAddVideoModal from "./album/AlbumAddVideoModal.svelte";
  import AlbumCoverPicker from "./album/AlbumCoverPicker.svelte";

  const album = $derived(appState.activeAlbum);
  const memberIds = $derived(album ? appState.albumMembers[album.id] || [] : []);
  const memberVideos = $derived(
    memberIds.map((id) => appState.videos.find((v) => v.id === id)).filter(Boolean)
  );

  // Inline edit name / description
  let isEditingName = $state(false);
  let editedName = $state("");
  let isEditingDesc = $state(false);
  let editedDesc = $state("");
  let nameEl = $state(null);
  let descEl = $state(null);

  // Modals
  let showAddVideo = $state(false);
  let showCoverPicker = $state(false);
  let coverFileInput = $state(null);

  $effect(() => {
    if (album) {
      editedName = album.name;
      editedDesc = album.description || "";
      appState.ensureAlbumMembers(album.id);
    }
  });

  $effect(() => {
    if (isEditingName) nameEl?.focus();
  });

  $effect(() => {
    if (isEditingDesc) descEl?.focus();
  });

  async function saveName() {
    if (!album) return;
    const next = editedName.trim();
    isEditingName = false;
    if (!next || next === album.name) return;
    try {
      await updateAlbum(album.id, { name: next });
      await appState.loadAlbums();
    } catch (err) {
      appState.addToast(err.message || "Gagal menyimpan nama series", "error");
    }
  }

  async function saveDesc() {
    if (!album) return;
    const next = editedDesc;
    isEditingDesc = false;
    if (next === (album.description || "")) return;
    try {
      await updateAlbum(album.id, { description: next });
      await appState.loadAlbums();
    } catch (err) {
      appState.addToast(err.message || "Gagal menyimpan deskripsi", "error");
    }
  }

  async function handleCoverUpload(e) {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file || !album) return;
    try {
      await uploadAlbumCover(album.id, file);
      await appState.loadAlbums();
      appState.addToast("Cover series diperbarui", "success");
    } catch (err) {
      appState.addToast(err.message || "Gagal mengunggah cover", "error");
    }
  }

  async function handleDelete() {
    if (!album) return;
    // vidme-modal (07-12-26): modal custom, bukan confirm() native.
    const current = album;
    const ok = await appState.askConfirm({
      title: `Hapus series "${current.name}"?`,
      message: "Series akan dihapus. Video di dalamnya TIDAK akan terhapus.",
      confirmLabel: "Hapus series",
    });
    if (!ok) return;
    appState.setConfirmBusy(true);
    try {
      await deleteAlbum(current.id);
      await appState.loadAlbums();
      appState.navigate("/series");
    } catch (err) {
      appState.addToast(err.message || "Gagal menghapus series", "error");
    } finally {
      appState.setConfirmBusy(false);
      appState.resolveConfirm(false);
    }
  }

  // vidme-album-remove-member (17-12-26): keluarkan video yang salah masuk
  // series tanpa menghapus series / video.
  async function handleRemoveMember(video) {
    if (!album) return;
    const current = album;
    const ok = await appState.askConfirm({
      title: `Keluarkan "${video.title}" dari series?`,
      message: "Video hanya dikeluarkan dari series ini; videonya tetap ada di koleksi.",
      confirmLabel: "Keluarkan",
      danger: false,
    });
    if (!ok) return;
    appState.setConfirmBusy(true);
    try {
      await removeVideoFromAlbum(video.id, current.id);
      delete appState.albumMembers[current.id];
      await appState.ensureAlbumMembers(current.id);
    } catch (err) {
      appState.addToast(err.message || "Gagal mengeluarkan video", "error");
    } finally {
      appState.setConfirmBusy(false);
      appState.resolveConfirm(false);
    }
  }
</script>

{#if album}
  <div class="mx-auto w-full max-w-7xl px-4 py-6 md:px-8">
    <button
      type="button"
      onclick={() => appState.goBack("/series")}
      class="mb-5 flex h-9 items-center gap-2 rounded-xl border border-theme-border bg-theme-card px-3 text-xs font-medium text-theme-text transition-colors duration-200 hover:border-theme-accent active:scale-[0.97]"
    >
      <Icon name="arrow-left" class="h-4 w-4" />
      <span>Kembali</span>
    </button>

    <header class="mb-6">
      {#if isEditingName && auth.canWrite}
        <div class="flex items-center gap-2">
          <input
            bind:this={nameEl}
            type="text"
            bind:value={editedName}
            aria-label="Nama series"
            onkeydown={(e) => {
              if (e.key === "Enter") saveName();
              if (e.key === "Escape") {
                isEditingName = false;
                editedName = album.name;
              }
            }}
            onblur={saveName}
            class="min-w-0 flex-1 rounded-xl border border-theme-accent bg-theme-bg px-3 py-1.5 text-2xl font-bold tracking-tight text-theme-text outline-none md:text-3xl"
          />
          <button
            type="button"
            onclick={saveName}
            class="h-11 rounded-xl bg-theme-accent px-4 text-xs font-semibold text-white transition-colors duration-200 hover:bg-theme-accent-hover active:scale-[0.97]"
          >
            Simpan
          </button>
        </div>
      {:else}
        <div class="group/name flex items-center gap-2">
          <h1 class="text-2xl font-bold tracking-tight text-theme-text md:text-3xl">
            {album.name}
          </h1>
          {#if auth.canWrite}
            <button
              type="button"
              onclick={() => (isEditingName = true)}
              aria-label="Ubah nama series"
              title="Ubah nama series"
              class="flex h-11 w-11 items-center justify-center rounded-lg text-theme-muted transition-colors duration-200 hover:bg-theme-card hover:text-theme-text active:scale-[0.97]"
            >
              <Icon name="edit" class="h-4 w-4" />
            </button>
          {/if}
        </div>
      {/if}

      {#if isEditingDesc && auth.canWrite}
        <div class="mt-2 flex items-center gap-2">
          <input
            bind:this={descEl}
            type="text"
            bind:value={editedDesc}
            placeholder="Deskripsi series"
            aria-label="Deskripsi series"
            onkeydown={(e) => {
              if (e.key === "Enter") saveDesc();
              if (e.key === "Escape") {
                isEditingDesc = false;
                editedDesc = album.description || "";
              }
            }}
            onblur={saveDesc}
            class="min-w-0 flex-1 rounded-xl border border-theme-accent bg-theme-bg px-3 py-1.5 text-sm text-theme-text outline-none placeholder:text-theme-muted"
          />
          <button
            type="button"
            onclick={saveDesc}
            class="h-11 rounded-xl bg-theme-accent px-4 text-xs font-semibold text-white transition-colors duration-200 hover:bg-theme-accent-hover active:scale-[0.97]"
          >
            Simpan
          </button>
        </div>
      {:else if album.description || auth.canWrite}
        <div class="mt-1 flex items-center gap-2">
          {#if album.description}
            <p class="text-sm text-theme-muted">{album.description}</p>
          {/if}
          {#if auth.canWrite}
            <button
              type="button"
              onclick={() => (isEditingDesc = true)}
              aria-label="Ubah deskripsi series"
              title="Ubah deskripsi"
              class="flex h-11 w-11 items-center justify-center rounded-lg text-theme-muted transition-colors duration-200 hover:bg-theme-card hover:text-theme-text active:scale-[0.97]"
            >
              <Icon name="edit" class="h-4 w-4" />
            </button>
          {:else if !album.description}
            <p class="text-sm italic text-theme-muted">Tanpa deskripsi</p>
          {/if}
        </div>
      {/if}
    </header>

    {#if auth.canWrite}
      <div class="mb-6 flex flex-wrap items-center gap-2">
        <button
          type="button"
          onclick={() => (showAddVideo = true)}
          class="flex h-11 items-center gap-1.5 rounded-xl bg-theme-accent px-4 text-xs font-semibold text-white transition-colors duration-200 hover:bg-theme-accent-hover active:scale-[0.97]"
        >
          <Icon name="plus" class="h-4 w-4" />
          <span>Tambah Video</span>
        </button>

        <button
          type="button"
          onclick={() => coverFileInput?.click()}
          class="flex h-11 items-center gap-1.5 rounded-xl border border-theme-border bg-theme-card px-4 text-xs font-semibold text-theme-text transition-colors duration-200 hover:border-theme-accent active:scale-[0.97]"
        >
          <Icon name="upload" class="h-4 w-4" />
          <span>Ganti Cover</span>
        </button>
        <input
          bind:this={coverFileInput}
          type="file"
          accept="image/jpeg,image/png,image/webp"
          class="hidden"
          onchange={handleCoverUpload}
        />

        <button
          type="button"
          onclick={() => (showCoverPicker = true)}
          class="flex h-11 items-center gap-1.5 rounded-xl border border-theme-border bg-theme-card px-4 text-xs font-semibold text-theme-text transition-colors duration-200 hover:border-theme-accent active:scale-[0.97]"
        >
          <Icon name="image" class="h-4 w-4" />
          <span>Thumbnail Video</span>
        </button>

        <button
          type="button"
          onclick={handleDelete}
          class="ml-auto flex h-11 items-center gap-1.5 rounded-xl border border-theme-border px-4 text-xs font-semibold text-theme-danger transition-colors duration-200 hover:bg-theme-card active:scale-[0.97]"
        >
          <Icon name="trash" class="h-4 w-4" />
          <span>Hapus Series</span>
        </button>
      </div>
    {/if}

    {#if memberVideos.length === 0}
      <div class="flex flex-col items-center justify-center py-24 text-center">
        <Icon name="playlist" class="h-12 w-12 text-theme-muted" />
        <p class="mt-4 text-lg font-medium text-theme-text">Series masih kosong</p>
        <p class="mt-1 text-sm text-theme-muted">
          {auth.canWrite
            ? 'Tambahkan video lewat tombol "Tambah Video"'
            : "Belum ada video di series ini"}
        </p>
      </div>
    {:else}
      <div class="grid grid-cols-2 gap-4 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5">
        {#each memberVideos as video (video.id)}
          <VideoCard
            {video}
            onRemove={auth.canEdit(video) ? () => handleRemoveMember(video) : null}
          />
        {/each}
      </div>
    {/if}

    {#if showAddVideo}
      <AlbumAddVideoModal onClose={() => (showAddVideo = false)} />
    {/if}

    {#if showCoverPicker}
      <AlbumCoverPicker onClose={() => (showCoverPicker = false)} />
    {/if}
  </div>
{:else}
  <div class="flex h-[calc(100vh-4rem)] flex-col items-center justify-center px-4 text-center">
    <Icon name="film" class="h-12 w-12 text-theme-muted" />
    <p class="mt-4 text-lg font-medium text-theme-text">Series tidak ditemukan</p>
    <button
      type="button"
      onclick={() => appState.navigate("/series")}
      class="mt-4 flex h-11 items-center gap-2 rounded-xl border border-theme-border bg-theme-card px-4 text-xs font-semibold text-theme-text transition-colors duration-200 hover:border-theme-accent active:scale-[0.97]"
    >
      <Icon name="arrow-left" class="h-4 w-4" />
      <span>Ke daftar series</span>
    </button>
  </div>
{/if}
