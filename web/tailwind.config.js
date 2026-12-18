// vidme-v020-theme: colours come from CSS variables in src/app.css.
/** @type {import('tailwindcss').Config} */
export default {
  content: ['./index.html', './src/**/*.{svelte,js,ts}'],
  theme: {
    extend: {
      colors: {
        theme: {
          bg: 'var(--color-bg)',
          surface: 'var(--color-surface)',
          card: 'var(--color-card)',
          border: 'var(--color-border)',
          text: 'var(--color-text)',
          muted: 'var(--color-muted)',
          accent: 'var(--color-accent)',
          'accent-hover': 'var(--color-accent-hover)',
          'accent-2': 'var(--color-accent-2)',
          acid: 'var(--color-acid)',
          danger: 'var(--color-danger)',
        },
      },
      fontFamily: {
        sans: ['Inter', 'system-ui', '-apple-system', 'Segoe UI', 'Roboto', 'sans-serif'],
        mono: ['"IBM Plex Mono"', 'ui-monospace', 'SFMono-Regular', 'monospace'],
      },
      transitionTimingFunction: {
        'craft-out': 'cubic-bezier(.16, 1, .3, 1)',
        'craft-standard': 'cubic-bezier(.4, 0, .1, 1)',
      },
    },
  },
  plugins: [],
};
