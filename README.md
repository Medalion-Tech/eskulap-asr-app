# Eskulap ASR

Desktop application for Polish medical speech recognition, powered by the [lion-ai/eskulap-asr-turbo-beta](https://huggingface.co/lion-ai/eskulap-asr-turbo-beta) model.

## Features

- Record voice notes directly in the app
- Automatic transcription using a fine-tuned Whisper model optimized for Polish medical speech
- Compile multiple notes into a single text
- Copy to clipboard with one click
- Metal acceleration on Apple Silicon Macs

## Installation

Download the latest release from the [Releases](../../releases) page:

- **macOS**: Download the `.dmg` file, open it, drag the app to Applications.
  - The app is ad-hoc signed (no paid Apple Developer certificate), so
    Gatekeeper shows *"Eskulap ASR could not be opened — Apple cannot verify..."*
    on first launch.
  - **Fix (one command in Terminal):**
    ```bash
    sudo xattr -cr "/Applications/Eskulap ASR.app"
    ```
    This strips the `com.apple.quarantine` attribute macOS stamps on any file
    downloaded from the internet. After running it, launch normally from
    Launchpad / Applications.
  - On macOS Sequoia (15+) that alone may not suffice — instead open
    **System Settings → Privacy & Security**, scroll to the bottom, and click
    **"Open Anyway"** next to the block notice for Eskulap ASR.
- **Windows**: Download the `.exe` installer and run it.
  - Click "More info" > "Run anyway" if SmartScreen appears.

On first launch, the app will download the ASR model (~800 MB). This only happens once.

## Development

### Prerequisites

- [Node.js](https://nodejs.org/) >= 20
- [Rust](https://rustup.rs/) >= 1.77
- [Tauri CLI](https://v2.tauri.app/) (`cargo install tauri-cli`)

### Setup

```bash
npm install
cargo tauri dev
```

### Build

```bash
cargo tauri build
```

## Model Conversion

To convert the HuggingFace model to GGML Q8_0 format:

```bash
pip install torch transformers safetensors huggingface_hub
python scripts/convert-model.py
```

Then upload the resulting `ggml-model-q8_0.bin` to the HuggingFace repo.

## Web variant

A lightweight web variant lives under `web/` and runs as a standalone HTTP
server (`src-tauri/src/bin/server.rs`) that reuses the same Rust core
(`whisper_engine`, `model_manager`, `settings`) as the desktop app. The
browser captures audio via `MediaRecorder`, resamples to 16 kHz mono WAV,
and POSTs to `/api/transcribe`.

Scope is intentionally minimal: record → transcribe → copy. Notes, templates,
LLM formatting, HF auth and settings UI stay desktop-only.

### Run

```bash
npm --prefix web install
npm --prefix web run build
cargo build --release --bin server --features accel-metal
ESKULAP_MODEL_PATH=~/.cache/eskulap-asr/models/eskulap-asr-turbo-q8.bin \
  ./src-tauri/target/release/server
```

Environment variables:

- `ESKULAP_PORT` (default `8089`)
- `ESKULAP_MODEL_PATH` (default `~/.cache/eskulap-asr/models/eskulap-asr-turbo-q8.bin`)
- `ESKULAP_WEB_DIR` (default `<repo>/web/dist`)

The server serves the static frontend from `web/dist/` at `/` and exposes
`GET /api/info` plus `POST /api/transcribe` (body: `audio/wav`, max 50 MB).

## Tech Stack

- **Tauri 2.0** — lightweight desktop framework
- **whisper-rs** — Rust bindings for whisper.cpp
- **Svelte 5** — reactive UI
- **cpal** — cross-platform audio recording (desktop)
- **axum** — HTTP server for the web variant

## License

Apache-2.0
