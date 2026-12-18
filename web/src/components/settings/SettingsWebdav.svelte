<script>
  import { listWebdavTokens, createWebdavToken, revokeWebdavToken } from '../../lib/api.js';
  import { appState } from '../../lib/state.svelte.js';
  import Icon from '../Icon.svelte';

  // vidme-v020-settings-webdav: token WebDAV. Token plaintext hanya ada di
  // respons create — setelah ditutup, tidak bisa dilihat lagi.

  let tokens = $state([]);
  let loading = $state(true);
  let error = $state('');
  let name = $state('');
  let creating = $state(false);
  let busyId = $state(null);
  let fresh = $state(null);

  function fmtDate(value) {
    if (!value) return '—';
    const d = new Date(value);
    if (Number.isNaN(d.getTime())) return String(value);
    return d.toLocaleString('id-ID', { dateStyle: 'medium', timeStyle: 'short' });
  }

  async function load() {
    loading = true;
    error = '';
    try {
      const data = await listWebdavTokens();
      tokens = Array.isArray(data) ? data : (data?.items ?? []);
    } catch (err) {
      error = err?.message || 'Gagal memuat token.';
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    load();
  });

  async function create(e) {
    e?.preventDefault();
    if (creating) return;
    const n = name.trim();
    if (!n) {
      error = 'Nama token wajib diisi.';
      return;
    }
    creating = true;
    error = '';
    try {
      const res = await createWebdavToken(n);
      fresh = res;
      name = '';
      await load();
    } catch (err) {
      error = err?.message || 'Gagal membuat token.';
    } finally {
      creating = false;
    }
  }

  async function copyToken() {
    if (!fresh?.token) return;
    try {
      await navigator.clipboard.writeText(fresh.token);
      appState.addToast('Token disalin', 'success');
    } catch {
      appState.addToast('Gagal menyalin otomatis. Salin manual.', 'error');
    }
  }

  async function revoke(t) {
    const ok = await appState.askConfirm({
      title: 'Cabut token?',
      message: `Token "${t.name || 'tanpa nama'}" langsung tidak berlaku untuk klien WebDAV.`,
      confirmLabel: 'Cabut',
    });
    if (!ok) return;
    busyId = t.id;
    try {
      await revokeWebdavToken(t.id);
      if (fresh?.id === t.id) fresh = null;
      appState.addToast('Token dicabut', 'success');
      await load();
    } catch (err) {
      appState.addToast(err?.message || 'Gagal mencabut token', 'error');
    } finally {
      busyId = null;
    }
  }
</script>

<div class="flex flex-col gap-4">
  <div>
    <h3 class="text-sm font-semibold text-theme-text">Token WebDAV</h3>
    <p class="text-xs text-theme-muted">Untuk mount folder Vidme di file manager.</p>
  </div>

  <form class="flex flex-col gap-2 sm:flex-row" onsubmit={create}>
    <input
      bind:value={name}
      type="text"
      placeholder="Nama token, misal: laptop"
      aria-label="Nama token"
      disabled={creating}
      class="h-11 min-w-0 flex-1 rounded-lg border border-theme-border bg-theme-bg px-3 text-sm text-theme-text transition-colors duration-200 outline-none focus:border-theme-accent disabled:opacity-40"
    />
    <button
      type="submit"
      disabled={creating}
      class="flex h-11 shrink-0 items-center justify-center gap-2 rounded-lg bg-theme-accent px-4 text-sm font-semibold text-white transition-colors duration-200 hover:bg-theme-accent-hover active:scale-[0.97] disabled:opacity-50"
    >
      {#if creating}
        <Icon name="spinner" class="h-4 w-4 animate-spin" />
        Membuat…
      {:else}
        <Icon name="plus" class="h-4 w-4" />
        Buat token
      {/if}
    </button>
  </form>

  {#if fresh?.token}
    <div class="rounded-xl border border-theme-border bg-theme-bg p-3">
      <p class="flex items-start gap-2 text-xs text-theme-acid" role="alert">
        <Icon name="alert" class="mt-0.5 h-4 w-4 shrink-0" />
        <span>Token hanya muncul sekali. Simpan sekarang sebelum menutup panel ini.</span>
      </p>
      <code
        class="mt-2 block break-all rounded-lg border border-theme-border bg-theme-surface px-3 py-2 font-mono text-xs text-theme-text"
      >
        {fresh.token}
      </code>
      <div class="mt-2 flex items-center gap-2">
        <button
          type="button"
          onclick={copyToken}
          class="flex h-11 items-center gap-2 rounded-lg border border-theme-border px-3 text-xs font-semibold text-theme-text transition-colors duration-200 hover:bg-theme-surface active:scale-[0.97]"
        >
          <Icon name="copy" class="h-4 w-4" />
          Salin
        </button>
        <button
          type="button"
          onclick={() => (fresh = null)}
          class="flex h-11 items-center rounded-lg px-3 text-xs font-semibold text-theme-muted transition-colors duration-200 hover:text-theme-text active:scale-[0.97]"
        >
          Sudah kusimpan
        </button>
      </div>
    </div>
  {/if}

  {#if error}
    <p
      class="flex items-start gap-2 rounded-lg border border-theme-border bg-theme-bg px-3 py-2 text-xs text-theme-danger"
      role="alert"
    >
      <Icon name="alert" class="mt-0.5 h-4 w-4 shrink-0" />
      <span>{error}</span>
    </p>
  {/if}

  {#if loading && !tokens.length}
    <p class="flex items-center gap-2 py-6 text-sm text-theme-muted">
      <Icon name="spinner" class="h-4 w-4 animate-spin" />
      Memuat token…
    </p>
  {:else if !tokens.length}
    <p class="rounded-lg border border-theme-border bg-theme-bg px-3 py-6 text-center text-sm text-theme-muted">
      Belum ada token WebDAV.
    </p>
  {:else}
    <ul class="flex flex-col gap-2">
      {#each tokens as t (t.id)}
        <li
          class="flex flex-col gap-2 rounded-xl border border-theme-border bg-theme-card p-3 sm:flex-row sm:items-center sm:justify-between"
        >
          <div class="min-w-0">
            <p class="truncate text-sm font-semibold text-theme-text">{t.name || 'tanpa nama'}</p>
            <p class="mono-label mt-1 text-[10px] text-theme-muted">
              Dibuat {fmtDate(t.created_at)}
            </p>
            <p class="mono-label text-[10px] text-theme-muted">
              Terakhir dipakai {fmtDate(t.last_used_at)}
            </p>
          </div>
          <button
            type="button"
            onclick={() => revoke(t)}
            disabled={busyId === t.id}
            class="flex h-11 shrink-0 items-center justify-center gap-2 rounded-lg border border-theme-border px-3 text-xs font-semibold text-theme-danger transition-colors duration-200 hover:bg-theme-bg active:scale-[0.97] disabled:opacity-40"
          >
            <Icon name="trash" class="h-4 w-4" />
            {busyId === t.id ? 'Memproses…' : 'Cabut'}
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</div>
