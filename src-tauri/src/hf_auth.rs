// HuggingFace OAuth (Authorization Code + PKCE) for desktop apps.
//
// Public OAuth app — no client secret. Token stored in OS-native credential
// store (Keychain on macOS, Credential Manager on Windows, Secret Service on
// Linux) via the `keyring` crate.
//
// Set HF_CLIENT_ID below to the Client ID issued at
// https://huggingface.co/settings/applications/new after registering an app
// with redirect URI http://localhost:47823/callback and scopes:
// `openid profile email gated-repos`.

use base64::Engine;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use url::Url;

// Placeholder client ID — overridden at compile time via HF_OAUTH_CLIENT_ID
// env var (see `client_id()` below). Register the OAuth app at
// https://huggingface.co/settings/applications/new with:
//   - Redirect URI: http://localhost:47823/callback
//   - Scopes: openid profile email gated-repos
//   - Type: Public (no client secret)
pub const HF_CLIENT_ID_DEFAULT: &str = "REPLACE_WITH_HF_OAUTH_CLIENT_ID";
pub const HF_REDIRECT_PORT: u16 = 47823;
pub const HF_REDIRECT_URI: &str = "http://localhost:47823/callback";
pub const HF_AUTHORIZE_URL: &str = "https://huggingface.co/oauth/authorize";
pub const HF_TOKEN_URL: &str = "https://huggingface.co/oauth/token";
pub const HF_USERINFO_URL: &str = "https://huggingface.co/oauth/userinfo";
pub const HF_SCOPES: &str = "openid profile email gated-repos";
pub const HF_WHOAMI_URL: &str = "https://huggingface.co/api/whoami-v2";

pub const KEYCHAIN_SERVICE: &str = "com.lionai.eskulap-asr";
pub const KEYCHAIN_ACCOUNT: &str = "huggingface_oauth_token";

const CALLBACK_TIMEOUT_SECS: u64 = 300;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HfUser {
    #[serde(default)]
    pub sub: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub preferred_username: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub picture: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: String,
}

pub struct OauthFlow {
    pub authorize_url: String,
    pub state: String,
    pub code_verifier: String,
}

/// Distinguishes "this token is bad" from "we couldn't reach HF right now".
/// Callers should only delete stored tokens on `Unauthorized` — never on
/// `Transient`, otherwise users silently get logged out by a flaky network.
#[derive(Debug)]
pub enum HfApiError {
    /// HF returned 401/403 — token is invalid, revoked, or expired.
    Unauthorized,
    /// Network failure, timeout, 5xx, parse error, or any other non-auth issue.
    Transient(String),
}

impl std::fmt::Display for HfApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HfApiError::Unauthorized => write!(f, "Token HuggingFace odrzucony (401/403)"),
            HfApiError::Transient(s) => write!(f, "{}", s),
        }
    }
}

pub fn client_id() -> &'static str {
    // option_env! bakes in HF_OAUTH_CLIENT_ID at compile time when set.
    option_env!("HF_OAUTH_CLIENT_ID").unwrap_or(HF_CLIENT_ID_DEFAULT)
}

pub fn is_configured() -> bool {
    client_id() != HF_CLIENT_ID_DEFAULT && !client_id().is_empty()
}

fn random_url_safe(byte_len: usize) -> String {
    let mut bytes = vec![0u8; byte_len];
    rand::thread_rng().fill_bytes(&mut bytes);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(&bytes)
}

pub fn generate_code_verifier() -> String {
    // RFC 7636: code_verifier is 43-128 chars from the URL-safe alphabet.
    // 64 random bytes encoded as base64url ≈ 86 chars.
    random_url_safe(64)
}

pub fn code_challenge_from_verifier(verifier: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(verifier.as_bytes());
    let digest = hasher.finalize();
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest)
}

fn build_authorize_url(challenge: &str, state: &str) -> Result<String, String> {
    let mut url = Url::parse(HF_AUTHORIZE_URL).map_err(|e| e.to_string())?;
    url.query_pairs_mut()
        .append_pair("client_id", client_id())
        .append_pair("redirect_uri", HF_REDIRECT_URI)
        .append_pair("response_type", "code")
        .append_pair("scope", HF_SCOPES)
        .append_pair("state", state)
        .append_pair("code_challenge", challenge)
        .append_pair("code_challenge_method", "S256");
    Ok(url.into())
}

pub fn start_flow() -> Result<OauthFlow, String> {
    let verifier = generate_code_verifier();
    let challenge = code_challenge_from_verifier(&verifier);
    let state = random_url_safe(24);
    let authorize_url = build_authorize_url(&challenge, &state)?;
    Ok(OauthFlow {
        authorize_url,
        state,
        code_verifier: verifier,
    })
}

/// Bind the localhost callback listener up-front so the port is reserved
/// before the browser opens. Returns the bound listener; pass it to
/// `await_callback`.
pub async fn bind_callback_listener() -> Result<TcpListener, String> {
    TcpListener::bind(("127.0.0.1", HF_REDIRECT_PORT))
        .await
        .map_err(|e| {
            format!(
                "Nie można otworzyć portu {} (czy inna aplikacja go używa?): {}",
                HF_REDIRECT_PORT, e
            )
        })
}

pub async fn await_callback(
    listener: TcpListener,
    expected_state: &str,
) -> Result<String, String> {
    let (mut stream, _addr) = tokio::time::timeout(
        Duration::from_secs(CALLBACK_TIMEOUT_SECS),
        listener.accept(),
    )
    .await
    .map_err(|_| "Timeout: nie otrzymano odpowiedzi z HuggingFace (5 min)".to_string())?
    .map_err(|e| format!("Błąd przyjęcia połączenia: {}", e))?;

    let path = read_request_path(&mut stream).await?;

    // The browser sends a GET to e.g. /callback?code=...&state=...
    let parsed = Url::parse(&format!("http://localhost{}", path))
        .map_err(|e| format!("Nie można sparsować URL callbacku: {}", e))?;
    let params: HashMap<String, String> = parsed.query_pairs().into_owned().collect();

    let (body, ok) = render_callback_page(&params, expected_state);
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    stream
        .write_all(response.as_bytes())
        .await
        .map_err(|e| format!("Błąd odpowiedzi HTTP: {}", e))?;
    let _ = stream.shutdown().await;

    if !ok {
        if let Some(err) = params.get("error") {
            return Err(format!("Logowanie nieudane: {}", err));
        }
        return Err("Nieprawidłowy callback OAuth (state mismatch lub brak kodu)".to_string());
    }

    params
        .get("code")
        .cloned()
        .ok_or_else(|| "Brak kodu autoryzacji w callbacku".to_string())
}

async fn read_request_path(stream: &mut tokio::net::TcpStream) -> Result<String, String> {
    let mut reader = BufReader::new(stream);
    let mut request_line = String::new();
    reader
        .read_line(&mut request_line)
        .await
        .map_err(|e| format!("Błąd czytania requesta: {}", e))?;

    // Drain remaining headers
    loop {
        let mut line = String::new();
        let n = reader
            .read_line(&mut line)
            .await
            .map_err(|e| format!("Błąd czytania nagłówków: {}", e))?;
        if n == 0 || line == "\r\n" || line == "\n" {
            break;
        }
    }

    let path = request_line
        .split_whitespace()
        .nth(1)
        .ok_or("Nieprawidłowy request HTTP")?
        .to_string();
    Ok(path)
}

fn render_callback_page(params: &HashMap<String, String>, expected_state: &str) -> (String, bool) {
    if let Some(err) = params.get("error") {
        return (
            format!(
                "<!doctype html><html><head><meta charset=utf-8><title>Eskulap ASR</title>\
                <style>body{{font-family:-apple-system,BlinkMacSystemFont,Segoe UI,sans-serif;\
                background:#fafafa;color:#111;display:flex;align-items:center;justify-content:center;\
                height:100vh;margin:0}}.card{{max-width:420px;text-align:center;padding:32px;\
                background:#fff;border:1px solid #e5e5e5;border-radius:12px}}h2{{margin:0 0 12px;\
                color:#dc2626}}p{{color:#555;line-height:1.5}}</style></head>\
                <body><div class=card><h2>Logowanie anulowane</h2><p>{}</p>\
                <p>Możesz zamknąć tę kartę i wrócić do aplikacji.</p></div></body></html>",
                html_escape(err)
            ),
            false,
        );
    }
    if params.get("state").map(String::as_str) != Some(expected_state) {
        return (
            "<!doctype html><html><body style='font-family:-apple-system,sans-serif;padding:40px;\
            text-align:center'><h2 style='color:#dc2626'>Błąd bezpieczeństwa</h2>\
            <p>Nieprawidłowy state token (możliwa próba CSRF). Spróbuj ponownie z aplikacji.</p>\
            </body></html>"
                .to_string(),
            false,
        );
    }
    if params.get("code").is_none() {
        return (
            "<!doctype html><html><body><p>Brak kodu autoryzacji.</p></body></html>".to_string(),
            false,
        );
    }
    (
        "<!doctype html><html><head><meta charset=utf-8><title>Eskulap ASR</title>\
        <style>body{font-family:-apple-system,BlinkMacSystemFont,Segoe UI,sans-serif;\
        background:#fafafa;color:#111;display:flex;align-items:center;justify-content:center;\
        height:100vh;margin:0}.card{max-width:420px;text-align:center;padding:32px;\
        background:#fff;border:1px solid #e5e5e5;border-radius:12px}h2{margin:0 0 12px;\
        color:#16a34a}p{color:#555;line-height:1.5}</style></head>\
        <body><div class=card><h2>Zalogowano</h2>\
        <p>Możesz zamknąć tę kartę i wrócić do aplikacji Eskulap ASR.</p></div>\
        <script>setTimeout(()=>window.close(),1500)</script></body></html>"
            .to_string(),
        true,
    )
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub async fn exchange_code(code: &str, verifier: &str) -> Result<String, String> {
    let client = reqwest::Client::new();
    let resp = client
        .post(HF_TOKEN_URL)
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("client_id", client_id()),
            ("code_verifier", verifier),
            ("redirect_uri", HF_REDIRECT_URI),
        ])
        .send()
        .await
        .map_err(|e| format!("Błąd wymiany tokena: {}", e))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("Token endpoint zwrócił {}: {}", status, body));
    }

    let token: TokenResponse = resp
        .json()
        .await
        .map_err(|e| format!("Błąd parsowania odpowiedzi tokena: {}", e))?;
    Ok(token.access_token)
}

pub async fn fetch_user_info(token: &str) -> Result<HfUser, HfApiError> {
    let client = reqwest::Client::new();
    // /oauth/userinfo gives OIDC claims; fallback to whoami-v2 if it doesn't.
    let resp = client
        .get(HF_USERINFO_URL)
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| HfApiError::Transient(format!("Błąd pobierania profilu: {}", e)))?;

    let status = resp.status();
    if status == reqwest::StatusCode::UNAUTHORIZED
        || status == reqwest::StatusCode::FORBIDDEN
    {
        return Err(HfApiError::Unauthorized);
    }
    if status.is_success() {
        return resp
            .json::<HfUser>()
            .await
            .map_err(|e| HfApiError::Transient(format!("Błąd parsowania profilu: {}", e)));
    }

    // Non-auth error (e.g. 500) — try whoami-v2 as a fallback. This also
    // handles user-pasted personal tokens (which userinfo rejects for non-
    // OAuth tokens).
    fetch_user_via_whoami(token).await
}

async fn fetch_user_via_whoami(token: &str) -> Result<HfUser, HfApiError> {
    let client = reqwest::Client::new();
    let resp = client
        .get(HF_WHOAMI_URL)
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| HfApiError::Transient(format!("Błąd whoami: {}", e)))?;
    let status = resp.status();
    if status == reqwest::StatusCode::UNAUTHORIZED
        || status == reqwest::StatusCode::FORBIDDEN
    {
        return Err(HfApiError::Unauthorized);
    }
    if !status.is_success() {
        return Err(HfApiError::Transient(format!("whoami status {}", status)));
    }
    #[derive(Deserialize)]
    struct Whoami {
        name: String,
        #[serde(default)]
        email: Option<String>,
        #[serde(rename = "avatarUrl", default)]
        avatar_url: Option<String>,
    }
    let w: Whoami = resp
        .json()
        .await
        .map_err(|e| HfApiError::Transient(format!("Błąd parsowania whoami: {}", e)))?;
    Ok(HfUser {
        sub: w.name.clone(),
        name: w.name.clone(),
        preferred_username: Some(w.name),
        email: w.email,
        picture: w.avatar_url,
    })
}

pub fn store_token(token: &str) -> Result<(), String> {
    let entry = keyring::Entry::new(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT)
        .map_err(|e| format!("Błąd Keychain: {}", e))?;
    entry
        .set_password(token)
        .map_err(|e| format!("Nie można zapisać tokena w Keychain: {}", e))
}

pub fn load_token() -> Option<String> {
    let entry = keyring::Entry::new(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT).ok()?;
    entry.get_password().ok()
}

pub fn delete_token() -> Result<(), String> {
    let entry = keyring::Entry::new(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT)
        .map_err(|e| format!("Błąd Keychain: {}", e))?;
    match entry.delete_credential() {
        Ok(_) => Ok(()),
        Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(format!("Nie można usunąć tokena: {}", e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_test_vector_rfc7636() {
        // Verifier from RFC 7636 Appendix B
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let challenge = code_challenge_from_verifier(verifier);
        assert_eq!(challenge, "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }

    #[test]
    fn verifier_length_within_rfc_bounds() {
        let v = generate_code_verifier();
        assert!(v.len() >= 43 && v.len() <= 128, "got len {}", v.len());
    }

    #[test]
    fn authorize_url_contains_required_params() {
        let url = build_authorize_url("ch", "st").unwrap();
        assert!(url.contains("client_id="));
        assert!(url.contains("redirect_uri=http"));
        assert!(url.contains("response_type=code"));
        assert!(url.contains("code_challenge=ch"));
        assert!(url.contains("code_challenge_method=S256"));
        assert!(url.contains("state=st"));
        assert!(url.contains("gated-repos"));
    }
}
