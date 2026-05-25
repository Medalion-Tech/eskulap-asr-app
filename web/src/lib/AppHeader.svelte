<script lang="ts">
  import { onMount } from "svelte";

  interface ServerInfo {
    version: string;
    backend: string;
    model_ready: boolean;
    model_loaded: boolean;
  }

  let info: ServerInfo | null = $state(null);

  function isServerInfo(x: unknown): x is ServerInfo {
    return (
      typeof x === "object" &&
      x !== null &&
      typeof (x as ServerInfo).version === "string" &&
      typeof (x as ServerInfo).backend === "string" &&
      typeof (x as ServerInfo).model_ready === "boolean" &&
      typeof (x as ServerInfo).model_loaded === "boolean"
    );
  }

  onMount(async () => {
    try {
      const r = await fetch("/api/info");
      if (!r.ok) return;
      const body: unknown = await r.json();
      if (isServerInfo(body)) info = body;
    } catch {
      // ignore — Recorder will surface the error
    }
  });

  const isGpu = $derived(
    info?.backend === "metal" || info?.backend === "vulkan" || info?.backend === "cuda",
  );
  const backendLabel = $derived(info?.backend ? info.backend.toUpperCase() : "");
</script>

<header class="app-header">
  <div class="title-group">
    <span class="app-name">Eskulap ASR</span>
    {#if info?.version}
      <span class="version-badge" title="Wersja serwera">v{info.version}</span>
    {/if}
    <span class="web-pill">web</span>
  </div>
  <div class="right">
    {#if info}
      <span class="accel-badge" class:gpu={isGpu} title="Akcelerator backendu">
        <span class="accel-dot"></span>
        {backendLabel}
      </span>
    {/if}
  </div>
</header>

<style>
  .app-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 20px;
    height: 48px;
    border-bottom: 1px solid var(--border);
    background: var(--bg);
    flex-shrink: 0;
  }

  .title-group {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }

  .app-name {
    font-size: 14px;
    font-weight: 600;
    color: var(--text);
    letter-spacing: -0.01em;
  }

  .version-badge {
    font-size: 10px;
    font-weight: 500;
    color: var(--text-muted);
    padding: 1px 5px;
    border-radius: 4px;
    background: var(--bg-subtle);
    border: 1px solid var(--border);
    user-select: none;
    font-variant-numeric: tabular-nums;
  }

  .web-pill {
    font-size: 10px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    padding: 2px 6px;
    border-radius: 4px;
    background: var(--accent-soft-bg);
    color: var(--accent-text);
    border: 1px solid var(--accent-soft-border);
  }

  .right {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .accel-badge {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    font-weight: 500;
    color: var(--text-muted);
    padding: 3px 8px;
    border-radius: 5px;
    border: 1px solid var(--border);
    background: var(--bg-subtle);
    cursor: default;
    user-select: none;
    white-space: nowrap;
  }

  .accel-badge.gpu {
    color: var(--accent-text);
    background: var(--accent-soft-bg);
    border-color: var(--accent-soft-border);
  }

  .accel-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--text-muted);
    flex-shrink: 0;
  }

  .accel-badge.gpu .accel-dot {
    background: var(--accent);
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 25%, transparent);
  }
</style>
