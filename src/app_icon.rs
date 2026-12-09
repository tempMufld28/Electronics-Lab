use crate::storage::MAX_ICON_FILE_BYTES;
use eframe::egui;
use image::{ImageFormat, ImageReader, Limits};
use std::fs::{self, File};
use std::io::{Cursor, ErrorKind, Read};
use std::path::{Component, Path};

pub const MAX_ICON_DIMENSION: u32 = 2048;
const MAX_ICON_ALLOC_BYTES: u64 = (MAX_ICON_DIMENSION as u64) * (MAX_ICON_DIMENSION as u64) * 4 * 2;
const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const MIN_PNG_IHDR_BYTES: usize = 33; // 8-byte sig + 4 len + 4 "IHDR" + 13 data + 4 CRC

/// Validates that `path` points to a readable, bounded PNG image file whose
/// decoded dimensions do not exceed `2048x2048`.
#[allow(dead_code)]
pub fn validate_custom_icon(path: &Path) -> Result<(), String> {
    decode_icon_file(path).map(|_| ())
}

/// Loads icon RGBA8 pixel data and dimensions `(rgba, width, height)` from a
/// user-configured custom PNG file. Returns `None` when `custom_path` is `None`
/// or when the custom icon cannot be validated/decoded.
pub fn load_icon_rgba(custom_path: Option<&Path>) -> Option<(Vec<u8>, u32, u32)> {
    let path = custom_path?;
    decode_icon_file(path).ok()
}

/// Loads `eframe::egui::IconData` suitable for viewport / window icon configuration.
pub fn load_window_icon(custom_path: Option<&Path>) -> Option<egui::IconData> {
    let (rgba, width, height) = load_icon_rgba(custom_path)?;
    Some(egui::IconData {
        rgba,
        width,
        height,
    })
}

/// Uploads the application logo into an `egui::TextureHandle` for rendering in
/// menus, headers, and the setup wizard.
pub fn load_logo_texture(
    ctx: &egui::Context,
    custom_path: Option<&Path>,
) -> Option<egui::TextureHandle> {
    let (rgba, width, height) = load_icon_rgba(custom_path)?;
    let image = egui::ColorImage::from_rgba_unmultiplied([width as usize, height as usize], &rgba);
    Some(ctx.load_texture(
        "electronics_lab_app_logo",
        image,
        egui::TextureOptions::LINEAR,
    ))
}

fn describe_icon_io_error(action: &str, err: &std::io::Error) -> String {
    let reason = match err.kind() {
        ErrorKind::NotFound => "not found",
        ErrorKind::PermissionDenied => "permission denied",
        ErrorKind::InvalidInput => "invalid path",
        ErrorKind::TimedOut => "timed out",
        _ => "I/O error",
    };
    format!("{action} ({reason}).")
}

fn validate_icon_path_syntax(path: &Path) -> Result<(), String> {
    let raw = path
        .to_str()
        .ok_or_else(|| "Invalid icon file path.".to_string())?;
    if raw.trim().is_empty()
        || raw.len() > 4096
        || raw.chars().any(|c| {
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
        })
        || raw.split(['/', '\\']).any(|seg| seg == "..")
        || path.components().any(|c| matches!(c, Component::ParentDir))
    {
        return Err("Invalid icon file path.".to_string());
    }
    Ok(())
}

/// Reads an icon file into memory while rejecting symlinks, FIFOs, directories,
/// device nodes, TOCTOU file swaps, and files exceeding `MAX_ICON_FILE_BYTES`.
fn read_icon_file_bounded(path: &Path) -> Result<Vec<u8>, String> {
    validate_icon_path_syntax(path)?;

    // Inspect via lstat (does NOT follow symlinks) before opening to reject
    // symlinks, FIFOs (which could block on open), directories, and devices.
    let pre_meta = fs::symlink_metadata(path)
        .map_err(|e| describe_icon_io_error("Failed to inspect icon file", &e))?;
    let pre_ft = pre_meta.file_type();
    if pre_ft.is_symlink() {
        return Err("Icon path cannot be a symbolic link.".to_string());
    }
    if !pre_ft.is_file() {
        return Err("Icon path is not a regular file.".to_string());
    }
    if pre_meta.len() > MAX_ICON_FILE_BYTES {
        return Err(format!(
            "Icon image exceeds the maximum size of {MAX_ICON_FILE_BYTES} bytes."
        ));
    }

    let file =
        File::open(path).map_err(|e| describe_icon_io_error("Failed to open icon file", &e))?;
    let post_meta = file
        .metadata()
        .map_err(|e| describe_icon_io_error("Failed to inspect opened icon file", &e))?;
    if !post_meta.file_type().is_file() {
        return Err("Icon path is not a regular file.".to_string());
    }

    // Verify the opened descriptor matches the inspected inode to defeat
    // TOCTOU symlink/file swaps between lstat and open.
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if pre_meta.dev() != post_meta.dev() || pre_meta.ino() != post_meta.ino() {
            return Err("Icon file changed unexpectedly during open.".to_string());
        }
    }

    if post_meta.len() > MAX_ICON_FILE_BYTES {
        return Err(format!(
            "Icon image exceeds the maximum size of {MAX_ICON_FILE_BYTES} bytes."
        ));
    }

    let initial_cap =
        usize::try_from(post_meta.len().min(MAX_ICON_FILE_BYTES).min(256 * 1024)).unwrap_or(0);
    let mut buf = Vec::with_capacity(initial_cap);
    let limit = MAX_ICON_FILE_BYTES.saturating_add(1);
    file.take(limit)
        .read_to_end(&mut buf)
        .map_err(|e| describe_icon_io_error("Failed to read icon file", &e))?;

    if (buf.len() as u64) > MAX_ICON_FILE_BYTES {
        return Err(format!(
            "Icon image exceeds the maximum size of {MAX_ICON_FILE_BYTES} bytes."
        ));
    }
    Ok(buf)
}

fn icon_decoder_limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_ICON_DIMENSION);
    limits.max_image_height = Some(MAX_ICON_DIMENSION);
    limits.max_alloc = Some(MAX_ICON_ALLOC_BYTES);
    limits
}

/// Parses the PNG IHDR dimensions directly from raw bytes with zero allocation.
fn parse_png_ihdr_dimensions(bytes: &[u8]) -> Result<(u32, u32), String> {
    if bytes.len() < MIN_PNG_IHDR_BYTES || !bytes.starts_with(PNG_SIGNATURE) {
        return Err("Unsupported or unrecognized icon format (PNG required).".to_string());
    }
    let chunk_len = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    if chunk_len != 13 || &bytes[12..16] != b"IHDR" {
        return Err("Invalid PNG icon header.".to_string());
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    Ok((width, height))
}

fn decode_icon_file(path: &Path) -> Result<(Vec<u8>, u32, u32), String> {
    let bytes = read_icon_file_bounded(path)?;
    decode_icon_bytes(&bytes)
}

fn decode_icon_bytes(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32), String> {
    if bytes.is_empty() {
        return Err("Icon image is empty.".to_string());
    }
    if (bytes.len() as u64) > MAX_ICON_FILE_BYTES {
        return Err(format!(
            "Icon image exceeds the maximum size of {MAX_ICON_FILE_BYTES} bytes."
        ));
    }
    if !bytes.starts_with(PNG_SIGNATURE) {
        return Err("Unsupported or unrecognized icon format (PNG required).".to_string());
    }

    // Zero-allocation IHDR dimension check BEFORE instantiating any decoder.
    let (ihdr_w, ihdr_h) = parse_png_ihdr_dimensions(bytes)?;
    if ihdr_w == 0 || ihdr_h == 0 || ihdr_w > MAX_ICON_DIMENSION || ihdr_h > MAX_ICON_DIMENSION {
        return Err(format!(
            "Icon dimensions {ihdr_w}x{ihdr_h} are outside allowed bounds (1..={MAX_ICON_DIMENSION})."
        ));
    }
    let ihdr_rgba_bytes = (ihdr_w as u64)
        .checked_mul(ihdr_h as u64)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| "Icon image dimensions overflow memory bounds.".to_string())?;
    if ihdr_rgba_bytes > MAX_ICON_ALLOC_BYTES {
        return Err("Icon image exceeds allowed memory limits.".to_string());
    }

    let guessed = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| "Failed to inspect icon image format.".to_string())?;
    if guessed.format() != Some(ImageFormat::Png) {
        return Err("Unsupported or unrecognized icon format (PNG required).".to_string());
    }

    // Enforce strict decoder limits during BOTH header inspection (protecting
    // against compressed ancillary chunk bombs like iCCP/zTXt) and full decode.
    let mut dim_reader = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Png);
    dim_reader.limits(icon_decoder_limits());
    let (header_w, header_h) = dim_reader
        .into_dimensions()
        .map_err(|_| "Failed to read PNG icon dimensions.".to_string())?;
    if header_w != ihdr_w
        || header_h != ihdr_h
        || header_w == 0
        || header_h == 0
        || header_w > MAX_ICON_DIMENSION
        || header_h > MAX_ICON_DIMENSION
    {
        return Err(format!(
            "Icon dimensions {header_w}x{header_h} are outside allowed bounds (1..={MAX_ICON_DIMENSION})."
        ));
    }

    let mut reader = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Png);
    reader.limits(icon_decoder_limits());

    let decoded = reader
        .decode()
        .map_err(|_| "Failed to decode PNG icon image.".to_string())?;

    let rgba = decoded.to_rgba8();
    let (width, height) = rgba.dimensions();
    if width != ihdr_w
        || height != ihdr_h
        || width == 0
        || height == 0
        || width > MAX_ICON_DIMENSION
        || height > MAX_ICON_DIMENSION
    {
        return Err(format!(
            "Icon dimensions {width}x{height} are outside allowed bounds (1..={MAX_ICON_DIMENSION})."
        ));
    }

    let expected_len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| "Icon image dimensions overflow memory bounds.".to_string())?;
    let raw = rgba.into_raw();
    if raw.len() != expected_len {
        return Err("Decoded icon buffer size mismatch.".to_string());
    }

    Ok((raw, width, height))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageFormat, Rgba, RgbaImage};
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_path(label: &str) -> (PathBuf, PathBuf) {
        let seq = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "electronics_lab_icon_{label}_{}_{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("icon.png");
        (dir, file)
    }

    #[test]
    fn no_default_icon_returns_none() {
        assert!(load_icon_rgba(None).is_none());
        assert!(load_window_icon(None).is_none());
    }

    #[test]
    fn custom_valid_icon_is_validated_and_loaded() {
        let (dir, path) = temp_path("valid");
        let img = RgbaImage::from_pixel(32, 32, Rgba([10, 120, 220, 255]));
        img.save_with_format(&path, ImageFormat::Png).unwrap();

        validate_custom_icon(&path).unwrap();
        let (rgba, w, h) = load_icon_rgba(Some(&path)).unwrap();
        assert_eq!((w, h), (32, 32));
        assert_eq!(rgba.len(), 32 * 32 * 4);
        assert_eq!(&rgba[..4], &[10, 120, 220, 255]);

        let icon_data = load_window_icon(Some(&path)).expect("window icon should load");
        assert_eq!(icon_data.width, 32);
        assert_eq!(icon_data.height, 32);
        assert_eq!(icon_data.rgba, rgba);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_or_missing_custom_icon_fails_validation_and_returns_none() {
        let (dir, path) = temp_path("invalid");
        fs::write(&path, b"not a valid png file").unwrap();

        assert!(validate_custom_icon(&path).is_err());
        assert!(load_icon_rgba(Some(&path)).is_none());
        assert!(load_window_icon(Some(&path)).is_none());

        let missing = dir.join("does_not_exist.png");
        assert!(validate_custom_icon(&missing).is_err());
        assert!(load_icon_rgba(Some(&missing)).is_none());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn oversized_dimensions_are_rejected() {
        let (dir, path) = temp_path("oversized");
        // Encode a 2049x1 PNG (tiny file size, exceeds 2048px dimension limit)
        let img = RgbaImage::from_pixel(MAX_ICON_DIMENSION + 1, 1, Rgba([0, 0, 0, 255]));
        img.save_with_format(&path, ImageFormat::Png).unwrap();

        assert!(validate_custom_icon(&path).is_err());
        assert!(load_icon_rgba(Some(&path)).is_none());

        let _ = fs::remove_dir_all(&dir);
    }

    /// Builds a minimal synthetic PNG claiming arbitrary `(width, height)` in IHDR
    /// with a tiny dummy IDAT chunk, simulating a decompression bomb.
    fn crafted_png_header(width: u32, height: u32) -> Vec<u8> {
        let mut out = Vec::with_capacity(96);
        out.extend_from_slice(PNG_SIGNATURE);
        // IHDR chunk: length = 13
        out.extend_from_slice(&13u32.to_be_bytes());
        let mut ihdr = Vec::with_capacity(17);
        ihdr.extend_from_slice(b"IHDR");
        ihdr.extend_from_slice(&width.to_be_bytes());
        ihdr.extend_from_slice(&height.to_be_bytes());
        ihdr.push(8); // bit depth
        ihdr.push(6); // RGBA
        ihdr.push(0); // compression
        ihdr.push(0); // filter
        ihdr.push(0); // interlace
        out.extend_from_slice(&ihdr);
        out.extend_from_slice(&crc32_ieee(&ihdr).to_be_bytes());
        // Minimal IDAT chunk (so PNG header parser stops cleanly at IDAT)
        let idat_payload = [
            0x78u8, 0x01, 0x01, 0x00, 0x00, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x01,
        ];
        out.extend_from_slice(&(idat_payload.len() as u32).to_be_bytes());
        let mut idat = Vec::with_capacity(4 + idat_payload.len());
        idat.extend_from_slice(b"IDAT");
        idat.extend_from_slice(&idat_payload);
        out.extend_from_slice(&idat);
        out.extend_from_slice(&crc32_ieee(&idat).to_be_bytes());
        // IEND chunk
        out.extend_from_slice(&0u32.to_be_bytes());
        let iend = b"IEND";
        out.extend_from_slice(iend);
        out.extend_from_slice(&crc32_ieee(iend).to_be_bytes());
        out
    }

    fn crc32_ieee(data: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in data {
            crc ^= u32::from(b);
            for _ in 0..8 {
                if (crc & 1) != 0 {
                    crc = (crc >> 1) ^ 0xEDB8_8320;
                } else {
                    crc >>= 1;
                }
            }
        }
        !crc
    }

    #[test]
    fn decompression_bomb_header_is_rejected_before_allocation() {
        // 65535x65535 RGBA would require ~17 GiB if allocated!
        let bomb = crafted_png_header(65_535, 65_535);
        assert!(bomb.len() < 100);
        let err = decode_icon_bytes(&bomb).unwrap_err();
        assert!(
            err.contains("outside allowed bounds"),
            "unexpected err: {err}"
        );

        // Zero-dimension PNG is also rejected
        let zero = crafted_png_header(0, 32);
        assert!(decode_icon_bytes(&zero).is_err());
    }

    #[test]
    fn non_png_formats_and_oversized_buffers_are_rejected() {
        // TIFF little-endian header ("II*\0") must be rejected even if tiff crate is linked
        let tiff_magic = b"II*\x00\x08\x00\x00\x00";
        assert!(decode_icon_bytes(tiff_magic).is_err());

        // JPEG header must be rejected
        let jpeg_magic = b"\xFF\xD8\xFF\xE0\x00\x10JFIF";
        assert!(decode_icon_bytes(jpeg_magic).is_err());

        // Empty payload rejected
        assert!(decode_icon_bytes(b"").is_err());

        // Oversized byte payload rejected immediately
        let oversized = vec![0u8; (MAX_ICON_FILE_BYTES as usize) + 1];
        assert!(decode_icon_bytes(&oversized).is_err());

        // Truncated PNG signature without valid IHDR rejected immediately
        assert!(decode_icon_bytes(PNG_SIGNATURE).is_err());

        // PNG signature followed by non-IHDR chunk rejected immediately
        let mut fake_chunk = Vec::from(*PNG_SIGNATURE);
        fake_chunk.extend_from_slice(&13u32.to_be_bytes());
        fake_chunk.extend_from_slice(b"tEXt01234567890120123");
        assert!(decode_icon_bytes(&fake_chunk).is_err());
    }

    #[test]
    fn symlinks_directories_fifos_traversal_and_oversized_files_are_rejected() {
        let (dir, valid_png) = temp_path("special_icon");
        let img = RgbaImage::from_pixel(16, 16, Rgba([255, 0, 128, 255]));
        img.save_with_format(&valid_png, ImageFormat::Png).unwrap();

        // Directory rejected without leaking path
        let dir_err = validate_custom_icon(&dir).unwrap_err();
        assert!(
            !dir_err.contains(&dir.to_string_lossy().to_string()),
            "error leaked path: {dir_err}"
        );
        assert!(load_icon_rgba(Some(&dir)).is_none());

        // Traversal and NUL/control bytes rejected
        for bad in [
            Path::new("/tmp/../etc/passwd"),
            Path::new("/tmp/..\\etc\\icon.png"),
            Path::new("/tmp/bad\0icon.png"),
            Path::new("/tmp/bad\u{202E}gnp.png"),
            Path::new(""),
        ] {
            assert!(
                validate_custom_icon(bad).is_err(),
                "expected rejection for {bad:?}"
            );
        }

        // Oversized file on disk rejected before reading full content
        let oversized_path = dir.join("huge.png");
        {
            let f = File::create(&oversized_path).unwrap();
            f.set_len(MAX_ICON_FILE_BYTES + 1).unwrap();
        }
        assert!(validate_custom_icon(&oversized_path).is_err());
        assert!(load_icon_rgba(Some(&oversized_path)).is_none());

        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;

            // Live symlink to a valid PNG must be rejected
            let link_png = dir.join("link.png");
            symlink(&valid_png, &link_png).unwrap();
            let err = validate_custom_icon(&link_png).unwrap_err();
            assert!(err.contains("symbolic link"), "unexpected err: {err}");
            assert!(load_icon_rgba(Some(&link_png)).is_none());

            // Dangling symlink must be rejected
            let dangling = dir.join("dangling.png");
            symlink(dir.join("missing.png"), &dangling).unwrap();
            assert!(validate_custom_icon(&dangling).is_err());

            // FIFO named pipe must be rejected immediately without blocking
            let fifo = dir.join("trap.png");
            if let Ok(status) = std::process::Command::new("mkfifo").arg(&fifo).status()
                && status.success()
            {
                assert!(validate_custom_icon(&fifo).is_err());
                assert!(load_icon_rgba(Some(&fifo)).is_none());
            }
        }

        let _ = fs::remove_dir_all(&dir);
    }
}
