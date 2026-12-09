use std::env;
use std::fs;
use std::path::Path;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=GITHUB_SHA");
    println!("cargo:rerun-if-env-changed=GITHUB_REF_NAME");

    let git_head = Path::new(".git/HEAD");
    if git_head.exists() {
        println!("cargo:rerun-if-changed=.git/HEAD");
        if let Some(ref_path) = resolve_git_head_ref(git_head) {
            println!("cargo:rerun-if-changed={}", ref_path);
        }
    }

    let commit_sha = env::var("GITHUB_SHA")
        .ok()
        .and_then(|v| sanitize_sha(&v))
        .or_else(|| run_git(&["rev-parse", "HEAD"]).and_then(|v| sanitize_sha(&v)))
        .unwrap_or_else(|| "unknown".to_string());

    let branch = env::var("GITHUB_REF_NAME")
        .ok()
        .and_then(|v| sanitize_branch(&v))
        .or_else(|| {
            run_git(&["rev-parse", "--abbrev-ref", "HEAD"])
                .and_then(|v| sanitize_branch(&v))
                .filter(|v| v != "HEAD")
        })
        .unwrap_or_else(|| "main".to_string());

    println!("cargo:rustc-env=ELECTRONICS_LAB_COMMIT_SHA={commit_sha}");
    println!("cargo:rustc-env=ELECTRONICS_LAB_BRANCH={branch}");
}

fn run_git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

fn sanitize_sha(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if !(7..=64).contains(&trimmed.len()) {
        return None;
    }
    if !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(trimmed.to_ascii_lowercase())
}

fn sanitize_branch(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 128
        || trimmed.starts_with('-')
        || trimmed.starts_with('/')
        || trimmed.ends_with('/')
        || trimmed.contains("..")
    {
        return None;
    }
    if !trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.'))
    {
        return None;
    }
    Some(trimmed.to_string())
}

fn resolve_git_head_ref(git_head: &Path) -> Option<String> {
    let meta = fs::metadata(git_head).ok()?;
    if !meta.is_file() || meta.len() > 4096 {
        return None;
    }
    let contents = fs::read_to_string(git_head).ok()?;
    let rel = contents.trim().strip_prefix("ref:")?.trim();
    if !rel.starts_with("refs/")
        || rel.len() > 256
        || rel.contains("..")
        || rel.contains('\\')
        || !rel
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.'))
    {
        return None;
    }
    let full = format!(".git/{rel}");
    Path::new(&full).is_file().then_some(full)
}
