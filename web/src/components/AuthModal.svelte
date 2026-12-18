<script>
  import { untrack } from 'svelte';
  import { auth } from '../lib/auth.svelte.js';
  import Icon from './Icon.svelte';

  // vidme-v020-auth: satu pintu masuk. Dibuka oleh auth.requireLogin() atau
  // handler global 401. Error ditampilkan di bawah form, bukan toast.

  let username = $state('');
  let password = $state('');
  let trustDevice = $state(false);
  let busy = $state(false);
  let error = $state('');
  let userEl = $state(null);
  let passwordEl = $state(null);

  $effect(() => {
    if (!auth.loginOpen) return;
    untrack(() => {
      password = '';
      error = '';
      busy = false;
    });
    queueMicrotask(() => userEl?.focus());
  });

  function close() {
    if (busy) return;
    auth.closeLogin();
  }

  function onWindowKey(e) {
    if (auth.loginOpen && e.key === 'Escape') {
      e.preventDefault();
      close();
    }
  }

  async function submit(e) {
    e?.preventDefault();
    if (busy) return;
    const u = username.trim();
    if (!u || !password) {
      error = 'Username dan password wajib diisi.';
      (u ? passwordEl : userEl)?.focus();
      return;
    }
    busy = true;
    error = '';
    try {
      await auth.login(u, password, trustDevice);
      password = '';
    } catch (err) {
      if (err?.status === 429) {
        error = err.message || 'Terlalu banyak percobaan. Coba lagi sebentar.';
      } else {
        error = err?.message || 'Gagal masuk.';
      }
      passwordEl?.focus();
    } finally {
      busy = false;
    }
  }
</script>

<svelte:window onkeydown={onWindowKey} />

{#if auth.loginOpen}
  <div class="fixed inset-0 z-[110] flex items-center justify-center p-4">
    <button
      type="button"
      class="modal-backdrop absolute inset-0 bg-black/60 backdrop-blur-sm"
      aria-label="Tutup"
      tabindex="-1"
      onclick={close}
    ></button>

    <div
      class="modal-panel relative w-full max-w-sm rounded-2xl border border-theme-border bg-theme-surface p-5 shadow-2xl"
      role="dialog"
      aria-modal="true"
      aria-labelledby="auth-modal-title"
      tabindex="-1"
    >
      <div class="flex items-start justify-between gap-3">
        <div>
          <h2 id="auth-modal-title" class="text-lg font-bold tracking-tight text-theme-text">
            Masuk
          </h2>
          <p class="mt-1 text-xs text-theme-muted">Pakai akun Vidme kamu.</p>
        </div>
        <button
          type="button"
          aria-label="Tutup"
          disabled={busy}
          onclick={close}
          class="flex h-11 w-11 shrink-0 items-center justify-center rounded-lg text-theme-muted transition-colors duration-200 hover:bg-theme-bg hover:text-theme-text active:scale-[0.97] disabled:opacity-40"
        >
          <Icon name="close" class="h-5 w-5" />
        </button>
      </div>

      <form class="mt-4 flex flex-col gap-3" onsubmit={submit}>
        <label class="flex flex-col gap-1">
          <span class="mono-label text-[10px] text-theme-muted">Username</span>
          <input
            bind:this={userEl}
            bind:value={username}
            type="text"
            name="username"
            autocomplete="username"
            autocapitalize="none"
            spellcheck="false"
            disabled={busy}
            class="h-11 w-full rounded-lg border border-theme-border bg-theme-bg px-3 text-sm text-theme-text transition-colors duration-200 outline-none focus:border-theme-accent disabled:opacity-40"
          />
        </label>

        <label class="flex flex-col gap-1">
          <span class="mono-label text-[10px] text-theme-muted">Password</span>
          <input
            bind:this={passwordEl}
            bind:value={password}
            type="password"
            name="password"
            autocomplete="current-password"
            disabled={busy}
            class="h-11 w-full rounded-lg border border-theme-border bg-theme-bg px-3 text-sm text-theme-text transition-colors duration-200 outline-none focus:border-theme-accent disabled:opacity-40"
          />
        </label>

        <label class="flex items-center gap-2 text-sm text-theme-text">
          <input
            bind:checked={trustDevice}
            type="checkbox"
            disabled={busy}
            class="h-4 w-4 accent-theme-accent"
          />
          Percayai perangkat ini
        </label>

        {#if error}
          <p
            class="flex items-start gap-2 rounded-lg border border-theme-border bg-theme-bg px-3 py-2 text-xs text-theme-danger"
            role="alert"
          >
            <Icon name="alert" class="mt-0.5 h-4 w-4 shrink-0" />
            <span>{error}</span>
          </p>
        {/if}

        <button
          type="submit"
          disabled={busy}
          class="mt-1 flex h-11 items-center justify-center gap-2 rounded-lg bg-theme-accent px-4 text-sm font-semibold text-white transition-colors duration-200 hover:bg-theme-accent-hover active:scale-[0.97] disabled:opacity-50"
        >
          {#if busy}
            <Icon name="spinner" class="h-4 w-4 animate-spin" />
            Memproses…
          {:else}
            <Icon name="lock" class="h-4 w-4" />
            Masuk
          {/if}
        </button>
      </form>
    </div>
  </div>
{/if}

<style>
  .modal-backdrop {
    opacity: 0;
    animation: auth-fade 0.18s cubic-bezier(0.4, 0, 0.1, 1) forwards;
  }

  .modal-panel {
    opacity: 0;
    transform: scale(0.95);
    transform-origin: center;
    animation: auth-pop 0.2s cubic-bezier(0.4, 0, 0.1, 1) forwards;
  }

  @keyframes auth-fade {
    to {
      opacity: 1;
    }
  }

  @keyframes auth-pop {
    to {
      opacity: 1;
      transform: scale(1);
    }
  }
</style>
