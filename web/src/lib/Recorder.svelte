<script lang="ts">
  import { onDestroy } from "svelte";
  import Waveform from "./Waveform.svelte";
  import { startRecording, type RecorderHandle } from "./audio";

  interface Note {
    id: string;
    timestamp: string;
    text: string;
    ms: number;
  }

  interface Props {
    onNote: (note: Note) => void;
  }

  let { onNote }: Props = $props();

  let session: RecorderHandle | null = $state(null);
  let isRecording = $state(false);
  let isTranscribing = $state(false);
  let secs = $state(0);
  let error = $state("");
  let timer: ReturnType<typeof setInterval> | null = null;

  function formatTime(s: number): string {
    const m = Math.floor(s / 60);
    const r = s % 60;
    return `${m}:${r.toString().padStart(2, "0")}`;
  }

  async function toggle() {
    if (isTranscribing) return;
    if (isRecording) {
      await stop();
    } else {
      await start();
    }
  }

  async function start() {
    try {
      error = "";
      session = await startRecording();
      isRecording = true;
      secs = 0;
      timer = setInterval(() => {
        secs++;
      }, 1000);
    } catch (e) {
      error = `Brak dostępu do mikrofonu: ${(e as Error).message}`;
    }
  }

  async function stop() {
    if (!session) return;
    if (timer) {
      clearInterval(timer);
      timer = null;
    }
    isRecording = false;
    isTranscribing = true;
    const current = session;
    session = null;

    try {
      const wav = await current.stop();
      const t0 = performance.now();
      const r = await fetch("/api/transcribe", {
        method: "POST",
        headers: { "Content-Type": "audio/wav" },
        body: wav,
      });
      if (!r.ok) {
        const t = await r.text();
        throw new Error(`HTTP ${r.status}: ${t}`);
      }
      const data: { text: string; ms: number } = await r.json();
      const wall = performance.now() - t0;
      if (data.text.trim()) {
        onNote({
          id: crypto.randomUUID(),
          timestamp: new Date().toISOString(),
          text: data.text.trim(),
          ms: Math.round(wall),
        });
      }
    } catch (e) {
      error = (e as Error).message;
    } finally {
      isTranscribing = false;
    }
  }

  onDestroy(() => {
    if (timer) {
      clearInterval(timer);
      timer = null;
    }
    // Stop the underlying MediaRecorder + tracks if recording was in flight.
    if (session) {
      session.stop().catch(() => {});
      session = null;
    }
  });
</script>

<section class="recorder">
  <div class="waveform-container" class:active={isRecording}>
    <Waveform active={isRecording} levels={session?.levels ?? null} />
  </div>

  <div class="controls">
    <button
      class="record-btn"
      class:recording={isRecording}
      disabled={isTranscribing}
      onclick={toggle}
      aria-label={isRecording ? "Zatrzymaj nagrywanie" : "Rozpocznij nagrywanie"}
    >
      {#if isTranscribing}
        <div class="spinner"></div>
      {:else if isRecording}
        <span class="stop-shape"></span>
      {:else}
        <span class="mic-shape"></span>
      {/if}
    </button>

    <div class="label">
      {#if isTranscribing}
        <span class="label-dim">Transkrypcja…</span>
      {:else if isRecording}
        <span class="time">{formatTime(secs)}</span>
      {:else}
        <span class="label-dim">Naciśnij, aby nagrać</span>
      {/if}
    </div>
  </div>

  {#if error}
    <div class="error">{error}</div>
  {/if}
</section>

<style>
  .recorder {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 24px 24px 16px;
    gap: 14px;
  }

  .waveform-container {
    width: 100%;
    max-width: 560px;
    height: 64px;
    opacity: 0.35;
    transition: opacity var(--duration-base) var(--easing);
  }

  .waveform-container.active {
    opacity: 1;
  }

  .controls {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
  }

  .record-btn {
    width: 56px;
    height: 56px;
    border-radius: 50%;
    background: var(--surface);
    border: 1px solid var(--border);
    display: flex;
    align-items: center;
    justify-content: center;
    box-shadow: var(--shadow-sm);
    transition:
      transform var(--duration-fast) var(--easing),
      border-color var(--duration-fast) var(--easing),
      box-shadow var(--duration-fast) var(--easing);
  }

  .record-btn:hover:not(:disabled) {
    transform: scale(1.05);
    box-shadow: var(--shadow-md);
    border-color: var(--accent);
  }

  .record-btn:active:not(:disabled) {
    transform: scale(0.96);
  }

  .record-btn.recording {
    border-color: var(--danger);
    animation: record-pulse 1.8s ease-in-out infinite;
  }

  @keyframes record-pulse {
    0%,
    100% {
      box-shadow: 0 0 0 0 color-mix(in srgb, var(--danger) 28%, transparent);
    }
    50% {
      box-shadow: 0 0 0 12px color-mix(in srgb, var(--danger) 0%, transparent);
    }
  }

  .mic-shape {
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: var(--accent);
    transition: background var(--duration-fast) var(--easing);
  }

  .record-btn:hover:not(:disabled) .mic-shape {
    background: var(--accent-hover);
  }

  .stop-shape {
    width: 14px;
    height: 14px;
    border-radius: 2px;
    background: var(--danger);
  }

  .spinner {
    width: 18px;
    height: 18px;
    border: 2px solid var(--gray-5);
    border-top-color: var(--accent);
    border-radius: 50%;
    animation: spin 0.7s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .label {
    min-height: 18px;
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }

  .label-dim {
    color: var(--text-muted);
  }

  .time {
    color: var(--accent-text);
    font-weight: 500;
    font-variant-numeric: tabular-nums;
  }

  .error {
    margin-top: 4px;
    font-size: 12px;
    color: var(--danger);
    background: var(--danger-soft-bg);
    padding: 6px 10px;
    border-radius: var(--radius-sm);
  }
</style>
