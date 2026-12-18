<script>
  import Icon from "./Icon.svelte";
  import { theme, toggleTheme } from "../lib/theme.svelte.js";

  const isLight = $derived(theme.theme === "light");
  const label = $derived(isLight ? "Ganti ke tema gelap" : "Ganti ke tema terang");
</script>

<button
  type="button"
  onclick={toggleTheme}
  aria-label={label}
  title={label}
  class="relative inline-flex h-11 w-20 shrink-0 items-center rounded-full border border-theme-border bg-theme-card p-1 transition-colors duration-200 active:scale-[0.97]"
>
  <span
    aria-hidden="true"
    class="absolute left-1 top-1 h-9 w-9 rounded-full bg-theme-accent transition-transform duration-300 ease-craft-standard {isLight
      ? 'translate-x-[36px]'
      : 'translate-x-0'}"
  ></span>
  <span
    class="relative z-10 flex h-9 w-9 items-center justify-center transition-colors duration-200 {isLight
      ? 'text-theme-muted'
      : 'text-theme-text'}">
    <Icon name="moon" class="h-[18px] w-[18px]" />
  </span>
  <span
    class="relative z-10 flex h-9 w-9 items-center justify-center transition-colors duration-200 {isLight
      ? 'text-theme-text'
      : 'text-theme-muted'}">
    <Icon name="sun" class="h-[18px] w-[18px]" />
  </span>
</button>
