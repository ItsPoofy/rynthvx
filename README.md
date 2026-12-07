# RynthVX

<p align="center">
  <img src="assets/branding/app-icon.png" alt="RynthVX icon" width="96" height="96">
</p>

A singing voice and instrument synthesis engine built with Rust and egui.

[Releases](https://github.com/ItsPoofy/rynthvx/releases) · [Setup guide](#resources-and-configuration) · [Build guide](#build-and-run) · [VST3 & ARA2 plugins](#vst3-and-ara2-plugins) · [中文指南](README.zh-CN.md) · [Report an issue](https://github.com/ItsPoofy/rynthvx/issues)

## Resources and configuration

On first start, a setup wizard helps you migrate your existing voices, instruments, and supporting resources into RynthVX. **You must supply the resource files yourself.** Voicebanks, instrument libraries, phoneme data, and optional components are not bundled with the editor.

On Windows, the wizard detects supported installations and lets you choose which resources to use:

- **Read from their current folders:** keep resources where they are and add those locations to RynthVX.
- **Copy into RynthVX:** copy resources into the managed library so they remain available if you remove the original installation.

You can skip the wizard and configure resources later in **Settings → Resources**. On Linux and macOS, add your resource folders manually there; installation detection is currently Windows-only.

### Add voices and instruments

- To use existing libraries in place, choose **+ Add Folder** under **Voices** or **Instruments**. Keep those folders available and use **Rescan** after changing their contents externally.
- To install copies, choose **Open Product Manager ↗** and drag bank packages or bank folders into Product Manager.
- For modern voice and instrument banks, drop the complete ID folder. Preserve the `<id>/<revision>/*.dnni` structure and accompanying metadata.

### R2 legacy synthesis

**Use the original legacy edition of an R2 bank for legacy synthesis.** R2 banks repackaged for R3 use the current engine's compatibility mode instead. The bank edition you load determines which engine is used.

### Supporting resources

- **Phoneme data:** under **Settings → Resources → Phoneme Data**, add the data folder or its installation folder. Detected formats appear beside each source. Different voice generations may require different phoneme data.
- **Room effects:** select your `.drirpack` file under **Settings → Resources → Instruments → Room Pack**.

When installing optional components, preserve their `models` subfolders and restart RynthVX afterward. **Advanced Overrides** are available for manual troubleshooting; they are not required for normal folder setup.

### Supported resources

| Type | Windows | Linux | macOS |
| --- | --- | --- | --- |
| R1 STD | Supported | Supported | Supported |
| R2 STD | Supported | Supported | Supported |
| R2 AI | Supported | Supported | Supported |
| R2 AI Flat | Supported | Supported | Supported |
| R3 AI | Supported | Supported | Supported |
| R3 AI 2 | Supported | Supported | Supported |
| Inst | Supported | Supported | Supported |

### Configuration and library locations

Settings and resource files use separate directories:

| Platform | Settings | Resources and cache |
| --- | --- | --- |
| Windows | `%LOCALAPPDATA%/RynthVX` | `%LOCALAPPDATA%/RynthV` |
| Linux | `$XDG_CONFIG_HOME/RynthVX` | `$XDG_CONFIG_HOME/RynthV` |
| macOS | `~/Library/Application Support/RynthVX` | `~/Library/Application Support/RynthV` |

On Linux, use `$HOME/.config` when `XDG_CONFIG_HOME` is unset or is not an absolute path. The managed library lives in `Library/Voices`, `Library/Instruments`, and `Library/Phonemes` inside the resource directory. Additional folders selected in Settings are read in place.

## Build and run

Requires Rust 1.99.0, as specified in `rust-toolchain.toml`.

### Windows

Requires MSVC, the Windows SDK, and a graphics card that supports DirectX 12 (or Vulkan).

```powershell
cargo run --release
```

Or build the release binary directly (`target\release\rynthvx.exe`):

```powershell
cargo build --release --locked --bin rynthvx
```

### Linux

Supports X11 and Wayland, using Vulkan or OpenGL. Example build commands for Ubuntu 24.04:

```sh
sudo apt install build-essential pkg-config libasound2-dev libwayland-dev libxkbcommon-dev \
  fontconfig fonts-noto-cjk libvulkan1 libegl1 libgl1 xdg-desktop-portal xdg-desktop-portal-gtk
cargo build --release --locked --bins
./target/release/rynthvx
```

Requires working graphics drivers, an ALSA audio device, and the XDG portal backend for your desktop environment. On KDE, use `xdg-desktop-portal-kde`.

### macOS

Requires Xcode Command Line Tools and a Mac that supports Metal. Before the first build, install the command line tools:

```sh
xcode-select --install
```

Then build and run from the project directory:

```sh
cargo build --release --locked --bins
./target/release/rynthvx
```

### VST3 and ARA2 plugins

The workspace includes native VST3 instrument and ARA2 FX plugin crates (`crates/rynthv_plugin_vst3` and `crates/rynthv_ara_vst3`; `crates/ara2_sys` is self-contained with no external ARA SDK required):

- **`RynthVX Plugin.vst3`** (`rynthv_plugin_vst3`): VST3 instrument plugin with DAW transport/tempo sync, host virtual MIDI input, optional per-track/aspiration multi-bus outputs (**Settings → Audio & MIDI → Host Audio Routing**), FL Studio Link, and ARA Bridge Link.
- **`RynthVX ARA.vst3`** (`rynthv_ara_vst3`): ARA2 FX/bridge plugin for timeline-locked DAW integration and audio/note extraction.

Build both plugin DLLs in release mode:

```powershell
cargo build --release -p rynthv_plugin_vst3 -p rynthv_ara_vst3
```

Package them into standard `.vst3` bundles under `target\vst3\` (`RynthVX Plugin.vst3` and `RynthVX ARA.vst3`):

```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts\package_vst3.ps1 -Profile release
```

Install the packaged bundles into `C:\Program Files\Common Files\VST3` from an elevated (Administrator) PowerShell prompt:

```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts\install_vst3.ps1
```

To run the plugin integration tests:

```powershell
cargo test -p rynthv_plugin_test
```

### Command line tools

For command line synthesis and catalog/instrument diagnostic tools, run:

```powershell
cargo run --release --locked --bin rynthvx-synth -- --help
cargo run --release --locked --bin rynthvx-catalog -- --help
```
