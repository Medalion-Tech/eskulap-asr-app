//! Standalone HTTP server exposing Eskulap's whisper transcription over the
//! network. Shares the `WhisperEngine` core with the Tauri desktop app; this
//! bin is the entry point for the web variant served behind a Cloudflare
//! tunnel as `asr.medalion.app`.
//!
//! Env:
//!   ESKULAP_PORT       (default 8089)
//!   ESKULAP_MODEL_PATH (default ~/.cache/eskulap-asr/models/eskulap-asr-turbo-q8.bin)
//!   ESKULAP_WEB_DIR    (default ../../web/dist relative to bin)

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use app_lib::settings::AsrSettings;
use app_lib::whisper_engine::WhisperEngine;
use axum::{
    body::Bytes,
    extract::State,
    http::StatusCode,
    response::Json,
    routing::{get, post},
    Router,
};
use serde::Serialize;
use tokio::sync::Mutex;
use axum::http::{header, HeaderValue, Method};
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::services::ServeDir;
use tower_http::trace::TraceLayer;

const MAX_AUDIO_BYTES: usize = 50 * 1024 * 1024;

struct AppState {
    engine: Mutex<Option<WhisperEngine>>,
    model_path: PathBuf,
    backend: &'static str,
}

fn backend_label() -> &'static str {
    if cfg!(feature = "accel-metal") {
        "metal"
    } else if cfg!(feature = "accel-cuda") {
        "cuda"
    } else if cfg!(feature = "accel-vulkan") {
        "vulkan"
    } else {
        "cpu"
    }
}

fn default_model_path() -> PathBuf {
    if let Ok(p) = std::env::var("ESKULAP_MODEL_PATH") {
        return PathBuf::from(p);
    }
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    home.join(".cache/eskulap-asr/models/eskulap-asr-turbo-q8.bin")
}

fn default_web_dir() -> PathBuf {
    if let Ok(p) = std::env::var("ESKULAP_WEB_DIR") {
        return PathBuf::from(p);
    }
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
    // target/release/server → repo/src-tauri/../web/dist (resolve via repo root)
    let repo_root = exe
        .parent() // release/
        .and_then(|p| p.parent()) // target/
        .and_then(|p| p.parent()) // src-tauri/
        .and_then(|p| p.parent()) // repo root
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    repo_root.join("web/dist")
}

#[derive(Serialize)]
struct InfoResponse {
    version: String,
    backend: String,
    model_ready: bool,
    model_loaded: bool,
}

async fn info(State(state): State<Arc<AppState>>) -> Json<InfoResponse> {
    let loaded = state.engine.lock().await.is_some();
    Json(InfoResponse {
        version: env!("CARGO_PKG_VERSION").to_string(),
        backend: state.backend.to_string(),
        model_ready: state.model_path.exists(),
        model_loaded: loaded,
    })
}

#[derive(Serialize)]
struct TranscribeResponse {
    text: String,
    ms: u128,
    samples: usize,
}

async fn ensure_engine(state: &AppState) -> Result<(), (StatusCode, String)> {
    let mut guard = state.engine.lock().await;
    if guard.is_none() {
        if !state.model_path.exists() {
            return Err((
                StatusCode::SERVICE_UNAVAILABLE,
                format!("Model file not found at {}", state.model_path.display()),
            ));
        }
        log::info!(
            "Loading WhisperEngine from {}",
            state.model_path.display()
        );
        let engine = tokio::task::block_in_place(|| {
            WhisperEngine::new(&state.model_path)
                .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))
        })?;
        *guard = Some(engine);
    }
    Ok(())
}

async fn transcribe(
    State(state): State<Arc<AppState>>,
    body: Bytes,
) -> Result<Json<TranscribeResponse>, (StatusCode, String)> {
    if body.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Empty body".into()));
    }

    ensure_engine(&state).await?;

    let pcm = tokio::task::spawn_blocking({
        let body = body.clone();
        move || decode_wav_16k_mono(&body)
    })
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("join: {e}")))?
    .map_err(|e| (StatusCode::BAD_REQUEST, e))?;

    let samples = pcm.len();
    let engine = {
        let guard = state.engine.lock().await;
        guard.as_ref().expect("engine present after ensure").clone()
    };

    let t0 = std::time::Instant::now();
    let text = tokio::task::spawn_blocking(move || {
        let settings = AsrSettings::default();
        engine.transcribe(&pcm, &settings, |_p| {})
    })
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("join: {e}")))?
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;
    let ms = t0.elapsed().as_millis();

    Ok(Json(TranscribeResponse { text, ms, samples }))
}

/// Decode a WAV (PCM16 / float32, 16kHz mono expected) into Vec<f32>.
/// We accept other sample rates / channel counts but only resample by simple
/// linear interpolation as a safety net; the browser is expected to send
/// 16kHz mono directly.
fn decode_wav_16k_mono(bytes: &[u8]) -> Result<Vec<f32>, String> {
    use std::io::Cursor;
    let mut reader = hound::WavReader::new(Cursor::new(bytes))
        .map_err(|e| format!("WAV header invalid: {e}"))?;
    let spec = reader.spec();

    // Validate header fields up front — these come from an untrusted client,
    // and bad values would otherwise drive division-by-zero, bit-shift UB,
    // or huge allocations on a public endpoint.
    if spec.channels == 0 || spec.channels > 8 {
        return Err(format!("Unsupported channel count: {}", spec.channels));
    }
    if spec.sample_rate == 0 || spec.sample_rate > 192_000 {
        return Err(format!("Unsupported sample rate: {}", spec.sample_rate));
    }
    if !matches!(spec.bits_per_sample, 8 | 16 | 24 | 32) {
        return Err(format!("Unsupported bit depth: {}", spec.bits_per_sample));
    }

    let channels = spec.channels as usize;
    let sample_rate = spec.sample_rate as usize;

    let mut interleaved: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Int => {
            let bits = spec.bits_per_sample;
            let scale = 1.0_f32 / (1_i64 << (bits - 1)) as f32;
            reader
                .samples::<i32>()
                .map(|s| s.map(|v| v as f32 * scale).map_err(|e| e.to_string()))
                .collect::<Result<Vec<_>, _>>()?
        }
        hound::SampleFormat::Float => reader
            .samples::<f32>()
            .map(|s| s.map_err(|e| e.to_string()))
            .collect::<Result<Vec<_>, _>>()?,
    };

    // Downmix to mono.
    let mono: Vec<f32> = if channels == 1 {
        std::mem::take(&mut interleaved)
    } else {
        interleaved
            .chunks(channels)
            .map(|frame| frame.iter().sum::<f32>() / channels as f32)
            .collect()
    };

    if mono.is_empty() {
        return Err("WAV contains no audio samples".into());
    }

    // Resample to 16k if needed (linear).
    if sample_rate == 16_000 {
        Ok(mono)
    } else {
        let ratio = 16_000.0_f64 / sample_rate as f64;
        let out_len = (mono.len() as f64 * ratio).round() as usize;
        let mut out = Vec::with_capacity(out_len);
        for i in 0..out_len {
            let src = i as f64 / ratio;
            let i0 = src.floor() as usize;
            let i1 = (i0 + 1).min(mono.len() - 1);
            let t = (src - i0 as f64) as f32;
            let s = mono[i0] * (1.0 - t) + mono[i1] * t;
            out.push(s);
        }
        Ok(out)
    }
}

/// Build a CORS layer. By default only same-origin and the local Vite dev
/// server are allowed; set `ESKULAP_ALLOWED_ORIGINS` to a comma-separated
/// list (e.g. `https://asr.medalion.app,http://localhost:5174`) to override.
/// Special value `*` enables permissive CORS (use only for local testing).
fn build_cors_layer() -> CorsLayer {
    let raw = std::env::var("ESKULAP_ALLOWED_ORIGINS").unwrap_or_default();

    if raw.trim() == "*" {
        log::warn!("CORS: permissive (any origin) — set ESKULAP_ALLOWED_ORIGINS to lock down");
        return CorsLayer::permissive();
    }

    let origins: Vec<HeaderValue> = if raw.trim().is_empty() {
        ["http://localhost:5174", "http://127.0.0.1:5174"]
            .into_iter()
            .filter_map(|s| s.parse().ok())
            .collect()
    } else {
        raw.split(',')
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse::<HeaderValue>().ok())
            .collect()
    };

    log::info!("CORS allowed origins: {:?}", origins);

    CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers([header::CONTENT_TYPE])
        .allow_credentials(false)
}

#[tokio::main]
async fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let model_path = default_model_path();
    let web_dir = default_web_dir();
    let backend = backend_label();
    let port: u16 = std::env::var("ESKULAP_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8089);

    log::info!("model path: {}", model_path.display());
    log::info!("web dir:    {}", web_dir.display());
    log::info!("backend:    {}", backend);

    let state = Arc::new(AppState {
        engine: Mutex::new(None),
        model_path,
        backend,
    });

    let mut app = Router::new()
        .route("/api/info", get(info))
        .route("/api/transcribe", post(transcribe));

    if web_dir.exists() {
        app = app.fallback_service(ServeDir::new(&web_dir).append_index_html_on_directories(true));
    } else {
        log::warn!(
            "web dir {} not found — static frontend disabled. Build with `npm --prefix web run build`.",
            web_dir.display()
        );
    }

    let app = app
        .layer(RequestBodyLimitLayer::new(MAX_AUDIO_BYTES))
        .layer(build_cors_layer())
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    log::info!("listening on http://{}", addr);
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

