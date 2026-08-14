//! telewatch — relays GitHub organisation webhooks to Telegram.
//!
//! A single org-level webhook covers every repository, including ones created
//! later, and delivers immediately. That is why this is a webhook receiver
//! rather than a poller of the events API.

mod config;
mod github;
mod signature;
mod telegram;

use actix_web::{web, App, HttpRequest, HttpResponse, HttpServer, Responder};
use config::Config;
use telegram::Telegram;
use tracing::{error, info, warn};

/// GitHub caps webhook payloads at 25 MB.
const MAX_PAYLOAD: usize = 26 * 1024 * 1024;

struct AppState {
    secret: String,
    telegram: Telegram,
}

#[actix_web::get("/health")]
async fn health() -> impl Responder {
    HttpResponse::Ok().body("ok")
}

#[actix_web::post("/gh-webhook")]
async fn webhook(
    req: HttpRequest,
    body: web::Bytes,
    state: web::Data<AppState>,
) -> impl Responder {
    let header = req
        .headers()
        .get("X-Hub-Signature-256")
        .and_then(|v| v.to_str().ok());

    if !signature::verify(&state.secret, &body, header) {
        warn!("rejected delivery: bad or missing signature");
        return HttpResponse::Unauthorized().body("bad signature");
    }

    let event = req
        .headers()
        .get("X-GitHub-Event")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_owned();

    let payload: serde_json::Value = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(err) => {
            error!(%event, %err, "unparsable payload");
            // The signature was valid, so this is our problem, not GitHub's.
            // Returning 2xx keeps the hook from being auto-disabled.
            return HttpResponse::NoContent().finish();
        }
    };

    if let Some(message) = github::render(&event, &payload) {
        // Answer GitHub first; Telegram is slower and must not delay the ack or
        // risk a redelivery. Failures are logged, never retried into a loop.
        let telegram = state.telegram.clone();
        actix_web::rt::spawn(async move {
            if let Err(err) = telegram.send(&message).await {
                error!(%err, "telegram delivery failed");
            }
        });
        info!(%event, "relayed");
    }

    HttpResponse::Ok().body("ok")
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .init();

    let config = match Config::from_env() {
        Ok(config) => config,
        Err(err) => {
            error!("{err:#}");
            std::process::exit(1);
        }
    };

    let telegram = match Telegram::new(
        config.telegram_token,
        config.telegram_chat_id,
        config.telegram_thread_id,
    ) {
        Ok(client) => client,
        Err(err) => {
            error!("telegram client: {err:#}");
            std::process::exit(1);
        }
    };

    let state = web::Data::new(AppState {
        secret: config.webhook_secret,
        telegram,
    });

    info!(listen = %config.listen, "telewatch started");

    HttpServer::new(move || {
        App::new()
            .app_data(state.clone())
            .app_data(web::PayloadConfig::new(MAX_PAYLOAD))
            .service(health)
            .service(webhook)
    })
    .bind(&config.listen)?
    .run()
    .await
}
