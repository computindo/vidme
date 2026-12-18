<script>
  import { tick } from "svelte";
  import { appState } from "../lib/state.svelte.js";
  import { auth } from "../lib/auth.svelte.js";
  import Logo from "./Logo.svelte";
  import Icon from "./Icon.svelte";
  import ThemeToggle from "./ThemeToggle.svelte";

  let localSearch = $state(appState.q);
  let debounceTimer = null;
  let desktopSearchInput = $state(null);
  let mobileSearchInput = $state(null);

  // vidme-search-paging: ganti kata kunci selalu mulai dari halaman 1 (setQuery).
  function handleSearchInput(e) {
    localSearch = e.target.value;
    clearTimeout(debounceTimer);
    debounceTimer = setTimeout(() => {
      appState.setQuery(localSearch);
    }, 250);
  }

  function refocusSearchInput() {
    const el = appState.mobileSearchOpen ? mobileSearchInput : desktopSearchInput;
    if (el) el.focus({ preventScroll: true });
  }

  function clearSearch() {
    clearTimeout(debounceTimer);
    localSearch = "";
    appState.setQuery("");
    refocusSearchInput();
  }

  // vidme-search-keyboard: buka search mobile -> input langsung fokus.
  $effect(() => {
    if (appState.mobileSearchOpen) {
      tick().then(() => {
        if (mobileSearchInput) mobileSearchInput.focus({ preventScroll: true });
      });
    }
  });
</script>

<header
  class="sticky top-0 z-30 flex h-16 w-full items-center gap-2 border-b border-theme-border bg-theme-surface px-3 backdrop-blur-xl md:gap-3 md:px-4"
>
  <div class="flex shrink-0 items-center gap-2">
    {#if !appState.sidebarOpen}
      <button
        id="sidebarRevealBtn"
        type="button"
        onclick={() => appState.toggleSidebar()}
        aria-label="Buka sidebar"
        title="Buka sidebar"
        class="hidden h-11 w-11 items-center justify-center rounded-xl border border-theme-border text-theme-muted transition-colors duration-200 hover:bg-theme-card hover:text-theme-text active:scale-[0.97] lg:flex"
      >
        <Icon name="panel" class="h-5 w-5" />
      </button>
    {/if}

    <Logo symbolClass="h-8 w-8 shrink-0" textClass="text-xl" gradId="vidme-grad-nav" />
  </div>

  <div class="relative mx-auto hidden w-full max-w-md flex-1 md:block">
    <div class="relative flex items-center">
      <span class="pointer-events-none absolute left-3.5 text-theme-muted">
        <Icon name="search" class="h-[18px] w-[18px]" />
      </span>
      <input
        type="text"
        aria-label="Cari video"
        placeholder="Cari video..."
        value={localSearch}
        oninput={handleSearchInput}
        bind:this={desktopSearchInput}
        class="h-11 w-full rounded-full border border-theme-border bg-theme-bg pl-11 pr-11 text-sm text-theme-text placeholder-theme-muted transition-colors duration-200 focus:border-theme-accent focus:outline-none"
      />
      {#if localSearch}
        <button
          type="button"
          aria-label="Bersihkan pencarian"
          onpointerdown={(e) => e.preventDefault()}
          onclick={clearSearch}
          class="absolute right-2 flex h-8 w-8 items-center justify-center rounded-full text-theme-muted transition-colors duration-200 hover:bg-theme-card hover:text-theme-text active:scale-[0.97]"
        >
          <Icon name="close" class="h-4 w-4" />
        </button>
      {/if}
    </div>
  </div>

  <div class="ml-auto flex shrink-0 items-center gap-1.5 md:gap-2">
    <ThemeToggle />

    {#if auth.canWrite}
      <button
        type="button"
        onclick={() => appState.toggleSelectMode()}
        aria-label="Mode pilih video"
        aria-pressed={appState.isSelectMode}
        title="Mode pilih video"
        class="hidden h-11 w-11 items-center justify-center rounded-xl border transition-colors duration-200 active:scale-[0.97] sm:flex {appState.isSelectMode
          ? 'border-transparent bg-theme-accent text-white'
          : 'border-theme-border text-theme-muted hover:bg-theme-card hover:text-theme-text'}"
      >
        <Icon name="checklist" class="h-5 w-5" />
      </button>

      <button
        type="button"
        onclick={() => (appState.uploadDrawerOpen = !appState.uploadDrawerOpen)}
        aria-label="Upload video"
        class="hidden h-11 items-center gap-2 rounded-full bg-theme-accent px-4 text-sm font-semibold text-white transition-colors duration-200 hover:bg-theme-accent-hover active:scale-[0.97] lg:flex"
      >
        <Icon name="upload" class="h-[18px] w-[18px]" />
        <span>Upload</span>
      </button>
    {/if}

    {#if auth.isAuthed}
      <div
        class="flex items-center gap-1 rounded-full border border-theme-border bg-theme-card p-1 pl-1"
      >
        <span class="flex items-center gap-2 pl-1.5 text-theme-text">
          <Icon name="user" class="h-[18px] w-[18px] shrink-0" />
          <span class="mono-label hidden max-w-[9rem] truncate normal-case tracking-normal md:inline">
            {auth.user?.username}
          </span>
        </span>
        <button
          type="button"
          onclick={() => (appState.settingsOpen = true)}
          aria-label="Pengaturan"
          title="Pengaturan"
          class="flex h-9 w-9 items-center justify-center rounded-full text-theme-muted transition-colors duration-200 hover:bg-theme-surface hover:text-theme-text active:scale-[0.97]"
        >
          <Icon name="settings" class="h-[18px] w-[18px]" />
        </button>
        <button
          type="button"
          onclick={() => auth.logout()}
          aria-label="Keluar"
          title="Keluar"
          class="flex h-9 w-9 items-center justify-center rounded-full text-theme-muted transition-colors duration-200 hover:bg-theme-surface hover:text-theme-danger active:scale-[0.97]"
        >
          <Icon name="logout" class="h-[18px] w-[18px]" />
        </button>
      </div>
    {:else}
      <button
        type="button"
        onclick={() => auth.requireLogin()}
        class="flex h-11 items-center gap-2 rounded-full border border-theme-border px-4 text-sm font-semibold text-theme-text transition-colors duration-200 hover:bg-theme-card active:scale-[0.97]"
      >
        <Icon name="lock" class="h-[18px] w-[18px]" />
        <span>Masuk</span>
      </button>
    {/if}
  </div>
</header>

{#if appState.mobileSearchOpen}
  <div
    class="sticky top-16 z-20 flex w-full items-center border-b border-theme-border bg-theme-surface px-4 py-2.5 backdrop-blur-xl md:hidden"
  >
    <div class="relative flex w-full items-center">
      <span class="pointer-events-none absolute left-3.5 text-theme-muted">
        <Icon name="search" class="h-[18px] w-[18px]" />
      </span>
      <input
        type="text"
        aria-label="Cari video"
        placeholder="Cari video..."
        value={localSearch}
        oninput={handleSearchInput}
        bind:this={mobileSearchInput}
        class="h-11 w-full rounded-full border border-theme-border bg-theme-bg pl-11 pr-11 text-sm text-theme-text placeholder-theme-muted transition-colors duration-200 focus:border-theme-accent focus:outline-none"
      />
      {#if localSearch}
        <button
          type="button"
          aria-label="Bersihkan pencarian"
          onpointerdown={(e) => e.preventDefault()}
          onclick={clearSearch}
          class="absolute right-2 flex h-8 w-8 items-center justify-center rounded-full text-theme-muted transition-colors duration-200 hover:bg-theme-card hover:text-theme-text active:scale-[0.97]"
        >
          <Icon name="close" class="h-4 w-4" />
        </button>
      {/if}
    </div>
  </div>
{/if}
