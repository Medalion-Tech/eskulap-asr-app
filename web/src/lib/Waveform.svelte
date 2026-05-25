<script lang="ts">
  import { onDestroy } from "svelte";

  interface Props {
    active: boolean;
    levels: Float32Array | null;
  }

  let { active, levels }: Props = $props();

  const BAR_COUNT = 72;

  let canvas: HTMLCanvasElement;
  let displayed: Float32Array = new Float32Array(BAR_COUNT);
  let rafId: number | null = null;

  function readLatest(): Float32Array {
    const out = new Float32Array(BAR_COUNT);
    if (!levels) return out;
    const src = levels;
    // levels has 288 samples; aggregate 4 per bar by peak
    const per = src.length / BAR_COUNT;
    for (let i = 0; i < BAR_COUNT; i++) {
      const start = Math.floor(i * per);
      const end = Math.floor((i + 1) * per);
      let peak = 0;
      for (let j = start; j < end; j++) {
        const v = src[j] ?? 0;
        if (v > peak) peak = v;
      }
      out[i] = peak;
    }
    return out;
  }

  function tick() {
    const latest = readLatest();
    for (let i = 0; i < BAR_COUNT; i++) {
      const target = latest[i];
      const current = displayed[i];
      const rate = target > current ? 0.55 : 0.18;
      displayed[i] = current + (target - current) * rate;
    }
    draw();
    if (active) {
      rafId = requestAnimationFrame(tick);
    }
  }

  function draw() {
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const dpr = window.devicePixelRatio || 1;
    const w = canvas.clientWidth;
    const h = canvas.clientHeight;
    if (canvas.width !== w * dpr || canvas.height !== h * dpr) {
      canvas.width = w * dpr;
      canvas.height = h * dpr;
    }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);

    const gap = 2;
    const barWidth = Math.max(1.5, (w - gap * (BAR_COUNT - 1)) / BAR_COUNT);
    const centerY = h / 2;
    const maxBarHeight = h * 0.95;

    const styles = getComputedStyle(document.documentElement);
    const accent = styles.getPropertyValue("--accent").trim() || "#12a594";
    const accentSoft = styles.getPropertyValue("--teal-7").trim() || "#49bda5";
    const idle = styles.getPropertyValue("--gray-6").trim() || "#dbdbd7";

    for (let i = 0; i < BAR_COUNT; i++) {
      const value = displayed[i] ?? 0;
      const scaled = Math.min(1, Math.pow(value * 2.2, 0.65));
      const barHeight = Math.max(2, scaled * maxBarHeight);
      const age = 1 - i / BAR_COUNT;
      const opacity = 0.35 + age * 0.65;
      const x = i * (barWidth + gap);
      const y = centerY - barHeight / 2;

      if (value < 0.005) {
        ctx.fillStyle = idle;
        ctx.globalAlpha = 0.35;
      } else {
        ctx.fillStyle = age > 0.55 ? accent : accentSoft;
        ctx.globalAlpha = opacity;
      }

      const r = Math.min(barWidth / 2, 1.5);
      roundRect(ctx, x, y, barWidth, barHeight, r);
      ctx.fill();
    }
    ctx.globalAlpha = 1;
  }

  function roundRect(
    ctx: CanvasRenderingContext2D,
    x: number,
    y: number,
    w: number,
    h: number,
    r: number,
  ) {
    ctx.beginPath();
    ctx.moveTo(x + r, y);
    ctx.arcTo(x + w, y, x + w, y + h, r);
    ctx.arcTo(x + w, y + h, x, y + h, r);
    ctx.arcTo(x, y + h, x, y, r);
    ctx.arcTo(x, y, x + w, y, r);
    ctx.closePath();
  }

  $effect(() => {
    if (active) {
      displayed = new Float32Array(BAR_COUNT);
      rafId = requestAnimationFrame(tick);
      return () => {
        if (rafId !== null) {
          cancelAnimationFrame(rafId);
          rafId = null;
        }
      };
    }

    if (rafId !== null) {
      cancelAnimationFrame(rafId);
      rafId = null;
    }
    const fadeEnd = setInterval(() => {
      let anyAlive = false;
      for (let i = 0; i < BAR_COUNT; i++) {
        displayed[i] *= 0.82;
        if (displayed[i] > 0.01) anyAlive = true;
      }
      draw();
      if (!anyAlive) {
        clearInterval(fadeEnd);
        displayed = new Float32Array(BAR_COUNT);
        draw();
      }
    }, 30);
    return () => clearInterval(fadeEnd);
  });

  onDestroy(() => {
    if (rafId !== null) cancelAnimationFrame(rafId);
  });
</script>

<canvas bind:this={canvas} class="waveform"></canvas>

<style>
  .waveform {
    width: 100%;
    height: 100%;
    display: block;
  }
</style>
