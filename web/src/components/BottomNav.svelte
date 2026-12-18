<script>
  import { appState } from "../lib/state.svelte.js";
  import { auth } from "../lib/auth.svelte.js";
  import Icon from "./Icon.svelte";

  const isHomeActive = $derived(
    appState.currentRoute === "grid" && !appState.virtualView && !appState.activeFolderId && !appState.activeAlbumId
  );

  const items = $derived([
    { key: "home", icon: "home", label: "Home", active: isHomeActive, run: () => appState.navigate("/") },
    {
      key: "search",
      icon: "search",
      label: "Search",
      active: appState.mobileSearchOpen,
      run: () => appState.toggleMobileSearch(),
    },
    ...(auth.canWrite
      ? [
          {
            key: "upload",
            icon: "upload",
            label: "Upload",
            active: appState.uploadDrawerOpen,
            run: () => (appState.uploadDrawerOpen = !appState.uploadDrawerOpen),
          },
        ]
      : []),
    {
      key: "library",
      icon: "layers",
      label: "Library",
      active: appState.sidebarOpen,
      run: () => appState.toggleSidebar(),
    },
  ]);
</script>

<!-- vidme-bottomnav-sidebar: bottom bar ikut hilang saat sidebar terbuka di mobile. -->
{#if !appState.isSelectMode && !appState.sidebarOpen}
  <nav
    id="bottomNav"
    aria-label="Navigasi utama"
    class="fixed inset-x-0 bottom-0 z-40 flex select-none items-stretch justify-around gap-1 border-t border-theme-border bg-theme-surface px-2 pb-[max(0.5rem,env(safe-area-inset-bottom))] pt-2 backdrop-blur-xl lg:hidden"
  >
    {#each items as item (item.key)}
      <button
        type="button"
        onclick={item.run}
        aria-label={item.label}
        aria-current={item.active ? "page" : undefined}
        class="flex min-h-11 flex-1 flex-col items-center justify-center gap-1 rounded-xl px-2 py-1 text-[11px] transition-colors duration-200 active:scale-[0.97] {item.active
          ? 'text-theme-accent-2'
          : 'text-theme-muted'}">
        <span class="relative flex items-center justify-center">
          <Icon name={item.icon} class="h-5 w-5" />
          {#if item.key === "upload" && appState.activeUploads.length > 0}
            <span
              class="tabular absolute -right-2.5 -top-1.5 flex h-[18px] min-w-[18px] items-center justify-center rounded-full bg-theme-danger px-1 text-[10px] font-bold text-white"
            >
              {appState.activeUploads.length}
            </span>
          {/if}
        </span>
        <span class="font-medium">{item.label}</span>
      </button>
    {/each}
  </nav>
{/if}
