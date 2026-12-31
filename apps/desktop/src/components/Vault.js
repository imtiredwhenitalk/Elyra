import { invoke } from "../services/tauri.js";

function readBackup(file) {
  if (!file || file.size > 8 * 1024 * 1024) throw new Error("Choose a backup up to 8 MiB.");
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(new Error("Cannot read backup."));
    reader.onload = () => resolve(reader.result.split(",")[1]);
    reader.readAsDataURL(file);
  });
}

export function mountVault(panel) {
  panel.innerHTML = `
    <div class="security-card-heading"><div><h3>Elyra Security Vault</h3>
      <p data-state role="status">Checking vault…</p>
    </div></div>
    <fieldset disabled>
      <p data-mode="system">Create a local vault to move future credential changes here. Import copies saved passwords, tokens and private keys. System originals remain and may become outdated. Without the master password there is no recovery.</p>
      <label data-mode="system locked">Master password
        <input type="password" autocomplete="off" data-password maxlength="1024">
      </label>
      <label data-mode="system">Confirm password (12 characters minimum)
        <input type="password" autocomplete="off" data-confirm maxlength="1024">
      </label>
      <div class="vault-actions">
        <button type="button" class="security-action" data-mode="system" data-action="import">Create and import</button>
        <button type="button" class="security-action" data-mode="system" data-action="create">Create empty vault</button>
        <button type="button" class="security-action" data-mode="locked" data-action="unlock">Unlock</button>
        <button type="button" class="security-action" data-mode="unlocked" data-action="lock">Lock now</button>
        <button type="button" class="security-action" data-mode="unlocked" data-action="backup">Save encrypted backup</button>
      </div>
      <details data-mode="system unlocked">
        <summary>Restore encrypted backup</summary>
        <p>Use a matching workspace. Only missing secrets are added. A new vault uses the backup password. Restoring can reactivate old credentials.</p>
        <input type="file" aria-label="Vault backup" accept=".elyravault">
        <label>Backup master password<input type="password" autocomplete="off" data-source></label>
        <button type="button" class="security-action" data-action="restore">Restore missing entries</button>
      </details>
    </fieldset>
    <p role="status" data-message></p>`;
  const find = (selector) => panel.querySelector(selector);
  const fields = find("fieldset");
  const message = find("[data-message]");
  const clear = () => panel.querySelectorAll("input").forEach((input) => { input.value = ""; });
  let state;
  let busy = false;
  let version = 0;
  async function refresh() {
    const request = ++version;
    let mode;
    try { mode = await invoke("vault_status"); } catch { mode = "unavailable"; }
    if (request !== version) return;
    if (state !== mode) {
      clear();
      find("details").open = false;
      if (state === "unlocked" && mode === "locked") message.textContent = "";
      state = mode;
    }
    const labels = {
      system: "Using the system keyring",
      locked: "Locked · Unlock to use saved credentials",
      unlocked: "Unlocked · Locks 5 minutes after unlock, even during sync",
    };
    find("[data-state]").textContent = labels[mode] || "Vault unavailable. Use the desktop app.";
    fields.hidden = !Object.hasOwn(labels, mode);
    fields.disabled = busy || fields.hidden;
    panel.querySelectorAll("[data-mode]").forEach((el) => {
      el.hidden = !el.dataset.mode.split(" ").includes(mode);
    });
  }
  panel.addEventListener("click", async (event) => {
    const action = event.target.closest("[data-action]")?.dataset.action;
    if (!action || busy) return;
    const creating = ["create", "import"].includes(action);
    if (creating && (Array.from(find("[data-password]").value).length < 12 ||
        find("[data-password]").value !== find("[data-confirm]").value)) {
      message.textContent = "Enter two matching passwords of at least 12 characters.";
      return;
    }
    if (action === "create" && !window.confirm("Existing system credentials will no longer be used. You will need to re-enter them. Continue?")) return;
    busy = true;
    ++version;
    fields.disabled = true;
    message.textContent = "Working…";
    try {
      const backup = action === "restore" ? await readBackup(find("[type=file]").files[0]) : "";
      const password = action === "restore" ? find("[data-source]").value :
        creating || action === "unlock" ? find("[data-password]").value : "";
      clear();
      const result = await invoke("vault_action", { action, password, backup });
      message.textContent = result;
    } catch (error) {
      message.textContent = error.message || String(error);
    } finally {
      clear();
      busy = false;
      await refresh();
    }
  });
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) clear();
    else if (!busy) refresh();
  });
  const timer = setInterval(() => {
    if (!panel.isConnected) clearInterval(timer);
    else if (!busy && state === "unlocked") refresh();
  }, 3000);
  refresh();
}
