// vidme-v020-theme: tema dark/light, persist di localStorage['vidme-theme'].
// Nilai awal sudah dipasang index.html (vidme-theme-boot) supaya tanpa FOUC.
const KEY = 'vidme-theme';

function readInitial() {
  if (typeof document === 'undefined') return 'dark';
  return document.documentElement.dataset.theme === 'light' ? 'light' : 'dark';
}

class ThemeState {
  theme = $state(readInitial());

  apply() {
    if (typeof document !== 'undefined') {
      document.documentElement.dataset.theme = this.theme;
    }
  }

  initTheme() {
    this.apply();
  }

  setTheme(next) {
    this.theme = next === 'light' ? 'light' : 'dark';
    this.apply();
    try {
      localStorage.setItem(KEY, this.theme);
    } catch {
      /* storage diblokir: tema tetap jalan untuk sesi ini */
    }
  }

  toggleTheme() {
    this.setTheme(this.theme === 'dark' ? 'light' : 'dark');
  }
}

export const theme = new ThemeState();

export function initTheme() {
  theme.initTheme();
}

export function toggleTheme() {
  theme.toggleTheme();
}
