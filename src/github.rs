use serde_json::Value;

/// Render a GitHub webhook payload as a Telegram HTML message.
///
/// Returns `None` for anything not worth reporting. That filtering is the point:
/// a channel that fires on every event gets muted within a week, and once muted
/// the things that matter get muted with it.
pub fn render(event: &str, payload: &Value) -> Option<String> {
    let repo = escape(field(payload, &["repository", "name"]));
    let actor = escape(field(payload, &["sender", "login"]));

    match event {
        "push" => render_push(payload, &repo, &actor),
        "pull_request" => render_pull_request(payload, &repo, &actor),
        "create" | "delete" => render_branch(payload, &repo, &actor, event),
        "release" => render_release(payload, &repo, &actor),
        "repository" => {
            let action = field(payload, &["action"]);
            Some(format!("<b>{actor}</b> {action} repository <code>{repo}</code>"))
        }
        "member" => {
            let action = field(payload, &["action"]);
            let member = escape(field(payload, &["member", "login"]));
            Some(format!(
                "<b>{actor}</b> {action} <b>{member}</b> on <code>{repo}</code>"
            ))
        }
        _ => None,
    }
}

fn render_push(payload: &Value, repo: &str, actor: &str) -> Option<String> {
    let commits = payload["commits"].as_array().map_or(0, Vec::len);
    // Branch creation and deletion also arrive as pushes with no commits; the
    // dedicated create/delete events already cover those.
    if commits == 0 {
        return None;
    }
    let branch = field(payload, &["ref"]).rsplit('/').next().unwrap_or_default();
    let subject = escape(&first_line(field(payload, &["head_commit", "message"]), 80));
    let url = field(payload, &["compare"]);
    let plural = if commits == 1 { "commit" } else { "commits" };
    Some(format!(
        "<b>{actor}</b> pushed {commits} {plural} to <code>{repo}/{branch}</code>\n\
         {subject}\n<a href=\"{url}\">diff</a>"
    ))
}

fn render_pull_request(payload: &Value, repo: &str, actor: &str) -> Option<String> {
    let merged = payload["pull_request"]["merged"].as_bool().unwrap_or(false);
    let verb = match (field(payload, &["action"]), merged) {
        ("opened", _) => "opened",
        ("reopened", _) => "reopened",
        ("ready_for_review", _) => "marked ready",
        ("closed", true) => "merged",
        ("closed", false) => "closed without merging",
        // synchronize, labeled, assigned and friends are noise
        _ => return None,
    };
    let number = payload["number"].as_u64().unwrap_or_default();
    let title = escape(&first_line(field(payload, &["pull_request", "title"]), 80));
    let head = escape(field(payload, &["pull_request", "head", "ref"]));
    let base = escape(field(payload, &["pull_request", "base", "ref"]));
    let url = field(payload, &["pull_request", "html_url"]);
    Some(format!(
        "<b>{actor}</b> {verb} PR #{number} in <code>{repo}</code>\n\
         {title}\n<code>{head} → {base}</code>\n<a href=\"{url}\">view</a>"
    ))
}

fn render_branch(payload: &Value, repo: &str, actor: &str, event: &str) -> Option<String> {
    if field(payload, &["ref_type"]) != "branch" {
        return None;
    }
    let name = escape(field(payload, &["ref"]));
    let verb = if event == "create" { "created" } else { "deleted" };
    Some(format!(
        "<b>{actor}</b> {verb} branch <code>{name}</code> in <code>{repo}</code>"
    ))
}

fn render_release(payload: &Value, repo: &str, actor: &str) -> Option<String> {
    if field(payload, &["action"]) != "published" {
        return None;
    }
    let tag = escape(field(payload, &["release", "tag_name"]));
    let url = field(payload, &["release", "html_url"]);
    Some(format!(
        "<b>{actor}</b> released <code>{tag}</code> in <code>{repo}</code>\n\
         <a href=\"{url}\">notes</a>"
    ))
}

/// Read a nested string field, returning `""` when any part of the path is absent.
fn field<'a>(value: &'a Value, path: &[&str]) -> &'a str {
    let mut cursor = value;
    for key in path {
        cursor = &cursor[*key];
    }
    cursor.as_str().unwrap_or_default()
}

/// Escape the characters Telegram's HTML parse mode treats as markup. Titles and
/// commit messages are user input and would otherwise break the message.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn first_line(text: &str, max_chars: usize) -> String {
    let line = text.lines().next().unwrap_or_default();
    if line.chars().count() > max_chars {
        format!("{}…", line.chars().take(max_chars).collect::<String>())
    } else {
        line.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn renders_a_push() {
        let payload = json!({
            "ref": "refs/heads/development",
            "commits": [{}, {}],
            "head_commit": {"message": "fix: handle expired otp\n\nlonger body"},
            "compare": "https://example.test/compare",
            "repository": {"name": "auth-service"},
            "sender": {"login": "globallstudent"}
        });
        let out = render("push", &payload).expect("push should render");
        assert!(out.contains("pushed 2 commits"));
        assert!(out.contains("auth-service/development"));
        assert!(out.contains("fix: handle expired otp"));
        // only the subject line, never the body
        assert!(!out.contains("longer body"));
    }

    #[test]
    fn ignores_a_push_with_no_commits() {
        let payload = json!({"ref": "refs/heads/x", "commits": [], "repository": {}, "sender": {}});
        assert!(render("push", &payload).is_none());
    }

    #[test]
    fn distinguishes_merged_from_closed() {
        let base = |merged: bool| {
            json!({
                "action": "closed",
                "number": 7,
                "pull_request": {
                    "merged": merged, "title": "add thing",
                    "head": {"ref": "feature"}, "base": {"ref": "production"},
                    "html_url": "https://example.test/pr/7"
                },
                "repository": {"name": "core-service"},
                "sender": {"login": "asilbek"}
            })
        };
        assert!(render("pull_request", &base(true)).unwrap().contains("merged PR #7"));
        assert!(render("pull_request", &base(false))
            .unwrap()
            .contains("closed without merging"));
    }

    #[test]
    fn ignores_noisy_pull_request_actions() {
        let payload = json!({"action": "synchronize", "pull_request": {}, "repository": {}, "sender": {}});
        assert!(render("pull_request", &payload).is_none());
    }

    #[test]
    fn escapes_html_in_user_supplied_text() {
        let payload = json!({
            "ref": "refs/heads/main",
            "commits": [{}],
            "head_commit": {"message": "<script>alert(1)</script>"},
            "compare": "",
            "repository": {"name": "x"},
            "sender": {"login": "<b>eve</b>"}
        });
        let out = render("push", &payload).unwrap();
        assert!(!out.contains("<script>"));
        assert!(out.contains("&lt;script&gt;"));
    }

    #[test]
    fn ignores_tag_creation() {
        let payload = json!({"ref_type": "tag", "ref": "v1", "repository": {}, "sender": {}});
        assert!(render("create", &payload).is_none());
    }

    #[test]
    fn ignores_unknown_events() {
        assert!(render("watch", &json!({"repository": {}, "sender": {}})).is_none());
    }
}
