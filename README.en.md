[Español](README.md) | **English**

<!-- Place your application logo image at assets/app_icon.png and uncomment the line below -->
<!-- <p align="center"><img src="assets/app_icon.png" alt="Electronics Lab" width="128" /></p> -->

<h1 align="center">Electronics Lab</h1>

<p align="center">
  <strong>Virtual analog and digital electronics laboratory for the desktop</strong>
</p>

---

## Overview

Electronics Lab is an open-source, cross-platform desktop application built in Rust for interactively designing, simulating, and analyzing analog and digital electronic circuits. It is built for students, educators, and hobbyists who need a responsive, accessible environment to experiment with electronics without requiring physical lab hardware.

### Architecture Summary

| Layer | Technology | Responsibility |
| --- | --- | --- |
| Language | Rust (2024 edition) | Native performance, memory safety, and cross-platform builds |
| User Interface | `eframe` / `egui` 0.33.3 | Immediate-mode rendering, custom frameless title bar, dialogs, and theming |
| Serialization | `serde` / `serde_json` | Local storage for circuits, custom logic chips, and user preferences |
| Native Dialogs | `rfd` | Operating-system native file open/save dialogs |
| Graphical Export | `image` + SVG writer | PNG schematic export and SVG truth-table export |
| Target Platforms | Linux, Windows, macOS | Standalone native desktop binary with no external runtime dependencies |

---

## Core Features

### Unified UX/UI Across Views

- **Maximized Main Window and Dedicated First-Run Installer**: the main application launches in a maximized window to maximize canvas space, while the first-run visual installer opens in a compact dedicated window with a vertical `1-2-3` dotted-line step flow for **Language**, **VS Code Themes**, and **Workspace**.
- **Structured Main Menu**:
  - **Home**: saved circuits table displaying **Name**, **Location**, and **Last opened** date for quick access.
  - **Schematic**: direct workspace entry with **New** and **Open** actions.
  - **Logic Circuits**: direct workspace entry with **New** and **Open** actions.
  - Bottom-left **Settings** and **About** actions: **Settings** provides version, theme, and language controls, while **About** displays the application name, version, and **GNU GPLv3** license details.
- **Left-Aligned Custom Title Bar**:
  - On the **Main Menu**, displays only the application name alongside the frameless window controls (minimize, maximize/restore, close).
  - Inside the **Schematic** and **Logic Circuits** editors, integrates the **File**, **Edit**, **View**, **Grid**, and **Pre-built** menus directly into the title bar along with the unsaved-changes indicator (`*`).
- Unified toolbar, collapsible sidebars, status bar, modal dialogs, and keyboard shortcuts across every workspace view.

### Analog Electronics and Simulation

- **Schematic Editor**: configurable grid (lines, dots, or hidden), cursor-centered zoom, panning, multi-selection, 90-degree rotation, and orthogonal wire routing with automatic pin snapping.
- **DC/AC Nodal Simulation**: modified nodal analysis for DC operating points with iterative conduction models for diodes, LEDs, resistors, voltage sources, switches, and simplified transistor and relay models.
- **Electrical Readouts**: voltage, current, and conventional current-direction visualization on supported components.
- **Signal Generators and Virtual Instruments**: sinusoidal, square, and triangular wave generation alongside an integrated virtual oscilloscope, voltmeter, and ammeter.
- **Isolated Simulation Tab**: runs against an independent copy of the edited circuit so switches and probes can be exercised without modifying the source schematic.

### Digital Electronics

- **Logic Gates**: AND, OR, NOT, NAND, NOR, XOR, and XNOR gates with configurable input counts.
- **Truth Tables and Synthesis**: automatic generation and interactive editing of truth tables with up to 12 inputs, sum-of-products combinational circuit synthesis, and SVG export.
- **Reusable Custom Chips**: package any digital circuit into a reusable custom chip available in **My Chips**.
- **Interactive Binary Simulation and Examples**: per-channel interactive toggles and built-in example circuits, including a working **1-bit ALU**.

### Interface, Themes, and Configuration

- **Visual First-Run Setup Wizard**: launches on initial startup in a compact dedicated window featuring a vertical `1-2-3` dotted-line flow to configure **Language**, **VS Code Themes**, and **Workspace** before entering the main application.
- **Built-in VS Code Themes**:
  - Dark themes: *Dark Modern*, *Dark+*, *Monokai*, *Solarized Dark*, *Tomorrow Night Blue*, *Abyss*, and *High Contrast Dark*.
  - Light themes: *Light Modern*, *Light+*, *Solarized Light*, and *High Contrast Light*.
- **Bilingual Interface (Spanish / English)**: switch languages live across the entire interface without restarting.
- **Safe Close Protection**: confirmation dialog with **Save & Exit / Discard & Exit / Cancel** actions whenever closing the application with unsaved circuit changes.
- **Non-blocking Update Notifications**: asynchronous background check for new commits on the `main` (`stable`) branch without interrupting active work.

---

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+N` | New circuit |
| `Ctrl+O` | Open circuit (JSON) |
| `Ctrl+S` | Save circuit |
| `Ctrl+Shift+S` | Save circuit as |
| `Ctrl+Z` | Undo |
| `Ctrl+Y` / `Ctrl+Shift+Z` | Redo |
| `Ctrl+C` | Copy selection |
| `Ctrl+X` | Cut selection |
| `Ctrl+V` | Paste selection |
| `Ctrl+D` | Duplicate selection |
| `Ctrl+A` | Select all |
| `Delete` / `Backspace` | Delete selection |
| `R` | Rotate component or selection 90 degrees |
| `W` | Activate wire / connect terminals tool |
| `H` | Activate pan / hand tool |
| `F5` | Start or toggle simulation |
| `Ctrl++` | Zoom in |
| `Ctrl+-` | Zoom out |
| `Ctrl+0` | Reset zoom to 100% |
| `Ctrl+1` | Switch to Home view |
| `Ctrl+2` | Switch to Analog Schematic Editor |
| `Ctrl+3` | Switch to Digital Logic Editor |
| `Ctrl+,` | Open Settings (version, theme, language, custom image) |
| `F1` | Open Help and Keyboard Shortcuts reference |

---

## Installation

### 1. Prebuilt Binaries from GitHub Releases

Download the installer or archive matching your operating system from the [GitHub Releases](https://github.com/RustyGalaxy734/Electronics-Lab/releases) page:

- **Windows (`.msi`)**: run the `.msi` installer and follow the setup prompts.
- **Debian / Ubuntu (`.deb`)**:
  ```bash
  sudo apt install ./electronics-lab_*.deb
  ```
- **Fedora / RHEL (`.rpm`)**:
  ```bash
  sudo dnf install ./electronics-lab-*.rpm
  ```
- **Portable Archive (`.tar.gz`)**:
  ```bash
  tar -xzf electronics-lab-*.tar.gz
  cd electronics-lab-*
  ./simulador-electronico
  ```

#### Checksum Verification (`SHA256SUMS.txt`)

Every release ships with a `SHA256SUMS.txt` manifest to verify download integrity prior to installation:

- On Linux / macOS:
  ```bash
  sha256sum -c SHA256SUMS.txt --ignore-missing
  ```
- On Windows (PowerShell):
  ```powershell
  Get-FileHash .\electronics-lab-*.msi -Algorithm SHA256
  ```
  Compare the output digest against the matching entry in `SHA256SUMS.txt`.

### 2. Downloading Release Bundles from GitHub Packages

Release bundles are also published as OCI artifacts on GitHub Container Registry (`ghcr.io/rustygalaxy734/electronics-lab-packages`). Pull a release bundle with [ORAS CLI](https://oras.land/):

```bash
oras pull ghcr.io/rustygalaxy734/electronics-lab-packages:latest
```

You can also browse published versions and manifests directly under the repository's **Packages** section on GitHub.

### 3. Building from Source with Cargo

#### Prerequisites

- **Stable Rust and Cargo** (2024 edition). See [rustup.rs](https://rustup.rs/) to install the toolchain.
- **Git** to clone the repository.
- On Linux, desktop development libraries (`gtk3`, `libxkbcommon`, `wayland` or `x11` depending on your distribution).

#### Build Commands

```bash
git clone https://github.com/RustyGalaxy734/Electronics-Lab.git
cd Electronics-Lab
cargo run
```

To compile an optimized release binary:

```bash
cargo build --release
```

The resulting executable is created at `target/release/simulador-electronico` (or `target/release/simulador-electronico.exe` on Windows).

---

## Customization

### Adding or Replacing the Application Icon and Branding

When you are ready to add a custom application logo, you can place a PNG file at `assets/app_icon.png`. This image is used across:

- The operating-system window icon.
- In-app branding whenever a custom image is configured.
- Desktop entries and installers (`.msi`, `.deb`, `.rpm`, and `.desktop` files).

To add your own icon to a build:

1. Place a square PNG image at `assets/app_icon.png` (512x512 or 256x256 pixels with a transparent background is recommended), and optionally uncomment the `<img>` line in the header of this README.
2. Rebuild the application with `cargo build --release` or regenerate installers following [packaging/README.md](packaging/README.md).

You can also configure a custom in-app branding image directly from **Settings** (`Ctrl+,`) without rebuilding. When no custom image is configured, the interface renders cleanly without a placeholder icon.

### Themes and Language

- Open **Settings** from the bottom-left Main Menu button or with `Ctrl+,` to inspect the version, switch between all built-in VS Code themes, and toggle the interface language between **English** and **Español**.
- You can also relaunch the Visual First-Run Setup Wizard from **Settings**.

---

## Project Status and Educational Disclaimer

Electronics Lab is under active development (version `0.1.0`). While it provides DC nodal simulation and comprehensive digital logic editing, several electrical models are simplified and not every catalog component has full electrical simulation yet. Detailed transient responses for capacitors, inductors, and transformers are still planned.

**Educational Disclaimer**: this software is intended strictly for educational, demonstration, and learning purposes. It does not replace professional SPICE simulation tools or validation on physical hardware.

---

## Security and Privacy

- **HTTPS-Only Update Check**: update notifications perform a single read-only HTTPS request against the public GitHub API to inspect the latest commit on the `main` (`stable`) branch, executed asynchronously without blocking the UI.
- **Zero Telemetry**: the application collects no usage analytics, personal identifiers, or diagnostic telemetry.
- **Local-Only Storage**: circuits, custom logic chips, and user preferences are stored locally in JSON format on your machine.
- **Verifiable Releases**: official release artifacts are published alongside `SHA256SUMS.txt` checksums.

---

## Documentation

- [User Guide (Spanish)](docs/guia-usuario.md) — Step-by-step usage of the analog editor, virtual instruments, and digital logic workspace.
- [Project Architecture (Spanish)](docs/arquitectura.md) — Codebase layout, data models, and simulation architecture.
- [Packaging and Distribution Guide](packaging/README.md) — Instructions for building `.msi`, `.deb`, `.rpm`, and release bundles.

---

## License and Author

Electronics Lab is distributed under the **GNU General Public License v3.0 (GPL-3.0)**. See [LICENSE](LICENSE) for full terms and conditions.

Developed by [RustyGalaxy734](https://github.com/RustyGalaxy734).
