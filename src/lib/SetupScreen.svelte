<script lang="ts">
  import { onMount } from "svelte";
  import { invoke, Channel } from "@tauri-apps/api/core";
  import {
    screen,
    downloadProgress,
    downloadStage,
    statusMessage,
    notes,
    templates,
  } from "./stores";
  import HfLoginModal from "./HfLoginModal.svelte";
  import LicenseAcceptModal from "./LicenseAcceptModal.svelte";

  interface HfUser {
    sub: string;
    name: string;
    preferred_username?: string | null;
    email?: string | null;
    picture?: string | null;
  }

  let downloading = $state(false);
  let error = $state("");
  let llmEnabled = $state(true);
  let hfUser = $state<HfUser | null>(null);
  let checkingHf = $state(true);
  let showLogin = $state(false);
  let licenseRepoId = $state<string | null>(null);

  interface DlProgress {
    stage: string;
    downloaded: number;
    total: number;
    percent: number;
  }

  onMount(async () => {
    try {
      hfUser = await invoke<HfUser | null>("hf_current_user");
    } catch (e) {
      // Non-fatal — treat as logged out
      hfUser = null;
    } finally {
      checkingHf = false;
    }
  });

  async function runDownloadStage(
    cmd: string,
    label: string
  ): Promise<void> {
    $downloadProgress = 0;
    $statusMessage = label;
    const onProgress = new Channel<DlProgress>();
    onProgress.onmessage = (p) => {
      $downloadStage = p.stage;
      $downloadProgress = Math.round(p.percent);
    };
    await invoke(cmd, { onProgress });
    $downloadProgress = 100;
  }

  function parseGatedError(msg: string): { kind: string; repoId: string } | null {
    // Backend returns "GATED_LICENSE_NOT_ACCEPTED:org/repo" or
    // "HF_LOGIN_REQUIRED:org/repo" (wrapped in Tauri's "...: error message").
    const m = msg.match(/(GATED_LICENSE_NOT_ACCEPTED|HF_LOGIN_REQUIRED):([\w\-./]+)/);
    if (!m) return null;
    return { kind: m[1], repoId: m[2] };
  }

  async function handleDownload() {
    downloading = true;
    error = "";

    try {
      await invoke("set_settings", { newSettings: { llm_enabled: llmEnabled } });

      const whisperExists: boolean = await invoke("check_model_exists");
      const llmExists: boolean = await invoke("check_llm_model_exists");

      const stages: Array<{ cmd: string; label: string }> = [];
      if (!whisperExists) {
        stages.push({
          cmd: "download_model",
          label: "Pobieranie modelu ASR…",
        });
      }
      if (llmEnabled && !llmExists) {
        stages.push({
          cmd: "download_llm_model",
          label: "Pobieranie modelu LLM…",
        });
      }

      for (let i = 0; i < stages.length; i++) {
        const s = stages[i];
        const label =
          stages.length > 1 ? `${s.label} (${i + 1}/${stages.length})` : s.label;
        await runDownloadStage(s.cmd, label);
      }

      $statusMessage = "Ładowanie modelu ASR…";
      await invoke("load_model");
      // LLM loads lazily on first use.

      const savedNotes = await invoke<
        Array<{
          id: string;
          timestamp: string;
          text: string;
          raw_transcription?: string | null;
          template_id?: string | null;
          template_name?: string | null;
        }>
      >("get_notes");
      $notes = savedNotes.map((n) => ({ ...n, selected: false }));
      $templates = await invoke("get_templates");

      $statusMessage = "";
      $screen = "main";
    } catch (e: any) {
      const msg = e?.toString() || "Pobieranie nie powiodło się";
      const gated = parseGatedError(msg);
      if (gated) {
        $statusMessage = "";
        downloading = false;
        if (gated.kind === "HF_LOGIN_REQUIRED") {
          showLogin = true;
        } else {
          licenseRepoId = gated.repoId;
        }
        return;
      }
      error = msg;
      $statusMessage = "";
      downloading = false;
    }
  }

  function onLoginSuccess(user: HfUser) {
    hfUser = user;
    showLogin = false;
    // Auto-resume download attempt after successful login.
    handleDownload();
  }

  function onLicenseRetry() {
    licenseRepoId = null;
    handleDownload();
  }
</script>

<div class="setup">
  <div class="titlebar-spacer"></div>
  <div class="content">
    <div class="logo">
      <svg width="44" height="44" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
        <path d="M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z"/>
        <path d="M19 10v2a7 7 0 0 1-14 0v-2"/>
        <line x1="12" y1="19" x2="12" y2="22"/>
      </svg>
    </div>
    <h1>Eskulap ASR</h1>
    <p class="subtitle">Transkrypcja mowy medycznej + szablony notatek</p>

    <div class="models">
      <div class="model-row">
        <span class="model-name">lion-ai/eskulap-asr-turbo-beta</span>
        <span class="model-quant">Q8_0 · ~800 MB</span>
      </div>
      {#if llmEnabled}
        <div class="model-row">
          <span class="model-name">unsloth/gemma-4-E4B-it-GGUF</span>
          <span class="model-quant">Q4_K_M · ~5 GB</span>
        </div>
      {/if}
    </div>

    {#if !downloading}
      <label class="llm-toggle">
        <input type="checkbox" bind:checked={llmEnabled} />
        <span class="llm-toggle-body">
          <span class="llm-toggle-title">Włącz AI streszczenia notatek</span>
          <span class="llm-toggle-desc">
            Pobierze dodatkowy model (~5 GB). Możesz zmienić to później w Ustawieniach.
          </span>
        </span>
      </label>
    {/if}

    {#if !checkingHf && hfUser}
      <div class="hf-status">
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <polyline points="20 6 9 17 4 12"/>
        </svg>
        <span>Zalogowano jako <strong>{hfUser.preferred_username || hfUser.name}</strong></span>
      </div>
    {/if}

    <div class="action">
      {#if !downloading}
        <button class="btn btn-solid download-btn" onclick={handleDownload}>
          {llmEnabled ? "Pobierz modele" : "Pobierz model ASR"}
        </button>
        <p class="hint">
          {llmEnabled ? "Łącznie ok. 5,8 GB · jednorazowo" : "Ok. 800 MB · jednorazowo"}
        </p>
      {:else}
        <div class="progress-container">
          <div class="progress-bar">
            <div
              class="progress-fill"
              style="width: {$downloadProgress}%"
            ></div>
          </div>
          <p class="progress-text">
            {#if $downloadProgress < 100}
              {$downloadProgress}% · {$statusMessage}
            {:else}
              {$statusMessage}
            {/if}
          </p>
        </div>
      {/if}
    </div>

    {#if error}
      <p class="error">{error}</p>
    {/if}
  </div>
</div>

{#if showLogin}
  <HfLoginModal
    onSuccess={onLoginSuccess}
    onClose={() => (showLogin = false)}
  />
{/if}

{#if licenseRepoId}
  <LicenseAcceptModal
    repoId={licenseRepoId}
    onRetry={onLicenseRetry}
    onClose={() => (licenseRepoId = null)}
  />
{/if}

<style>
  .setup {
    height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--bg);
  }

  .titlebar-spacer {
    height: 28px;
    -webkit-app-region: drag;
    app-region: drag;
  }

  .content {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    padding: 24px;
  }

  .logo {
    color: var(--accent);
    margin-bottom: 14px;
  }

  h1 {
    font-size: 26px;
    font-weight: 600;
    letter-spacing: -0.025em;
    color: var(--text);
    margin-bottom: 6px;
  }

  .subtitle {
    color: var(--text-muted);
    font-size: 14px;
    margin-bottom: 18px;
    letter-spacing: -0.005em;
  }

  .models {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-bottom: 28px;
  }

  .model-row {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: 11px;
    color: var(--text-muted);
    padding: 4px 10px;
    border-radius: 6px;
    border: 1px solid var(--border);
    background: var(--bg-subtle);
  }

  .model-name {
    font-variant-numeric: tabular-nums;
  }

  .model-quant {
    padding: 1px 5px;
    background: var(--accent-soft-bg);
    color: var(--accent-text);
    border-radius: 3px;
    font-size: 10px;
    font-weight: 600;
    letter-spacing: 0.02em;
  }

  .hf-status {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    color: var(--accent-text);
    padding: 4px 10px;
    background: var(--accent-soft-bg);
    border: 1px solid var(--accent-soft-border);
    border-radius: 6px;
    margin-bottom: 14px;
  }

  .hf-status strong {
    font-weight: 600;
  }

  .action {
    min-height: 80px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
  }

  .download-btn {
    padding: 0 24px;
    height: 36px;
    font-size: 14px;
  }

  .hint {
    color: var(--text-muted);
    font-size: 12px;
    margin-top: 14px;
  }

  .progress-container {
    width: 340px;
  }

  .progress-bar {
    height: 4px;
    background: var(--gray-4);
    border-radius: 2px;
    overflow: hidden;
  }

  .progress-fill {
    height: 100%;
    background: var(--accent);
    border-radius: 2px;
    transition: width 300ms var(--easing);
  }

  .progress-text {
    margin-top: 12px;
    font-size: 12px;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }

  .llm-toggle {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    max-width: 360px;
    padding: 10px 14px;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--bg-subtle);
    margin-bottom: 20px;
    cursor: pointer;
    text-align: left;
  }

  .llm-toggle input {
    margin-top: 2px;
  }

  .llm-toggle-body {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .llm-toggle-title {
    font-size: 13px;
    color: var(--text);
    font-weight: 500;
  }

  .llm-toggle-desc {
    font-size: 11px;
    color: var(--text-muted);
    line-height: 1.4;
  }

  .error {
    color: var(--danger);
    font-size: 13px;
    margin-top: 20px;
    max-width: 360px;
    line-height: 1.5;
  }
</style>
