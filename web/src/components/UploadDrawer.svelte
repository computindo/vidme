<script>
  import { onDestroy } from 'svelte';
  import { appState } from '../lib/state.svelte.js';
  import { uploadTusFile } from '../lib/tus.js';
  import { formatBytes } from '../lib/utils.js';
  import Icon from './Icon.svelte';
  import UploadQueueItem from './upload/UploadQueueItem.svelte';

  let fileInput = $state(null);
  let isDragging = $state(false);
  let isUploading = $state(false);
  let uploadQueue = $state([]);
  let interpolationTimer = null;

  const stagedCount = $derived(uploadQueue.filter((q) => q.status === 'staged').length);

  // vidme-upload-follow (15-12-26): pola lirik — daftar antrian menarik kembali
  // ke kartu yang SEDANG diunggah tiap antrian pindah (video selesai -> berikutnya).
  // Tanpa highlight; hanya scroll. Kartu dikoleksi via aksi trackCard.
  const activeUploadId = $derived(
    uploadQueue.find((q) => q.status === 'uploading')?.id ?? null
  );
  const cardEls = new Map();

  function trackCard(node, id) {
    cardEls.set(id, node);
    return {
      destroy() {
        cardEls.delete(id);
      },
    };
  }

  $effect(() => {
    const id = activeUploadId;
    if (!id) return;
    const el = cardEls.get(id);
    if (el) el.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
  });

  function handleFileSelect(files) {
    if (!files || files.length === 0) return;
    for (const f of Array.from(files)) {
      const cleanName = f.name.replace(/\.[^.]+$/, '');
      uploadQueue.push({
        id: Math.random().toString(36).slice(2),
        file: f,
        name: f.name,
        title: cleanName,
        folderId: appState.activeFolderId || '',
        size: f.size,
        progress: 0,
        bytesSent: 0,
        bytesTotal: f.size,
        displayProgress: 0,
        speed: 0,
        eta: 0,
        chunkSize: 0,
        chunkTarget: 0,
        chunkIndex: 0,
        displayEta: 0,
        anchorSent: 0,
        anchorAt: Date.now(),
        status: 'staged',
        error: null,
        controller: new AbortController(),
      });
    }
    if (fileInput) fileInput.value = '';
  }

  function cancelUpload(item) {
    if (item.status === 'uploading') {
      item.controller.abort();
    }
    item.status = 'cancelled';
    uploadQueue = uploadQueue.filter((q) => q.id !== item.id);
    if (!uploadQueue.some((q) => q.status === 'uploading' || q.status === 'queued')) {
      stopInterpolationTimer();
    }
  }

  function startUploadAll() {
    let hasStaged = false;
    for (const item of uploadQueue) {
      if (item.status === 'staged') {
        item.status = 'queued';
        hasStaged = true;
      }
    }
    if (hasStaged) {
      startInterpolationTimer();
      processQueue();
    }
  }

  function startInterpolationTimer() {
    if (interpolationTimer) return;
    interpolationTimer = setInterval(() => {
      const active = uploadQueue.find((u) => u.status === 'uploading');
      if (!active) {
        if (!isUploading) stopInterpolationTimer();
        return;
      }
      if (active.speed > 0 && active.bytesTotal > 0) {
        const dt = (Date.now() - active.anchorAt) / 1000;
        // vidme-tus-display (07-12-26): clamp ke jendela chunk yang sedang
        // terbang (chunkTarget dari onChunkStart). Tanpa ini GUI melampaui
        // chunk terkonfirmasi server (mis. tampil 7.4MB padahal chunk-2 belum
        // landed; yang benar setelah landed = 12MiB kumulatif).
        const ceiling = active.chunkTarget > active.anchorSent
          ? Math.min(active.chunkTarget, active.bytesTotal)
          : active.bytesTotal;
        const interpolated = Math.min(ceiling, active.anchorSent + active.speed * dt);
        // vidme-tus-display v2 (08-12-26): interpolasi HANYA utk bar halus + ETA.
        // Angka MB utama = offset server keras (bytesSent), snap tiap chunk landing.
        active.displayProgress = Math.round((interpolated / active.bytesTotal) * 100);
        active.displayEta = Math.max(0, Math.round((active.bytesTotal - interpolated) / active.speed));
      }
    }, 1000);
  }

  function stopInterpolationTimer() {
    if (interpolationTimer) {
      clearInterval(interpolationTimer);
      interpolationTimer = null;
    }
  }

  onDestroy(() => {
    stopInterpolationTimer();
  });

  async function processQueue() {
    if (isUploading) return;
    const nextItem = uploadQueue.find((item) => item.status === 'queued');
    if (!nextItem) {
      stopInterpolationTimer();
      return;
    }

    isUploading = true;
    nextItem.status = 'uploading';
    nextItem.anchorAt = Date.now();
    nextItem.anchorSent = 0;
    startInterpolationTimer();

    try {
      await uploadTusFile(
        nextItem.file,
        nextItem.folderId || null,
        (prog) => {
          nextItem.bytesSent = prog.offset;
          nextItem.bytesTotal = prog.total;
          nextItem.progress = prog.progress;
          nextItem.speed = prog.speed;
          nextItem.eta = prog.eta;
          nextItem.chunkSize = prog.chunkSize;
          nextItem.chunkIndex = prog.chunkIndex;
          nextItem.anchorSent = prog.offset;
          nextItem.anchorAt = Date.now();
          nextItem.displayProgress = prog.progress;
          nextItem.displayEta = prog.eta;

          let entry = appState.activeUploads.find((u) => u.id === nextItem.id);
          if (!entry) {
            entry = {
              id: nextItem.id,
              title: nextItem.title || nextItem.name,
              progress: prog.progress,
              speed: prog.speed,
              eta: prog.eta,
            };
            appState.activeUploads = [...appState.activeUploads, entry];
          } else {
            entry.title = nextItem.title || nextItem.name;
            entry.progress = prog.progress;
            entry.speed = prog.speed;
            entry.eta = prog.eta;
          }
        },
        nextItem.controller.signal,
        nextItem.title,
        // vidme-tus-display (07-12-26): catat jendela chunk in-flight untuk clamp GUI.
        (info) => {
          nextItem.chunkSize = info.chunkSize;
          nextItem.chunkTarget = info.chunkEnd;
        }
      );
      nextItem.status = 'done';
      nextItem.displayProgress = 100;
      appState.addToast(`Upload selesai: ${nextItem.title || nextItem.name}`, 'success');
      appState.loadVideos();
    } catch (err) {
      if (nextItem.controller.signal.aborted) {
        nextItem.status = 'cancelled';
      } else {
        nextItem.status = 'error';
        nextItem.error = err.message;
        appState.addToast(`Gagal: ${err.message}`, 'error');
      }
    } finally {
      appState.activeUploads = appState.activeUploads.filter((u) => u.id !== nextItem.id);
      isUploading = false;
      processQueue();
    }
  }
</script>

{#if appState.uploadDrawerOpen}
  <div class="fixed inset-0 z-50 flex items-end justify-center bg-black/60 backdrop-blur-sm sm:items-center sm:p-4">
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Upload Video"
      tabindex="-1"
      class="drawer-panel w-full max-w-xl rounded-t-2xl border border-theme-border bg-theme-surface p-6 shadow-2xl sm:rounded-2xl"
    >
      <div class="flex items-center justify-between border-b border-theme-border pb-4">
        <h3 class="flex items-center gap-2 text-lg font-bold tracking-tight text-theme-text">
          <Icon name="upload" class="h-5 w-5 text-theme-accent" />
          <span>Upload Video</span>
        </h3>
        <button
          type="button"
          onclick={() => (appState.uploadDrawerOpen = false)}
          aria-label="Tutup drawer upload"
          class="-mr-2 flex h-11 w-11 items-center justify-center rounded-lg text-theme-muted transition-colors duration-200 hover:bg-theme-card hover:text-theme-text active:scale-[0.97]"
        >
          <Icon name="close" class="h-5 w-5" />
        </button>
      </div>

      <div
        role="region"
        aria-label="Area unggah berkas"
        class="mt-4 flex flex-col items-center justify-center rounded-xl border-2 border-dashed p-8 text-center transition-colors duration-200 {isDragging
          ? 'border-theme-accent bg-theme-card'
          : 'border-theme-border bg-theme-bg hover:border-theme-accent-2'}"
        ondragover={(e) => {
          e.preventDefault();
          isDragging = true;
        }}
        ondragleave={() => (isDragging = false)}
        ondrop={(e) => {
          e.preventDefault();
          isDragging = false;
          handleFileSelect(e.dataTransfer.files);
        }}
      >
        <Icon name="upload" class="h-9 w-9 text-theme-muted" />
        <p class="mt-3 text-sm font-medium text-theme-text">
          Tarik &amp; lepas file video ke sini, atau
        </p>
        <button
          type="button"
          onclick={() => fileInput?.click()}
          class="mt-3 rounded-xl bg-theme-accent px-5 py-2.5 text-xs font-semibold text-white transition-colors duration-200 hover:bg-theme-accent-hover active:scale-[0.97]"
        >
          Pilih File
        </button>
        <input
          bind:this={fileInput}
          type="file"
          multiple
          class="hidden"
          onchange={(e) => handleFileSelect(e.target.files)}
        />
        <p class="mt-3 text-[11px] text-theme-muted">
          Format wajib: MP4 (Codec H.264). Protokol TUS resumable.
        </p>
      </div>

      {#if uploadQueue.length > 0}
        <div class="mt-6 max-h-56 space-y-3 overflow-y-auto pr-1">
          {#each uploadQueue as item (item.id)}
            <div use:trackCard={item.id}>
              <UploadQueueItem {item} onCancel={() => cancelUpload(item)} />
            </div>
          {/each}
        </div>
      {/if}

      <div class="mt-6 flex items-center justify-between gap-3">
        {#if stagedCount > 0}
          <button
            type="button"
            onclick={startUploadAll}
            disabled={isUploading}
            class="flex items-center gap-2 rounded-xl bg-theme-accent px-5 py-2.5 text-xs font-semibold text-white transition-colors duration-200 hover:bg-theme-accent-hover active:scale-[0.97] disabled:opacity-50"
          >
            <Icon name="play" class="h-4 w-4" filled />
            <span>Mulai Upload ({stagedCount})</span>
          </button>
        {:else if isUploading}
          <span class="flex items-center gap-2 text-xs font-medium text-theme-accent">
            <Icon name="spinner" class="h-4 w-4 animate-spin" />
            <span>Mengunggah antrian...</span>
          </span>
        {:else}
          <span class="mono-label text-theme-muted">
            {uploadQueue.length > 0 ? `${uploadQueue.length} berkas di antrian` : 'Belum ada berkas'}
          </span>
        {/if}

        <button
          type="button"
          onclick={() => (appState.uploadDrawerOpen = false)}
          class="rounded-xl border border-theme-border px-4 py-2 text-xs font-semibold text-theme-text transition-colors duration-200 hover:bg-theme-card active:scale-[0.97]"
        >
          Tutup
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .drawer-panel {
    animation: drawer-in 180ms cubic-bezier(0.16, 1, 0.3, 1);
  }
  @keyframes drawer-in {
    from {
      opacity: 0;
      transform: scale(0.95);
    }
    to {
      opacity: 1;
      transform: scale(1);
    }
  }
</style>
