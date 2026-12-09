use crate::storage::{
    MAX_SETTINGS_FILE_BYTES, app_config_dir, atomic_write_bytes, read_bounded_string,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf, Prefix};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MAX_RECENT_CIRCUITS: usize = 50;

const MAX_RECENT_CIRCUITS_INSPECT: usize = 256;
const MAX_THEME_ID_LEN: usize = 32;
const MAX_SETTINGS_PATH_BYTES: usize = 4096;
const FULL_SHA_HEX_LEN: usize = 40;
const MAX_CIRCUIT_NAME_CHARS: usize = 120;
const MAX_LAST_OPENED_CHARS: usize = 32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CircuitKind {
    #[default]
    Schematic,
    Logic,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentCircuit {
    #[serde(default)]
    pub name: String,
    pub path: PathBuf,
    #[serde(default)]
    pub kind: CircuitKind,
    #[serde(default)]
    pub last_opened: String,
}

fn default_language() -> String {
    "es".to_string()
}

fn default_theme_id() -> String {
    "dark-modern".to_string()
}

fn default_check_updates() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default = "default_theme_id")]
    pub theme_id: String,
    #[serde(default)]
    pub setup_completed: bool,
    #[serde(default)]
    pub working_dir: Option<PathBuf>,
    #[serde(default)]
    pub grid_style: u8,
    #[serde(default = "default_check_updates")]
    pub check_updates_on_startup: bool,
    #[serde(default)]
    pub dismissed_update_sha: Option<String>,
    #[serde(default)]
    pub custom_icon_path: Option<PathBuf>,
    #[serde(default)]
    pub recent_circuits: Vec<RecentCircuit>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: default_language(),
            theme_id: default_theme_id(),
            setup_completed: false,
            working_dir: None,
            grid_style: 0,
            check_updates_on_startup: default_check_updates(),
            dismissed_update_sha: None,
            custom_icon_path: None,
            recent_circuits: Vec::new(),
        }
    }
}

impl AppSettings {
    /// Returns the default path to `settings.json` inside the platform config directory.
    pub fn settings_path() -> Result<PathBuf, String> {
        Ok(app_config_dir()?.join("settings.json"))
    }

    /// Loads application settings from the default settings path, falling back
    /// to defaults if the file is missing, unreadable, or malformed.
    pub fn load() -> Self {
        Self::settings_path()
            .map(|path| Self::load_from_path(&path))
            .unwrap_or_default()
    }

    /// Persists application settings atomically to the default settings path.
    pub fn save(&self) -> Result<(), String> {
        let path = Self::settings_path()?;
        self.save_to_path(&path)
    }

    /// Loads and normalizes application settings from an explicit path.
    /// Falls back to `AppSettings::default()` on I/O, size-limit, or JSON errors.
    pub fn load_from_path(path: &Path) -> Self {
        let Ok(raw) = read_bounded_string(path, MAX_SETTINGS_FILE_BYTES) else {
            return Self::default();
        };
        serde_json::from_str::<Self>(&raw)
            .map(Self::normalized)
            .unwrap_or_default()
    }

    /// Normalizes and atomically writes application settings to an explicit path
    /// with restrictive permissions (`0600` on Unix).
    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        let clean = self.clone().normalized();
        let data = serde_json::to_vec_pretty(&clean)
            .map_err(|_| "Failed to serialize settings.".to_string())?;
        atomic_write_bytes(path, &data, true)
    }

    /// Records a circuit file at the top of `recent_circuits`, deduplicating by
    /// canonicalized/normalized path and enforcing `MAX_RECENT_CIRCUITS`. Invalid
    /// paths (relative, traversal `..`, symlinks, non-regular files, non-JSON
    /// paths, reserved device names, or control/bidi chars) are ignored silently.
    pub fn record_recent_circuit(&mut self, path: &Path, kind: CircuitKind) {
        let Some(clean_path) = resolve_recent_circuit_path(path) else {
            return;
        };
        let name = circuit_name_from_path(&clean_path);
        let last_opened = current_utc_timestamp();

        let target_lexical = strip_curdir_if_safe(&clean_path);
        let target_canonical = canonical_existing_regular(&clean_path);

        self.recent_circuits.retain(|entry| {
            !paths_match_recent(
                &entry.path,
                &clean_path,
                target_lexical.as_deref(),
                target_canonical.as_deref(),
            )
        });
        self.recent_circuits.insert(
            0,
            RecentCircuit {
                name,
                path: clean_path,
                kind,
                last_opened,
            },
        );
        self.recent_circuits.truncate(MAX_RECENT_CIRCUITS);
    }

    /// Removes any recent circuit entry matching `path` (by exact path, lexically
    /// normalized path, or canonicalized path in either direction).
    pub fn remove_recent_circuit(&mut self, path: &Path) {
        let target_lexical = strip_curdir_if_safe(path);
        let target_canonical = canonical_existing_path(path);
        self.recent_circuits.retain(|entry| {
            !paths_match_recent(
                &entry.path,
                path,
                target_lexical.as_deref(),
                target_canonical.as_deref(),
            )
        });
    }

    /// Clamps and sanitizes all fields into valid canonical values.
    pub fn normalized(mut self) -> Self {
        self.language = match self.language.trim().to_ascii_lowercase().as_str() {
            "en" => "en".to_string(),
            _ => "es".to_string(),
        };

        let theme = self.theme_id.trim().to_ascii_lowercase();
        self.theme_id = if is_valid_theme_slug(&theme) {
            theme
        } else {
            default_theme_id()
        };

        self.grid_style = self.grid_style.min(2);

        self.dismissed_update_sha = self.dismissed_update_sha.and_then(|sha| {
            let trimmed = sha.trim();
            if trimmed.len() == FULL_SHA_HEX_LEN && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
                Some(trimmed.to_ascii_lowercase())
            } else {
                None
            }
        });

        self.working_dir = self.working_dir.and_then(sanitize_settings_path);
        self.custom_icon_path = self
            .custom_icon_path
            .and_then(|p| sanitize_settings_file_path(p, "png"));

        let cap = self.recent_circuits.len().min(MAX_RECENT_CIRCUITS);
        let mut seen_paths = HashSet::with_capacity(cap);
        let mut clean_recent = Vec::with_capacity(cap);
        for entry in self
            .recent_circuits
            .into_iter()
            .take(MAX_RECENT_CIRCUITS_INSPECT)
        {
            if clean_recent.len() >= MAX_RECENT_CIRCUITS {
                break;
            }
            let Some(clean_path) = sanitize_settings_file_path(entry.path, "json") else {
                continue;
            };
            let dedup_key =
                canonical_existing_regular(&clean_path).unwrap_or_else(|| clean_path.clone());
            if !seen_paths.insert(dedup_key) {
                continue;
            }
            let clean_name = sanitize_display_text(&entry.name, MAX_CIRCUIT_NAME_CHARS);
            let name = if clean_name.is_empty() {
                circuit_name_from_path(&clean_path)
            } else {
                clean_name
            };
            let last_opened = sanitize_display_text(&entry.last_opened, MAX_LAST_OPENED_CHARS);
            clean_recent.push(RecentCircuit {
                name,
                path: clean_path,
                kind: entry.kind,
                last_opened,
            });
        }
        self.recent_circuits = clean_recent;

        self
    }
}

fn is_valid_theme_slug(slug: &str) -> bool {
    if slug.is_empty()
        || slug.len() > MAX_THEME_ID_LEN
        || slug.starts_with('-')
        || slug.ends_with('-')
    {
        return false;
    }
    slug.bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn is_unsafe_display_char(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{061C}'
                | '\u{200B}'
                | '\u{200E}'
                | '\u{200F}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2060}'
                | '\u{2066}'..='\u{2069}'
                | '\u{FEFF}'
        )
}

fn sanitize_display_text(input: &str, max_chars: usize) -> String {
    input
        .chars()
        .skip_while(|&c| c.is_whitespace() || is_unsafe_display_char(c))
        .filter(|&c| !is_unsafe_display_char(c))
        .take(max_chars)
        .collect::<String>()
        .trim_end()
        .to_string()
}

fn has_unsafe_network_or_device_prefix(raw: &str, path: &Path) -> bool {
    // Reject Windows UNC network shares and raw device namespaces on all OSes
    // (while permitting Windows verbatim disk paths like `\\?\C:\...`).
    if raw.starts_with(r"\\.\")
        || raw.starts_with("//./")
        || raw.starts_with(r"\\?\UNC\")
        || raw.starts_with("//?/UNC/")
        || raw.starts_with("//")
    {
        return true;
    }
    if let Some(rest) = raw.strip_prefix(r"\\?\") {
        let bytes = rest.as_bytes();
        let is_drive = bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && (bytes[2] == b'\\' || bytes[2] == b'/');
        if !is_drive {
            return true;
        }
    } else if raw.starts_with(r"\\") {
        return true;
    }

    path.components().any(|c| match c {
        Component::Prefix(prefix) => matches!(
            prefix.kind(),
            Prefix::UNC(_, _)
                | Prefix::VerbatimUNC(_, _)
                | Prefix::DeviceNS(_)
                | Prefix::Verbatim(_)
        ),
        _ => false,
    })
}

fn has_unsafe_path_syntax(path: &Path) -> bool {
    let Some(raw) = path.to_str() else {
        return true;
    };
    if raw.trim().is_empty()
        || raw.len() > MAX_SETTINGS_PATH_BYTES
        || raw.chars().any(is_unsafe_display_char)
        || has_unsafe_network_or_device_prefix(raw, path)
    {
        return true;
    }
    if raw.split(['/', '\\']).any(|seg| seg == "..") {
        return true;
    }
    path.components().any(|c| matches!(c, Component::ParentDir))
}

fn is_windows_reserved_filename(name: &str) -> bool {
    let stem = name
        .trim_end_matches([' ', '.'])
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end_matches(' ');
    let upper = stem.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "CLOCK$"
            | "COM0"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT0"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

fn sanitize_settings_file_path(path: PathBuf, required_ext: &str) -> Option<PathBuf> {
    let clean = sanitize_settings_path(path)?;

    let file_name = clean.file_name()?.to_str()?;
    if file_name.is_empty()
        || file_name.ends_with('.')
        || file_name.ends_with(' ')
        || is_windows_reserved_filename(file_name)
    {
        return None;
    }

    let ext = clean.extension()?.to_str()?;
    if !ext.eq_ignore_ascii_case(required_ext) {
        return None;
    }

    let stem = clean.file_stem()?.to_str()?;
    if stem.trim().is_empty() || is_windows_reserved_filename(stem) {
        return None;
    }

    // Reject symlinks (including dangling symlinks) and non-regular files
    // (directories, FIFOs, sockets, device nodes) when the path exists on disk.
    match std::fs::symlink_metadata(&clean) {
        Ok(meta) => {
            let ft = meta.file_type();
            if ft.is_symlink() || !ft.is_file() {
                return None;
            }
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(_) => return None,
    }

    Some(clean)
}

fn canonical_existing_regular(path: &Path) -> Option<PathBuf> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    let ft = meta.file_type();
    if ft.is_symlink() || !ft.is_file() {
        return None;
    }
    std::fs::canonicalize(path).ok()
}

fn canonical_existing_path(path: &Path) -> Option<PathBuf> {
    if has_unsafe_path_syntax(path) || !path.is_absolute() {
        return None;
    }
    std::fs::canonicalize(path).ok()
}

fn strip_curdir_if_safe(path: &Path) -> Option<PathBuf> {
    if has_unsafe_path_syntax(path) {
        return None;
    }
    let mut clean = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::ParentDir => return None,
            Component::CurDir => {}
            other => clean.push(other.as_os_str()),
        }
    }
    (!clean.as_os_str().is_empty()).then_some(clean)
}

fn paths_match_recent(
    stored: &Path,
    target: &Path,
    target_lexical: Option<&Path>,
    target_canonical: Option<&Path>,
) -> bool {
    if stored == target {
        return true;
    }
    let stored_lexical = strip_curdir_if_safe(stored);
    if let (Some(sl), Some(tl)) = (stored_lexical.as_deref(), target_lexical)
        && sl == tl
    {
        return true;
    }
    if let Some(tl) = target_lexical
        && stored == tl
    {
        return true;
    }
    if let Some(tc) = target_canonical {
        if stored == tc || stored_lexical.as_deref() == Some(tc) {
            return true;
        }
        if let Some(sc) = canonical_existing_path(stored)
            && sc == tc
        {
            return true;
        }
    } else if let Some(sc) = canonical_existing_path(stored)
        && (sc == target || target_lexical.is_some_and(|tl| sc == tl))
    {
        return true;
    }
    false
}

fn resolve_recent_circuit_path(path: &Path) -> Option<PathBuf> {
    // Validate syntax, absoluteness, `.json` extension, reserved names, and
    // symlink/non-regular file checks BEFORE any canonicalization so relative
    // paths and symlinks can never be silently elevated into valid entries.
    let clean = sanitize_settings_file_path(path.to_path_buf(), "json")?;
    match std::fs::symlink_metadata(&clean) {
        Ok(meta) => {
            let ft = meta.file_type();
            if ft.is_symlink() || !ft.is_file() {
                return None;
            }
            let canonical = std::fs::canonicalize(&clean).ok()?;
            sanitize_settings_file_path(canonical, "json")
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Some(clean),
        Err(_) => None,
    }
}

fn circuit_name_from_path(path: &Path) -> String {
    let raw = path
        .file_stem()
        .and_then(|s| s.to_str())
        .or_else(|| path.file_name().and_then(|s| s.to_str()))
        .unwrap_or("");
    let cleaned = sanitize_display_text(raw, MAX_CIRCUIT_NAME_CHARS);
    if cleaned.is_empty() {
        "Untitled".to_string()
    } else {
        cleaned
    }
}

fn current_utc_timestamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format_utc_timestamp(secs)
}

fn format_utc_timestamp(secs_since_epoch: u64) -> String {
    // Clamp to 9999-12-31 23:59:59 UTC so calendar arithmetic never overflows.
    const MAX_UTC_SECS: u64 = 253_402_300_799;
    let clamped = secs_since_epoch.min(MAX_UTC_SECS);
    let days = (clamped / 86_400) as i64;
    let secs_of_day = clamped % 86_400;
    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;

    // Howard Hinnant's civil_from_days algorithm (proleptic Gregorian calendar).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    let year = if m <= 2 { y + 1 } else { y };

    format!("{year:04}-{m:02}-{d:02} {hour:02}:{minute:02}")
}

fn sanitize_settings_path(path: PathBuf) -> Option<PathBuf> {
    if has_unsafe_path_syntax(&path) || !path.is_absolute() {
        return None;
    }

    let mut clean = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::ParentDir => return None,
            Component::CurDir => {}
            other => clean.push(other.as_os_str()),
        }
    }

    (!clean.as_os_str().is_empty()).then_some(clean)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_settings_path(label: &str) -> (PathBuf, PathBuf) {
        let seq = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "electronics_lab_settings_{label}_{}_{seq}",
            std::process::id()
        ));
        let file = dir.join("settings.json");
        (dir, file)
    }

    /// Platform-native absolute base directory guaranteed not to exist on disk
    /// and free of `.`/`..` components for deterministic cross-platform path tests.
    fn virtual_abs_root() -> PathBuf {
        let mut clean = PathBuf::new();
        for comp in std::env::temp_dir().components() {
            match comp {
                Component::CurDir | Component::ParentDir => {}
                other => clean.push(other.as_os_str()),
            }
        }
        clean.push(format!(
            "electronics_lab_virtual_root_{}",
            std::process::id()
        ));
        clean
    }

    #[test]
    fn defaults_match_specification() {
        let s = AppSettings::default();
        assert_eq!(s.language, "es");
        assert_eq!(s.theme_id, "dark-modern");
        assert!(!s.setup_completed);
        assert_eq!(s.working_dir, None);
        assert_eq!(s.grid_style, 0);
        assert!(s.check_updates_on_startup);
        assert_eq!(s.dismissed_update_sha, None);
        assert_eq!(s.custom_icon_path, None);
        assert!(s.recent_circuits.is_empty());
    }

    #[test]
    fn save_and_load_round_trip() {
        let (dir, path) = temp_settings_path("roundtrip");
        let root = virtual_abs_root();
        let circuits_unnorm = root.join(".").join("circuits");
        let circuits_clean = root.join("circuits");
        let icon_path = root.join("logo.png");
        let half_adder_unnorm = circuits_unnorm.join("half_adder.json");
        let half_adder_clean = circuits_clean.join("half_adder.json");
        let rc_filter_clean = circuits_clean.join("rc_filter.json");

        let full_sha_upper = "ABCDEF0123456789ABCDEF0123456789ABCDEF01";
        let full_sha_lower = "abcdef0123456789abcdef0123456789abcdef01";
        let original = AppSettings {
            language: "EN".to_string(),
            theme_id: "light-modern".to_string(),
            setup_completed: true,
            working_dir: Some(circuits_unnorm),
            grid_style: 2,
            check_updates_on_startup: false,
            dismissed_update_sha: Some(full_sha_upper.to_string()),
            custom_icon_path: Some(icon_path.clone()),
            recent_circuits: vec![
                RecentCircuit {
                    name: "Half Adder".to_string(),
                    path: half_adder_unnorm,
                    kind: CircuitKind::Logic,
                    last_opened: "2026-04-01 12:30".to_string(),
                },
                RecentCircuit {
                    name: "RC Filter".to_string(),
                    path: rc_filter_clean,
                    kind: CircuitKind::Schematic,
                    last_opened: "2026-04-01 11:00".to_string(),
                },
            ],
        };

        original.save_to_path(&path).unwrap();

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        let loaded = AppSettings::load_from_path(&path);

        assert_eq!(loaded.language, "en");
        assert_eq!(loaded.theme_id, "light-modern");
        assert!(loaded.setup_completed);
        assert_eq!(loaded.working_dir, Some(circuits_clean));
        assert_eq!(loaded.grid_style, 2);
        assert!(!loaded.check_updates_on_startup);
        assert_eq!(
            loaded.dismissed_update_sha,
            Some(full_sha_lower.to_string())
        );
        assert_eq!(loaded.custom_icon_path, Some(icon_path));
        assert_eq!(loaded.recent_circuits.len(), 2);
        assert_eq!(loaded.recent_circuits[0].name, "Half Adder");
        assert_eq!(loaded.recent_circuits[0].path, half_adder_clean);
        assert_eq!(loaded.recent_circuits[0].kind, CircuitKind::Logic);
        assert_eq!(loaded.recent_circuits[0].last_opened, "2026-04-01 12:30");
        assert_eq!(loaded.recent_circuits[1].kind, CircuitKind::Schematic);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn normalization_clamps_and_sanitizes_invalid_values() {
        let (dir, path) = temp_settings_path("normalize");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            &path,
            r#"{
                "language": "fr",
                "theme_id": "../evil",
                "grid_style": 99,
                "dismissed_update_sha": "abcdef1234567",
                "working_dir": "/tmp/../etc/passwd",
                "custom_icon_path": "/tmp/bad\u0000icon.png"
            }"#,
        )
        .unwrap();

        let loaded = AppSettings::load_from_path(&path);
        assert_eq!(loaded.language, "es");
        assert_eq!(loaded.theme_id, "dark-modern");
        assert_eq!(loaded.grid_style, 2);
        assert_eq!(loaded.dismissed_update_sha, None);
        assert_eq!(loaded.working_dir, None);
        assert_eq!(loaded.custom_icon_path, None);
        assert!(loaded.check_updates_on_startup);
        assert!(loaded.recent_circuits.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn normalization_enforces_strict_theme_sha_and_path_rules() {
        for bad_theme in [
            "",
            "   ",
            "-dark",
            "dark-",
            "dark_modern",
            "dark modern",
            "dark/modern",
            "dark\nmodern",
            &"a".repeat(MAX_THEME_ID_LEN + 1),
        ] {
            let s = AppSettings {
                theme_id: bad_theme.to_string(),
                ..Default::default()
            }
            .normalized();
            assert_eq!(
                s.theme_id, "dark-modern",
                "expected fallback for theme {bad_theme:?}"
            );
        }

        // Exact 40 hex chars required for dismissed_update_sha
        for bad_sha in [
            "",
            "0123456",
            &"a".repeat(39),
            &"a".repeat(41),
            &"a".repeat(64),
            &format!("{}g", "a".repeat(39)),
        ] {
            let s = AppSettings {
                dismissed_update_sha: Some(bad_sha.to_string()),
                ..Default::default()
            }
            .normalized();
            assert_eq!(
                s.dismissed_update_sha, None,
                "expected None for SHA {bad_sha:?}"
            );
        }

        // Path sanitization rejects relative paths, traversal, NUL/control/bidi chars, and huge lengths
        let root = virtual_abs_root();
        let root_s = root.to_string_lossy();
        for bad_path in [
            String::new(),
            "   ".to_string(),
            "relative/path".to_string(),
            format!("{root_s}/../etc/shadow"),
            format!("{root_s}/has\0null.png"),
            format!("{root_s}/has\nnewline.png"),
            format!("{root_s}/spoof\u{202E}gnp.exe"),
            format!("{root_s}/{}", "a".repeat(MAX_SETTINGS_PATH_BYTES + 1)),
        ] {
            let s = AppSettings {
                working_dir: Some(PathBuf::from(&bad_path)),
                custom_icon_path: Some(PathBuf::from(&bad_path)),
                ..Default::default()
            }
            .normalized();
            assert_eq!(s.working_dir, None, "expected None for path {bad_path:?}");
            assert_eq!(
                s.custom_icon_path, None,
                "expected None for path {bad_path:?}"
            );
        }
    }

    #[test]
    fn record_recent_circuit_inserts_deduplicates_and_caps() {
        let (dir, _) = temp_settings_path("recent_ops");
        fs::create_dir_all(&dir).unwrap();
        let file_a = dir.join("voltage_divider.json");
        let file_b = dir.join("alu_4bit.json");
        fs::write(&file_a, b"{}").unwrap();
        fs::write(&file_b, b"{}").unwrap();

        let mut settings = AppSettings::default();
        settings.record_recent_circuit(&file_a, CircuitKind::Schematic);
        assert_eq!(settings.recent_circuits.len(), 1);
        assert_eq!(settings.recent_circuits[0].name, "voltage_divider");
        assert_eq!(settings.recent_circuits[0].kind, CircuitKind::Schematic);
        assert_eq!(settings.recent_circuits[0].last_opened.len(), 16);
        assert_eq!(&settings.recent_circuits[0].last_opened[4..5], "-");
        assert_eq!(&settings.recent_circuits[0].last_opened[7..8], "-");
        assert_eq!(&settings.recent_circuits[0].last_opened[10..11], " ");
        assert_eq!(&settings.recent_circuits[0].last_opened[13..14], ":");

        settings.record_recent_circuit(&file_b, CircuitKind::Logic);
        assert_eq!(settings.recent_circuits.len(), 2);
        assert_eq!(settings.recent_circuits[0].name, "alu_4bit");
        assert_eq!(settings.recent_circuits[1].name, "voltage_divider");

        // Re-recording file_a moves it to index 0 and updates kind without duplicating
        settings.record_recent_circuit(&file_a, CircuitKind::Logic);
        assert_eq!(settings.recent_circuits.len(), 2);
        assert_eq!(settings.recent_circuits[0].name, "voltage_divider");
        assert_eq!(settings.recent_circuits[0].kind, CircuitKind::Logic);
        assert_eq!(settings.recent_circuits[1].name, "alu_4bit");

        // Remove file_a
        settings.remove_recent_circuit(&file_a);
        assert_eq!(settings.recent_circuits.len(), 1);
        assert_eq!(settings.recent_circuits[0].name, "alu_4bit");

        let vroot = virtual_abs_root();
        // Invalid paths are rejected silently
        settings.record_recent_circuit(Path::new("relative/circuit.json"), CircuitKind::Schematic);
        settings.record_recent_circuit(
            &vroot.join("..").join("etc").join("passwd"),
            CircuitKind::Schematic,
        );
        settings.record_recent_circuit(&vroot.join("bad\0circuit.json"), CircuitKind::Schematic);
        assert_eq!(settings.recent_circuits.len(), 1);

        // Enforce MAX_RECENT_CIRCUITS cap
        for i in 0..(MAX_RECENT_CIRCUITS + 15) {
            let p = vroot.join(format!("electronics_lab_cap_circuit_{i}.json"));
            settings.record_recent_circuit(&p, CircuitKind::Schematic);
        }
        assert_eq!(settings.recent_circuits.len(), MAX_RECENT_CIRCUITS);
        assert_eq!(
            settings.recent_circuits[0].name,
            format!("electronics_lab_cap_circuit_{}", MAX_RECENT_CIRCUITS + 14)
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn normalization_sanitizes_deduplicates_and_truncates_recent_circuits() {
        let root = virtual_abs_root();
        let long_name = "X".repeat(MAX_CIRCUIT_NAME_CHARS + 50);
        let long_date = "2026-01-01 00:00".to_string() + &"Z".repeat(50);

        let mut list = vec![
            // Invalid traversal path -> dropped
            RecentCircuit {
                name: "evil".to_string(),
                path: root.join("..").join("etc").join("passwd"),
                kind: CircuitKind::Schematic,
                last_opened: "2026-01-01 00:00".to_string(),
            },
            // Relative path -> dropped
            RecentCircuit {
                name: "rel".to_string(),
                path: PathBuf::from("relative/demo.json"),
                kind: CircuitKind::Logic,
                last_opened: "2026-01-01 00:00".to_string(),
            },
            // Valid path with control/bidi chars in name and last_opened -> sanitized
            RecentCircuit {
                name: format!("  \u{202E}my\0circuit\n{}  ", long_name),
                path: root.join(".").join("first.json"),
                kind: CircuitKind::Logic,
                last_opened: format!("\u{2066}\t{}\n", long_date),
            },
            // Duplicate of first.json -> dropped (keeps first occurrence)
            RecentCircuit {
                name: "duplicate".to_string(),
                path: root.join("first.json"),
                kind: CircuitKind::Schematic,
                last_opened: "2025-01-01 00:00".to_string(),
            },
            // Empty/control-only name -> derived from path stem
            RecentCircuit {
                name: "\u{202E}\x07\n".to_string(),
                path: root.join("auto_named.json"),
                kind: CircuitKind::Schematic,
                last_opened: "2026-02-02 08:15".to_string(),
            },
        ];

        // Append extra entries to exceed MAX_RECENT_CIRCUITS
        for i in 0..MAX_RECENT_CIRCUITS {
            list.push(RecentCircuit {
                name: format!("circuit_{i}"),
                path: root.join(format!("extra_{i}.json")),
                kind: CircuitKind::Schematic,
                last_opened: "2026-03-01 10:00".to_string(),
            });
        }

        let normalized = AppSettings {
            recent_circuits: list,
            ..Default::default()
        }
        .normalized();

        assert_eq!(normalized.recent_circuits.len(), MAX_RECENT_CIRCUITS);

        let first = &normalized.recent_circuits[0];
        assert_eq!(first.path, root.join("first.json"));
        assert_eq!(first.kind, CircuitKind::Logic);
        assert_eq!(first.name.chars().count(), MAX_CIRCUIT_NAME_CHARS);
        assert!(first.name.starts_with("mycircuit"));
        assert!(!first.name.chars().any(is_unsafe_display_char));
        assert_eq!(first.last_opened.chars().count(), MAX_LAST_OPENED_CHARS);
        assert!(first.last_opened.starts_with("2026-01-01 00:00"));
        assert!(!first.last_opened.chars().any(is_unsafe_display_char));

        let second = &normalized.recent_circuits[1];
        assert_eq!(second.path, root.join("auto_named.json"));
        assert_eq!(second.name, "auto_named");
    }

    #[test]
    fn recent_circuits_json_round_trip_and_defaults() {
        let root = virtual_abs_root();
        let json = serde_json::json!({
            "recent_circuits": [
                {
                    "name": "Blink LED",
                    "path": root.join("blink.json"),
                    "kind": "schematic",
                    "last_opened": "2026-05-10 14:22"
                },
                {
                    "path": root.join("counter_4bit.json"),
                    "kind": "logic"
                },
                {
                    "name": "Default Kind",
                    "path": root.join("default_kind.json"),
                    "last_opened": "2026-05-10 15:00"
                }
            ]
        })
        .to_string();

        let parsed: AppSettings = serde_json::from_str::<AppSettings>(&json)
            .unwrap()
            .normalized();
        assert_eq!(parsed.recent_circuits.len(), 3);
        assert_eq!(parsed.recent_circuits[0].kind, CircuitKind::Schematic);
        assert_eq!(parsed.recent_circuits[1].name, "counter_4bit");
        assert_eq!(parsed.recent_circuits[1].kind, CircuitKind::Logic);
        assert_eq!(parsed.recent_circuits[1].last_opened, "");
        assert_eq!(parsed.recent_circuits[2].kind, CircuitKind::Schematic);

        let serialized = serde_json::to_string(&parsed).unwrap();
        assert!(serialized.contains("\"kind\":\"schematic\""));
        assert!(serialized.contains("\"kind\":\"logic\""));
        let reparsed: AppSettings = serde_json::from_str(&serialized).unwrap();
        assert_eq!(reparsed, parsed);
    }

    #[test]
    fn utc_timestamp_calendar_algorithm_matches_known_dates() {
        // Unix epoch
        assert_eq!(format_utc_timestamp(0), "1970-01-01 00:00");
        // Known timestamp: 1_700_000_000 = 2023-11-14 22:13:20 UTC
        assert_eq!(format_utc_timestamp(1_700_000_000), "2023-11-14 22:13");
        // Leap day 2000-02-29 12:34:00 UTC (divisible by 400)
        assert_eq!(format_utc_timestamp(951_827_640), "2000-02-29 12:34");
        // Leap day 2024-02-29 23:59:59 UTC
        assert_eq!(format_utc_timestamp(1_709_251_199), "2024-02-29 23:59");
        // Non-leap century year 2100-03-01 00:00:00 UTC
        assert_eq!(format_utc_timestamp(4_107_542_400), "2100-03-01 00:00");
        // Clamped upper bound 9999-12-31 23:59 UTC
        assert_eq!(format_utc_timestamp(u64::MAX), "9999-12-31 23:59");
    }

    #[test]
    fn missing_and_corrupt_files_fall_back_to_default() {
        let (dir, path) = temp_settings_path("corrupt");
        assert_eq!(AppSettings::load_from_path(&path), AppSettings::default());

        fs::create_dir_all(&dir).unwrap();
        fs::write(&path, b"{not valid json").unwrap();
        assert_eq!(AppSettings::load_from_path(&path), AppSettings::default());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn recent_circuits_rejects_non_json_reserved_unc_backslash_and_bidi() {
        let root = virtual_abs_root();
        let root_s = root.to_string_lossy();
        let bad_paths = [
            "/".to_string(),
            r"C:\".to_string(),
            "/etc/passwd".to_string(),
            format!("{root_s}/evil.sh"),
            format!("{root_s}/not_a_circuit.txt"),
            format!("{root_s}/logo.png"),
            format!("{root_s}/.json"),
            format!("{root_s}/CON.json"),
            format!("{root_s}/nul.json"),
            format!("{root_s}/COM1.json"),
            format!("{root_s}/LPT9.json"),
            format!("{root_s}/trailing_dot.json."),
            format!("{root_s}/trailing_space.json "),
            format!("{root_s}/..\\etc\\evil.json"),
            "//attacker.example/share/evil.json".to_string(),
            r"\\attacker.example\share\evil.json".to_string(),
            r"\\.\COM1\evil.json".to_string(),
            r"\\?\UNC\attacker\share\evil.json".to_string(),
            format!("{root_s}/line\u{2028}sep.json"),
            format!("{root_s}/para\u{2029}sep.json"),
            format!("{root_s}/zwsp\u{200B}spoof.json"),
        ];

        let mut settings = AppSettings::default();
        for bad in &bad_paths {
            settings.record_recent_circuit(Path::new(bad), CircuitKind::Schematic);
        }
        assert!(
            settings.recent_circuits.is_empty(),
            "expected all invalid paths rejected, got: {:?}",
            settings.recent_circuits
        );

        let from_norm = AppSettings {
            recent_circuits: bad_paths
                .iter()
                .map(|p| RecentCircuit {
                    name: "ok".to_string(),
                    path: PathBuf::from(p),
                    kind: CircuitKind::Logic,
                    last_opened: "2026-01-01 00:00".to_string(),
                })
                .collect(),
            ..Default::default()
        }
        .normalized();
        assert!(
            from_norm.recent_circuits.is_empty(),
            "expected normalized() to drop all invalid recent paths, got: {:?}",
            from_norm.recent_circuits
        );

        // Display text strips line/paragraph separators and invisible zero-width spoofers too.
        let cleaned = AppSettings {
            recent_circuits: vec![RecentCircuit {
                name: "Safe\u{2028}Name\u{2029}\u{200B}\u{2060}\u{202E}!".to_string(),
                path: root.join("clean_circuit.json"),
                kind: CircuitKind::Schematic,
                last_opened: "2026-01-01\u{2028} 10:00\u{200B}".to_string(),
            }],
            ..Default::default()
        }
        .normalized();
        assert_eq!(cleaned.recent_circuits.len(), 1);
        assert_eq!(cleaned.recent_circuits[0].name, "SafeName!");
        assert_eq!(cleaned.recent_circuits[0].last_opened, "2026-01-01 10:00");
    }

    #[test]
    fn recent_circuits_and_custom_icon_reject_symlinks_directories_and_fifos() {
        let (dir, _) = temp_settings_path("special_files");
        fs::create_dir_all(&dir).unwrap();

        let real_json = dir.join("real.json");
        fs::write(&real_json, b"{}").unwrap();
        let fake_dir_json = dir.join("dir_as_file.json");
        fs::create_dir_all(&fake_dir_json).unwrap();
        let real_png = dir.join("real.png");
        fs::write(&real_png, b"\x89PNG\r\n\x1a\n").unwrap();

        // Directory with .json extension must be rejected everywhere
        let mut settings = AppSettings::default();
        settings.record_recent_circuit(&fake_dir_json, CircuitKind::Schematic);
        assert!(settings.recent_circuits.is_empty());

        let norm_dir = AppSettings {
            custom_icon_path: Some(dir.clone()),
            recent_circuits: vec![RecentCircuit {
                name: "dir".to_string(),
                path: fake_dir_json.clone(),
                kind: CircuitKind::Schematic,
                last_opened: String::new(),
            }],
            ..Default::default()
        }
        .normalized();
        assert!(norm_dir.recent_circuits.is_empty());
        assert_eq!(norm_dir.custom_icon_path, None);

        // Non-PNG custom_icon_path must be rejected
        let norm_non_png = AppSettings {
            custom_icon_path: Some(real_json.clone()),
            ..Default::default()
        }
        .normalized();
        assert_eq!(norm_non_png.custom_icon_path, None);

        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;

            let link_json = dir.join("link.json");
            symlink(&real_json, &link_json).unwrap();
            let dangling_json = dir.join("dangling.json");
            symlink(dir.join("missing_target.json"), &dangling_json).unwrap();
            let link_png = dir.join("link.png");
            symlink(&real_png, &link_png).unwrap();

            // record_recent_circuit rejects both live and dangling symlinks
            settings.record_recent_circuit(&link_json, CircuitKind::Logic);
            settings.record_recent_circuit(&dangling_json, CircuitKind::Logic);
            assert!(settings.recent_circuits.is_empty());

            // normalized() drops symlinks from recent_circuits and custom_icon_path
            let norm_links = AppSettings {
                custom_icon_path: Some(link_png),
                recent_circuits: vec![
                    RecentCircuit {
                        name: "link".to_string(),
                        path: link_json,
                        kind: CircuitKind::Logic,
                        last_opened: String::new(),
                    },
                    RecentCircuit {
                        name: "dangling".to_string(),
                        path: dangling_json,
                        kind: CircuitKind::Logic,
                        last_opened: String::new(),
                    },
                ],
                ..Default::default()
            }
            .normalized();
            assert!(norm_links.recent_circuits.is_empty());
            assert_eq!(norm_links.custom_icon_path, None);

            // FIFO named pipe with .json extension must be rejected without blocking
            let fifo_json = dir.join("trap.json");
            if let Ok(status) = std::process::Command::new("mkfifo")
                .arg(&fifo_json)
                .status()
                && status.success()
            {
                settings.record_recent_circuit(&fifo_json, CircuitKind::Schematic);
                assert!(settings.recent_circuits.is_empty());

                let norm_fifo = AppSettings {
                    recent_circuits: vec![RecentCircuit {
                        name: "fifo".to_string(),
                        path: fifo_json,
                        kind: CircuitKind::Schematic,
                        last_opened: String::new(),
                    }],
                    ..Default::default()
                }
                .normalized();
                assert!(norm_fifo.recent_circuits.is_empty());
            }
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn record_recent_circuit_rejects_existing_relative_paths_and_handles_missing_safely() {
        let mut settings = AppSettings::default();

        // Even an existing relative path in the working directory must NEVER be
        // silently promoted to an absolute path via canonicalize().
        settings.record_recent_circuit(Path::new("Cargo.toml"), CircuitKind::Schematic);
        settings.record_recent_circuit(Path::new("./Cargo.toml"), CircuitKind::Schematic);
        settings.record_recent_circuit(Path::new("relative_missing.json"), CircuitKind::Logic);
        assert!(settings.recent_circuits.is_empty());

        // Non-existent absolute .json path is handled cleanly without leaking
        // parent directories into `name` or panicking.
        let missing = virtual_abs_root()
            .join("secret_parent_dir")
            .join("nonexistent_lab_circuit.json");
        settings.record_recent_circuit(&missing, CircuitKind::Logic);
        assert_eq!(settings.recent_circuits.len(), 1);
        assert_eq!(settings.recent_circuits[0].name, "nonexistent_lab_circuit");
        assert!(
            !settings.recent_circuits[0]
                .name
                .contains("secret_parent_dir")
        );
    }

    #[test]
    fn remove_recent_circuit_matches_unnormalized_canonical_and_deleted_paths() {
        let (dir, _) = temp_settings_path("remove_match");
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("oscillator.json");
        fs::write(&file, b"{}").unwrap();

        // 1. Stored unnormalized in memory -> removed by normalized path
        let mut settings = AppSettings {
            recent_circuits: vec![RecentCircuit {
                name: "oscillator".to_string(),
                path: dir.join(".").join("oscillator.json"),
                kind: CircuitKind::Schematic,
                last_opened: "2026-04-01 00:00".to_string(),
            }],
            ..Default::default()
        };
        settings.remove_recent_circuit(&file);
        assert!(settings.recent_circuits.is_empty());

        // 2. Recorded (canonicalized) -> removed by unnormalized `/./` path even after deletion
        settings.record_recent_circuit(&file, CircuitKind::Schematic);
        assert_eq!(settings.recent_circuits.len(), 1);
        let stored_path = settings.recent_circuits[0].path.clone();
        let unnormalized_stored = stored_path
            .parent()
            .unwrap()
            .join(".")
            .join(stored_path.file_name().unwrap());
        fs::remove_file(&file).unwrap();
        settings.remove_recent_circuit(&unnormalized_stored);
        assert!(settings.recent_circuits.is_empty());

        // 3. Canonical vs non-canonical parent symlink match (Unix)
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let real_dir = dir.join("real_sub");
            fs::create_dir_all(&real_dir).unwrap();
            let real_file = real_dir.join("filter.json");
            fs::write(&real_file, b"{}").unwrap();

            let link_dir = dir.join("link_sub");
            symlink(&real_dir, &link_dir).unwrap();
            let via_link = link_dir.join("filter.json");

            // Stored via link_dir, removed via real_dir
            let mut s1 = AppSettings {
                recent_circuits: vec![RecentCircuit {
                    name: "filter".to_string(),
                    path: via_link.clone(),
                    kind: CircuitKind::Schematic,
                    last_opened: String::new(),
                }],
                ..Default::default()
            };
            s1.remove_recent_circuit(&real_file);
            assert!(s1.recent_circuits.is_empty());

            // Stored via real_dir, removed via link_dir
            let mut s2 = AppSettings {
                recent_circuits: vec![RecentCircuit {
                    name: "filter".to_string(),
                    path: real_file,
                    kind: CircuitKind::Schematic,
                    last_opened: String::new(),
                }],
                ..Default::default()
            };
            s2.remove_recent_circuit(&via_link);
            assert!(s2.recent_circuits.is_empty());
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn oversized_recent_circuits_array_is_strictly_bounded() {
        let root = virtual_abs_root();
        let huge_list: Vec<RecentCircuit> = (0..1000)
            .map(|i| RecentCircuit {
                name: format!("c{i}"),
                path: root.join(format!("huge_recent_{i}.json")),
                kind: CircuitKind::Schematic,
                last_opened: "2026-01-01 00:00".to_string(),
            })
            .collect();

        let normalized = AppSettings {
            recent_circuits: huge_list,
            ..Default::default()
        }
        .normalized();
        assert_eq!(normalized.recent_circuits.len(), MAX_RECENT_CIRCUITS);
    }
}
