<script>
  import { appState } from "../lib/state.svelte.js";

  // vidme-confirm-modal (07-12-26): modal SATU untuk confirm + input.
  // Dipasang sekali di App.svelte; dipicu via appState.askConfirm/askInput.
  // Semua jalur keluar melewati resolveConfirm agar promise pemanggil tidak hang.

  let inputValue = $state("");
  let inputEl = $state(null);
  let cancelBtnEl = $state(null);

  const req = $derived(appState.confirmRequest);
  const busy = $derived(appState._confirmBusy);

  // Fokus awal: input mode -> field teks; confirm mode -> tombol Batal (aman).
  // vidme-askinput-initial (16-12-26): mode input terisi initialValue bila ada (rename folder).
  $effect(() => {
    if (!req) return;
    const mode = req.mode;
    inputValue = mode === "input" ? (req.initialValue ?? "") : "";
    queueMicrotask(() => {
      if (mode === "input") inputEl?.focus();
      else cancelBtnEl?.focus();
    });
  });

  function cancel() {
    if (busy) return;
    appState.resolveConfirm(req?.mode === "input" ? null : false);
  }

  function confirm() {
    if (busy || !req) return;
    if (req.mode === "input") {
      const v = inputValue.trim();
      appState.resolveConfirm(v ? v : null);
    } else {
      appState.resolveConfirm(true);
    }
  }

  function onKeydown(e) {
    if (!req) return;
    if (e.key === "Escape") {
      e.preventDefault();
      cancel();
    } else if (e.key === "Enter" && req.mode === "input") {
      e.preventDefault();
      confirm();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

{#if req}
  <div class="fixed inset-0 z-[100] flex items-center justify-center p-4">
    <button
      type="button"
      tabindex="-1"
      aria-label="Tutup dialog"
      onclick={cancel}
      class="absolute inset-0 cursor-default bg-black/70 backdrop-blur-sm"
    ></button>

    <div
      role="dialog"
      aria-modal="true"
      aria-label={req.title}
      tabindex="-1"
      class="dialog-panel relative w-full max-w-sm rounded-2xl border border-theme-border bg-theme-surface p-5 shadow-2xl"
    >
      <h3 class="text-base font-bold tracking-tight text-theme-text">{req.title}</h3>

      {#if req.mode === "input"}
        <input
          bind:this={inputEl}
          bind:value={inputValue}
          type="text"
          placeholder={req.placeholder}
          aria-label={req.title}
          disabled={busy}
          class="mt-3 w-full rounded-xl border border-theme-border bg-theme-bg px-3 py-2.5 text-sm text-theme-text outline-none transition-colors duration-200 placeholder:text-theme-muted focus:border-theme-accent disabled:opacity-40"
        />
      {:else}
        <p class="mt-2 whitespace-pre-line text-sm text-theme-muted">{req.message}</p>
      {/if}

      <div class="mt-5 flex items-center justify-end gap-2">
        <button
          bind:this={cancelBtnEl}
          type="button"
          disabled={busy}
          onclick={cancel}
          class="h-11 rounded-xl border border-theme-border bg-theme-card px-4 text-xs font-semibold text-theme-text transition-colors duration-200 hover:border-theme-accent active:scale-[0.97] disabled:opacity-40"
        >
          {req.cancelLabel}
        </button>
        <button
          type="button"
          disabled={busy}
          onclick={confirm}
          class="h-11 rounded-xl px-4 text-xs font-semibold text-white transition-colors duration-200 hover:bg-theme-accent-hover active:scale-[0.97] disabled:opacity-40 {req.danger
            ? 'bg-theme-danger'
            : 'bg-theme-accent'}"
        >
          {busy ? "Memproses…" : req.mode === "input" ? req.submitLabel : req.confirmLabel}
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .dialog-panel {
    animation: dialog-in 180ms cubic-bezier(0.16, 1, 0.3, 1);
    transform-origin: center;
  }
  @keyframes dialog-in {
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
