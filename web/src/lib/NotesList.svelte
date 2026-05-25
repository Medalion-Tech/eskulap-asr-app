<script lang="ts">
  interface Note {
    id: string;
    timestamp: string;
    text: string;
    ms: number;
  }

  interface Props {
    notes: Note[];
    onDelete: (id: string) => void;
    onClear: () => void;
  }

  let { notes, onDelete, onClear }: Props = $props();

  let toast = $state("");
  let toastTimer: ReturnType<typeof setTimeout> | null = null;

  function showToast(msg: string) {
    toast = msg;
    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      toast = "";
    }, 1600);
  }

  async function copy(text: string) {
    try {
      await navigator.clipboard.writeText(text);
      showToast("Skopiowano do schowka");
    } catch {
      showToast("Nie udało się skopiować");
    }
  }

  async function copyAll() {
    const all = notes
      .map((n) => n.text)
      .reverse()
      .join("\n\n");
    if (!all) return;
    try {
      await navigator.clipboard.writeText(all);
      showToast(`Skopiowano ${notes.length} ${notes.length === 1 ? "notatkę" : "notatki"}`);
    } catch {
      showToast("Nie udało się skopiować");
    }
  }

  function formatTime(iso: string): string {
    const d = new Date(iso);
    const today = new Date();
    const sameDay = d.toDateString() === today.toDateString();
    const hh = d.getHours().toString().padStart(2, "0");
    const mm = d.getMinutes().toString().padStart(2, "0");
    if (sameDay) return `${hh}:${mm}`;
    const dd = d.getDate().toString().padStart(2, "0");
    const mo = (d.getMonth() + 1).toString().padStart(2, "0");
    return `${dd}.${mo} ${hh}:${mm}`;
  }
</script>

<div class="notes-wrap">
  <div class="notes-header">
    <h2>Transkrypcje</h2>
    <div class="actions">
      {#if notes.length > 1}
        <button class="btn btn-ghost" onclick={copyAll}>Kopiuj wszystko</button>
      {/if}
      {#if notes.length > 0}
        <button class="btn btn-danger-ghost" onclick={onClear}>Wyczyść</button>
      {/if}
    </div>
  </div>

  {#if notes.length === 0}
    <div class="empty">
      <div class="empty-icon">
        <svg
          width="32"
          height="32"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.5"
          stroke-linecap="round"
          stroke-linejoin="round"
        >
          <path d="M12 1a3 3 0 0 0-3 3v8a3 3 0 0 0 6 0V4a3 3 0 0 0-3-3z"/>
          <path d="M19 10v2a7 7 0 0 1-14 0v-2"/>
          <line x1="12" y1="19" x2="12" y2="23"/>
          <line x1="8" y1="23" x2="16" y2="23"/>
        </svg>
      </div>
      <p>Brak transkrypcji. Naciśnij mikrofon, aby zacząć.</p>
    </div>
  {:else}
    <ul class="notes">
      {#each notes as note (note.id)}
        <li class="note">
          <div class="note-meta">
            <span class="ts">{formatTime(note.timestamp)}</span>
            <span class="dot">·</span>
            <span class="ms">{note.ms} ms</span>
          </div>
          <p class="text">{note.text}</p>
          <div class="row-actions">
            <button class="btn btn-ghost" onclick={() => copy(note.text)}>Kopiuj</button>
            <button class="btn btn-danger-ghost" onclick={() => onDelete(note.id)}>Usuń</button>
          </div>
        </li>
      {/each}
    </ul>
  {/if}

  {#if toast}
    <div class="toast">{toast}</div>
  {/if}
</div>

<style>
  .notes-wrap {
    position: relative;
    padding: 8px 20px 32px;
    max-width: 720px;
    width: 100%;
    margin: 0 auto;
  }

  .notes-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 0 16px;
  }

  .notes-header h2 {
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--text-muted);
    margin: 0;
  }

  .actions {
    display: flex;
    gap: 4px;
  }

  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
    padding: 48px 24px;
    color: var(--text-muted);
    text-align: center;
  }

  .empty-icon {
    width: 48px;
    height: 48px;
    border-radius: 50%;
    background: var(--bg-subtle);
    border: 1px solid var(--border);
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text-faint);
  }

  .empty p {
    margin: 0;
    font-size: 13px;
  }

  .notes {
    list-style: none;
    padding: 0;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .note {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 14px 16px;
    box-shadow: var(--shadow-xs);
    animation: note-in 0.25s ease-out;
  }

  @keyframes note-in {
    from {
      opacity: 0;
      transform: translateY(-4px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  .note-meta {
    display: flex;
    gap: 6px;
    align-items: center;
    font-size: 11px;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }

  .ts {
    font-weight: 500;
    color: var(--text-secondary);
  }

  .dot {
    color: var(--text-faint);
  }

  .text {
    margin: 8px 0 12px;
    font-size: 14px;
    line-height: 1.55;
    color: var(--text);
    white-space: pre-wrap;
    word-break: break-word;
  }

  .row-actions {
    display: flex;
    gap: 4px;
  }

  .toast {
    position: fixed;
    bottom: 24px;
    left: 50%;
    transform: translateX(-50%);
    padding: 8px 16px;
    background: var(--gray-12);
    color: var(--gray-1);
    border-radius: 20px;
    font-size: 13px;
    font-weight: 500;
    box-shadow: var(--shadow-md);
    pointer-events: none;
    animation: toast-in 0.2s ease-out;
    z-index: 100;
  }

  @keyframes toast-in {
    from {
      opacity: 0;
      transform: translate(-50%, 8px);
    }
    to {
      opacity: 1;
      transform: translate(-50%, 0);
    }
  }
</style>
