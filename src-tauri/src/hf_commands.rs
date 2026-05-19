use crate::hf_auth::{self, HfUser};
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

/// Run the full OAuth + PKCE flow: bind localhost listener, open browser,
/// wait for callback, exchange code, fetch user info, store token.
#[tauri::command]
pub async fn hf_oauth_login(app: AppHandle) -> Result<HfUser, String> {
    if !hf_auth::is_configured() {
        return Err("OAuth nie jest skonfigurowany w tym buildzie (brak HF_OAUTH_CLIENT_ID). Użyj 'Wklej token' w ustawieniach zaawansowanych.".to_string());
    }

    // Bind listener BEFORE opening the browser so the port is reserved.
    // If another process owns 47823 this fails fast with a clear message.
    let listener = hf_auth::bind_callback_listener().await?;
    let flow = hf_auth::start_flow()?;

    // Open system browser to the HF consent page.
    app.opener()
        .open_url(flow.authorize_url.clone(), None::<&str>)
        .map_err(|e| format!("Nie można otworzyć przeglądarki: {}", e))?;

    let code = hf_auth::await_callback(listener, &flow.state).await?;
    let token = hf_auth::exchange_code(&code, &flow.code_verifier).await?;
    let user = hf_auth::fetch_user_info(&token)
        .await
        .map_err(|e| e.to_string())?;
    hf_auth::store_token(&token)?;
    log::info!("HF OAuth login successful: {}", user.name);
    Ok(user)
}

/// Validate a user-pasted personal token via whoami-v2 and store it on success.
/// Escape hatch for users who can't / don't want to use OAuth.
#[tauri::command]
pub async fn hf_set_token_manual(token: String) -> Result<HfUser, String> {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return Err("Token jest pusty".to_string());
    }
    let user = hf_auth::fetch_user_info(trimmed)
        .await
        .map_err(|e| e.to_string())?;
    hf_auth::store_token(trimmed)?;
    log::info!("HF manual token accepted for user: {}", user.name);
    Ok(user)
}

/// Return the cached user identity if a token is stored, else None.
/// Validates against HF in case the token was revoked.
///
/// Only clears the stored token on an explicit auth failure (401/403). On
/// transient failures (offline, HF down, timeout, 5xx) the token is left in
/// Keychain so that opening the app while disconnected doesn't silently
/// log the user out.
#[tauri::command]
pub async fn hf_current_user() -> Result<Option<HfUser>, String> {
    let token = match hf_auth::load_token() {
        Some(t) => t,
        None => return Ok(None),
    };
    match hf_auth::fetch_user_info(&token).await {
        Ok(user) => Ok(Some(user)),
        Err(hf_auth::HfApiError::Unauthorized) => {
            log::info!("Stored HF token is unauthorized; clearing from Keychain");
            let _ = hf_auth::delete_token();
            Ok(None)
        }
        Err(hf_auth::HfApiError::Transient(e)) => {
            log::warn!("HF user info transient failure (token kept in Keychain): {}", e);
            // Token might still be valid — we just can't verify it right now.
            // Returning None makes the UI show logged-out, but the next attempt
            // (e.g. after reconnecting) will validate successfully without
            // forcing the user through OAuth again.
            Ok(None)
        }
    }
}

#[tauri::command]
pub fn hf_logout() -> Result<(), String> {
    hf_auth::delete_token()?;
    log::info!("HF token cleared from Keychain");
    Ok(())
}

/// Open the HuggingFace model page in the system browser so the user can
/// click "Agree and access repository" (gated model license acceptance).
#[tauri::command]
pub async fn hf_open_model_page(app: AppHandle, repo_id: String) -> Result<(), String> {
    // Defensive check — only allow huggingface.co URLs constructed from a
    // simple repo_id (org/name format), no scheme injection.
    if !is_valid_repo_id(&repo_id) {
        return Err(format!("Nieprawidłowe repo_id: {}", repo_id));
    }
    let url = format!("https://huggingface.co/{}", repo_id);
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| format!("Nie można otworzyć przeglądarki: {}", e))?;
    Ok(())
}

fn is_valid_repo_id(s: &str) -> bool {
    if s.is_empty() || s.len() > 200 {
        return false;
    }
    s.chars().all(|c| {
        c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' || c == '/'
    }) && s.contains('/')
        && !s.contains("//")
        && !s.starts_with('/')
        && !s.ends_with('/')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repo_id_validation() {
        assert!(is_valid_repo_id("lion-ai/eskulap-asr-turbo-beta"));
        assert!(is_valid_repo_id("unsloth/gemma-4-E4B-it-GGUF"));
        assert!(!is_valid_repo_id(""));
        assert!(!is_valid_repo_id("no-slash"));
        assert!(!is_valid_repo_id("/leading"));
        assert!(!is_valid_repo_id("trailing/"));
        assert!(!is_valid_repo_id("double//slash"));
        assert!(!is_valid_repo_id("with space/repo"));
        assert!(!is_valid_repo_id("scheme://injection/x"));
    }
}
