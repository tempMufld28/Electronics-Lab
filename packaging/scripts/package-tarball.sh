#!/usr/bin/env bash
# Package a portable Electronics Lab .tar.gz archive for Linux targets.
#
# Usage:
#   packaging/scripts/package-tarball.sh [OPTIONS]
#
# Options:
#   --version <ver>      Package version without leading 'v' (default: read from Cargo.toml)
#   --target <triple>    Rust target triple (default: host triple from rustc -vV)
#   --binary <path>      Path to compiled release binary (default: target/release/simulador-electronico)
#   --output-dir <dir>   Output directory for archive (default: dist)
#   -h, --help           Show this help message

set -Eeuo pipefail
IFS=$'\n\t'

readonly SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
readonly REPO_ROOT="$(cd -- "${SCRIPT_DIR}/../.." && pwd -P)"
readonly APP_SLUG="electronics-lab"
readonly BIN_NAME="simulador-electronico"

STAGING_ROOT=""

cleanup() {
  if [[ -n "${STAGING_ROOT}" && -d "${STAGING_ROOT}" ]]; then
    rm -rf -- "${STAGING_ROOT}"
  fi
}

trap cleanup EXIT
trap 'printf "Error: packaging failed at line %d\n" "$LINENO" >&2' ERR

usage() {
  cat <<'EOF'
Usage: package-tarball.sh [OPTIONS]

Packages the Electronics Lab release binary and desktop/documentation assets into
electronics-lab-<version>-<target>.tar.gz.

Options:
  --version <ver>      Release version (e.g. 0.1.0). Defaults to Cargo.toml version.
  --target <triple>    Target triple (e.g. x86_64-unknown-linux-gnu). Defaults to rustc host.
  --binary <path>      Path to release binary. Defaults to target/release/simulador-electronico.
  --output-dir <dir>   Directory where the .tar.gz archive is written. Defaults to dist.
  -h, --help           Display this help message and exit.
EOF
}

log_info() {
  printf '[package-tarball] %s\n' "$*" >&2
}

die() {
  printf '[package-tarball] ERROR: %s\n' "$*" >&2
  exit 1
}

read_cargo_version() {
  local cargo_toml="${REPO_ROOT}/Cargo.toml"
  [[ -r "${cargo_toml}" ]] || die "Cannot read ${cargo_toml}"

  local version=""
  local in_package=0
  local line=""
  while IFS= read -r line; do
    if [[ "${line}" =~ ^\[package\][[:space:]]*$ ]]; then
      in_package=1
      continue
    fi
    if [[ "${in_package}" -eq 1 && "${line}" =~ ^\[ ]]; then
      break
    fi
    if [[ "${in_package}" -eq 1 && "${line}" =~ ^[[:space:]]*version[[:space:]]*=[[:space:]]*\"([^\"]+)\" ]]; then
      version="${BASH_REMATCH[1]}"
      break
    fi
  done < "${cargo_toml}"

  [[ -n "${version}" ]] || die "Could not extract package.version from ${cargo_toml}"
  printf '%s' "${version}"
}

detect_host_target() {
  command -v rustc >/dev/null 2>&1 || die "rustc not found; pass --target explicitly"
  local host=""
  host="$(rustc -vV | awk '/^host:/ { print $2; exit }')"
  [[ -n "${host}" ]] || die "Unable to detect Rust host target; pass --target explicitly"
  printf '%s' "${host}"
}

main() {
  local version=""
  local target=""
  local binary_path="${REPO_ROOT}/target/release/${BIN_NAME}"
  local output_dir="${REPO_ROOT}/dist"

  while [[ $# -gt 0 ]]; do
    case "$1" in
      --version)
        [[ $# -ge 2 ]] || die "--version requires a value"
        version="${2#v}"
        shift 2
        ;;
      --target)
        [[ $# -ge 2 ]] || die "--target requires a value"
        target="$2"
        shift 2
        ;;
      --binary)
        [[ $# -ge 2 ]] || die "--binary requires a value"
        binary_path="$2"
        shift 2
        ;;
      --output-dir)
        [[ $# -ge 2 ]] || die "--output-dir requires a value"
        output_dir="$2"
        shift 2
        ;;
      -h|--help)
        usage
        exit 0
        ;;
      *)
        die "Unknown argument: $1 (use --help for usage)"
        ;;
    esac
  done

  command -v tar >/dev/null 2>&1 || die "Required command 'tar' not found"
  command -v install >/dev/null 2>&1 || die "Required command 'install' not found"

  if [[ -z "${version}" ]]; then
    version="$(read_cargo_version)"
  fi
  if [[ -z "${target}" ]]; then
    target="$(detect_host_target)"
  fi

  # Validate version and target to prevent path traversal and option injection in archive names.
  if [[ ! "${version}" =~ ^[0-9A-Za-z][0-9A-Za-z._+-]*$ || "${version}" == *".."* ]]; then
    die "Invalid version string: ${version}"
  fi
  if [[ ! "${target}" =~ ^[0-9A-Za-z][0-9A-Za-z._-]*$ || "${target}" == *".."* ]]; then
    die "Invalid target triple: ${target}"
  fi

  [[ -f "${binary_path}" ]] || die "Release binary not found: ${binary_path}"
  [[ -r "${REPO_ROOT}/LICENSE" ]] || die "Required file not found: ${REPO_ROOT}/LICENSE"
  [[ -r "${REPO_ROOT}/README.md" ]] || die "Required file not found: ${REPO_ROOT}/README.md"
  [[ -r "${REPO_ROOT}/packaging/linux/electronics-lab.desktop" ]] || die "Required file not found: packaging/linux/electronics-lab.desktop"

  local package_name="${APP_SLUG}-${version}-${target}"
  STAGING_ROOT="$(mktemp -d "${TMPDIR:-/tmp}/${APP_SLUG}-pkg.XXXXXX")"
  local stage_dir="${STAGING_ROOT}/${package_name}"

  mkdir -p -- \
    "${stage_dir}" \
    "${stage_dir}/share/applications" \
    "${stage_dir}/share/metainfo" \
    "${output_dir}"

  install -m 0755 -- "${binary_path}" "${stage_dir}/${BIN_NAME}"
  install -m 0644 -- "${REPO_ROOT}/LICENSE" "${stage_dir}/LICENSE"
  install -m 0644 -- "${REPO_ROOT}/README.md" "${stage_dir}/README.md"

  if [[ -f "${REPO_ROOT}/README.en.md" && -r "${REPO_ROOT}/README.en.md" && ! -L "${REPO_ROOT}/README.en.md" ]]; then
    install -m 0644 -- "${REPO_ROOT}/README.en.md" "${stage_dir}/README.en.md"
  else
    log_info "Note: README.en.md not found, skipping English README"
  fi

  install -m 0644 -- \
    "${REPO_ROOT}/packaging/linux/electronics-lab.desktop" \
    "${stage_dir}/share/applications/electronics-lab.desktop"

  if [[ -f "${REPO_ROOT}/packaging/linux/io.github.rustygalaxy734.electronics-lab.metainfo.xml" && -r "${REPO_ROOT}/packaging/linux/io.github.rustygalaxy734.electronics-lab.metainfo.xml" && ! -L "${REPO_ROOT}/packaging/linux/io.github.rustygalaxy734.electronics-lab.metainfo.xml" ]]; then
    install -m 0644 -- \
      "${REPO_ROOT}/packaging/linux/io.github.rustygalaxy734.electronics-lab.metainfo.xml" \
      "${stage_dir}/share/metainfo/io.github.rustygalaxy734.electronics-lab.metainfo.xml"
  fi

  if [[ -f "${REPO_ROOT}/assets/app_icon.png" && -r "${REPO_ROOT}/assets/app_icon.png" && ! -L "${REPO_ROOT}/assets/app_icon.png" ]]; then
    mkdir -p -- "${stage_dir}/share/icons/hicolor/256x256/apps"
    install -m 0644 -- \
      "${REPO_ROOT}/assets/app_icon.png" \
      "${stage_dir}/share/icons/hicolor/256x256/apps/electronics-lab.png"
  else
    log_info "Note: assets/app_icon.png not found, skipping icon installation"
  fi

  local archive_path="${output_dir}/${package_name}.tar.gz"
  tar -C "${STAGING_ROOT}" -czf "${archive_path}" -- "${package_name}"

  log_info "Created ${archive_path}"
  printf '%s\n' "${archive_path}"
}

main "$@"
