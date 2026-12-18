<script>
  import { listUsers, createUser, updateUser, deleteUser } from '../../lib/api.js';
  import { appState } from '../../lib/state.svelte.js';
  import { auth } from '../../lib/auth.svelte.js';
  import Icon from '../Icon.svelte';

  // vidme-v020-settings-admin: kelola akun. Backend pemilik aturan terakhir
  // (username_taken, self_lockout) — UI cuma menerjemahkan jadi pesan pendek.

  let users = $state([]);
  let loading = $state(true);
  let error = $state('');
  let busy = $state(false);
  let busyId = $state(null);

  let newUsername = $state('');
  let newPassword = $state('');
  let newRole = $state('uploader');

  function fmtDate(value) {
    if (!value) return '—';
    const d = new Date(value);
    if (Number.isNaN(d.getTime())) return String(value);
    return d.toLocaleString('id-ID', { dateStyle: 'medium' });
  }

  function friendly(err) {
    if (err?.code === 'username_taken' || err?.status === 409) return 'Username sudah dipakai.';
    if (err?.code === 'self_lockout') {
      return 'Akunmu sendiri tidak bisa dinonaktifkan, dihapus, atau diturunkan jadi uploader.';
    }
    return err?.message || 'Terjadi kesalahan.';
  }

  async function load() {
    loading = true;
    error = '';
    try {
      const data = await listUsers();
      users = Array.isArray(data) ? data : (data?.items ?? []);
    } catch (err) {
      error = friendly(err);
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    load();
  });

  async function addUser(e) {
    e?.preventDefault();
    if (busy) return;
    const username = newUsername.trim();
    if (!username || !newPassword) {
      error = 'Username dan password wajib diisi.';
      return;
    }
    busy = true;
    error = '';
    try {
      await createUser(username, newPassword, newRole);
      newUsername = '';
      newPassword = '';
      newRole = 'uploader';
      appState.addToast('Pengguna ditambahkan', 'success');
      await load();
    } catch (err) {
      error = friendly(err);
    } finally {
      busy = false;
    }
  }

  async function patch(u, payload, okMsg) {
    busyId = u.id;
    error = '';
    try {
      await updateUser(u.id, payload);
      if (okMsg) appState.addToast(okMsg, 'success');
      await load();
    } catch (err) {
      error = friendly(err);
      await load();
    } finally {
      busyId = null;
    }
  }

  function changeRole(u, role) {
    if (role === u.role) return;
    patch(u, { role }, `Role ${u.username} jadi ${role}`);
  }

  function toggleActive(u) {
    patch(u, { is_active: !u.is_active }, u.is_active ? `${u.username} dinonaktifkan` : `${u.username} diaktifkan`);
  }

  async function resetPassword(u) {
    const pw = await appState.askInput({
      title: `Reset password ${u.username}`,
      placeholder: 'Password baru',
      submitLabel: 'Simpan',
    });
    if (!pw) return;
    await patch(u, { password: pw }, `Password ${u.username} direset`);
  }

  async function removeUser(u) {
    const ok = await appState.askConfirm({
      title: `Hapus ${u.username}?`,
      message: 'Akun hilang permanen. Video yang sudah diunggah tetap tinggal.',
      confirmLabel: 'Hapus',
    });
    if (!ok) return;
    busyId = u.id;
    error = '';
    try {
      await deleteUser(u.id);
      appState.addToast('Pengguna dihapus', 'success');
      await load();
    } catch (err) {
      error = friendly(err);
      await load();
    } finally {
      busyId = null;
    }
  }
</script>

<div class="flex flex-col gap-4">
  <div>
    <h3 class="text-sm font-semibold text-theme-text">Pengguna</h3>
    <p class="text-xs text-theme-muted">Admin bisa semuanya, uploader hanya unggah video sendiri.</p>
  </div>

  <form class="flex flex-col gap-2 sm:flex-row" onsubmit={addUser}>
    <input
      bind:value={newUsername}
      type="text"
      placeholder="Username"
      aria-label="Username baru"
      autocapitalize="none"
      spellcheck="false"
      disabled={busy}
      class="h-11 min-w-0 flex-1 rounded-lg border border-theme-border bg-theme-bg px-3 text-sm text-theme-text transition-colors duration-200 outline-none focus:border-theme-accent disabled:opacity-40"
    />
    <input
      bind:value={newPassword}
      type="password"
      placeholder="Password"
      aria-label="Password baru"
      autocomplete="new-password"
      disabled={busy}
      class="h-11 min-w-0 flex-1 rounded-lg border border-theme-border bg-theme-bg px-3 text-sm text-theme-text transition-colors duration-200 outline-none focus:border-theme-accent disabled:opacity-40"
    />
    <select
      bind:value={newRole}
      disabled={busy}
      aria-label="Role pengguna baru"
      class="h-11 shrink-0 rounded-lg border border-theme-border bg-theme-bg px-3 text-sm text-theme-text transition-colors duration-200 outline-none focus:border-theme-accent disabled:opacity-40"
    >
      <option value="uploader">uploader</option>
      <option value="admin">admin</option>
    </select>
    <button
      type="submit"
      disabled={busy}
      class="flex h-11 shrink-0 items-center justify-center gap-2 rounded-lg bg-theme-accent px-4 text-sm font-semibold text-white transition-colors duration-200 hover:bg-theme-accent-hover active:scale-[0.97] disabled:opacity-50"
    >
      {#if busy}
        <Icon name="spinner" class="h-4 w-4 animate-spin" />
        Menambah…
      {:else}
        <Icon name="plus" class="h-4 w-4" />
        Tambah
      {/if}
    </button>
  </form>

  {#if error}
    <p
      class="flex items-start gap-2 rounded-lg border border-theme-border bg-theme-bg px-3 py-2 text-xs text-theme-danger"
      role="alert"
    >
      <Icon name="alert" class="mt-0.5 h-4 w-4 shrink-0" />
      <span>{error}</span>
    </p>
  {/if}

  {#if loading && !users.length}
    <p class="flex items-center gap-2 py-6 text-sm text-theme-muted">
      <Icon name="spinner" class="h-4 w-4 animate-spin" />
      Memuat pengguna…
    </p>
  {:else if !users.length}
    <p class="rounded-lg border border-theme-border bg-theme-bg px-3 py-6 text-center text-sm text-theme-muted">
      Belum ada pengguna.
    </p>
  {:else}
    <ul class="flex flex-col gap-2">
      {#each users as u (u.id)}
        <li class="flex flex-col gap-3 rounded-xl border border-theme-border bg-theme-card p-3">
          <div class="flex flex-wrap items-center gap-2">
            <span class="truncate text-sm font-semibold text-theme-text">{u.username}</span>
            {#if auth.user?.id === u.id}
              <span class="mono-label rounded-full border border-theme-border px-2 py-0.5 text-[10px] text-theme-acid">
                Kamu
              </span>
            {/if}
            {#if !u.is_active}
              <span class="mono-label rounded-full border border-theme-border px-2 py-0.5 text-[10px] text-theme-danger">
                Nonaktif
              </span>
            {/if}
            <span class="mono-label text-[10px] text-theme-muted">Dibuat {fmtDate(u.created_at)}</span>
          </div>

          <div class="flex flex-wrap items-center gap-2">
            <select
              value={u.role}
              disabled={busyId === u.id}
              aria-label="Role {u.username}"
              onchange={(e) => changeRole(u, e.currentTarget.value)}
              class="h-11 rounded-lg border border-theme-border bg-theme-bg px-3 text-xs text-theme-text transition-colors duration-200 outline-none focus:border-theme-accent disabled:opacity-40"
            >
              <option value="uploader">uploader</option>
              <option value="admin">admin</option>
            </select>

            <button
              type="button"
              disabled={busyId === u.id}
              onclick={() => toggleActive(u)}
              class="flex h-11 items-center gap-2 rounded-lg border border-theme-border px-3 text-xs font-semibold text-theme-text transition-colors duration-200 hover:bg-theme-bg active:scale-[0.97] disabled:opacity-40"
            >
              <Icon name={u.is_active ? 'check-circle' : 'lock'} class="h-4 w-4" />
              {u.is_active ? 'Nonaktifkan' : 'Aktifkan'}
            </button>

            <button
              type="button"
              disabled={busyId === u.id}
              onclick={() => resetPassword(u)}
              class="flex h-11 items-center gap-2 rounded-lg border border-theme-border px-3 text-xs font-semibold text-theme-text transition-colors duration-200 hover:bg-theme-bg active:scale-[0.97] disabled:opacity-40"
            >
              <Icon name="key" class="h-4 w-4" />
              Reset password
            </button>

            <button
              type="button"
              disabled={busyId === u.id}
              onclick={() => removeUser(u)}
              class="ml-auto flex h-11 items-center gap-2 rounded-lg border border-theme-border px-3 text-xs font-semibold text-theme-danger transition-colors duration-200 hover:bg-theme-bg active:scale-[0.97] disabled:opacity-40"
            >
              <Icon name="trash" class="h-4 w-4" />
              Hapus
            </button>
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</div>
