<script>
  import { appState } from "../lib/state.svelte.js";

  // vidme-confirm-modal (07-12-26): modal SATU untuk confirm + input.
  // Dipasang sekali di App.svelte; dipicu via appState.askConfirm/askInput.
  // Semua jalur keluar melewati resolveConfirm agar promise pemanggil tidak hang.

  let inputValue = $state("");
  let inputEl = null;
  let cancelBtnEl = null;

  const req = $derived(appState.confirmRequest);
  const busy = $derived(appState._confirmBusy);

  // Fokus awal: input mode -> field teks; confirm mode -> tombol Batal (aman).
  // vidme-askinput-initial (16-12-26): mode input terisi initialValue bila ada (rename folder).
  $effect(() => {
    if (!req) return;
    inputValue = req.mode === "input" ? (req.initialValue ?? "") : "";
    queueMicrotask(() => {
      if (req.mode === "input") inputEl?.focus();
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

{#if req}
  <div
    class="fixed inset-0 z-[100] flex items-center justify-center bg-black/70 backdrop-blur-sm p-4"
    role="dialog"
    aria-modal="true"
    aria-label={req.title}
    onclick={cancel}
    onkeydown={onKeydown}
  >
    <div
      class="w-full max-w-sm rounded-2xl border border-theme-border bg-[#10182b] p-5 shadow-2xl"
      onclick={(e) => e.stopPropagation()}
    >
      <h3 class="text-base font-bold text-white">{req.title}</h3>

      {#if req.mode === "confirm"}
        <p class="mt-2 whitespace-pre-line text-sm text-slate-300">{req.message}</p>
        <div class="mt-5 flex items-center justify-end gap-2">
          <button
            bind:this={cancelBtnEl}
            type="button"
            disabled={busy}
            onclick={cancel}
            class="rounded-lg border border-slate-700 bg-slate-800 px-4 py-2 text-xs font-semibold text-slate-200 transition-colors hover:bg-slate-700 disabled:opacity-40"
          >
            {req.cancelLabel}
          </button>
          <button
            type="button"
            disabled={busy}
            onclick={confirm}
            class="rounded-lg px-4 py-2 text-xs font-semibold text-white shadow transition-colors disabled:opacity-40 {req.danger
              ? 'bg-red-600 hover:bg-red-500'
              : 'bg-indigo-600 hover:bg-indigo-500'}"
          >
            {busy ? "Memproses…" : req.confirmLabel}
          </button>
        </div>
      {:else}
        <input
          bind:this={inputEl}
          bind:value={inputValue}
          type="text"
          placeholder={req.placeholder}
          disabled={busy}
          class="mt-3 w-full rounded-lg border border-theme-border bg-theme-bg px-3 py-2 text-sm text-white outline-none focus:border-indigo-500 disabled:opacity-40"
        />
        <div class="mt-5 flex items-center justify-end gap-2">
          <button
            type="button"
            disabled={busy}
            onclick={cancel}
            class="rounded-lg border border-slate-700 bg-slate-800 px-4 py-2 text-xs font-semibold text-slate-200 transition-colors hover:bg-slate-700 disabled:opacity-40"
          >
            {req.cancelLabel}
          </button>
          <button
            type="button"
            disabled={busy}
            onclick={confirm}
            class="rounded-lg bg-indigo-600 px-4 py-2 text-xs font-semibold text-white shadow transition-colors hover:bg-indigo-500 disabled:opacity-40"
          >
            {busy ? "Memproses…" : req.submitLabel}
          </button>
        </div>
      {/if}
    </div>
  </div>
{/if}
