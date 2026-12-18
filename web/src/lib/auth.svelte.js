// vidme-v020-auth: identitas sesi + gating role. Sumber tunggal untuk UI:
// tamu (user null), uploader, admin. 401 dari apiFetch masuk ke handler global.
import { apiFetch, setUnauthorizedHandler, fetchMe, login as apiLogin, logout as apiLogout } from './api.js';

class AuthState {
  user = $state(null);
  ready = $state(false);
  loginOpen = $state(false);

  get isAuthed() {
    return !!this.user;
  }

  get isAdmin() {
    return this.user?.role === 'admin';
  }

  get canWrite() {
    return !!this.user;
  }

  /** Uploader may only edit their own videos; admin everything. */
  canEdit(video) {
    if (!this.user) return false;
    if (this.user.role === 'admin') return true;
    return !!video && video.uploaded_by === this.user.id;
  }

  async bootstrap() {
    try {
      // /api/auth/me 401 = tamu biasa, bukan alasan membuka modal login.
      this.user = await fetchMe();
    } catch {
      this.user = null;
    } finally {
      this.ready = true;
    }
  }

  async login(username, password, trustDevice) {
    const res = await apiLogin(username, password, trustDevice);
    this.user = res.user;
    this.loginOpen = false;
    return res.user;
  }

  async logout() {
    try {
      await apiLogout();
    } catch {
      /* logout idempotent di backend; abaikan kegagalan jaringan */
    }
    this.user = null;
  }

  requireLogin() {
    this.loginOpen = true;
  }

  closeLogin() {
    this.loginOpen = false;
  }
}

export const auth = new AuthState();

setUnauthorizedHandler(() => {
  auth.user = null;
  auth.loginOpen = true;
});
