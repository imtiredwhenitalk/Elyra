import { decryptText, encryptText, fingerprint, generateEncryptionKey } from "../services/crypto.js";

export function createCryptoCard(notify = () => {}) {
  const card = document.createElement("section");
  card.className = "security-card";
  card.innerHTML = `
    <div class="security-card-heading">
      <span class="security-icon">⌾</span>
      <div><h3>Local encryption check</h3><p data-engine></p></div>
    </div>
    <div class="security-card-body">
      <div><small>Sample text</small><strong>Elyra private note</strong></div>
      <div><small>Encrypted · Base64</small><strong data-cipher style="white-space:normal;overflow-wrap:anywhere">—</strong></div>
      <div><small>Decrypted</small><strong data-plain>—</strong></div>
      <div><small>Round-trip check</small><strong role="status" data-result>Not run</strong></div>
    </div>
    <details><summary>Temporary key fingerprint</summary><code data-fingerprint style="overflow-wrap:anywhere">—</code></details>
    <button class="security-action" type="button">Run encryption check <span>→</span></button>
    <p class="security-note">Uses a temporary key and sample text only. This check does not encrypt outgoing mail or unlock your Vault.</p>`;
  card.querySelector("[data-engine]").textContent = "AES-256-GCM · " +
    (window.__TAURI__?.core?.invoke ? "Rust desktop" : "Web Crypto browser preview");
  const action = card.querySelector("button");
  const result = card.querySelector("[data-result]");
  const cipher = card.querySelector("[data-cipher]");
  const identifier = card.querySelector("[data-fingerprint]");
  const plain = card.querySelector("[data-plain]");
  const sample = "Elyra private note";
  action.addEventListener("click", async () => {
    action.disabled = true;
    identifier.textContent = cipher.textContent = plain.textContent = "—";
    delete result.dataset.status;
    result.textContent = "Generating key…";
    let stage = "Key generation";
    try {
      const key = await generateEncryptionKey();
      stage = "Fingerprint";
      identifier.textContent = await fingerprint(key);
      stage = "Encryption";
      result.textContent = "Encrypting…";
      const encrypted = await encryptText(key, sample);
      cipher.textContent = encrypted;
      stage = "Decryption";
      result.textContent = "Decrypting…";
      const decrypted = await decryptText(key, encrypted);
      if (decrypted !== sample) {
        result.textContent = "Mismatch";
        result.dataset.status = "error";
        notify("Decrypted sample does not match the original.", "error");
        return;
      }
      plain.textContent = decrypted;
      result.textContent = "Passed";
      result.dataset.status = "success";
      notify("Sample encrypted and decrypted successfully.", "success");
    } catch {
      result.textContent = stage + " failed";
      result.dataset.status = "error";
      notify(result.textContent + ". Local check incomplete.", "error");
    } finally {
      action.disabled = false;
    }
  });
  return card;
}
