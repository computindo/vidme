<script>
  import { listSessions, revokeSession } from '../../lib/api.js';
  import { appState } from '../../lib/state.svelte.js';
  import Icon from '../Icon.svelte';

  // vidme-v020-settings-devices: daftar sesi aktif + keluarkan perangkat.

  let sessions = $state([]);
  let loading = $state(true);
  let error = $state('');
  let busyId = $state(null);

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
      const data = await listSessions();
      sessions = Array.isArray(data) ? data : (data?.items ?? []);
    } catch (err) {
      error = err?.message || 'Gagal memuat perangkat.';
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    load();
  });

  async function revoke(s) {
    const name = s.device_name || 'Perangkat tanpa nama';
    const ok = await appState.askConfirm({
      title: 'Keluarkan perangkat?',
      message: `Sesi "${name}" akan diakhiri. Kalau ini perangkat yang sedang kamu pakai, kamu akan diminta masuk lagi.`,
      confirmLabel: 'Keluarkan',
    });
    if (!ok) return;
    busyId = s.id;
    try {
      await revokeSession(s.id);
      appState.addToast('Perangkat dikeluarkan', 'success');
      await load();
    } catch (err) {
      appState.addToast(err?.message || 'Gagal mengeluarkan perangkat', 'error');
    } finally {
      busyId = null;
    }
  }
</script>

<div class="flex flex-col gap-3">
  <div class="flex items-center justify-between gap-3">
    <div>
      <h3 class="text-sm font-semibold text-theme-text">Perangkat & sesi</h3>
      <p class="text-xs text-theme-muted">Sesi yang masih login dengan akunmu.</p>
    </div>
    <button
      type="button"
      onclick={load}
      disabled={loading}
      aria-label="Muat ulang daftar perangkat"
      class="flex h-11 items-center gap-2 rounded-lg border border-theme-border px-3 text-xs font-semibold text-theme-muted transition-colors duration-200 hover:text-theme-text active:scale-[0.97] disabled:opacity-40"
    >
      <Icon name="spinner" class="h-4 w-4 {loading ? 'animate-spin' : ''}" />
      Muat ulang
    </button>
  </div>

  {#if loading && !sessions.length}
    <p class="flex items-center gap-2 py-6 text-sm text-theme-muted">
      <Icon name="spinner" class="h-4 w-4 animate-spin" />
      Memuat perangkat…
    </p>
  {:else if error}
    <p
      class="flex items-start gap-2 rounded-lg border border-theme-border bg-theme-bg px-3 py-2 text-xs text-theme-danger"
      role="alert"
    >
      <Icon name="alert" class="mt-0.5 h-4 w-4 shrink-0" />
      <span>{error}</span>
    </p>
  {:else if !sessions.length}
    <p class="rounded-lg border border-theme-border bg-theme-bg px-3 py-6 text-center text-sm text-theme-muted">
      Belum ada sesi lain.
    </p>
  {:else}
    <ul class="flex flex-col gap-2">
      {#each sessions as s (s.id)}
        <li
          class="flex flex-col gap-2 rounded-xl border border-theme-border bg-theme-card p-3 sm:flex-row sm:items-center sm:justify-between"
        >
          <div class="min-w-0 flex-1">
            <div class="flex flex-wrap items-center gap-2">
              <span class="truncate text-sm font-semibold text-theme-text">
                {s.device_name || 'Perangkat tanpa nama'}
              </span>
              {#if s.is_trusted}
                <span
                  class="mono-label rounded-full border border-theme-border px-2 py-0.5 text-[10px] text-theme-acid"
                >
                  Dipercaya
                </span>
              {/if}
            </div>
            {#if s.user_agent}
              <p
                class="mt-1 truncate text-xs text-theme-muted"
                title={s.user_agent}
              >
                {s.user_agent}
              </p>
            {/if}
            <p class="mono-label mt-1 text-[10px] text-theme-muted">
              Terakhir aktif {fmtDate(s.last_seen_at)}
            </p>
            <p class="mono-label text-[10px] text-theme-muted">
              Berakhir {fmtDate(s.expires_at)}
            </p>
          </div>
          <button
            type="button"
            onclick={() => revoke(s)}
            disabled={busyId === s.id}
            class="flex h-11 shrink-0 items-center justify-center gap-2 rounded-lg border border-theme-border px-3 text-xs font-semibold text-theme-danger transition-colors duration-200 hover:bg-theme-bg active:scale-[0.97] disabled:opacity-40"
          >
            <Icon name="logout" class="h-4 w-4" />
            {busyId === s.id ? 'Memproses…' : 'Keluarkan'}
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</div>
