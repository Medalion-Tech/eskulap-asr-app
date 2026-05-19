<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";

  interface HfUser {
    sub: string;
    name: string;
    preferred_username?: string | null;
    email?: string | null;
    picture?: string | null;
  }

  type Phase = "idle" | "logging-in" | "manual" | "validating" | "success" | "error";

  let {
    onSuccess,
    onClose,
  }: {
    onSuccess: (user: HfUser) => void;
    onClose: () => void;
  } = $props();

  let phase = $state<Phase>("idle");
  let error = $state("");
  let manualToken = $state("");
  let user = $state<HfUser | null>(null);

  async function startOauth() {
    phase = "logging-in";
    error = "";
    try {
      const u = await invoke<HfUser>("hf_oauth_login");
      user = u;
      phase = "success";
    } catch (e: any) {
      error = e?.toString() || "Logowanie nieudane";
      phase = "error";
    }
  }

  async function submitManual() {
    if (!manualToken.trim()) return;
    phase = "validating";
    error = "";
    try {
      const u = await invoke<HfUser>("hf_set_token_manual", { token: manualToken.trim() });
      user = u;
      phase = "success";
    } catch (e: any) {
      error = e?.toString() || "Token odrzucony";
      phase = "manual";
    }
  }

  function continueToApp() {
    if (user) onSuccess(user);
  }

  function tryAgain() {
    error = "";
    phase = "idle";
  }
</script>

<div class="hf-modal" role="dialog" aria-modal="true" aria-labelledby="hf-modal-title">
  <div class="hf-card">
    <header class="hf-header">
      <h3 id="hf-modal-title">Połącz konto HuggingFace</h3>
      {#if phase !== "logging-in" && phase !== "validating"}
        <button class="btn btn-ghost btn-sm" onclick={onClose} aria-label="Zamknij">
          Anuluj
        </button>
      {/if}
    </header>

    {#if phase === "idle"}
      <div class="body">
        <p class="lede">
          Model ASR jest objęty licencją wymagającą zalogowania na HuggingFace
          (darmowe dla firm do 1 mln PLN obrotu).
        </p>
        <button class="btn btn-solid btn-hf" onclick={startOauth}>
          <svg width="16" height="16" viewBox="0 0 95 88" fill="currentColor" aria-hidden="true">
            <path d="M47.5 0C21.3 0 0 21.3 0 47.5S21.3 95 47.5 95 95 73.7 95 47.5 73.7 0 47.5 0z" opacity="0.1"/>
            <circle cx="47.5" cy="44" r="22" fill="currentColor"/>
          </svg>
          <span>Zaloguj się przez HuggingFace</span>
        </button>
        <details class="how-it-works">
          <summary>Jak to działa? (pierwszy raz — ok. 3 minuty)</summary>
          <ol class="steps">
            <li>
              <span class="step-num">1</span>
              <span class="step-body">
                <strong>Otwiera się przeglądarka na HuggingFace.</strong>
                Jeśli masz już konto — zaloguj się. Jeśli nie — kliknij
                <em>„Sign up"</em>, podaj email, nazwę użytkownika i hasło.
              </span>
            </li>
            <li>
              <span class="step-num">2</span>
              <span class="step-body">
                <strong>Sprawdź skrzynkę email.</strong>
                HuggingFace wyśle link weryfikacyjny — kliknij go (sprawdź
                spam, jeśli nie widzisz). To wymagane tylko za pierwszym razem.
              </span>
            </li>
            <li>
              <span class="step-num">3</span>
              <span class="step-body">
                <strong>Przyznaj uprawnienia aplikacji.</strong>
                HuggingFace pokaże listę uprawnień (profil, email, gated repos)
                — kliknij <em>„Authorize"</em>. Tab zamknie się automatycznie.
              </span>
            </li>
            <li>
              <span class="step-num">4</span>
              <span class="step-body">
                <strong>Wróć do tej aplikacji — pojawi się Twoje konto.</strong>
                Następnie aplikacja poprosi o zaakceptowanie licencji Eskulap
                ASR (jednym kliknięciem na stronie modelu) i pobierze model.
              </span>
            </li>
          </ol>
          <p class="note">
            HuggingFace to neutralna platforma hostująca modele AI (jak GitHub
            dla kodu). Twoje konto tam jest darmowe i nieobowiązkowo używane
            tylko raz — żeby zaakceptować licencję modelu.
          </p>
        </details>
        <button class="link-btn" onclick={() => (phase = "manual")}>
          Mam już token HF (zaawansowane)
        </button>
      </div>
    {:else if phase === "logging-in"}
      <div class="body center">
        <div class="spinner" aria-hidden="true"></div>
        <p class="status">Czekam na autoryzację w przeglądarce…</p>
        <p class="hint">Wróć tutaj po zaakceptowaniu uprawnień.</p>
      </div>
    {:else if phase === "manual"}
      <div class="body">
        <label class="field">
          <span>Token HuggingFace</span>
          <textarea
            rows="3"
            placeholder="hf_..."
            bind:value={manualToken}
            spellcheck="false"
            autocorrect="off"
            autocapitalize="off"
          ></textarea>
        </label>
        <p class="hint">
          Wygeneruj token z dostępem do
          <code>lion-ai/eskulap-asr-turbo-beta</code> na
          <span class="mono">huggingface.co/settings/tokens</span>.
        </p>
        {#if error}<p class="error">{error}</p>{/if}
        <div class="actions">
          <button class="btn btn-ghost" onclick={() => (phase = "idle")}>Wstecz</button>
          <button
            class="btn btn-solid"
            onclick={submitManual}
            disabled={!manualToken.trim()}
          >
            Zapisz token
          </button>
        </div>
      </div>
    {:else if phase === "validating"}
      <div class="body center">
        <div class="spinner" aria-hidden="true"></div>
        <p class="status">Sprawdzam token…</p>
      </div>
    {:else if phase === "success" && user}
      <div class="body">
        <div class="user-card">
          {#if user.picture}
            <img class="avatar" src={user.picture} alt="" />
          {:else}
            <div class="avatar avatar-placeholder">
              {(user.preferred_username || user.name || "?").charAt(0).toUpperCase()}
            </div>
          {/if}
          <div class="user-info">
            <div class="user-name">{user.preferred_username || user.name}</div>
            {#if user.email}<div class="user-email">{user.email}</div>{/if}
          </div>
        </div>
        <button class="btn btn-solid btn-block" onclick={continueToApp}>
          Kontynuuj
        </button>
      </div>
    {:else if phase === "error"}
      <div class="body">
        <p class="error big">{error}</p>
        <p class="hint">
          Spróbuj ponownie albo użyj opcji „mam już token HF".
        </p>
        <div class="actions">
          <button class="btn btn-ghost" onclick={() => (phase = "manual")}>
            Wklej token ręcznie
          </button>
          <button class="btn btn-solid" onclick={tryAgain}>Spróbuj ponownie</button>
        </div>
      </div>
    {/if}
  </div>
</div>

<style>
  .hf-modal {
    position: fixed;
    inset: 0;
    background: color-mix(in srgb, var(--gray-12) 40%, transparent);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 100;
    padding: 20px;
  }

  .hf-card {
    width: 100%;
    max-width: 440px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    box-shadow: var(--shadow-md);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .hf-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 14px 18px;
    border-bottom: 1px solid var(--border);
  }

  .hf-header h3 {
    font-size: 14px;
    font-weight: 600;
    color: var(--text);
  }

  .body {
    padding: 18px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .body.center {
    align-items: center;
    text-align: center;
    padding: 32px 18px;
  }

  .lede {
    font-size: 13px;
    color: var(--text);
    line-height: 1.5;
  }

  .hint {
    font-size: 12px;
    color: var(--text-muted);
    line-height: 1.45;
  }

  .hint code,
  .mono {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 11px;
    background: var(--bg-subtle);
    padding: 1px 5px;
    border-radius: 3px;
  }

  .status {
    font-size: 13px;
    color: var(--text);
    font-weight: 500;
  }

  .btn-hf {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    height: 36px;
    width: 100%;
    font-size: 14px;
  }

  .btn-block {
    width: 100%;
  }

  .link-btn {
    background: none;
    border: none;
    color: var(--text-muted);
    font-size: 12px;
    cursor: pointer;
    padding: 0;
    text-decoration: underline;
    align-self: flex-start;
  }

  .link-btn:hover {
    color: var(--text);
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .field span {
    font-size: 11px;
    font-weight: 600;
    color: var(--text-muted);
  }

  textarea {
    width: 100%;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface);
    color: var(--text);
    padding: 8px;
    font: inherit;
    font-size: 12px;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    resize: vertical;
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
    line-height: 1.4;
  }

  .error.big {
    font-size: 13px;
  }

  .user-card {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px;
    background: var(--bg-subtle);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
  }

  .avatar {
    width: 40px;
    height: 40px;
    border-radius: 50%;
    object-fit: cover;
    background: var(--gray-4);
    flex-shrink: 0;
  }

  .avatar-placeholder {
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 16px;
    font-weight: 600;
    color: var(--text);
  }

  .user-info {
    min-width: 0;
    flex: 1;
  }

  .user-name {
    font-size: 13px;
    font-weight: 600;
    color: var(--text);
  }

  .user-email {
    font-size: 11px;
    color: var(--text-muted);
    margin-top: 2px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .how-it-works {
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--bg-subtle);
    padding: 0;
    overflow: hidden;
  }

  .how-it-works > summary {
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

  .how-it-works > summary::-webkit-details-marker {
    display: none;
  }

  .how-it-works > summary::after {
    content: "›";
    position: absolute;
    right: 14px;
    top: 50%;
    transform: translateY(-50%) rotate(90deg);
    font-size: 16px;
    color: var(--text-muted);
    transition: transform var(--duration-fast, 150ms) var(--easing, ease);
  }

  .how-it-works[open] > summary::after {
    transform: translateY(-50%) rotate(-90deg);
  }

  .how-it-works > summary:hover {
    background: var(--bg-hover, color-mix(in srgb, var(--text) 4%, transparent));
  }

  .steps {
    list-style: none;
    padding: 4px 12px 12px 12px;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
    border-top: 1px solid var(--border);
  }

  .steps li {
    display: flex;
    gap: 10px;
    align-items: flex-start;
  }

  .step-num {
    flex-shrink: 0;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    background: var(--accent);
    color: white;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 11px;
    font-weight: 600;
    margin-top: 1px;
  }

  .step-body {
    font-size: 12px;
    color: var(--text);
    line-height: 1.45;
  }

  .step-body strong {
    font-weight: 600;
  }

  .step-body em {
    font-style: normal;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 11px;
    background: var(--surface);
    padding: 1px 4px;
    border-radius: 3px;
    border: 1px solid var(--border);
  }

  .note {
    font-size: 11px;
    color: var(--text-muted);
    line-height: 1.45;
    padding: 0 12px 12px 12px;
    border-top: 1px solid var(--border);
    padding-top: 10px;
    margin-top: 0;
  }

  .spinner {
    width: 28px;
    height: 28px;
    border: 2px solid var(--gray-4);
    border-top-color: var(--accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to { transform: rotate(360deg); }
  }
</style>
