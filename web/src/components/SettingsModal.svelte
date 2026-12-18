<script>
  import { untrack } from 'svelte';
  import { appState } from '../lib/state.svelte.js';
  import { auth } from '../lib/auth.svelte.js';
  import Icon from './Icon.svelte';
  import SettingsDevices from './settings/SettingsDevices.svelte';
  import SettingsWebdav from './settings/SettingsWebdav.svelte';
  import SettingsAdmin from './settings/SettingsAdmin.svelte';

  // vidme-v020-settings: satu modal, tiga panel. Tab Pengguna hanya untuk admin.

  let tab = $state('devices');
  let panelEl = $state(null);

  const tabs = $derived(
    auth.isAdmin
      ? [
          { id: 'devices', label: 'Perangkat', icon: 'devices' },
          { id: 'webdav', label: 'WebDAV', icon: 'key' },
          { id: 'users', label: 'Pengguna', icon: 'account' },
        ]
      : [
          { id: 'devices', label: 'Perangkat', icon: 'devices' },
          { id: 'webdav', label: 'WebDAV', icon: 'key' },
        ]
  );

  // Tab Pengguna tidak boleh tetap aktif setelah role turun / logout.
  $effect(() => {
    if (!auth.isAdmin && tab === 'users') tab = 'devices';
  });

  $effect(() => {
    if (!appState.settingsOpen) return;
    untrack(() => {
      tab = auth.isAdmin ? tab : 'devices';
    });
    queueMicrotask(() => panelEl?.focus());
  });

  function close() {
    appState.settingsOpen = false;
  }

  function onWindowKey(e) {
    if (!appState.settingsOpen) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      close();
      return;
    }
    if (e.key !== 'Tab' || !panelEl) return;
    const nodes = panelEl.querySelectorAll(
      'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])'
    );
    if (!nodes.length) return;
    const first = nodes[0];
    const last = nodes[nodes.length - 1];
    const active = document.activeElement;
    if (e.shiftKey && (active === first || active === panelEl)) {
      e.preventDefault();
      last.focus();
    } else if (!e.shiftKey && active === last) {
      e.preventDefault();
      first.focus();
    }
  }
</script>

<svelte:window onkeydown={onWindowKey} />

{#if appState.settingsOpen}
  <div class="fixed inset-0 z-[90] flex items-center justify-center p-3 sm:p-6">
    <button
      type="button"
      class="modal-backdrop absolute inset-0 bg-black/60 backdrop-blur-sm"
      aria-label="Tutup"
      tabindex="-1"
      onclick={close}
    ></button>

    <div
      bind:this={panelEl}
      class="modal-panel relative flex max-h-[88vh] w-full max-w-3xl flex-col overflow-hidden rounded-2xl border border-theme-border bg-theme-surface shadow-2xl"
      role="dialog"
      aria-modal="true"
      aria-labelledby="settings-modal-title"
      tabindex="-1"
    >
      <div class="flex items-center justify-between gap-3 border-b border-theme-border px-5 py-3">
        <h2
          id="settings-modal-title"
          class="flex items-center gap-2 text-base font-bold tracking-tight text-theme-text"
        >
          <Icon name="settings" class="h-5 w-5 text-theme-muted" />
          Pengaturan
        </h2>
        <button
          type="button"
          aria-label="Tutup"
          onclick={close}
          class="flex h-11 w-11 items-center justify-center rounded-lg text-theme-muted transition-colors duration-200 hover:bg-theme-bg hover:text-theme-text active:scale-[0.97]"
        >
          <Icon name="close" class="h-5 w-5" />
        </button>
      </div>

      <div
        class="flex gap-1 overflow-x-auto border-b border-theme-border px-3 py-2"
        role="tablist"
        aria-label="Bagian pengaturan"
      >
        {#each tabs as t (t.id)}
          <button
            type="button"
            role="tab"
            aria-selected={tab === t.id}
            onclick={() => (tab = t.id)}
            class="flex h-11 shrink-0 items-center gap-2 rounded-lg px-3 text-xs font-semibold transition-colors duration-200 active:scale-[0.97] {tab ===
            t.id
              ? 'bg-theme-bg text-theme-text'
              : 'text-theme-muted hover:text-theme-text'}"
          >
            <Icon name={t.icon} class="h-4 w-4" />
            {t.label}
          </button>
        {/each}
      </div>

      <div class="min-h-0 flex-1 overflow-y-auto px-5 py-4" role="tabpanel">
        {#if tab === 'devices'}
          <SettingsDevices />
        {:else if tab === 'webdav'}
          <SettingsWebdav />
        {:else if tab === 'users' && auth.isAdmin}
          <SettingsAdmin />
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .modal-backdrop {
    opacity: 0;
    animation: settings-fade 0.18s cubic-bezier(0.4, 0, 0.1, 1) forwards;
  }

  .modal-panel {
    opacity: 0;
    transform: scale(0.95);
    transform-origin: center;
    animation: settings-pop 0.2s cubic-bezier(0.4, 0, 0.1, 1) forwards;
  }

  @keyframes settings-fade {
    to {
      opacity: 1;
    }
  }

  @keyframes settings-pop {
    to {
      opacity: 1;
      transform: scale(1);
    }
  }
</style>
