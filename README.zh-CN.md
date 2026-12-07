# RynthVX

<p align="center">
  <img src="assets/branding/app-icon.png" alt="RynthVX icon" width="96" height="96">
</p>

基于 Rust 与 egui 构建的歌声与乐器合成引擎。

[发布版本](https://github.com/ItsPoofy/rynthvx/releases) · [配置指南](#资源与配置) · [构建指南](#编译与运行) · [VST3 与 ARA2 插件](#vst3-与-ara2-插件) · [English](README.md) · [问题反馈](https://github.com/ItsPoofy/rynthvx/issues)

## 资源与配置

首次启动时，设置向导会引导您将已有的声库、乐器库和配套资源迁移到 RynthVX。**您必须自行提供资源文件。** 编辑器本身不捆绑声库、乐器库、音素数据或可选模块。

在 Windows 上，向导会自动检测已支持的安装目录，并让您选择资源使用方式：

- **从当前文件夹直接读取：** 保留资源在原位置不变，仅将其路径添加到 RynthVX。
- **复制到 RynthVX：** 将资源复制到 RynthVX 的托管库目录中，即使移除原安装位置也能继续使用。

您也可以跳过向导，之后随时在 **设置 → 资源**（**Settings → Resources**）中配置。在 Linux 和 macOS 上请在该页面手动添加资源目录（目前自动安装检测仅支持 Windows）。

### 添加声库与乐器库

- 若要原地读取现有库文件，请在 **声库**（**Voices**）或 **乐器**（**Instruments**）下点击 **+ 添加文件夹**。请保持原目录可访问，外部改动后点击 **重新扫描**。
- 若要复制安装，可点击 **打开产品管理器 ↗**，将声库/乐器压缩包或文件夹拖入产品管理器窗口。
- 对于现代声库与乐器库，请保留完整的 ID 目录，保持 `<id>/<revision>/*.dnni` 结构及随附元数据完整。

### R2 传统合成

**使用传统合成引擎时，请使用 R2 声库的原版传统版本。** 为 R3 重新打包的 R2 声库会改为走当前引擎的兼容模式。最终启用哪套合成引擎取决于您加载的声库版本。

### 配套资源

- **音素数据：** 在 **设置 → 资源 → 音素数据** 下添加数据目录或其安装根目录，检测到的数据格式会显示在对应来源旁。不同代声库可能需要不同的音素数据。
- **房间混响效果：** 在 **设置 → 资源 → 乐器 → 房间效果包（Room Pack）** 中选择您的 `.drirpack` 文件。

安装可选组件（如本地性能/辅助模块）时，请保留其 `models` 子目录结构并重启 RynthVX。**高级覆盖（Advanced Overrides）** 仅用于手动排障，常规目录设置无需修改。

### 支持的资源类型

| 类型 | Windows | Linux | macOS |
| --- | --- | --- | --- |
| R1 STD | 支持 | 支持 | 支持 |
| R2 STD | 支持 | 支持 | 支持 |
| R2 AI | 支持 | 支持 | 支持 |
| R2 AI Flat | 支持 | 支持 | 支持 |
| R3 AI | 支持 | 支持 | 支持 |
| R3 AI 2 | 支持 | 支持 | 支持 |
| Inst（乐器） | 支持 | 支持 | 支持 |

### 配置与资源目录位置

配置与资源缓存分别存放在不同目录：

| 平台 | 配置文件 | 资源与缓存 |
| --- | --- | --- |
| Windows | `%LOCALAPPDATA%/RynthVX` | `%LOCALAPPDATA%/RynthV` |
| Linux | `$XDG_CONFIG_HOME/RynthVX` | `$XDG_CONFIG_HOME/RynthV` |
| macOS | `~/Library/Application Support/RynthVX` | `~/Library/Application Support/RynthV` |

在 Linux 上，若未设置 `XDG_CONFIG_HOME` 或其不是绝对路径，则会回退到 `$HOME/.config`。托管库位于资源目录下的 `Library/Voices`、`Library/Instruments` 与 `Library/Phonemes` 中；用户在设置中额外添加的目录则保持原地读取。

## 编译与运行

需要 Rust `1.99.0`（已在 `rust-toolchain.toml` 中指定）。

### Windows

需要安装 MSVC、Windows SDK 以及支持 DirectX 12（或 Vulkan）的显卡：

```powershell
cargo run --release
```

或直接编译独立版发布可执行文件（产物位于 `target\release\rynthvx.exe`）：

```powershell
cargo build --release --locked --bin rynthvx
```

### Linux

支持 X11 与 Wayland，渲染后端可使用 Vulkan 或 OpenGL。Ubuntu 24.04 参考命令如下：

```sh
sudo apt install build-essential pkg-config libasound2-dev libwayland-dev libxkbcommon-dev \
  fontconfig fonts-noto-cjk libvulkan1 libegl1 libgl1 xdg-desktop-portal xdg-desktop-portal-gtk
cargo build --release --locked --bins
./target/release/rynthvx
```

需要可用的显卡驱动、ALSA 音频设备，以及与当前桌面环境匹配的 XDG Portal 后端（KDE 桌面请使用 `xdg-desktop-portal-kde`）。

### macOS

需要安装 Xcode 命令行工具以及支持 Metal 的 Mac。首次构建前请运行：

```sh
xcode-select --install
```

随后在项目根目录构建并运行：

```sh
cargo build --release --locked --bins
./target/release/rynthvx
```

### VST3 与 ARA2 插件

工作区内置原生的 VST3 乐器插件与 ARA2 FX 桥接插件 crate（`crates/rynthv_plugin_vst3` 与 `crates/rynthv_ara_vst3`；`crates/ara2_sys` 为纯 Rust 自包含实现，无需额外下载外部 ARA SDK）：

- **`RynthVX Plugin.vst3`**（`rynthv_plugin_vst3`）：VST3 乐器插件，支持宿主走带/曲速同步、宿主虚拟 MIDI 输入、可选的分轨与气声（Aspiration）多总线输出（可在 **设置 → 音频与 MIDI → Host Audio Routing** 中切换）、FL Studio Link 及 ARA Bridge Link。
- **`RynthVX ARA.vst3`**（`rynthv_ara_vst3`）：ARA2 效果器/时间轴桥接插件，用于在支持的 DAW 中同步时间轴与音频/音符分析提取。

编译 Release 版本的两个插件 DLL：

```powershell
cargo build --release -p rynthv_plugin_vst3 -p rynthv_ara_vst3
```

将其打包为标准的 `.vst3` 目录结构（输出到 `target\vst3\RynthVX Plugin.vst3` 与 `target\vst3\RynthVX ARA.vst3`）：

```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts\package_vst3.ps1 -Profile release
```

以 **管理员身份** 打开 PowerShell，将其安装到系统目录 `C:\Program Files\Common Files\VST3`：

```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts\install_vst3.ps1
```

运行插件集成测试：

```powershell
cargo test -p rynthv_plugin_test
```

### 命令行工具

如需使用命令行合成或声库/乐器诊断工具，可运行：

```powershell
cargo run --release --locked --bin rynthvx-synth -- --help
cargo run --release --locked --bin rynthvx-catalog -- --help
```
