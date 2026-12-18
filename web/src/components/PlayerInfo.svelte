<script>
  import { appState } from "../lib/state.svelte.js";
  import { auth } from "../lib/auth.svelte.js";
  import { updateVideoTitle, setVideoTags, deleteVideo } from "../lib/api.js";
  import { fmt, slugify } from "../lib/utils.js";
  import Icon from "./Icon.svelte";

  // vidme-v020-playerinfo: panel info di bawah video teater — judul (edit
  // inline), metadata, tag, dan aksi. Semua mutasi digated auth.canEdit.
  const video = $derived(appState.activeVideo);
  const canEdit = $derived(auth.canEdit(video));

  let isEditingTitle = $state(false);
  let editedTitle = $state("");
  let tagInput = $state("");
  let busy = $state(false);
  let syncedId = $state(null);

  const videoTagChips = $derived(
    video?.tags
      ? video.tags.split(",").map((t) => t.trim()).filter(Boolean).slice(0, 5)
      : []
  );

  const normTags = (s) =>
    String(s || "")
      .split(",")
      .map((t) => t.trim().toLowerCase())
      .filter(Boolean)
      .join(",");

  // Sinkron input hanya saat video berganti — SSE yang memperbarui video aktif
  // tidak boleh menimpa ketikan pengguna.
  $effect(() => {
    if (!video) return;
    if (syncedId !== video.id) {
      syncedId = video.id;
      isEditingTitle = false;
      editedTitle = video.title || "";
      tagInput = video.tags || "";
    }
  });

  function startEdit() {
    if (!canEdit || !video) return;
    editedTitle = video.title || "";
    isEditingTitle = true;
  }

  async function saveTitle() {
    const next = editedTitle.trim();
    isEditingTitle = false;
    if (!video || !next || next === video.title) return;
    try {
      const res = await updateVideoTitle(video.id, next);
      appState.updateVideoInState(res && res.id ? res : { ...video, title: next });
      appState.addToast("Judul tersimpan", "success");
    } catch (err) {
      appState.addToast(err?.message || "Gagal menyimpan judul", "error");
    }
  }

  function onTitleKeydown(e) {
    if (e.key === "Enter") {
      e.preventDefault();
      e.stopPropagation();
      saveTitle();
    } else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      isEditingTitle = false;
    }
  }

  async function saveTags() {
    if (!video) return;
    const next = normTags(tagInput);
    tagInput = next;
    if (next === normTags(video.tags)) return;
    busy = true;
    try {
      const res = await setVideoTags(video.id, next);
      appState.updateVideoInState(res && res.id ? res : { ...video, tags: next });
      appState.addToast("Tag tersimpan", "success");
    } catch (err) {
      appState.addToast(err?.message || "Gagal menyimpan tag", "error");
    } finally {
      busy = false;
    }
  }

  async function copyLink() {
    if (!video) return;
    try {
      await navigator.clipboard.writeText(`${location.origin}/v/${video.id}`);
      appState.addToast("Link disalin", "success");
    } catch {
      appState.addToast("Gagal menyalin link", "error");
    }
  }

  async function handleDelete() {
    if (!video || !canEdit) return;
    const ok = await appState.askConfirm({
      title: `Hapus video "${video.title}"?`,
      message: "Video dan file turunannya akan dihapus permanen.",
      confirmLabel: "Hapus video",
    });
    if (!ok) return;
    busy = true;
    try {
      await deleteVideo(video.id);
      appState.closeVideo();
      appState.addToast("Video dihapus", "success");
      await appState.loadVideos();
    } catch (err) {
      appState.addToast(err?.message || "Gagal menghapus video", "error");
    } finally {
      busy = false;
    }
  }

  const dateLabel = $derived(
    video?.created_at
      ? new Date(video.created_at).toLocaleDateString("id-ID", {
          day: "numeric",
          month: "short",
          year: "numeric",
        })
      : "-"
  );
</script>

{#if video}
  <section
    class="rounded-2xl border border-theme-border bg-theme-surface p-5 shadow-sm md:p-6"
    aria-label="Info video"
  >
    {#if isEditingTitle}
      <div class="flex items-center gap-2">
        <input
          type="text"
          bind:value={editedTitle}
          onkeydown={onTitleKeydown}
          aria-label="Judul video"
          class="min-w-0 flex-1 rounded-lg border border-theme-border bg-theme-bg px-3 py-2 text-xl font-bold tracking-tight text-theme-text focus:border-theme-accent md:text-2xl"
        />
        <button
          type="button"
          onclick={saveTitle}
          class="h-11 rounded-lg bg-theme-accent px-4 text-sm font-semibold text-white transition-colors hover:bg-theme-accent-hover active:scale-[0.97]"
        >
          Simpan
        </button>
      </div>
    {:else}
      <div class="group/title flex items-start gap-2">
        {#if canEdit}
          <button
            type="button"
            onclick={startEdit}
            title="Klik untuk ubah judul"
            class="text-left text-xl font-bold tracking-tight text-theme-text transition-colors hover:text-theme-accent md:text-2xl active:scale-[0.97]"
          >
            {video.title || "Tanpa judul"}
          </button>
          <button
            type="button"
            onclick={startEdit}
            aria-label="Ubah judul"
            class="flex h-11 w-11 shrink-0 items-center justify-center rounded-lg text-theme-muted transition-colors hover:bg-theme-card hover:text-theme-accent active:scale-[0.97]"
          >
            <Icon name="edit" class="h-4 w-4" />
          </button>
        {:else}
          <h2 class="text-xl font-bold tracking-tight text-theme-text md:text-2xl">
            {video.title || "Tanpa judul"}
          </h2>
        {/if}
      </div>
    {/if}

    <dl class="mt-4 flex flex-wrap items-center gap-x-6 gap-y-3 text-sm text-theme-text">
      <div class="flex items-center gap-2">
        <dt class="mono-label text-theme-muted">Durasi</dt>
        <dd class="tabular">{fmt(video.duration)}</dd>
      </div>
      <div class="flex items-center gap-2">
        <dt class="mono-label text-theme-muted">Ukuran</dt>
        <dd class="tabular">
          {video.size_bytes ? (video.size_bytes / 1024 / 1024).toFixed(1) + " MB" : "-"}
        </dd>
      </div>
      <div class="flex items-center gap-2">
        <dt class="mono-label text-theme-muted">Orientasi</dt>
        <dd>{video.is_portrait ? "Portrait" : "Landscape"}</dd>
      </div>
      <div class="flex items-center gap-2">
        <dt class="mono-label text-theme-muted">Tanggal</dt>
        <dd class="tabular">{dateLabel}</dd>
      </div>
    </dl>

    {#if videoTagChips.length > 0 || canEdit}
      <div class="mt-5 border-t border-theme-border pt-4">
        {#if videoTagChips.length > 0}
          <div class="mb-3 flex flex-wrap gap-1.5">
            {#each videoTagChips as tag (tag)}
              <button
                type="button"
                onclick={() => appState.navigate(`/tag/${slugify(tag)}`)}
                title={`Lihat tag #${tag}`}
                class="flex min-h-9 items-center gap-1 rounded-lg bg-theme-bg px-2.5 py-1 text-xs text-theme-muted transition-colors hover:text-theme-accent active:scale-[0.97]"
              >
                <Icon name="tag" class="h-3.5 w-3.5" />
                <span>#{tag}</span>
              </button>
            {/each}
          </div>
        {/if}

        {#if canEdit}
          <div class="flex items-center gap-2">
            <Icon name="tag" class="hidden h-4 w-4 shrink-0 text-theme-muted sm:block" />
            <input
              type="text"
              bind:value={tagInput}
              placeholder="Tag dipisah koma, mis. journey,trip"
              aria-label="Tag video"
              onkeydown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  saveTags();
                }
              }}
              disabled={busy}
              class="min-w-0 flex-1 rounded-lg border border-theme-border bg-theme-bg px-3 py-2 text-sm text-theme-text placeholder:text-theme-muted focus:border-theme-accent disabled:opacity-50"
            />
            <button
              type="button"
              onclick={saveTags}
              disabled={busy}
              class="h-11 shrink-0 rounded-lg bg-theme-accent px-4 text-sm font-semibold text-white transition-colors hover:bg-theme-accent-hover disabled:opacity-50 active:scale-[0.97]"
            >
              Simpan Tag
            </button>
          </div>
        {/if}
      </div>
    {/if}

    <div class="mt-5 flex flex-wrap items-center gap-2 border-t border-theme-border pt-4">
      <button
        type="button"
        onclick={copyLink}
        class="flex h-11 items-center gap-2 rounded-lg border border-theme-border bg-theme-card px-4 text-sm font-medium text-theme-text transition-colors hover:border-theme-accent hover:text-theme-accent active:scale-[0.97]"
      >
        <Icon name="copy" class="h-4 w-4" />
        <span>Salin link</span>
      </button>

      <a
        href={`/download/${video.id}`}
        download
        class="flex h-11 items-center gap-2 rounded-lg border border-theme-border bg-theme-card px-4 text-sm font-medium text-theme-text transition-colors hover:border-theme-accent hover:text-theme-accent active:scale-[0.97]"
      >
        <Icon name="download" class="h-4 w-4" />
        <span>Unduh</span>
      </a>

      {#if canEdit}
        <button
          type="button"
          onclick={handleDelete}
          disabled={busy}
          class="flex h-11 items-center gap-2 rounded-lg border border-theme-border bg-theme-card px-4 text-sm font-medium text-theme-text transition-colors hover:border-theme-danger hover:text-theme-danger disabled:opacity-50 active:scale-[0.97]"
        >
          <Icon name="trash" class="h-4 w-4" />
          <span>Hapus</span>
        </button>
      {/if}
    </div>
  </section>
{/if}
