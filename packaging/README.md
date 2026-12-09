# Electronics Lab — Packaging & Release Guide

This directory contains all cross-platform packaging metadata, installer definitions, and helper scripts used to build native installers and portable archives for **Electronics Lab** (`simulador-electronico`).

## Directory Structure

```text
packaging/
├── README.md
├── linux/
│   ├── electronics-lab.desktop
│   └── io.github.rustygalaxy734.electronics-lab.metainfo.xml
├── scripts/
│   ├── make-ico.py
│   └── package-tarball.sh
└── windows/
    └── main.wxs
```

## Application Icons (Optional)

No default `assets/app_icon.png` is bundled yet. All packaging scripts and CI jobs succeed cleanly without it. Users can also pick a custom PNG icon at runtime inside **Settings** (`custom_icon_path` in `settings.json`).

When you add your own **`assets/app_icon.png`** (recommended size: `256x256` or `512x512` RGBA PNG):

| Target / Package | How `assets/app_icon.png` is used |
| --- | --- |
| **In-app window icon** | Loaded at runtime from the user's `custom_icon_path` configured in Settings (no generated placeholder icon is embedded). |
| **Debian / Ubuntu (`.deb`)** | Uncomment the `assets/app_icon.png` entry under `[package.metadata.deb]` in `Cargo.toml` to install to `/usr/share/icons/hicolor/256x256/apps/electronics-lab.png` (referenced by `Icon=electronics-lab` in `electronics-lab.desktop`). |
| **Fedora / RHEL (`.rpm`)** | Uncomment the `assets/app_icon.png` entry under `[package.metadata.generate-rpm]` in `Cargo.toml` to install to `/usr/share/icons/hicolor/256x256/apps/electronics-lab.png`. |
| **Linux `.tar.gz`** | Automatically packaged under `share/icons/hicolor/256x256/apps/electronics-lab.png` when `assets/app_icon.png` exists; skipped cleanly otherwise. |
| **Windows Installer (`.msi`)** | Automatically converted during CI (or locally) to `assets/app_icon.ico` via `packaging/scripts/make-ico.py` when `assets/app_icon.png` exists and passed via `-d AppIconPath=assets\app_icon.ico` to WiX (`<?ifdef AppIconPath ?>`). Skipped cleanly if absent. |

---

## Automated Releases (GitHub Actions)

Releases are automated by [`.github/workflows/release.yml`](../.github/workflows/release.yml).

### Option A: Trigger via Git Tag (recommended)

1. Update `version` in `Cargo.toml` (and update `Cargo.lock` with `cargo check`).
2. Commit and push to `main`.
3. Create and push a semantic version tag starting with `v`:

```bash
git tag -a v0.1.0 -m "Release v0.1.0"
git push origin v0.1.0
```

### Option B: Trigger Manually (`workflow_dispatch`)

1. Open **Actions → Release → Run workflow** on GitHub.
2. Enter the release tag (for example `v0.1.0` or `v0.1.0-rc.1`).
3. Optionally check **Mark GitHub Release as a prerelease** (tags containing `-`, such as `v0.1.0-rc.1`, are automatically treated as prereleases).

### Artifacts Published

Each release builds and publishes:

- `electronics-lab_<version>_amd64.deb` — Debian / Ubuntu package
- `electronics-lab-<version>-1.x86_64.rpm` — Fedora / RHEL / openSUSE package
- `electronics-lab-<version>-x86_64-unknown-linux-gnu.tar.gz` — Portable Linux archive
- `electronics-lab-<version>-x86_64-pc-windows-msvc.msi` — Windows x64 MSI installer
- `electronics-lab-<version>-x86_64-pc-windows-msvc.tar.gz` — Portable Windows archive
- `SHA256SUMS.txt` — SHA-256 checksums for every artifact

### Distribution Channels

Every release is automatically published to **two** destinations:

1. **GitHub Releases** (`https://github.com/RustyGalaxy734/Electronics-Lab/releases`)
   - Auto-generated release notes, downloadable installers/archives, and `SHA256SUMS.txt`.
2. **GitHub Packages (`ghcr.io`)** (`ghcr.io/rustygalaxy734/electronics-lab-packages`)
   - Published as an OCI artifact bundle via [ORAS](https://oras.land/) using `GITHUB_TOKEN` (`packages: write`) and annotated with `org.opencontainers.image.source` so it automatically links to the repository's **Packages** tab.
   - Stable releases are tagged with both `:<tag>` and `:latest`; prereleases are tagged only with `:<tag>`.
   - Anyone can pull the full release bundle using ORAS:

```bash
oras pull ghcr.io/rustygalaxy734/electronics-lab-packages:latest
sha256sum -c SHA256SUMS.txt
```

---

## Building Packages Locally

### Prerequisites (Linux)

Debian / Ubuntu:

```bash
sudo apt-get install -y \
  libgtk-3-dev libxcb-render0-dev libxcb-shape0-dev \
  libxcb-xfixes0-dev libxkbcommon-dev libssl-dev pkg-config
```

Fedora:

```bash
sudo dnf install -y \
  gtk3-devel libxcb-devel libxkbcommon-devel openssl-devel pkgconf-pkg-config
```

Install Rust packaging subcommands:

```bash
cargo install --locked cargo-deb cargo-generate-rpm
```

### Build `.deb`, `.rpm`, and `.tar.gz` on Linux

```bash
cargo build --release --locked
mkdir -p dist

# Debian / Ubuntu .deb
cargo deb --no-build --output dist/

# Fedora / RHEL .rpm
cargo generate-rpm --output dist/

# Portable Linux .tar.gz
packaging/scripts/package-tarball.sh --output-dir dist
```

Install a portable `.tar.gz` desktop entry for the current user:

```bash
tar -xzf electronics-lab-0.1.0-x86_64-unknown-linux-gnu.tar.gz
cd electronics-lab-0.1.0-x86_64-unknown-linux-gnu
install -Dm755 simulador-electronico ~/.local/bin/simulador-electronico
cp -r share/* ~/.local/share/
update-desktop-database ~/.local/share/applications || true
```

### Build `.msi` on Windows

Requirements: Rust toolchain, Python 3.10+, and .NET SDK (for WiX CLI v5).

```powershell
# 1. (Optional) Generate Windows .ico if assets/app_icon.png exists
if (Test-Path "assets\app_icon.png") {
  python packaging/scripts/make-ico.py assets/app_icon.png assets/app_icon.ico
}

# 2. Build release binary
cargo build --release --locked

# 3. Install WiX v5 CLI and UI extension (one-time)
dotnet tool install --global wix --version 5.0.2
wix extension add -g WixToolset.UI.wixext/5.0.2

# 4. Build MSI installer (pass -d AppIconPath="assets\app_icon.ico" only if generated)
New-Item -ItemType Directory -Force -Path dist | Out-Null
$wixArgs = @(
  "build", "packaging\windows\main.wxs",
  "-arch", "x64",
  "-ext", "WixToolset.UI.wixext",
  "-d", "Version=0.1.0",
  "-d", "BinaryPath=target\release\simulador-electronico.exe",
  "-d", "RepoRoot=.",
  "-o", "dist\electronics-lab-0.1.0-x86_64-pc-windows-msvc.msi"
)
if (Test-Path "assets\app_icon.ico") {
  $wixArgs += @("-d", "AppIconPath=assets\app_icon.ico")
}
wix @wixArgs
```

---

## Validating Packaging Files

```bash
# Validate Linux desktop entry and AppStream metainfo
desktop-file-validate packaging/linux/electronics-lab.desktop
appstreamcli validate --no-net packaging/linux/io.github.rustygalaxy734.electronics-lab.metainfo.xml

# Validate WiX XML syntax
xmllint --noout packaging/windows/main.wxs

# Validate shell and Python scripts
bash -n packaging/scripts/package-tarball.sh
python3 -m py_compile packaging/scripts/make-ico.py
```
