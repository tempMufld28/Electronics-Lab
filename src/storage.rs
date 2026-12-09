use std::collections::hash_map::RandomState;
use std::env;
use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::hash::{BuildHasher, Hasher};
use std::io::{ErrorKind, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MAX_CIRCUIT_FILE_BYTES: u64 = 16 * 1024 * 1024;
pub const MAX_CHIP_FILE_BYTES: u64 = 4 * 1024 * 1024;
pub const MAX_ICON_FILE_BYTES: u64 = 4 * 1024 * 1024;
pub const MAX_SETTINGS_FILE_BYTES: u64 = 256 * 1024;

const MAX_CHIP_NAME_LEN: usize = 64;
const APP_DIR_UNIX: &str = "electronics-lab";
#[cfg(any(target_os = "windows", target_os = "macos"))]
const APP_DIR_PROPER: &str = "Electronics-Lab";

static TEMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

fn non_empty_env_path(key: &str) -> Option<PathBuf> {
    let val = env::var_os(key)?;
    if val.is_empty() {
        return None;
    }
    if let Some(s) = val.to_str()
        && s.chars().any(|c| c.is_control())
    {
        return None;
    }
    let path = PathBuf::from(val);
    if !path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, Component::ParentDir))
    {
        return None;
    }
    Some(path)
}

/// Returns the platform-appropriate configuration directory for Electronics Lab.
pub fn app_config_dir() -> Result<PathBuf, String> {
    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = non_empty_env_path("APPDATA") {
            return Ok(appdata.join(APP_DIR_PROPER));
        }
        if let Some(profile) = non_empty_env_path("USERPROFILE") {
            return Ok(profile
                .join("AppData")
                .join("Roaming")
                .join(APP_DIR_PROPER));
        }
        Err("Unable to determine Windows configuration directory (APPDATA/USERPROFILE unset)."
            .to_string())
    }

    #[cfg(target_os = "macos")]
    {
        let home = non_empty_env_path("HOME")
            .ok_or_else(|| "Unable to determine macOS HOME directory.".to_string())?;
        Ok(home
            .join("Library")
            .join("Application Support")
            .join(APP_DIR_PROPER))
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Some(xdg) = non_empty_env_path("XDG_CONFIG_HOME") {
            return Ok(xdg.join(APP_DIR_UNIX));
        }
        let home = non_empty_env_path("HOME").ok_or_else(|| {
            "Unable to determine configuration directory (XDG_CONFIG_HOME/HOME unset).".to_string()
        })?;
        Ok(home.join(".config").join(APP_DIR_UNIX))
    }
}

/// Returns the platform-appropriate application data directory for Electronics Lab.
pub fn app_data_dir() -> Result<PathBuf, String> {
    #[cfg(target_os = "windows")]
    {
        if let Some(local) = non_empty_env_path("LOCALAPPDATA") {
            return Ok(local.join(APP_DIR_PROPER));
        }
        if let Some(appdata) = non_empty_env_path("APPDATA") {
            return Ok(appdata.join(APP_DIR_PROPER));
        }
        if let Some(profile) = non_empty_env_path("USERPROFILE") {
            return Ok(profile.join("AppData").join("Local").join(APP_DIR_PROPER));
        }
        Err(
            "Unable to determine Windows data directory (LOCALAPPDATA/APPDATA/USERPROFILE unset)."
                .to_string(),
        )
    }

    #[cfg(target_os = "macos")]
    {
        let home = non_empty_env_path("HOME")
            .ok_or_else(|| "Unable to determine macOS HOME directory.".to_string())?;
        Ok(home
            .join("Library")
            .join("Application Support")
            .join(APP_DIR_PROPER))
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Some(xdg) = non_empty_env_path("XDG_DATA_HOME") {
            return Ok(xdg.join(APP_DIR_UNIX));
        }
        let home = non_empty_env_path("HOME").ok_or_else(|| {
            "Unable to determine data directory (XDG_DATA_HOME/HOME unset).".to_string()
        })?;
        Ok(home.join(".local").join("share").join(APP_DIR_UNIX))
    }
}

fn legacy_chips_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        non_empty_env_path("LOCALAPPDATA")
            .or_else(|| non_empty_env_path("APPDATA"))
            .map(|base| base.join("circuitlab").join("chips"))
    }

    #[cfg(target_os = "macos")]
    {
        non_empty_env_path("HOME").map(|home| {
            home.join("Library")
                .join("Application Support")
                .join("circuitlab")
                .join("chips")
        })
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        non_empty_env_path("XDG_DATA_HOME")
            .or_else(|| non_empty_env_path("HOME").map(|h| h.join(".local").join("share")))
            .map(|base| base.join("circuitlab").join("chips"))
    }
}

fn resolve_chips_dir(new_dir: PathBuf, legacy_dir: Option<PathBuf>) -> PathBuf {
    if !new_dir.exists()
        && let Some(legacy) = legacy_dir
        && legacy.is_dir()
    {
        return legacy;
    }
    new_dir
}

/// Returns the directory where custom logic chips are stored, preserving
/// compatibility with legacy `circuitlab/chips` when it already exists and
/// the new directory has not yet been created.
pub fn chips_dir() -> Result<PathBuf, String> {
    let new_dir = app_data_dir()?.join("chips");
    Ok(resolve_chips_dir(new_dir, legacy_chips_dir()))
}

/// Validates and normalizes a user-supplied custom chip name so it is safe to
/// use as a single filename stem across Linux, Windows, and macOS.
pub fn sanitize_chip_name(name: &str) -> Result<String, String> {
    if name.chars().any(|c| c.is_control()) {
        return Err("Chip name contains invalid control characters.".to_string());
    }
    let trimmed = name.trim_matches(' ');
    if trimmed.is_empty() {
        return Err("Chip name cannot be empty.".to_string());
    }
    if trimmed.chars().count() > MAX_CHIP_NAME_LEN {
        return Err(format!(
            "Chip name cannot exceed {MAX_CHIP_NAME_LEN} characters."
        ));
    }
    if trimmed == "."
        || trimmed == ".."
        || trimmed.starts_with('.')
        || trimmed.ends_with('.')
    {
        return Err("Invalid chip name.".to_string());
    }
    if !trimmed
        .chars()
        .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
    {
        return Err(
            "Chip name may only contain letters, numbers, spaces, hyphens, or underscores."
                .to_string(),
        );
    }
    if is_windows_reserved_name(trimmed) {
        return Err("Chip name uses a reserved system filename.".to_string());
    }
    Ok(trimmed.to_string())
}

/// Safely resolves the JSON file path for a custom chip inside `dir`, verifying
/// the resulting path stays strictly within `dir` with no traversal.
pub fn chip_file_path(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let clean = sanitize_chip_name(name)?;
    let filename = format!("{clean}.json");
    let path = dir.join(&filename);
    if path.parent() != Some(dir) || path.file_name() != Some(OsStr::new(&filename)) {
        return Err("Invalid chip destination path.".to_string());
    }
    Ok(path)
}

fn is_windows_reserved_name(name: &str) -> bool {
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

fn describe_io_error(action: &str, err: &std::io::Error) -> String {
    let reason = match err.kind() {
        ErrorKind::NotFound => "not found",
        ErrorKind::PermissionDenied => "permission denied",
        ErrorKind::AlreadyExists => "already exists",
        ErrorKind::InvalidInput => "invalid path",
        ErrorKind::TimedOut => "timed out",
        _ => "I/O error",
    };
    format!("{action} ({reason}).")
}

/// Reads a regular file into memory while enforcing a hard upper byte limit.
/// Inspects file metadata before and after opening to avoid blocking on FIFOs,
/// sockets, or device nodes and to defend against TOCTOU swaps.
pub fn read_bounded_bytes(path: &Path, max_bytes: u64) -> Result<Vec<u8>, String> {
    let pre_meta = fs::metadata(path)
        .map_err(|e| describe_io_error("Failed to inspect file", &e))?;
    if !pre_meta.is_file() {
        return Err("Target path is not a regular file.".to_string());
    }
    if pre_meta.len() > max_bytes {
        return Err(format!(
            "File exceeds the maximum allowed size of {max_bytes} bytes."
        ));
    }

    let file = File::open(path).map_err(|e| describe_io_error("Failed to open file", &e))?;
    let metadata = file
        .metadata()
        .map_err(|e| describe_io_error("Failed to inspect opened file", &e))?;
    if !metadata.is_file() {
        return Err("Target path is not a regular file.".to_string());
    }
    if metadata.len() > max_bytes {
        return Err(format!(
            "File exceeds the maximum allowed size of {max_bytes} bytes."
        ));
    }

    let initial_cap = usize::try_from(metadata.len().min(max_bytes).min(1024 * 1024)).unwrap_or(0);
    let mut buf = Vec::with_capacity(initial_cap);
    let limit = max_bytes.saturating_add(1);
    file.take(limit)
        .read_to_end(&mut buf)
        .map_err(|e| describe_io_error("Failed to read file", &e))?;

    if (buf.len() as u64) > max_bytes {
        return Err(format!(
            "File exceeds the maximum allowed size of {max_bytes} bytes."
        ));
    }
    Ok(buf)
}

/// Reads a UTF-8 text file into memory while enforcing a hard upper byte limit.
pub fn read_bounded_string(path: &Path, max_bytes: u64) -> Result<String, String> {
    let bytes = read_bounded_bytes(path, max_bytes)?;
    String::from_utf8(bytes).map_err(|_| "File is not valid UTF-8.".to_string())
}

/// Atomically writes `data` to `path` via a unique sibling temporary file and rename.
/// On Unix, when `restrictive_perms` is true, newly created parent directories use `0700`
/// and the written file uses `0600`.
pub fn atomic_write_bytes(
    path: &Path,
    data: &[u8],
    restrictive_perms: bool,
) -> Result<(), String> {
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| {
            !s.is_empty()
                && *s != "."
                && *s != ".."
                && !s.contains('/')
                && !s.contains('\\')
                && !s.chars().any(|c| c.is_control())
        })
        .ok_or_else(|| "Invalid destination file path.".to_string())?;

    if let Ok(meta) = fs::symlink_metadata(path)
        && meta.is_dir()
    {
        return Err("Destination path is a directory.".to_string());
    }

    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };

    ensure_parent_dir(parent, restrictive_perms)?;

    let (mut tmp_file, tmp_path) = create_unique_temp_file(parent, file_name, restrictive_perms)?;

    let write_res = (|| -> std::io::Result<()> {
        tmp_file.write_all(data)?;
        #[cfg(unix)]
        if restrictive_perms {
            use std::os::unix::fs::PermissionsExt;
            tmp_file.set_permissions(fs::Permissions::from_mode(0o600))?;
        }
        tmp_file.sync_all()?;
        Ok(())
    })();

    drop(tmp_file);

    if let Err(e) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(describe_io_error("Failed to write temporary file", &e));
    }

    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(describe_io_error("Failed to replace destination file", &e));
    }

    Ok(())
}

fn ensure_parent_dir(parent: &Path, restrictive_perms: bool) -> Result<(), String> {
    if let Ok(meta) = fs::metadata(parent) {
        if meta.is_dir() {
            return Ok(());
        }
        return Err("Parent path is not a directory.".to_string());
    }
    #[cfg(unix)]
    if restrictive_perms {
        use std::os::unix::fs::DirBuilderExt;
        return fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(parent)
            .map_err(|e| describe_io_error("Failed to create parent directory", &e));
    }
    let _ = restrictive_perms;
    fs::create_dir_all(parent)
        .map_err(|e| describe_io_error("Failed to create parent directory", &e))
}

fn random_entropy_u64(pid: u32, seq: u64, nanos: u128) -> u64 {
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u32(pid);
    hasher.write_u64(seq);
    hasher.write_u128(nanos);
    hasher.finish()
}

fn create_unique_temp_file(
    parent: &Path,
    file_name: &str,
    restrictive_perms: bool,
) -> Result<(File, PathBuf), String> {
    let pid = std::process::id();
    for _ in 0..32 {
        let seq = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let rand = random_entropy_u64(pid, seq, nanos);
        let candidate = parent.join(format!(".{file_name}.{pid}.{seq}.{rand:016x}.tmp"));

        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        if restrictive_perms {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let _ = restrictive_perms;

        match opts.open(&candidate) {
            Ok(file) => return Ok((file, candidate)),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(describe_io_error("Failed to create temporary file", &e));
            }
        }
    }
    Err("Exhausted attempts to create a unique temporary file.".to_string())
}

/// Escapes special XML/SVG characters (`&`, `<`, `>`, `"`, `'`) and strips
/// characters prohibited in XML 1.0 (`\x00`..`\x08`, `\x0B`, `\x0C`,
/// `\x0E`..`\x1F`, `\u{FFFE}`, `\u{FFFF}`).
pub fn escape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\x00'..='\x08' | '\x0B' | '\x0C' | '\x0E'..='\x1F' | '\u{FFFE}' | '\u{FFFF}' => {}
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_test_dir(label: &str) -> PathBuf {
        let seq = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let dir = env::temp_dir().join(format!("electronics_lab_storage_{label}_{pid}_{seq}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn sanitize_chip_name_accepts_valid_and_trims() {
        assert_eq!(sanitize_chip_name("  ALU_4bit-v2  ").unwrap(), "ALU_4bit-v2");
        assert_eq!(sanitize_chip_name("Sumador 1").unwrap(), "Sumador 1");
    }

    #[test]
    fn sanitize_chip_name_rejects_traversal_and_reserved() {
        for bad in [
            "",
            "   ",
            ".",
            "..",
            ".hidden",
            "trailing.",
            "../evil",
            "a/b",
            "a\\b",
            "bad.json",
            "null\0byte",
            "line\nbreak",
            "tab\tname",
            "\rcarriage",
            "CON",
            "CON.txt",
            "PRN",
            "AUX",
            "nul",
            "NUL.json",
            "com1",
            "COM9.txt",
            "LPT1",
            "LPT9",
            "CLOCK$",
        ] {
            assert!(
                sanitize_chip_name(bad).is_err(),
                "expected error for {bad:?}"
            );
        }
        let too_long = "a".repeat(MAX_CHIP_NAME_LEN + 1);
        assert!(sanitize_chip_name(&too_long).is_err());

        // Defense-in-depth: reserved-name detector also catches suffixed forms directly
        for reserved in ["CON", "CON.txt", "nul.json", "COM3.bak", "lpt9 .", "AUX."] {
            assert!(
                is_windows_reserved_name(reserved),
                "expected reserved detection for {reserved:?}"
            );
        }
        assert!(!is_windows_reserved_name("CONSOLE"));
        assert!(!is_windows_reserved_name("COM10"));
    }

    #[test]
    fn chip_file_path_keeps_target_inside_directory() {
        let dir = Path::new("/tmp/chips");
        assert_eq!(
            chip_file_path(dir, "ALU_4bit").unwrap(),
            PathBuf::from("/tmp/chips/ALU_4bit.json")
        );
        assert!(chip_file_path(dir, "../escape").is_err());
        assert!(chip_file_path(dir, "CON").is_err());
    }

    #[test]
    fn escape_xml_escapes_all_five_entities_and_strips_invalid_xml_controls() {
        assert_eq!(
            escape_xml(r#"<text id="a" data='b'>A & B</text>"#),
            "&lt;text id=&quot;a&quot; data=&apos;b&apos;&gt;A &amp; B&lt;/text&gt;"
        );
        assert_eq!(escape_xml("plain 123"), "plain 123");

        // Strip invalid XML 1.0 control characters while preserving \t, \n, \r
        let dirty = "ok\x00\x01\x07\x08\x0B\x0C\x0E\x1F\u{FFFE}\u{FFFF}\t\n\r<tag>";
        assert_eq!(escape_xml(dirty), "ok\t\n\r&lt;tag&gt;");
    }

    #[test]
    fn read_bounded_bytes_enforces_size_limit_and_rejects_special_files() {
        let dir = unique_test_dir("bounded");
        let file = dir.join("sample.bin");
        fs::write(&file, b"0123456789").unwrap();

        assert_eq!(read_bounded_bytes(&file, 10).unwrap(), b"0123456789");
        assert!(read_bounded_bytes(&file, 9).is_err());
        assert_eq!(read_bounded_string(&file, 10).unwrap(), "0123456789");

        // Rejects directory
        assert!(read_bounded_bytes(&dir, 1024).is_err());

        // Rejects FIFO (named pipe) immediately without blocking
        #[cfg(unix)]
        {
            let fifo = dir.join("trap.fifo");
            if let Ok(status) = std::process::Command::new("mkfifo").arg(&fifo).status()
                && status.success()
            {
                assert!(read_bounded_bytes(&fifo, 1024).is_err());
            }
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn atomic_write_bytes_replaces_symlink_without_following() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let dir = unique_test_dir("symlink");
            let secret = dir.join("secret.txt");
            let link = dir.join("target.json");
            fs::write(&secret, b"do-not-overwrite").unwrap();
            symlink(&secret, &link).unwrap();

            atomic_write_bytes(&link, b"{\"safe\":true}", true).unwrap();

            // Original target of symlink must remain untouched
            assert_eq!(fs::read(&secret).unwrap(), b"do-not-overwrite");
            // Link path is now a regular file with new content
            assert!(fs::symlink_metadata(&link).unwrap().file_type().is_file());
            assert_eq!(fs::read(&link).unwrap(), b"{\"safe\":true}");

            let _ = fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn atomic_write_bytes_creates_overwrites_and_sets_perms() {
        let dir = unique_test_dir("atomic");
        let nested = dir.join("nested").join("config.json");

        atomic_write_bytes(&nested, b"{\"v\":1}", true).unwrap();
        assert_eq!(fs::read(&nested).unwrap(), b"{\"v\":1}");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let file_mode = fs::metadata(&nested).unwrap().permissions().mode() & 0o777;
            assert_eq!(file_mode, 0o600);
            let dir_mode = fs::metadata(nested.parent().unwrap())
                .unwrap()
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(dir_mode, 0o700);
        }

        // Overwrite existing file atomically
        atomic_write_bytes(&nested, b"{\"v\":2}", true).unwrap();
        assert_eq!(fs::read(&nested).unwrap(), b"{\"v\":2}");

        // No stray temp files remain
        let remaining: Vec<_> = fs::read_dir(nested.parent().unwrap())
            .unwrap()
            .filter_map(|e| e.ok())
            .collect();
        assert_eq!(remaining.len(), 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolve_chips_dir_falls_back_to_legacy_when_present() {
        let dir = unique_test_dir("chips");
        let new_dir = dir.join("electronics-lab").join("chips");
        let legacy_dir = dir.join("circuitlab").join("chips");

        // Neither exists -> new_dir
        assert_eq!(
            resolve_chips_dir(new_dir.clone(), Some(legacy_dir.clone())),
            new_dir
        );

        // Legacy exists, new does not -> legacy_dir
        fs::create_dir_all(&legacy_dir).unwrap();
        assert_eq!(
            resolve_chips_dir(new_dir.clone(), Some(legacy_dir.clone())),
            legacy_dir
        );

        // Both exist -> new_dir wins
        fs::create_dir_all(&new_dir).unwrap();
        assert_eq!(
            resolve_chips_dir(new_dir.clone(), Some(legacy_dir.clone())),
            new_dir
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
