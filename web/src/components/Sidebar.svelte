<script>
  import { appState } from "../lib/state.svelte.js";
  import { auth } from "../lib/auth.svelte.js";
  import { slugify } from "../lib/utils.js";
  import { createFolder, deleteFolder, renameFolder } from "../lib/api.js";
  import Logo from "./Logo.svelte";
  import Icon from "./Icon.svelte";

  const portraitCount = $derived(appState.videos.filter((v) => v.is_portrait === 1).length);
  const landscapeCount = $derived(appState.videos.filter((v) => v.is_portrait === 0).length);
  const uncategorizedCount = $derived(appState.videos.filter((v) => !v.folder_id).length);

  // vidme-folder-action-menu: tombol titik-tiga per row folder membuka popup
  // Rename folder / Hapus folder. Pencet-tahan HANYA untuk pointer sentuh dan
  // membuka popup yang sama; hold mouse dimatikan. Klik biasa tetap navigate.
  const HOLD_MS = 600;
  let holdTimer = null;
  let suppressClickUntil = 0;
  let menuFolderId = $state(null);
  let categoriesOpen = $state(false);

  const items = [
    { key: "all", path: "/", icon: "video", label: "Semua video" },
    { key: "uncategorized", path: "/library/uncategorized", icon: "folder-off", label: "Uncategorized" },
    { key: "portrait", path: "/library/portrait", icon: "image", label: "Portrait" },
    { key: "landscape", path: "/library/landscape", icon: "film", label: "Landscape" },
  ];

  function isItemActive(key) {
    if (key === "all") return !appState.virtualView && !appState.activeFolderId && appState.currentRoute === "grid";
    return appState.virtualView === key;
  }

  function itemCount(key) {
    if (key === "all") return appState.total;
    if (key === "portrait") return portraitCount;
    if (key === "landscape") return landscapeCount;
    return uncategorizedCount;
  }

  function openFolderMenu(folder) {
    menuFolderId = menuFolderId === folder.id ? null : folder.id;
  }

  function closeFolderMenu() {
    menuFolderId = null;
  }

  function startHold(folder, e) {
    if (!e || e.pointerType !== "touch") return;
    if (e.isPrimary === false) return;
    cancelHold();
    holdTimer = setTimeout(() => {
      holdTimer = null;
      suppressClickUntil = Date.now() + 800;
      menuFolderId = folder.id;
    }, HOLD_MS);
  }

  function cancelHold() {
    if (holdTimer) {
      clearTimeout(holdTimer);
      holdTimer = null;
    }
  }

  async function handleRenameFolder(folder) {
    closeFolderMenu();
    const name = await appState.askInput({
      title: `Rename folder "${folder.name}"`,
      placeholder: "Nama folder baru",
      initialValue: folder.name,
      submitLabel: "Simpan",
    });
    if (!name || name === folder.name) return;
    try {
      await renameFolder(folder.id, name);
      await appState.loadFolders();
      appState.addToast("Folder di-rename", "success");
    } catch (err) {
      appState.addToast(err.message || "Gagal rename folder", "error");
    }
  }

  async function handleDeleteFolder(folder) {
    closeFolderMenu();
    const videoCount = folder.video_count ?? 0;
    const childCount = (folder.children || []).length;
    const ok = await appState.askConfirm({
      title: `Hapus folder "${folder.name}"?`,
      message:
        `Folder akan dihapus.\n` +
        `• ${videoCount} video di dalamnya pindah ke Uncategorized (tidak ikut terhapus).\n` +
        `• ${childCount} subfolder naik ke folder induknya.\n` +
        `Tindakan ini tidak dapat dibatalkan.`,
      confirmLabel: "Hapus folder",
    });
    if (!ok) return;
    appState.setConfirmBusy(true);
    try {
      await deleteFolder(folder.id);
      await Promise.all([appState.loadFolders(), appState.loadVideos()]);
      appState.resolveConfirm(false);
    } catch (err) {
      appState.resolveConfirm(false);
      appState.addToast(err.message || "Gagal hapus folder", "error");
    } finally {
      appState.setConfirmBusy(false);
    }
  }

  async function handleNewFolder() {
    const name = await appState.askInput({
      title: "Folder baru",
      placeholder: "Nama folder",
      submitLabel: "Buat",
    });
    if (!name || !String(name).trim()) return;
    try {
      await createFolder(String(name).trim(), null);
      await appState.loadFolders();
      appState.addToast("Folder dibuat", "success");
    } catch (err) {
      appState.addToast(err.message || "Gagal membuat folder", "error");
    }
  }

  function onFolderClick(folder, e) {
    if (Date.now() < suppressClickUntil) {
      e.preventDefault();
      e.stopPropagation();
      return;
    }
    closeFolderMenu();
    appState.navigate(`/${slugify(folder.name)}`);
  }
</script>

<svelte:window onkeydown={(e) => { if (e.key === "Escape") closeFolderMenu(); }} />

{#snippet folderNode(folder, depth)}
  <div class="relative flex items-center rounded-xl transition-colors duration-200" style="margin-left: {depth * 14}px">
    <button
      type="button"
      onclick={(e) => onFolderClick(folder, e)}
      onpointerdown={(e) => startHold(folder, e)}
      onpointerup={cancelHold}
      onpointerleave={cancelHold}
      onpointercancel={cancelHold}
      oncontextmenu={(e) => e.preventDefault()}
      aria-current={appState.activeFolderId === folder.id ? "page" : undefined}
      title="Klik untuk buka • titik tiga untuk rename/hapus"
      class="flex min-h-11 flex-1 select-none touch-pan-y items-center gap-2.5 truncate rounded-xl px-3 text-left text-sm font-medium transition-colors duration-200 active:scale-[0.97] {appState.activeFolderId ===
      folder.id
        ? 'bg-theme-card text-theme-accent-2'
        : 'text-theme-muted hover:bg-theme-card hover:text-theme-text'}"
    >
      <Icon name="folder" class="h-[18px] w-[18px] shrink-0" />
      <span class="truncate">{folder.name}</span>
      {#if (folder.video_count ?? 0) > 0}
        <span class="tabular mono-label ml-auto shrink-0 normal-case text-theme-muted">{folder.video_count}</span>
      {/if}
    </button>
    {#if auth.canWrite}
      <button
        type="button"
        aria-label={`Aksi folder ${folder.name}`}
        title="Rename / hapus folder"
        onclick={(e) => {
          e.stopPropagation();
          openFolderMenu(folder);
        }}
        class="mr-1 flex h-9 w-9 shrink-0 items-center justify-center rounded-lg text-theme-muted transition-colors duration-200 hover:bg-theme-surface hover:text-theme-text active:scale-[0.97]"
      >
        <Icon name="more" class="h-[18px] w-[18px]" />
      </button>
    {/if}
    {#if menuFolderId === folder.id}
      <div
        role="menu"
        class="absolute right-2 top-full z-50 mt-1 w-48 rounded-2xl border border-theme-border bg-theme-surface p-1 shadow-2xl"
      >
        <button
          type="button"
          role="menuitem"
          onclick={() => handleRenameFolder(folder)}
          class="flex w-full items-center gap-2 rounded-xl px-3 py-2.5 text-left text-sm text-theme-text transition-colors duration-200 hover:bg-theme-card active:scale-[0.97]"
        >
          <Icon name="edit" class="h-4 w-4" />
          Rename folder
        </button>
        <button
          type="button"
          role="menuitem"
          onclick={() => handleDeleteFolder(folder)}
          class="flex w-full items-center gap-2 rounded-xl px-3 py-2.5 text-left text-sm text-theme-danger transition-colors duration-200 hover:bg-theme-card active:scale-[0.97]"
        >
          <Icon name="trash" class="h-4 w-4" />
          Hapus folder
        </button>
      </div>
    {/if}
  </div>
  {#each folder.children || [] as child (child.id)}
    {@render folderNode(child, depth + 1)}
  {/each}
{/snippet}

{#if appState.sidebarOpen}
  <button
    type="button"
    aria-label="Tutup sidebar"
    onclick={() => appState.toggleSidebar()}
    class="fixed inset-0 z-30 bg-black/50 backdrop-blur-sm lg:hidden"
  ></button>
{/if}

{#if menuFolderId}
  <button
    type="button"
    aria-label="Tutup menu folder"
    class="fixed inset-0 z-30 cursor-default"
    onclick={closeFolderMenu}
  ></button>
{/if}

<aside
  id="sidebar"
  aria-label="Navigasi koleksi"
  class="fixed inset-y-0 left-0 z-40 flex h-screen w-[280px] flex-col overflow-hidden border-r border-theme-border bg-theme-surface p-5 transition-transform duration-300 ease-craft-standard {appState.sidebarOpen
    ? 'translate-x-0'
    : '-translate-x-full'}"
>
  <div class="mb-6 flex items-center justify-between gap-2">
    <Logo symbolClass="h-7 w-7 shrink-0" textClass="text-2xl" gradId="vidme-grad-side" />
    <button
      id="sidebarToggleBtn"
      type="button"
      onclick={() => appState.toggleSidebar()}
      aria-label="Tutup sidebar"
      title="Tutup sidebar"
      class="flex h-11 w-11 items-center justify-center rounded-xl text-theme-muted transition-colors duration-200 hover:bg-theme-card hover:text-theme-text active:scale-[0.97]"
    >
      <Icon name="collapse" class="h-5 w-5" />
    </button>
  </div>

  <nav id="folders" class="scrollbar -mr-1 min-h-0 flex-1 space-y-1 overflow-y-auto pr-1">
    {#each items as item (item.key)}
      <button
        type="button"
        onclick={() => appState.navigate(item.path)}
        aria-current={isItemActive(item.key) ? "page" : undefined}
        class="flex min-h-11 w-full items-center gap-2.5 rounded-xl px-3 text-left text-sm font-medium transition-colors duration-200 active:scale-[0.97] {isItemActive(
          item.key
        )
          ? 'bg-theme-card text-theme-accent-2'
          : 'text-theme-muted hover:bg-theme-card hover:text-theme-text'}"
      >
        <Icon name={item.icon} class="h-[18px] w-[18px] shrink-0" />
        <span class="truncate">{item.label}</span>
        <span class="tabular mono-label ml-auto shrink-0 normal-case text-theme-muted">{itemCount(item.key)}</span>
      </button>
    {/each}

    <!-- vidme-sidebar-dropdown: parent CATEGORIES collapsible, anak tepat dua:
         SERIES dan TAGS langsung ke halaman kumpulannya. -->
    <button
      type="button"
      aria-expanded={categoriesOpen}
      onclick={() => (categoriesOpen = !categoriesOpen)}
      class="mt-2 flex min-h-11 w-full items-center justify-between rounded-xl px-3 text-xs font-black uppercase tracking-wider transition-colors duration-200 active:scale-[0.97] {categoriesOpen
        ? 'bg-theme-card text-theme-text'
        : 'text-theme-muted hover:bg-theme-card hover:text-theme-text'}"
    >
      <span class="flex items-center gap-2.5">
        <Icon name="layers" class="h-[18px] w-[18px] shrink-0" />
        <span>Categories</span>
      </span>
      <Icon
        name="expand"
        class="h-4 w-4 shrink-0 transition-transform duration-200 {categoriesOpen ? 'rotate-180' : ''}"
      />
    </button>
    {#if categoriesOpen}
      <div class="ml-5 space-y-1 border-l border-theme-border pl-3">
        <button
          type="button"
          onclick={() => appState.navigate("/series")}
          class="flex min-h-11 w-full items-center gap-2.5 rounded-xl px-3 text-left text-[11px] font-bold uppercase tracking-wider transition-colors duration-200 active:scale-[0.97] {appState.currentRoute ===
          'seriesIndex'
            ? 'text-theme-accent-2'
            : 'text-theme-muted hover:bg-theme-card hover:text-theme-text'}"
        >
          <Icon name="playlist" class="h-4 w-4 shrink-0" />
          <span>Series</span>
          <span class="tabular mono-label ml-auto normal-case text-theme-muted">{appState.albums.length}</span>
        </button>
        <button
          type="button"
          onclick={() => appState.navigate("/tags")}
          class="flex min-h-11 w-full items-center gap-2.5 rounded-xl px-3 text-left text-[11px] font-bold uppercase tracking-wider transition-colors duration-200 active:scale-[0.97] {appState.currentRoute ===
          'tagIndex'
            ? 'text-theme-accent-2'
            : 'text-theme-muted hover:bg-theme-card hover:text-theme-text'}"
        >
          <Icon name="tag" class="h-4 w-4 shrink-0" />
          <span>Tags</span>
        </button>
      </div>
    {/if}

    <div class="mt-2 flex items-center justify-between px-3">
      <h2 class="mono-label text-theme-muted">Folder</h2>
      {#if auth.canWrite}
        <button
          type="button"
          onclick={handleNewFolder}
          aria-label="Folder baru"
          title="Folder baru"
          class="flex h-9 w-9 items-center justify-center rounded-lg text-theme-muted transition-colors duration-200 hover:bg-theme-card hover:text-theme-accent-2 active:scale-[0.97]"
        >
          <Icon name="plus" class="h-[18px] w-[18px]" />
        </button>
      {/if}
    </div>

    {#if appState.folders.length === 0}
      <p class="px-3 py-2 text-xs text-theme-muted">
        {auth.canWrite ? "Belum ada folder. Buat lewat tombol plus." : "Belum ada folder."}
      </p>
    {:else}
      {#each appState.folders as folder (folder.id)}
        {@render folderNode(folder, 0)}
      {/each}
    {/if}
  </nav>
</aside>
