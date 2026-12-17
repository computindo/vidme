<script>
  import { appState } from "../lib/state.svelte.js";
  import { slugify } from "../lib/utils.js";
  import { deleteFolder, renameFolder } from "../lib/api.js";
  import Logo from "./Logo.svelte";

  function countVideosByFolder(folderId) {
    return appState.videos.filter((v) => v.folder_id === folderId).length;
  }

  const portraitCount = $derived(appState.videos.filter((v) => v.is_portrait === 1).length);
  const landscapeCount = $derived(appState.videos.filter((v) => v.is_portrait === 0).length);
  const uncategorizedCount = $derived(appState.videos.filter((v) => !v.folder_id).length);

  // vidme-sidebar-series-tags (08-12-26): tagList/tagsOpen dipindah ke TagIndex.

  // vidme-folder-action-menu (16-12-26): tombol titik-tiga per row folder
  // membuka popup menu Rename folder / Hapus folder di semua tampilan.
  // Pencet-tahan HANYA untuk pointer sentuh (mobile, keputusan user) dan
  // membuka popup yang sama; hold mouse dimatikan. Klik biasa tetap navigate.
  const HOLD_MS = 600;
  let holdTimer = null;
  let suppressClickUntil = 0;
  let menuFolderId = $state(null);
  let categoriesOpen = $state(false);

  function countChildren(folderId) {
    return (appState.folders || []).filter((f) => f.parent_id === folderId).length;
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
    await renameFolder(folder.id, name);
  }

  async function handleDeleteFolder(folder) {
    closeFolderMenu();
    const videoCount = countVideosByFolder(folder.id);
    const childCount = countChildren(folder.id);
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
    } finally {
      appState.setConfirmBusy(false);
      appState.resolveConfirm(false);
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

{#if appState.sidebarOpen}
  <div
    role="presentation"
    onclick={() => appState.toggleSidebar()}
    class="fixed inset-0 z-30 bg-black/50 backdrop-blur-sm lg:hidden cursor-pointer"
  ></div>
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
  class="fixed inset-y-0 left-0 z-40 flex h-screen w-[280px] flex-col overflow-hidden border-r border-slate-800 bg-[#10182b] p-6 transition-transform duration-300 ease-in-out {appState.sidebarOpen ? 'translate-x-0' : '-translate-x-full'}"
>
  <div class="mb-8 flex items-center justify-between">
    <Logo symbolClass="h-7 w-7 shrink-0" textClass="text-2xl font-heading" gradId="vidme-grad-side" />
    <button
      id="sidebarToggleBtn"
      onclick={() => appState.toggleSidebar()}
      title="Collapse sidebar"
      class="flex h-8 w-8 items-center justify-center rounded-lg bg-transparent text-slate-500 hover:text-white transition-colors cursor-pointer"
    >
      <span class="material-symbols text-xl">left_panel_close</span>
    </button>
  </div>

  <div class="mb-4 flex items-center justify-between">
    <h2 class="text-xs font-semibold uppercase tracking-widest text-slate-500">Folders</h2>
  </div>

  <nav id="folders" class="flex-1 min-h-0 space-y-1 overflow-y-auto scrollbar pr-1">
    <button
      onclick={() => appState.navigate("/")}
      class="flex w-full items-center gap-3 rounded-lg px-3 py-2 text-left text-sm font-medium transition-colors {!appState.virtualView && !appState.activeFolderId ? "text-indigo-300 bg-slate-800" : "text-slate-400 hover:bg-slate-800"}"
    >
      <span class="material-symbols text-xl">video_library</span>
      <span>All videos</span>
    </button>

    <button
      onclick={() => appState.navigate("/library/uncategorized")}
      class="flex w-full items-center justify-between rounded-lg px-3 py-2 text-left text-sm font-medium transition-colors {appState.virtualView === 'uncategorized' ? 'text-indigo-300 bg-slate-800' : 'text-slate-400 hover:bg-slate-800'}"
    >
      <div class="flex items-center gap-3">
        <span class="material-symbols text-xl">folder_off</span>
        <span>Uncategorized</span>
      </div>
      <span class="text-xs text-slate-500">{uncategorizedCount}</span>
    </button>

    <button
      onclick={() => appState.navigate("/library/portrait")}
      class="flex w-full items-center justify-between rounded-lg px-3 py-2 text-left text-sm font-medium transition-colors {appState.virtualView === 'portrait' ? 'text-indigo-300 bg-slate-800' : 'text-slate-400 hover:bg-slate-800'}"
    >
      <div class="flex items-center gap-3">
        <span class="material-symbols text-xl">stay_current_portrait</span>
        <span>Portrait</span>
      </div>
      <span class="text-xs text-slate-500">{portraitCount}</span>
    </button>

    <button
      onclick={() => appState.navigate("/library/landscape")}
      class="flex w-full items-center justify-between rounded-lg px-3 py-2 text-left text-sm font-medium transition-colors {appState.virtualView === 'landscape' ? 'text-indigo-300 bg-slate-800' : 'text-slate-400 hover:bg-slate-800'}"
    >
      <div class="flex items-center gap-3">
        <span class="material-symbols text-xl">stay_current_landscape</span>
        <span>Landscape</span>
      </div>
      <span class="text-xs text-slate-500">{landscapeCount}</span>
    </button>

    <!-- vidme-sidebar-dropdown (16-12-26): parent CATEGORIES collapsible
         sesuai referensi user — mulai tertutup, chevron berotasi saat terbuka,
         anak tepat dua: SERIES dan TAGS langsung ke halaman kumpulannya. -->
    <button
      type="button"
      aria-expanded={categoriesOpen}
      onclick={() => (categoriesOpen = !categoriesOpen)}
      class="flex w-full items-center justify-between rounded-xl px-4 py-3 text-xs font-black uppercase tracking-wider transition-all cursor-pointer {categoriesOpen ? 'text-white bg-slate-800/60' : 'text-slate-400 hover:text-white hover:bg-slate-800'}"
    >
      <span class="flex items-center gap-3">
        <span class="material-symbols text-xl">layers</span>
        <span>Categories</span>
      </span>
      <span class="material-symbols text-base transition-transform duration-200 {categoriesOpen ? 'rotate-180 text-indigo-300' : 'text-slate-500'}">expand_more</span>
    </button>
    {#if categoriesOpen}
      <div class="overflow-hidden pl-6 border-l-2 border-slate-700/60 ml-6 space-y-1">
        <button
          type="button"
          onclick={() => appState.navigate("/series")}
          class="flex w-full items-center gap-3 rounded-lg px-3 py-2 text-left text-[11px] font-bold uppercase tracking-wider transition-all cursor-pointer {appState.currentRoute === 'seriesIndex' ? 'text-indigo-300' : 'text-slate-400 hover:text-white'}"
        >
          <span class="material-symbols text-base">photo_library</span>
          <span>Series</span>
          <span class="ml-auto text-[10px] text-slate-500">{appState.albums.length}</span>
        </button>
        <button
          type="button"
          onclick={() => appState.navigate("/tags")}
          class="flex w-full items-center gap-3 rounded-lg px-3 py-2 text-left text-[11px] font-bold uppercase tracking-wider transition-all cursor-pointer {appState.currentRoute === 'tagIndex' ? 'text-indigo-300' : 'text-slate-400 hover:text-white'}"
        >
          <span class="material-symbols text-base">sell</span>
          <span>Tags</span>
        </button>
      </div>
    {/if}

    {#if appState.folders.length > 0}
      {#each appState.folders as folder (folder.id)}
        <div class="relative flex items-center rounded-lg hover:bg-slate-800">
          <button
            onclick={(e) => onFolderClick(folder, e)}
            onpointerdown={(e) => startHold(folder, e)}
            onpointerup={cancelHold}
            onpointerleave={cancelHold}
            onpointercancel={cancelHold}
            oncontextmenu={(e) => e.preventDefault()}
            title="Klik untuk buka • titik tiga untuk rename/hapus"
            class="flex flex-1 items-center gap-3 py-2 px-3 text-left text-sm font-medium transition-colors truncate select-none touch-pan-y {appState.activeFolderId === folder.id ? "text-indigo-300" : "text-slate-400"}"
          >
            <span class="material-symbols text-xl text-slate-400">folder</span>
            <span class="truncate">{folder.name}</span>
            <span class="ml-auto text-xs text-slate-500">{countVideosByFolder(folder.id)}</span>
          </button>
          <button
            type="button"
            aria-label={`Aksi folder ${folder.name}`}
            title="Rename / hapus folder"
            onclick={(e) => { e.stopPropagation(); openFolderMenu(folder); }}
            class="mr-1 flex h-7 w-7 shrink-0 items-center justify-center rounded-md text-slate-500 transition-colors hover:bg-slate-700 hover:text-white cursor-pointer"
          >
            <span class="material-symbols text-lg">more_horiz</span>
          </button>
          {#if menuFolderId === folder.id}
            <div
              role="menu"
              class="absolute right-2 top-full z-50 mt-1 w-44 rounded-xl border border-slate-700 bg-[#1e293b] p-1 shadow-2xl"
            >
              <button
                type="button"
                role="menuitem"
                onclick={() => handleRenameFolder(folder)}
                class="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-left text-sm text-slate-200 transition-colors hover:bg-slate-700 cursor-pointer"
              >
                <span class="material-symbols text-base">edit</span>
                Rename folder
              </button>
              <button
                type="button"
                role="menuitem"
                onclick={() => handleDeleteFolder(folder)}
                class="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-left text-sm text-red-300 transition-colors hover:bg-red-950/60 cursor-pointer"
              >
                <span class="material-symbols text-base">delete</span>
                Hapus folder
              </button>
            </div>
          {/if}
        </div>
      {/each}
    {/if}

  </nav>
</aside>
