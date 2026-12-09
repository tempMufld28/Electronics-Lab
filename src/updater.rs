use serde::Deserialize;
use std::io::Read;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::Duration;

pub const REPO_OWNER: &str = "RustyGalaxy734";
pub const REPO_NAME: &str = "Electronics-Lab";
pub const TRACKED_BRANCH: &str = "main";
pub const REPO_WEB_URL: &str = "https://github.com/RustyGalaxy734/Electronics-Lab";

const EXPECTED_API_URL: &str =
    "https://api.github.com/repos/RustyGalaxy734/Electronics-Lab/commits/main";
const REPO_HOST: &str = "github.com";
const REPO_PATH_PREFIX: &str = "/RustyGalaxy734/Electronics-Lab";
const MAX_API_RESPONSE_BYTES: usize = 128 * 1024;
const MAX_REPO_URL_LEN: usize = 256;
const FULL_SHA_HEX_LEN: usize = 40;
const MAX_MESSAGE_CHARS: usize = 200;
const MAX_AUTHOR_CHARS: usize = 100;
const MAX_DATE_CHARS: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuildInfo {
    pub version: &'static str,
    pub commit_sha: &'static str,
    pub short_sha: &'static str,
    pub branch: &'static str,
}

pub fn build_info() -> BuildInfo {
    let version = env!("CARGO_PKG_VERSION");
    let commit_sha = option_env!("ELECTRONICS_LAB_COMMIT_SHA").unwrap_or("unknown");
    let short_sha = if commit_sha.len() >= 7 && commit_sha.is_ascii() {
        &commit_sha[..7]
    } else {
        commit_sha
    };
    let branch = option_env!("ELECTRONICS_LAB_BRANCH").unwrap_or(TRACKED_BRANCH);
    BuildInfo {
        version,
        commit_sha,
        short_sha,
        branch,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteCommit {
    pub sha: String,
    pub short_sha: String,
    pub message: String,
    pub author: String,
    pub date: String,
    pub html_url: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate {
        local_sha: String,
    },
    UpdateAvailable {
        local_sha: String,
        remote: RemoteCommit,
    },
    Error(String),
}

pub struct UpdateChecker {
    status: UpdateStatus,
    rx: Option<Receiver<UpdateStatus>>,
}

impl Default for UpdateChecker {
    fn default() -> Self {
        Self::new()
    }
}

impl UpdateChecker {
    pub fn new() -> Self {
        Self {
            status: UpdateStatus::Idle,
            rx: None,
        }
    }

    /// Starts an asynchronous background check against the GitHub API for the
    /// latest commit on `TRACKED_BRANCH`. Does nothing if a check is already in flight.
    pub fn check_async(&mut self) {
        if self.is_checking() {
            return;
        }
        let info = build_info();
        let (tx, rx) = mpsc::channel();
        let spawn_res = thread::Builder::new()
            .name("electronics-lab-updater".to_string())
            .spawn(move || {
                let result = fetch_and_compare(&info);
                let _ = tx.send(result);
            });

        match spawn_res {
            Ok(_) => {
                self.status = UpdateStatus::Checking;
                self.rx = Some(rx);
            }
            Err(_) => {
                self.rx = None;
                self.status =
                    UpdateStatus::Error("Unable to start background update check.".to_string());
            }
        }
    }

    /// Polls the background worker without blocking. Returns `true` when the status changed.
    pub fn poll(&mut self) -> bool {
        let Some(rx) = &self.rx else {
            return false;
        };
        match rx.try_recv() {
            Ok(new_status) => {
                self.status = new_status;
                self.rx = None;
                true
            }
            Err(TryRecvError::Empty) => false,
            Err(TryRecvError::Disconnected) => {
                self.rx = None;
                if matches!(self.status, UpdateStatus::Checking) {
                    self.status = UpdateStatus::Error("Update check was interrupted.".to_string());
                    true
                } else {
                    false
                }
            }
        }
    }

    pub fn status(&self) -> &UpdateStatus {
        &self.status
    }

    pub fn is_checking(&self) -> bool {
        matches!(self.status, UpdateStatus::Checking)
    }

    /// Verifies that a URL points strictly to the official Electronics-Lab GitHub repository
    /// over HTTPS with exact host/path allowlisting and no userinfo, query/fragment injection,
    /// percent-encoding tricks, whitespace, control characters, backslashes, or traversal.
    pub fn is_safe_repo_url(url: &str) -> bool {
        if url.is_empty() || url.len() > MAX_REPO_URL_LEN {
            return false;
        }
        if !url.bytes().all(|b| b.is_ascii_graphic()) {
            return false;
        }
        let Some(after_scheme) = url.strip_prefix("https://") else {
            return false;
        };
        let Some((host, rest_path)) = after_scheme.split_once('/') else {
            return false;
        };
        if host != REPO_HOST {
            return false;
        }
        let path = format!("/{rest_path}");
        if path.contains('?')
            || path.contains('#')
            || path.contains('@')
            || path.contains('\\')
            || path.contains('%')
            || path.contains("//")
        {
            return false;
        }
        if path == REPO_PATH_PREFIX {
            return true;
        }
        let Some(suffix) = path
            .strip_prefix(REPO_PATH_PREFIX)
            .and_then(|s| s.strip_prefix('/'))
        else {
            return false;
        };
        if suffix.is_empty() {
            return false;
        }
        suffix.split('/').all(|segment| {
            !segment.is_empty()
                && segment != "."
                && segment != ".."
                && !segment.contains("..")
                && segment
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        })
    }
}

fn is_safe_api_url(url: &str) -> bool {
    url == EXPECTED_API_URL
}

#[derive(Deserialize)]
struct ApiCommitResponse {
    sha: String,
    #[serde(default)]
    html_url: Option<String>,
    commit: ApiCommitDetail,
    #[serde(default)]
    author: Option<ApiGithubUser>,
}

#[derive(Deserialize)]
struct ApiCommitDetail {
    #[serde(default)]
    message: String,
    #[serde(default)]
    author: Option<ApiCommitAuthor>,
}

#[derive(Deserialize)]
struct ApiCommitAuthor {
    #[serde(default)]
    name: String,
    #[serde(default)]
    date: String,
}

#[derive(Deserialize)]
struct ApiGithubUser {
    #[serde(default)]
    login: String,
}

/// Pure JSON parser for GitHub's `/repos/{owner}/{repo}/commits/{branch}` endpoint.
pub fn parse_commit_response(json_bytes: &[u8]) -> Result<RemoteCommit, String> {
    if json_bytes.len() > MAX_API_RESPONSE_BYTES {
        return Err("GitHub API response exceeded size limit.".to_string());
    }
    let parsed: ApiCommitResponse = serde_json::from_slice(json_bytes)
        .map_err(|_| "Invalid GitHub API response.".to_string())?;

    let sha = validate_full_sha(&parsed.sha)
        .ok_or_else(|| "GitHub API response contained an invalid commit SHA.".to_string())?;
    let short_sha = sha[..7].to_string();

    let first_line = parsed
        .commit
        .message
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("No commit message");
    let message_clean = sanitize_display_text(first_line, MAX_MESSAGE_CHARS);
    let message = if message_clean.is_empty() {
        "No commit message".to_string()
    } else {
        message_clean
    };

    let author_raw = parsed
        .commit
        .author
        .as_ref()
        .map(|a| a.name.trim())
        .filter(|name| !name.is_empty())
        .or_else(|| {
            parsed
                .author
                .as_ref()
                .map(|u| u.login.trim())
                .filter(|login| !login.is_empty())
        })
        .unwrap_or("unknown");
    let author_clean = sanitize_display_text(author_raw, MAX_AUTHOR_CHARS);
    let author = if author_clean.is_empty() {
        "unknown".to_string()
    } else {
        author_clean
    };

    let date_raw = parsed
        .commit
        .author
        .as_ref()
        .map(|a| a.date.trim())
        .unwrap_or("");
    let date = sanitize_display_text(date_raw, MAX_DATE_CHARS);

    let html_url = parsed
        .html_url
        .as_deref()
        .map(str::trim)
        .filter(|url| UpdateChecker::is_safe_repo_url(url))
        .map(ToString::to_string)
        .unwrap_or_else(|| format!("{REPO_WEB_URL}/commit/{sha}"));

    Ok(RemoteCommit {
        sha,
        short_sha,
        message,
        author,
        date,
        html_url,
    })
}

/// Compares the local build commit SHA against the fetched remote commit.
pub fn compare_commits(local_sha: &str, remote: RemoteCommit) -> UpdateStatus {
    let trimmed = local_sha.trim();
    if let Some(normalized_local) = validate_local_sha(trimmed) {
        if validate_full_sha(&remote.sha).is_some()
            && (remote.sha == normalized_local || remote.sha.starts_with(&normalized_local))
        {
            return UpdateStatus::UpToDate {
                local_sha: normalized_local,
            };
        }
        return UpdateStatus::UpdateAvailable {
            local_sha: normalized_local,
            remote,
        };
    }

    let safe_local = sanitize_display_text(trimmed, FULL_SHA_HEX_LEN);
    UpdateStatus::UpdateAvailable {
        local_sha: if safe_local.is_empty() {
            "unknown".to_string()
        } else {
            safe_local
        },
        remote,
    }
}

fn fetch_and_compare(info: &BuildInfo) -> UpdateStatus {
    let api_url =
        format!("https://api.github.com/repos/{REPO_OWNER}/{REPO_NAME}/commits/{TRACKED_BRANCH}");
    if !is_safe_api_url(&api_url) {
        return UpdateStatus::Error("Blocked invalid update endpoint.".to_string());
    }
    let user_agent = format!("Electronics-Lab/{}", info.version);

    // Redirects are disabled (0) to eliminate redirect-based SSRF / internal network probing.
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout_read(Duration::from_secs(8))
        .timeout_write(Duration::from_secs(5))
        .timeout(Duration::from_secs(12))
        .redirects(0)
        .build();

    let response = match agent
        .get(&api_url)
        .set("Accept", "application/vnd.github+json")
        .set("User-Agent", &user_agent)
        .set("X-GitHub-Api-Version", "2022-11-28")
        .call()
    {
        Ok(resp) => resp,
        Err(ureq::Error::Status(403 | 429, _)) => {
            return UpdateStatus::Error(
                "GitHub API rate limit exceeded. Please try again later.".to_string(),
            );
        }
        Err(ureq::Error::Status(404, _)) => {
            return UpdateStatus::Error(
                "Repository or tracked branch was not found on GitHub.".to_string(),
            );
        }
        Err(ureq::Error::Status(code, _)) if code >= 500 => {
            return UpdateStatus::Error(format!(
                "GitHub service is temporarily unavailable (HTTP {code})."
            ));
        }
        Err(ureq::Error::Status(code, _)) => {
            return UpdateStatus::Error(format!("GitHub API returned HTTP {code}."));
        }
        Err(ureq::Error::Transport(_)) => {
            return UpdateStatus::Error(
                "Unable to reach GitHub (offline or connection timed out).".to_string(),
            );
        }
    };

    let status = response.status();
    if (300..400).contains(&status) {
        return UpdateStatus::Error("GitHub API redirect was blocked.".to_string());
    }
    if status != 200 {
        return UpdateStatus::Error(format!("GitHub API returned unexpected HTTP {status}."));
    }

    if !is_safe_api_url(response.get_url()) {
        return UpdateStatus::Error("Unexpected redirect away from GitHub API.".to_string());
    }

    if let Some(len_header) = response.header("Content-Length")
        && let Ok(declared_len) = len_header.trim().parse::<u64>()
        && declared_len > (MAX_API_RESPONSE_BYTES as u64)
    {
        return UpdateStatus::Error("GitHub API response exceeded size limit.".to_string());
    }

    let mut body = Vec::new();
    let read_res = response
        .into_reader()
        .take((MAX_API_RESPONSE_BYTES as u64) + 1)
        .read_to_end(&mut body);

    if read_res.is_err() {
        return UpdateStatus::Error("Failed to read GitHub API response.".to_string());
    }
    if body.len() > MAX_API_RESPONSE_BYTES {
        return UpdateStatus::Error("GitHub API response exceeded size limit.".to_string());
    }

    match parse_commit_response(&body) {
        Ok(remote) => compare_commits(info.commit_sha, remote),
        Err(err) => UpdateStatus::Error(err),
    }
}

fn validate_full_sha(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.len() != FULL_SHA_HEX_LEN {
        return None;
    }
    if !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(trimmed.to_ascii_lowercase())
}

fn validate_local_sha(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if !(7..=FULL_SHA_HEX_LEN).contains(&trimmed.len()) {
        return None;
    }
    if !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(trimmed.to_ascii_lowercase())
}

fn is_unsafe_display_char(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{061C}'
                | '\u{200E}'
                | '\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2066}'..='\u{2069}'
                | '\u{FEFF}'
        )
}

fn sanitize_display_text(input: &str, max_chars: usize) -> String {
    input
        .chars()
        .filter(|&c| !is_unsafe_display_char(c))
        .take(max_chars)
        .collect::<String>()
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_COMMIT_JSON: &[u8] = br#"{
        "sha": "0123456789abcdef0123456789abcdef01234567",
        "html_url": "https://github.com/RustyGalaxy734/Electronics-Lab/commit/0123456789abcdef0123456789abcdef01234567",
        "commit": {
            "message": "Add updater module\n\nDetailed body line",
            "author": {
                "name": "RustyGalaxy734",
                "date": "2026-04-10T12:34:56Z"
            }
        },
        "author": {
            "login": "RustyGalaxy734"
        }
    }"#;

    #[test]
    fn parse_commit_response_parses_valid_github_payload() {
        let remote = parse_commit_response(SAMPLE_COMMIT_JSON).unwrap();
        assert_eq!(remote.sha, "0123456789abcdef0123456789abcdef01234567");
        assert_eq!(remote.short_sha, "0123456");
        assert_eq!(remote.message, "Add updater module");
        assert_eq!(remote.author, "RustyGalaxy734");
        assert_eq!(remote.date, "2026-04-10T12:34:56Z");
        assert_eq!(
            remote.html_url,
            "https://github.com/RustyGalaxy734/Electronics-Lab/commit/0123456789abcdef0123456789abcdef01234567"
        );
    }

    #[test]
    fn parse_commit_response_sanitizes_unsafe_html_url_and_bad_sha() {
        let spoofed = br#"{
            "sha": "ABCDEF0123456789ABCDEF0123456789ABCDEF01",
            "html_url": "https://evil.example/phish",
            "commit": { "message": "Hi\u0007\u202Eevil\nSecond line" },
            "author": { "login": "\u001b[31mdev" }
        }"#;
        let remote = parse_commit_response(spoofed).unwrap();
        assert_eq!(remote.sha, "abcdef0123456789abcdef0123456789abcdef01");
        assert_eq!(remote.author, "[31mdev");
        assert_eq!(remote.message, "Hievil");
        assert_eq!(
            remote.html_url,
            "https://github.com/RustyGalaxy734/Electronics-Lab/commit/abcdef0123456789abcdef0123456789abcdef01"
        );

        // Remote SHA must be strictly 40 hex chars
        for bad_sha in [
            "",
            "not-hex!",
            "0123456",
            "abcdef1234567890",
            &"a".repeat(39),
            &"a".repeat(41),
            &"a".repeat(64),
        ] {
            let payload = format!(r#"{{"sha": "{bad_sha}", "commit": {{"message": "x"}}}}"#);
            assert!(
                parse_commit_response(payload.as_bytes()).is_err(),
                "expected remote SHA rejection for {bad_sha:?}"
            );
        }

        // Oversized JSON payload must be rejected before parsing
        let oversized = vec![b' '; MAX_API_RESPONSE_BYTES + 1];
        assert!(parse_commit_response(&oversized).is_err());

        // Malformed JSON error must not leak internal parser diagnostics
        let err = parse_commit_response(b"{not-json").unwrap_err();
        assert_eq!(err, "Invalid GitHub API response.");

        // Excessive message length is capped
        let long_msg = "x".repeat(500);
        let payload = format!(
            r#"{{"sha":"0123456789abcdef0123456789abcdef01234567","commit":{{"message":"{long_msg}"}}}}"#
        );
        let parsed = parse_commit_response(payload.as_bytes()).unwrap();
        assert_eq!(parsed.message.chars().count(), MAX_MESSAGE_CHARS);
    }

    #[test]
    fn compare_commits_detects_up_to_date_and_update_available() {
        let remote = parse_commit_response(SAMPLE_COMMIT_JSON).unwrap();

        assert_eq!(
            compare_commits("0123456789abcdef0123456789abcdef01234567", remote.clone()),
            UpdateStatus::UpToDate {
                local_sha: "0123456789abcdef0123456789abcdef01234567".to_string()
            }
        );

        // Short local SHA prefix matches full remote SHA
        assert_eq!(
            compare_commits("0123456", remote.clone()),
            UpdateStatus::UpToDate {
                local_sha: "0123456".to_string()
            }
        );

        // Different commit SHA reports update available
        assert!(matches!(
            compare_commits("fedcba9876543210", remote.clone()),
            UpdateStatus::UpdateAvailable { .. }
        ));

        // Unknown local SHA reports update available
        assert!(matches!(
            compare_commits("unknown", remote),
            UpdateStatus::UpdateAvailable { local_sha, .. } if local_sha == "unknown"
        ));
    }

    #[test]
    fn is_safe_repo_url_allows_only_official_https_repo() {
        assert!(UpdateChecker::is_safe_repo_url(REPO_WEB_URL));
        assert!(UpdateChecker::is_safe_repo_url(
            "https://github.com/RustyGalaxy734/Electronics-Lab/commit/0123456789abcdef0123456789abcdef01234567"
        ));
        assert!(UpdateChecker::is_safe_repo_url(
            "https://github.com/RustyGalaxy734/Electronics-Lab/releases"
        ));
        assert!(UpdateChecker::is_safe_repo_url(
            "https://github.com/RustyGalaxy734/Electronics-Lab/releases/tag/v0.1.0"
        ));

        let too_long = format!(
            "{REPO_WEB_URL}/commit/{}",
            "a".repeat(MAX_REPO_URL_LEN + 10)
        );
        for bad in [
            "",
            "http://github.com/RustyGalaxy734/Electronics-Lab",
            "https://github.com@evil.com/RustyGalaxy734/Electronics-Lab",
            "https://user:pass@github.com/RustyGalaxy734/Electronics-Lab",
            "https://github.com:443/RustyGalaxy734/Electronics-Lab",
            "https://github.com/RustyGalaxy734/Electronics-Lab.evil.com",
            "https://github.com/RustyGalaxy734/Electronics-Lab2/commit/123",
            "https://github.com/RustyGalaxy734/Electronics-Lab/",
            "https://github.com/RustyGalaxy734/Electronics-Lab//commit/123",
            "https://github.com/RustyGalaxy734/Electronics-Lab/../other",
            "https://github.com/RustyGalaxy734/Electronics-Lab/./commit/123",
            "https://github.com/RustyGalaxy734/Electronics-Lab/%2e%2e/other",
            "https://github.com/RustyGalaxy734/Electronics-Lab/commit/123?redirect=https://evil.com",
            "https://github.com/RustyGalaxy734/Electronics-Lab/commit/123#frag",
            "https://github.com/RustyGalaxy734/Electronics-Lab/commit/123 foo",
            "https://github.com/RustyGalaxy734/Electronics-Lab\\..\\evil",
            "https://github.com/RustyGalaxy734/Electronics-Lab/commit/123;rm",
            "https://github.com/RustyGalaxy734/Electronics-Lab\nhttps://evil.com",
            "https://user@github.com/RustyGalaxy734/Electronics-Lab",
            "javascript:alert(1)",
            "file:///etc/passwd",
            &too_long,
        ] {
            assert!(
                !UpdateChecker::is_safe_repo_url(bad),
                "expected URL to be rejected: {bad}"
            );
        }
    }

    #[test]
    fn is_safe_api_url_matches_only_exact_endpoint() {
        assert!(is_safe_api_url(EXPECTED_API_URL));
        for bad in [
            "http://api.github.com/repos/RustyGalaxy734/Electronics-Lab/commits/main",
            "https://api.github.com/repos/RustyGalaxy734/Electronics-Lab/commits/main?foo=bar",
            "https://api.github.com/repos/evil/repo/commits/main",
            "https://169.254.169.254/latest/meta-data/",
            "https://127.0.0.1:8080/admin",
        ] {
            assert!(!is_safe_api_url(bad), "expected API URL rejection: {bad}");
        }
    }

    #[test]
    fn checker_initial_state_and_poll_behavior() {
        let mut checker = UpdateChecker::new();
        assert_eq!(*checker.status(), UpdateStatus::Idle);
        assert!(!checker.is_checking());
        assert!(!checker.poll());

        let (tx, rx) = mpsc::channel();
        checker.status = UpdateStatus::Checking;
        checker.rx = Some(rx);
        assert!(checker.is_checking());
        assert!(!checker.poll());

        tx.send(UpdateStatus::UpToDate {
            local_sha: "0123456".to_string(),
        })
        .unwrap();
        assert!(checker.poll());
        assert!(!checker.is_checking());
        assert_eq!(
            *checker.status(),
            UpdateStatus::UpToDate {
                local_sha: "0123456".to_string()
            }
        );
    }

    #[test]
    fn build_info_exposes_non_empty_metadata() {
        let info = build_info();
        assert!(!info.version.is_empty());
        assert!(!info.commit_sha.is_empty());
        assert!(!info.short_sha.is_empty());
        assert!(!info.branch.is_empty());
    }
}
