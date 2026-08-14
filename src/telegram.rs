use anyhow::{bail, Result};
use std::time::Duration;

/// Minimal Telegram Bot API client — only `sendMessage` is needed.
#[derive(Clone)]
pub struct Telegram {
    http: reqwest::Client,
    token: String,
    chat_id: String,
    thread_id: Option<String>,
}

impl Telegram {
    pub fn new(token: String, chat_id: String, thread_id: Option<String>) -> Result<Self> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()?;
        Ok(Self { http, token, chat_id, thread_id })
    }

    pub async fn send(&self, html: &str) -> Result<()> {
        let url = format!("https://api.telegram.org/bot{}/sendMessage", self.token);
        let mut form = vec![
            ("chat_id", self.chat_id.as_str()),
            ("parse_mode", "HTML"),
            ("disable_web_page_preview", "true"),
            ("text", html),
        ];
        // Forum groups route by topic; without this the message lands in General.
        if let Some(thread) = &self.thread_id {
            form.push(("message_thread_id", thread.as_str()));
        }
        let response = self.http.post(url).form(&form).send().await?;

        if !response.status().is_success() {
            let status = response.status();
            // Telegram explains refusals in the body (bad chat id, bot not a
            // member, malformed HTML); without it the failure is unguessable.
            let body = response.text().await.unwrap_or_default();
            bail!("telegram returned {status}: {body}");
        }
        Ok(())
    }
}
