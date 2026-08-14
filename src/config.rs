use anyhow::{Context, Result};

/// Runtime configuration, read once at startup.
///
/// Every field is required. Missing configuration fails the process immediately
/// rather than at the first webhook, when the only symptom would be a delivery
/// that silently never arrives.
#[derive(Clone)]
pub struct Config {
    pub webhook_secret: String,
    pub telegram_token: String,
    pub telegram_chat_id: String,
    /// Forum topic to post into. Unset for a normal group or channel.
    pub telegram_thread_id: Option<String>,
    pub listen: String,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        Ok(Self {
            webhook_secret: required("TELEWATCH_WEBHOOK_SECRET")?,
            telegram_token: required("TELEWATCH_TELEGRAM_TOKEN")?,
            telegram_chat_id: required("TELEWATCH_TELEGRAM_CHAT_ID")?,
            telegram_thread_id: std::env::var("TELEWATCH_TELEGRAM_THREAD_ID")
                .ok()
                .filter(|v| !v.trim().is_empty()),
            listen: std::env::var("TELEWATCH_LISTEN")
                .unwrap_or_else(|_| "0.0.0.0:8099".to_owned()),
        })
    }
}

fn required(key: &str) -> Result<String> {
    let value = std::env::var(key).with_context(|| format!("{key} is not set"))?;
    if value.trim().is_empty() {
        anyhow::bail!("{key} is empty");
    }
    Ok(value)
}
