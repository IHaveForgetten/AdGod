import { apiFetch, esc, toast } from "../api";
import { t } from "../i18n";
import { ICON_LOGO } from "../icons";

export function renderLoginPage(container: HTMLElement, onSuccess: () => void): void {
  container.innerHTML = `
    <div class="center-page">
      <form class="login-card" id="login-form">
        <div style="display:flex;align-items:center;gap:10px;margin-bottom:8px;">
          ${ICON_LOGO}
          <h2 style="margin:0;font-size:19px;">${esc(t("loginTitle"))}</h2>
        </div>
        <p class="muted small" style="margin:0 0 18px;">${esc(t("loginSub"))}</p>
        <div class="field">
          <label>${esc(t("username"))}</label>
          <input class="input" id="l-user" name="username" required autocomplete="username" value="admin" />
        </div>
        <div class="field">
          <label>${esc(t("password"))}</label>
          <input class="input" id="l-pass" name="password" type="password" required autocomplete="current-password" />
        </div>
        <div id="l-err" class="small text-danger mb-2" style="min-height:16px;"></div>
        <button class="btn btn-primary" style="width:100%;" type="submit">${esc(t("signIn"))}</button>
      </form>
    </div>
  `;

  const form = container.querySelector("#login-form") as HTMLFormElement;
  const errBox = container.querySelector("#l-err") as HTMLElement;
  form.addEventListener("submit", async (e) => {
    e.preventDefault();
    errBox.textContent = "";
    const name = (container.querySelector("#l-user") as HTMLInputElement).value.trim();
    const password = (container.querySelector("#l-pass") as HTMLInputElement).value;
    try {
      await apiFetch("/control/login", {
        method: "POST",
        body: JSON.stringify({ name, password }),
      });
      toast("OK");
      onSuccess();
    } catch (err: any) {
      errBox.textContent = err.message || "Login failed";
    }
  });
}
