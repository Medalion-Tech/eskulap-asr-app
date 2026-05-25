/** Mic capture → 16 kHz mono WAV (PCM16). Also exposes live RMS levels. */

const TARGET_RATE = 16_000;

export type RecorderHandle = {
  /** Latest peak/RMS samples, written to by AnalyserNode polling (40 ms). */
  levels: Float32Array;
  /** Stop and resolve with a 16 kHz mono WAV blob. */
  stop: () => Promise<Blob>;
};

export async function startRecording(): Promise<RecorderHandle> {
  const stream = await navigator.mediaDevices.getUserMedia({
    audio: {
      channelCount: 1,
      echoCancellation: true,
      noiseSuppression: true,
      autoGainControl: true,
    },
  });

  const inputCtx = new AudioContext();
  const source = inputCtx.createMediaStreamSource(stream);
  const analyser = inputCtx.createAnalyser();
  analyser.fftSize = 2048;
  source.connect(analyser);
  const buf = new Float32Array(analyser.fftSize);
  const levels = new Float32Array(288);

  const tick = () => {
    analyser.getFloatTimeDomainData(buf);
    // Shift left, append new RMS at the end.
    const segments = levels.length;
    const samplesPerSegment = Math.floor(buf.length / 4); // sample 4 chunks of recent audio
    const newSamples = new Float32Array(4);
    for (let s = 0; s < 4; s++) {
      let sum = 0;
      const start = s * samplesPerSegment;
      const end = Math.min(start + samplesPerSegment, buf.length);
      for (let i = start; i < end; i++) sum += buf[i] * buf[i];
      newSamples[s] = Math.sqrt(sum / (end - start));
    }
    levels.copyWithin(0, 4);
    levels.set(newSamples, segments - 4);
    rafId = requestAnimationFrame(tick);
  };
  let rafId = requestAnimationFrame(tick);

  const chunks: Blob[] = [];
  const recorder = new MediaRecorder(stream, { mimeType: pickMime() });
  recorder.ondataavailable = (e) => {
    if (e.data && e.data.size > 0) chunks.push(e.data);
  };
  recorder.start(250);

  const stop = (): Promise<Blob> =>
    new Promise<Blob>((resolve, reject) => {
      recorder.onstop = async () => {
        cancelAnimationFrame(rafId);
        stream.getTracks().forEach((t) => t.stop());
        await inputCtx.close().catch(() => {});
        try {
          const blob = new Blob(chunks, { type: recorder.mimeType });
          const arrayBuf = await blob.arrayBuffer();
          const decodeCtx = new AudioContext();
          const decoded = await decodeCtx.decodeAudioData(arrayBuf);

          const monoLen = decoded.length;
          // Reuse decodeCtx for buffer creation (avoids an orphan OfflineAudioContext).
          const monoBuf = decodeCtx.createBuffer(1, monoLen, decoded.sampleRate);
          const out = monoBuf.getChannelData(0);
          if (decoded.numberOfChannels === 1) {
            out.set(decoded.getChannelData(0));
          } else {
            const l = decoded.getChannelData(0);
            const r = decoded.getChannelData(1);
            for (let i = 0; i < out.length; i++) out[i] = (l[i] + r[i]) * 0.5;
          }
          await decodeCtx.close().catch(() => {});

          // Resample to 16 kHz via OfflineAudioContext (closed implicitly after startRendering).
          const resampledLen = Math.ceil((monoLen * TARGET_RATE) / decoded.sampleRate);
          const resampler = new OfflineAudioContext(1, resampledLen, TARGET_RATE);
          const src = resampler.createBufferSource();
          src.buffer = monoBuf;
          src.connect(resampler.destination);
          src.start(0);
          const rendered = await resampler.startRendering();
          const wav = encodeWavPcm16(rendered.getChannelData(0), TARGET_RATE);
          resolve(wav);
        } catch (e) {
          reject(e);
        }
      };
      recorder.onerror = (e) => reject(e);
      recorder.stop();
    });

  return { levels, stop };
}

function pickMime(): string {
  const candidates = [
    "audio/webm;codecs=opus",
    "audio/webm",
    "audio/mp4",
    "audio/ogg;codecs=opus",
  ];
  for (const c of candidates) {
    if (MediaRecorder.isTypeSupported(c)) return c;
  }
  return "";
}

function encodeWavPcm16(samples: Float32Array, sampleRate: number): Blob {
  const numSamples = samples.length;
  const buffer = new ArrayBuffer(44 + numSamples * 2);
  const view = new DataView(buffer);
  let off = 0;
  const ws = (s: string) => {
    for (let i = 0; i < s.length; i++) view.setUint8(off++, s.charCodeAt(i));
  };
  const wu32 = (v: number) => {
    view.setUint32(off, v, true);
    off += 4;
  };
  const wu16 = (v: number) => {
    view.setUint16(off, v, true);
    off += 2;
  };
  ws("RIFF");
  wu32(36 + numSamples * 2);
  ws("WAVE");
  ws("fmt ");
  wu32(16);
  wu16(1);
  wu16(1);
  wu32(sampleRate);
  wu32(sampleRate * 2);
  wu16(2);
  wu16(16);
  ws("data");
  wu32(numSamples * 2);
  for (let i = 0; i < numSamples; i++) {
    const s = Math.max(-1, Math.min(1, samples[i]));
    view.setInt16(off, s < 0 ? s * 0x8000 : s * 0x7fff, true);
    off += 2;
  }
  return new Blob([buffer], { type: "audio/wav" });
}
