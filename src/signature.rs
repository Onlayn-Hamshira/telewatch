use hmac::{Hmac, Mac};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

/// Verify GitHub's `X-Hub-Signature-256` header against the raw request body.
///
/// This is the entire security model of a public webhook endpoint: without it,
/// anyone who learns the URL can post arbitrary messages into the team's
/// channel. `Mac::verify_slice` compares in constant time — a plain `==` on the
/// digest would leak timing information and allow the signature to be recovered
/// byte by byte.
pub fn verify(secret: &str, body: &[u8], header: Option<&str>) -> bool {
    let Some(header) = header else {
        return false;
    };
    let Some(hex_digest) = header.strip_prefix("sha256=") else {
        return false;
    };
    let Ok(expected) = hex::decode(hex_digest) else {
        return false;
    };
    let Ok(mut mac) = HmacSha256::new_from_slice(secret.as_bytes()) else {
        return false;
    };
    mac.update(body);
    mac.verify_slice(&expected).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "s3cr3t";
    const BODY: &[u8] = br#"{"action":"opened"}"#;

    fn valid_header() -> String {
        let mut mac = HmacSha256::new_from_slice(SECRET.as_bytes()).unwrap();
        mac.update(BODY);
        format!("sha256={}", hex::encode(mac.finalize().into_bytes()))
    }

    #[test]
    fn accepts_a_correct_signature() {
        assert!(verify(SECRET, BODY, Some(&valid_header())));
    }

    #[test]
    fn rejects_a_missing_header() {
        assert!(!verify(SECRET, BODY, None));
    }

    #[test]
    fn rejects_the_wrong_secret() {
        assert!(!verify("other", BODY, Some(&valid_header())));
    }

    #[test]
    fn rejects_a_tampered_body() {
        assert!(!verify(SECRET, b"{}", Some(&valid_header())));
    }

    #[test]
    fn rejects_a_malformed_header() {
        assert!(!verify(SECRET, BODY, Some("sha256=nothex")));
        assert!(!verify(SECRET, BODY, Some("deadbeef")));
    }
}
