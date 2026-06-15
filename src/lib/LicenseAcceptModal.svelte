<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { VOXMEDIC_LICENSE_FULL_TEXT, VOXMEDIC_LICENSE_NAME } from "./voxmedic-license";

  let {
    repoId,
    onRetry,
    onClose,
  }: {
    repoId: string;
    onRetry: () => void;
    onClose: () => void;
  } = $props();

  let opening = $state(false);
  let opened = $state(false);
  let error = $state("");

  async function openLicensePage() {
    opening = true;
    error = "";
    try {
      await invoke("hf_open_model_page", { repoId });
      opened = true;
    } catch (e: any) {
      error = e?.toString() || "Nie można otworzyć przeglądarki";
    } finally {
      opening = false;
    }
  }
</script>

<div class="lic-modal" role="dialog" aria-modal="true" aria-labelledby="lic-title">
  <div class="lic-card">
    <header class="lic-header">
      <h3 id="lic-title">Akceptacja licencji</h3>
      <button class="btn btn-ghost btn-sm" onclick={onClose}>Anuluj</button>
    </header>

    <div class="body">
      <p class="lede">
        Model <code>{repoId}</code> wymaga zaakceptowania licencji na stronie
        HuggingFace.
      </p>

      <section class="tldr-section tldr-ok">
        <header>
          <span class="tldr-icon" aria-hidden="true">✓</span>
          <span class="tldr-title">MOŻESZ używać bezpłatnie</span>
        </header>
        <ul>
          <li>Do badań, prywatnie, niekomercyjnie - bez ograniczeń</li>
          <li>Dla podmiotów, których roczny obrót nie przekracza <strong>1 000 000 PLN brutto</strong></li>
        </ul>
      </section>

      <section class="tldr-section tldr-warn">
        <header>
          <span class="tldr-icon" aria-hidden="true">!</span>
          <span class="tldr-title">PAMIĘTAJ - zastosowania medyczne</span>
        </header>
        <ul>
          <li>Model <strong>NIE jest wyrobem medycznym</strong> ani systemem diagnostycznym</li>
          <li>Każdy wynik wymaga weryfikacji przez personel medyczny</li>
          <li>Ty odpowiadasz za zgodność z RODO i ochronę danych pacjentów</li>
        </ul>
      </section>

      <details class="full-license">
        <summary>Pełna treść licencji ({VOXMEDIC_LICENSE_NAME})</summary>
        <div class="full-license-text">
          <pre>{VOXMEDIC_LICENSE_FULL_TEXT}</pre>
        </div>
      </details>

      {#if !opened}
        <button class="btn btn-solid btn-block" onclick={openLicensePage} disabled={opening}>
          {opening ? "Otwieranie…" : "Otwórz stronę licencji na HuggingFace"}
        </button>
        <p class="hint">
          Na stronie HuggingFace kliknij <em>„Agree and access repository"</em>,
          a następnie wróć tutaj.
        </p>
      {:else}
        <div class="opened-msg">
          <p>Strona została otwarta w przeglądarce.</p>
          <p class="hint">
            Po zaakceptowaniu licencji na HuggingFace wróć tutaj i kliknij poniżej.
          </p>
        </div>
        <div class="actions">
          <button class="btn btn-ghost" onclick={openLicensePage}>
            Otwórz ponownie
          </button>
          <button class="btn btn-solid" onclick={onRetry}>
            Już zaakceptowałem - spróbuj pobrać
          </button>
        </div>
      {/if}

      {#if error}<p class="error">{error}</p>{/if}
    </div>
  </div>
</div>

<style>
  .lic-modal {
    position: fixed;
    inset: 0;
    background: color-mix(in srgb, var(--gray-12) 40%, transparent);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 100;
    padding: 20px;
  }

  .lic-card {
    width: 100%;
    max-width: 500px;
    max-height: calc(100vh - 40px);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    box-shadow: var(--shadow-md);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .lic-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 14px 18px;
    border-bottom: 1px solid var(--border);
    flex-shrink: 0;
  }

  .lic-header h3 {
    font-size: 14px;
    font-weight: 600;
    color: var(--text);
  }

  .body {
    padding: 16px 18px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    overflow-y: auto;
  }

  .lede {
    font-size: 12.5px;
    color: var(--text-muted);
    line-height: 1.5;
    margin-bottom: 2px;
  }

  .lede code {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 11px;
    background: var(--bg-subtle);
    padding: 1px 5px;
    border-radius: 3px;
    color: var(--text);
  }

  .tldr-section {
    border-radius: var(--radius-sm);
    padding: 10px 12px;
    border: 1px solid;
  }

  .tldr-section header {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 6px;
  }

  .tldr-icon {
    flex-shrink: 0;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 11px;
    font-weight: 700;
    line-height: 1;
  }

  .tldr-title {
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.01em;
    text-transform: uppercase;
  }

  .tldr-section ul {
    list-style: none;
    padding: 0;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .tldr-section li {
    font-size: 12px;
    line-height: 1.45;
    color: var(--text);
    padding-left: 14px;
    position: relative;
  }

  .tldr-section li::before {
    content: "·";
    position: absolute;
    left: 4px;
    top: -2px;
    font-size: 16px;
    color: currentColor;
    opacity: 0.6;
  }

  .tldr-section li strong {
    font-weight: 600;
  }

  .tldr-section li code {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 10.5px;
    background: var(--surface);
    padding: 1px 4px;
    border-radius: 3px;
    border: 1px solid var(--border);
  }

  .tldr-ok {
    background: color-mix(in srgb, #16a34a 8%, var(--surface));
    border-color: color-mix(in srgb, #16a34a 25%, var(--border));
  }

  .tldr-ok .tldr-icon {
    background: #16a34a;
    color: white;
  }

  .tldr-ok .tldr-title {
    color: #15803d;
  }

  .tldr-warn {
    background: color-mix(in srgb, #ea580c 8%, var(--surface));
    border-color: color-mix(in srgb, #ea580c 25%, var(--border));
  }

  .tldr-warn .tldr-icon {
    background: #ea580c;
    color: white;
  }

  .tldr-warn .tldr-title {
    color: #c2410c;
  }

  .full-license {
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg-subtle);
    overflow: hidden;
    margin-top: 2px;
  }

  .full-license > summary {
    padding: 10px 12px;
    cursor: pointer;
    font-size: 12px;
    font-weight: 500;
    color: var(--text);
    user-select: none;
    list-style: none;
    position: relative;
    padding-right: 32px;
  }

  .full-license > summary::-webkit-details-marker {
    display: none;
  }

  .full-license > summary::after {
    content: "›";
    position: absolute;
    right: 14px;
    top: 50%;
    transform: translateY(-50%) rotate(90deg);
    font-size: 16px;
    color: var(--text-muted);
    transition: transform 150ms var(--easing, ease);
  }

  .full-license[open] > summary::after {
    transform: translateY(-50%) rotate(-90deg);
  }

  .full-license > summary:hover {
    background: color-mix(in srgb, var(--text) 4%, transparent);
  }

  .full-license-text {
    max-height: 280px;
    overflow-y: auto;
    padding: 12px;
    border-top: 1px solid var(--border);
    background: var(--surface);
  }

  .full-license-text pre {
    margin: 0;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 10.5px;
    line-height: 1.55;
    color: var(--text);
    white-space: pre-wrap;
    word-wrap: break-word;
  }

  .btn-block {
    width: 100%;
    margin-top: 4px;
  }

  .hint {
    font-size: 11.5px;
    color: var(--text-muted);
    line-height: 1.45;
  }

  .hint em {
    font-style: normal;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 10.5px;
    background: var(--bg-subtle);
    padding: 1px 4px;
    border-radius: 3px;
    border: 1px solid var(--border);
  }

  .opened-msg p {
    font-size: 13px;
    color: var(--text);
    line-height: 1.4;
  }

  .opened-msg p + p {
    margin-top: 6px;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 4px;
  }

  .error {
    color: var(--danger);
    font-size: 12px;
  }
</style>
