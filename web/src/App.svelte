<script lang="ts">
  import AppHeader from "./lib/AppHeader.svelte";
  import Recorder from "./lib/Recorder.svelte";
  import NotesList from "./lib/NotesList.svelte";

  interface Note {
    id: string;
    timestamp: string;
    text: string;
    ms: number;
  }

  const STORAGE_KEY = "voxmedic.web.notes.v1";

  function loadNotes(): Note[] {
    try {
      const raw = localStorage.getItem(STORAGE_KEY);
      if (!raw) return [];
      const parsed = JSON.parse(raw);
      if (Array.isArray(parsed)) return parsed;
    } catch {}
    return [];
  }

  let notes: Note[] = $state(loadNotes());

  $effect(() => {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(notes));
    } catch {}
  });

  function handleNote(note: Note) {
    notes = [note, ...notes];
  }

  function handleDelete(id: string) {
    notes = notes.filter((n) => n.id !== id);
  }

  function handleClear() {
    if (notes.length === 0) return;
    if (confirm(`Usunąć wszystkie transkrypcje (${notes.length})?`)) {
      notes = [];
    }
  }
</script>

<div class="main">
  <AppHeader />
  <Recorder onNote={handleNote} />
  <NotesList {notes} onDelete={handleDelete} onClear={handleClear} />
</div>

<style>
  .main {
    min-height: 100vh;
    display: flex;
    flex-direction: column;
    background: var(--bg);
  }
</style>
