<script>
  import { appState } from "../lib/state.svelte.js";
  import { slugify } from "../lib/utils.js";
  import { deleteFolder } from "../lib/api.js";

  function countVideosByFolder(folderId) {
    return appState.videos.filter((v) => v.folder_id === folderId).length;
  }

  const portraitCount = $derived(appState.videos.filter((v) => v.is_portrait === 1).length);
  const landscapeCount = $derived(appState.videos.filter((v) => v.is_portrait === 0).length);
  const uncategorizedCount = $derived(appState.videos.filter((v) => !v.folder_id).length);

  // vidme-sidebar-series-tags (08-12-26): tagList/tagsOpen dipindah ke TagIndex.

  // vidme-folder-hold-delete (07-12-26): hold 600ms pada row folder membuka
  // modal hapus. Klik biasa tetap navigate; klik terpicu hold ditelan.
  const HOLD_MS = 600;
  let holdTimer = null;
  let holdFolderId = null;
  let suppressClickUntil = 0;

  function countChildren(folderId) {
    return (appState.folders || []).filter((f) => f.parent_id === folderId).length;
  }

  function startHold(folder, e) {
    // Hanya pointer utama; mouse + sentuh sama-sama jalan lewat pointer events.
    if (e && e.isPrimary === false) return;
    cancelHold();
    holdFolderId = folder.id;
    holdTimer = setTimeout(async () => {
      holdTimer = null;
      suppressClickUntil = Date.now() + 800;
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
    }, HOLD_MS);
  }

  function cancelHold() {
    if (holdTimer) {
      clearTimeout(holdTimer);
      holdTimer = null;
    }
    holdFolderId = null;
  }

  function onFolderClick(folder, e) {
    if (Date.now() < suppressClickUntil) {
      e.preventDefault();
      e.stopPropagation();
      return;
    }
    appState.navigate(`/${slugify(folder.name)}`);
  }
</script>

{#if appState.sidebarOpen}
  <div
    role="presentation"
    onclick={() => appState.toggleSidebar()}
    class="fixed inset-0 z-30 bg-black/50 backdrop-blur-sm lg:hidden cursor-pointer"
  ></div>
{/if}

<aside
  id="sidebar"
  class="fixed inset-y-0 left-0 z-40 flex h-screen w-[280px] flex-col overflow-hidden border-r border-slate-800 bg-[#10182b] p-6 transition-transform duration-300 ease-in-out {appState.sidebarOpen ? 'translate-x-0' : '-translate-x-full'}"
>
  <div class="mb-8 flex items-center justify-between">
    <a
      href="/"
      onclick={(e) => {
        e.preventDefault();
        appState.navigate("/");
      }}
      class="flex items-center gap-3 text-2xl font-bold tracking-tight text-white font-heading"
    >
      <svg class="h-7 w-7 shrink-0" viewBox="0 0 32 32" fill="none" aria-hidden="true">
        <path d="M2.45 4.5L7.55 4.5L16 22.2L24.45 4.5L29.55 4.5L18.55 27.5L13.45 27.5Z" fill="#38bdf8" stroke="#38bdf8" stroke-width="1.4" stroke-linejoin="round"/>
        <path d="M13.08 6L13.08 12.93L19.08 9.46Z" fill="#7dd3fc"/>
      </svg>
      <span>Vid<span class="text-sky-400">Me</span></span>
    </a>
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

    {#if appState.folders.length > 0}
      {#each appState.folders as folder (folder.id)}
        <div class="flex items-center rounded-lg hover:bg-slate-800">
          <button
            onclick={(e) => onFolderClick(folder, e)}
            onpointerdown={(e) => startHold(folder, e)}
            onpointerup={cancelHold}
            onpointerleave={cancelHold}
            onpointercancel={cancelHold}
            oncontextmenu={(e) => e.preventDefault()}
            title="Klik untuk buka • tahan 600ms untuk hapus"
            class="flex flex-1 items-center gap-3 py-2 px-3 text-left text-sm font-medium transition-colors truncate select-none touch-pan-y {appState.activeFolderId === folder.id ? "text-indigo-300" : "text-slate-400"}"
          >
            <span class="material-symbols text-xl text-slate-400">folder</span>
            <span class="truncate">{folder.name}</span>
            <span class="ml-auto text-xs text-slate-500">{countVideosByFolder(folder.id)}</span>
          </button>
        </div>
      {/each}
    {/if}

    <!-- vidme-sidebar-series-tags (08-12-26): Albums & Tags hardcode diganti
         dua entry collapsed — klik = navigate ke halaman index /series & /tags.
         Daftar item tidak lagi dimunculkan di sidebar ("cukup sub-nya aja"). -->
    <button
      onclick={() => appState.navigate("/series")}
      class="flex w-full items-center gap-3 rounded-lg px-3 py-2 text-left text-sm font-medium transition-colors {appState.currentRoute === 'seriesIndex' ? 'text-indigo-300 bg-slate-800' : 'text-slate-400 hover:bg-slate-800'}"
    >
      <span class="material-symbols text-xl text-slate-400">photo_library</span>
      <span>Series</span>
      <span class="ml-auto text-xs text-slate-500">{appState.albums.length}</span>
      <span class="material-symbols text-base text-slate-500">chevron_right</span>
    </button>

    <button
      onclick={() => appState.navigate("/tags")}
      class="flex w-full items-center gap-3 rounded-lg px-3 py-2 text-left text-sm font-medium transition-colors {appState.currentRoute === 'tagIndex' ? 'text-indigo-300 bg-slate-800' : 'text-slate-400 hover:bg-slate-800'}"
    >
      <span class="material-symbols text-xl text-slate-400">sell</span>
      <span>Tags</span>
      <span class="material-symbols text-base text-slate-500">chevron_right</span>
    </button>
  </nav>
</aside>
