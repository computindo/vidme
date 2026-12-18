<script>
  import { appState } from "../lib/state.svelte.js";
  import Icon from "./Icon.svelte";

  const ICON = { error: "alert", success: "check-circle", info: "info" };
</script>

<div
  class="pointer-events-none fixed bottom-24 right-4 z-[70] flex max-w-[min(22rem,calc(100vw-2rem))] flex-col items-end gap-2 md:bottom-6"
  role="status"
  aria-live="polite"
>
  {#each appState.toasts as toast (toast.id)}
    <div
      class="toast-in pointer-events-auto flex w-full items-start gap-2.5 rounded-2xl border border-theme-border bg-theme-surface px-4 py-3 text-sm font-medium shadow-2xl backdrop-blur-xl {toast.type ===
      'error'
        ? 'text-theme-danger'
        : toast.type === 'success'
          ? 'text-theme-acid'
          : 'text-theme-text'}"
    >
      <Icon name={ICON[toast.type] || "info"} class="mt-px h-[18px] w-[18px] shrink-0" />
      <span class="min-w-0 flex-1 break-words text-theme-text">{toast.message}</span>
    </div>
  {/each}
</div>

<style>
  @keyframes toast-in {
    from {
      opacity: 0;
      transform: translateY(10px) scale(0.97);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }

  .toast-in {
    animation: toast-in 0.22s cubic-bezier(0.16, 1, 0.3, 1) both;
  }
</style>
