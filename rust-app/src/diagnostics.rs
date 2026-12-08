//! Session diagnostics contain actionable evidence, never authentication tokens.
use std::collections::VecDeque;

const LIMIT: usize = 100;

#[derive(Debug)]
pub struct Entry {
    pub operation: String,
    pub details: String,
    pub guidance: &'static str,
}

pub fn redact(text: &str, tokens: &[&str]) -> String {
    let mut text = text.to_owned();
    for token in tokens {
        if !token.trim().is_empty() {
            text = text.replace(token, "[token redacted]");
            text = text.replace(token.trim(), "[token redacted]");
        }
    }
    text
}

pub fn record(log: &mut VecDeque<Entry>, operation: String, details: String) -> String {
    let guidance = guidance(&details);
    let summary = format!(
        "{} {guidance}",
        details.lines().next().unwrap_or("Operation failed.")
    );
    if log.len() == LIMIT {
        log.pop_front();
    }
    log.push_back(Entry {
        operation,
        details,
        guidance,
    });
    summary
}

pub fn guidance(details: &str) -> &'static str {
    let text = details.to_lowercase();
    if text.contains("permission denied")
        || text.contains("operation not permitted")
        || text.contains("os error 13")
        || text.contains("os error 1)")
    {
        "Check rename/delete permission on the containing folder and share credentials. For portal paths under /run/flatpak/doc, choose the directly mounted share instead."
    } else if text.contains("read-only") || text.contains("os error 30") {
        "The destination is read-only. Reconnect the share with write access before retrying."
    } else if text.contains("stale file handle")
        || text.contains("not connected")
        || text.contains("os error 107")
        || text.contains("os error 116")
        || text.contains("no such file")
        || text.contains("os error 2)")
    {
        "Check that the share is mounted and reachable, then rescan. If a rename stopped, use Undo last batch before retrying."
    } else if text.contains("already exists")
        || text.contains("occupied")
        || text.contains("duplicated")
    {
        "Inspect the destination filename. Rename or uncheck the conflicting item; existing files are never overwritten."
    } else if text.contains("file changed") || text.contains("renamed file changed") {
        "Rescan to read the current file state. Keep the recovery record if a batch was interrupted."
    } else if text.contains("episode")
        && (text.contains("numbering")
            || text.contains("ambiguous")
            || text.contains("missing")
            || text.contains("multiple episodes"))
    {
        "Check the source listing and episode numbers. Use Adjust this file for an explicit individual match or manual filename."
    } else if text.contains("token") || text.contains("401") || text.contains("403") {
        "Check the TMDB API Read Access Token in Settings, then search again."
    } else if text.contains("online source") || text.contains("timed out") {
        "Check your connection and retry the search. No rename is performed by matching."
    } else if text.contains("safe no-overwrite") || text.contains("not supported") {
        "Try the directly mounted share. This filesystem must support a safe no-overwrite move; no unsafe fallback will be used."
    } else {
        "Open the error console for the affected paths and full details. After a partial rename, use Undo last batch before retrying."
    }
}

pub fn report(log: &VecDeque<Entry>) -> String {
    let mut text = String::from("SignalSort session errors (oldest first)\n");
    for entry in log {
        text.push_str(&format!(
            "\n{}\n{}\nNext step: {}\n",
            entry.operation, entry.details, entry.guidance
        ));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn redacts_saved_and_edited_tokens_and_bounds_session_history() {
        let details = redact(
            "saved-secret edited-secret",
            &["saved-secret", " edited-secret "],
        );
        assert!(!details.contains("saved-secret") && !details.contains("edited-secret"));
        let mut log = VecDeque::new();
        for i in 0..105 {
            record(&mut log, format!("job {i}"), details.clone());
        }
        assert_eq!(log.len(), 100);
        assert_eq!(log[0].operation, "job 5");
        assert!(!report(&log).contains("saved-secret"));
    }
    #[test]
    fn suggests_concrete_actions_for_share_and_collision_errors() {
        assert!(guidance("Operation not permitted (os error 1)").contains("directly mounted"));
        assert!(guidance("Read-only file system").contains("write access"));
        assert!(guidance("Stale file handle").contains("rescan"));
        assert!(guidance("Destination already exists").contains("never overwritten"));
    }
}
