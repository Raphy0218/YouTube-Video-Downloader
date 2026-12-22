//! Login (cookies) configuration for the download engine.
//!
//! YouTube does not offer a usable password/OAuth login for yt-dlp, so the
//! supported "login" methods are the user's own cookies:
//!   * a Netscape-format `cookies.txt` file (`--cookies`), or
//!   * reading cookies directly from a local browser profile
//!     (`--cookies-from-browser`).
//!
//! Cookies are used only locally by the engine process and are never sent
//! anywhere else, never logged, and their contents are never read by this
//! app (only the file's existence is checked).

use crate::i18n::{tr, trf};
use crate::types::{AuthMode, CookieBrowser, Settings};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AuthConfig {
    pub mode: AuthMode,
    pub cookies_file_path: String,
    pub cookies_browser: CookieBrowser,
}

impl AuthConfig {
    pub fn from_settings(settings: &Settings) -> Self {
        Self {
            mode: settings.auth_mode,
            cookies_file_path: settings.cookies_file_path.clone(),
            cookies_browser: settings.cookies_browser,
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.mode != AuthMode::None
    }

    /// Human-readable status for the settings UI (never includes contents).
    pub fn status_text(&self) -> String {
        match self.mode {
            AuthMode::None => tr("auth.status_none"),
            AuthMode::CookiesFile => {
                let path = self.cookies_file_path.trim();
                if path.is_empty() {
                    tr("auth.status_file_unset")
                } else if PathBuf::from(path).is_file() {
                    tr("auth.status_file_ok")
                } else {
                    tr("auth.status_file_missing")
                }
            }
            AuthMode::Browser => trf(
                "auth.status_browser",
                &[("browser", self.cookies_browser.label())],
            ),
        }
    }

    /// Validate before invoking the engine. A missing cookies file is a
    /// clear, early error instead of an obscure engine failure.
    pub fn validate(&self) -> Result<(), String> {
        if self.mode == AuthMode::CookiesFile {
            let path = self.cookies_file_path.trim();
            if path.is_empty() {
                return Err(tr("auth.error_file_unset"));
            }
            if !PathBuf::from(path).is_file() {
                return Err(trf(
                    "auth.error_file_missing",
                    &[("path", path.to_string())],
                ));
            }
        }
        Ok(())
    }

    /// yt-dlp arguments for this configuration (empty when disabled).
    /// The cookies file path is passed as a single argument; contents are
    /// never read or logged by this app.
    pub fn engine_args(&self) -> Vec<String> {
        match self.mode {
            AuthMode::None => Vec::new(),
            AuthMode::CookiesFile => vec![
                "--cookies".to_string(),
                self.cookies_file_path.trim().to_string(),
            ],
            AuthMode::Browser => vec![
                "--cookies-from-browser".to_string(),
                self.cookies_browser.yt_dlp_name().to_string(),
            ],
        }
    }
}
