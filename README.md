# telewatch

Relays GitHub organisation webhooks to a Telegram channel: pushes, pull requests,
branches, releases and membership changes across every repo in the org.

A single org-level webhook covers all repositories, including ones created later,
and delivers immediately — which is why this is a receiver rather than a poller.

## Configuration

All required; the process exits at startup if any is missing.

| Variable | Purpose |
|---|---|
| `TELEWATCH_WEBHOOK_SECRET` | Shared secret, identical to the one set on the GitHub webhook |
| `TELEWATCH_TELEGRAM_TOKEN` | Bot token from @BotFather |
| `TELEWATCH_TELEGRAM_CHAT_ID` | Target chat or channel id (negative for groups/channels) |
| `TELEWATCH_TELEGRAM_THREAD_ID` | Optional. Forum topic id; omit for a normal group or channel |
| `TELEWATCH_LISTEN` | Bind address, default `0.0.0.0:8099` |

## Endpoints

- `POST /gh-webhook` — webhook receiver. Rejects anything without a valid
  `X-Hub-Signature-256` with `401`.
- `GET /health` — liveness probe.

## Security

The signature check is the entire security model of a public webhook endpoint:
without it, anyone who learns the URL can post arbitrary messages into the
channel. Verification uses a constant-time comparison, and the body is not parsed
until the signature passes.

All user-supplied text (commit subjects, PR titles, usernames) is HTML-escaped
before being sent, so it cannot break out of Telegram's markup.

## Development

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
```
