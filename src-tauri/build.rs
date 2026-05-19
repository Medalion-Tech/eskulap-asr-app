use std::fs;
use std::path::PathBuf;

fn main() {
    forward_env_from_dotenv();
    tauri_build::build()
}

/// Load select keys from `<repo-root>/.env` and forward them as compile-time
/// env vars for `option_env!` (e.g. HF_OAUTH_CLIENT_ID in hf_auth.rs).
///
/// Lines like `KEY=value` and `KEY="value"` are supported; `#` lines and
/// blanks are ignored. Only whitelisted keys are forwarded so a typo in
/// .env can't shadow a system env var unexpectedly.
fn forward_env_from_dotenv() {
    const FORWARDED_KEYS: &[&str] = &["HF_OAUTH_CLIENT_ID"];

    let dotenv_path: PathBuf = PathBuf::from("..").join(".env");
    println!("cargo:rerun-if-changed=../.env");
    for key in FORWARDED_KEYS {
        println!("cargo:rerun-if-env-changed={}", key);
    }

    let contents = match fs::read_to_string(&dotenv_path) {
        Ok(c) => c,
        Err(_) => return, // No .env — fall back to system env / defaults.
    };

    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if !FORWARDED_KEYS.contains(&key) {
            continue;
        }
        // System env takes precedence (lets CI override .env without editing it).
        if std::env::var_os(key).is_some() {
            continue;
        }
        let value = strip_quotes(value.trim());
        println!("cargo:rustc-env={}={}", key, value);
    }
}

fn strip_quotes(s: &str) -> &str {
    let bytes = s.as_bytes();
    if bytes.len() >= 2
        && ((bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\''))
    {
        &s[1..s.len() - 1]
    } else {
        s
    }
}
