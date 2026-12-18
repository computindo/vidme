<script>
  import { appState } from "../lib/state.svelte.js";

  // Logo.svelte — lockup tunggal VidMe (Concept 2 "The Stream Box").
  // Dipakai Navbar & Sidebar; gradId unik per instance karena dua gradient
  // se-id dalam satu DOM tidak valid. Warna ikut token tema (bukan hex).
  let { symbolClass = "h-8 w-8 shrink-0", textClass = "text-xl", gradId = "vidme-grad-vidme" } = $props();
</script>

<a
  href="/"
  onclick={(e) => {
    e.preventDefault();
    appState.navigate("/");
  }}
  aria-label="Vidme — ke beranda"
  class="flex items-center gap-2 {textClass} font-bold tracking-[-0.03em] text-theme-text transition-colors duration-200 active:scale-[0.97]"
>
  <svg class={symbolClass} viewBox="0 0 256 256" fill="none" aria-hidden="true">
    <defs>
      <linearGradient id={gradId} x1="128" y1="24" x2="128" y2="232" gradientUnits="userSpaceOnUse">
        <stop offset="0%" style="stop-color: var(--color-accent-2)" />
        <stop offset="100%" style="stop-color: var(--color-accent)" />
      </linearGradient>
    </defs>
    <path d="M128 24 L218 76 L201 86 L128 44 L55 86 L38 76 Z" fill="url(#{gradId})" />
    <path d="M92 78 L164 78 L128 99 Z" fill="url(#{gradId})" />
    <path d="M38 92 L55 102 L55 170 L118 206 L118 226 L38 180 Z" fill="url(#{gradId})" />
    <path d="M71 95 L118 122 L118 188 L71 161 Z" fill="url(#{gradId})" />
    <path d="M218 92 L218 180 L138 226 L138 206 L201 170 L201 102 Z" fill="url(#{gradId})" />
    <path d="M185 95 L185 161 L138 188 L138 122 Z" fill="url(#{gradId})" />
  </svg>
  <span>Vidme</span>
</a>
