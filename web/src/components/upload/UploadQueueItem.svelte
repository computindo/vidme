<script>
  // vidme-v020-aurora: kartu antrian upload (dipindah dari UploadDrawer).
  // Props: item (objek antrian yang dimutasi induk), onCancel.
  import Icon from '../Icon.svelte';
  import { appState } from '../../lib/state.svelte.js';
  import { formatBytes, fmtEta } from '../../lib/utils.js';

  let { item, onCancel } = $props();

  const barPct = $derived(
    Math.max(0, Math.min(100, item.displayProgress || item.progress || 0))
  );
  const label = $derived(item.title || item.name);
</script>

<div class="rounded-xl border border-theme-border bg-theme-card p-3">
  <div class="flex items-start justify-between gap-2">
    {#if item.status === 'staged'}
      <div class="flex min-w-0 flex-1 flex-col gap-1.5">
        <input
          type="text"
          bind:value={item.title}
          placeholder="Judul video"
          aria-label="Judul video"
          class="w-full rounded-lg border border-theme-border bg-theme-bg px-2.5 py-1.5 text-xs text-theme-text outline-none transition-colors duration-200 focus:border-theme-accent"
        />
        <div class="flex flex-wrap items-center gap-2">
          <select
            bind:value={item.folderId}
            aria-label="Folder tujuan"
            class="rounded-lg border border-theme-border bg-theme-bg px-2 py-1 text-[11px] text-theme-text outline-none transition-colors duration-200 focus:border-theme-accent"
          >
            <option value="">Tanpa Folder</option>
            {#each appState.folders as f (f.id)}
              <option value={f.id}>{f.name}</option>
            {/each}
          </select>
          <span class="mono-label truncate text-theme-muted">
            {item.name} &bull; {formatBytes(item.size)}
          </span>
        </div>
      </div>
    {:else}
      <div class="flex min-w-0 flex-1 flex-col">
        <span class="truncate text-xs font-semibold text-theme-text">{label}</span>
        <span class="mono-label text-theme-muted">{formatBytes(item.size)}</span>
      </div>
    {/if}

    <button
      type="button"
      onclick={onCancel}
      aria-label="Batalkan {label}"
      title="Batalkan"
      class="-mr-1 -mt-1 flex h-11 w-11 shrink-0 items-center justify-center rounded-lg text-theme-muted transition-colors duration-200 hover:bg-theme-bg hover:text-theme-text active:scale-[0.97]"
    >
      <Icon name="close" class="h-4 w-4" />
    </button>
  </div>

  {#if item.status === 'uploading'}
    <div class="mt-1 h-2 w-full overflow-hidden rounded-full bg-theme-bg">
      <div
        class="h-full rounded-full bg-theme-accent transition-[width] duration-300 ease-craft-standard"
        style="width: {barPct}%"
      ></div>
    </div>
    <div class="mt-1.5 flex flex-wrap items-center justify-between gap-x-3 text-[11px]">
      <span class="tabular font-medium text-theme-text">
        {formatBytes(item.bytesSent || 0)} / {formatBytes(item.size)} &bull; {item.progress}%
      </span>
      <span class="tabular text-theme-muted">
        {formatBytes(item.speed || 0)}/s &bull; ETA {fmtEta(item.displayEta || item.eta)}
      </span>
    </div>
    {#if item.speed > 0 && item.chunkSize > 0}
      <div class="mono-label mt-1 tabular text-theme-muted">
        chunk #{item.chunkIndex + 1} &bull; {formatBytes(item.chunkSize)}
      </div>
    {/if}
  {:else if item.status === 'staged'}
    <div class="mt-2 flex items-center gap-1.5 text-[11px] text-theme-accent-2">
      <Icon name="edit" class="h-3.5 w-3.5" />
      <span>Siap diunggah &bull; tekan Mulai Upload</span>
    </div>
  {:else if item.status === 'queued'}
    <div class="mt-2 flex items-center gap-1.5 text-[11px] text-theme-muted">
      <Icon name="hourglass" class="h-3.5 w-3.5" />
      <span>Menunggu giliran antrian</span>
    </div>
  {:else if item.status === 'done'}
    <div class="mt-2 flex items-center gap-1.5 text-[11px] font-medium text-theme-acid">
      <Icon name="check-circle" class="h-3.5 w-3.5" />
      <span>Selesai &bull; siap diproses server</span>
    </div>
  {:else if item.status === 'error'}
    <div class="mt-2 flex items-start gap-1.5 text-[11px] text-theme-danger">
      <Icon name="alert" class="mt-px h-3.5 w-3.5 shrink-0" />
      <span class="min-w-0 break-words">Gagal: {item.error}</span>
    </div>
  {/if}
</div>
