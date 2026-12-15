<p align="center"><img src="app/icons/128x128.png" width="96" alt="Lumora"></p>

<h1 align="center">Lumora</h1>

<p align="center">
  One lightweight app for all the RGB lighting in your PC case — fans, RAM, graphics card, LED strips and cables.<br>
  <a href="README.uk.md">Українською</a>
</p>

![Effects](docs/screenshots/effects-en.png)

Lumora replaces heavy vendor lighting suites (ASUS Aura / Armoury Crate lighting and similar) with a single small app.
It talks to your hardware through the open-source [OpenRGB](https://openrgb.org) engine, which is bundled with the installer.

- **23 effects** — static, breathing, heartbeat, strobe, meteor, scanner, rainbow, wave, spin, fill, ambiance, twinkle, fire, music, curtain, radar, pulse, dynamic, screen sync, lightning, starfield, relay breathing, twin comets — with smooth crossfades when you switch
- **28 palettes** + your own gradient, perceptually even fades (OKLab), temporal dithering against 8-bit steps
- **Per-part effects** — e.g. spinning fans, breathing RAM and a static cable at the same time
- **Spatial effects** — the app knows where each part sits in your case (up/down waves, radar, curtain, pulse)
- **Setup wizard** — finds how many LEDs each ARGB header has with a few *Yes / No* questions and lets you split chains into fans, strips and cables
- **Presets** (also in the tray menu), **import / export** of settings
- **Music** and **screen sync** effects
- **Notifications** — flashes the case when Craft Agent / Claude Code finishes or needs your attention
- **Phone remote** — scan a QR code and control the lighting from your phone on the home network
- **Conflict helper** — turns ASUS Aura off with one click and lets you leave devices (mice, keyboards, microphones) to their vendor software
- **Light on resources** — about 0.5–1 % CPU with animated effects and ~0 % with a static colour; the window process is closed completely when you close the window
- Light and dark theme (or follow Windows), Ukrainian and English interface, signed automatic updates

| Per-part effects | Devices | Setup wizard |
|---|---|---|
| ![Per part](docs/screenshots/parts-en.png) | ![Devices](docs/screenshots/devices-en.png) | ![Wizard](docs/screenshots/wizard-en.png) |

<details><summary>Light theme</summary>

![Light theme](docs/screenshots/effects-light-en.png)

</details>

<p align="center"><img src="docs/screenshots/phone-en.png" width="260" alt="Phone remote"></p>

## Requirements

- Windows 10 or 11, 64-bit
- RGB hardware supported by [OpenRGB](https://openrgb.org/devices.html) (most motherboards with ARGB headers, many RAM modules, graphics cards and peripherals)
- Administrator rights — needed to reach RAM lighting over SMBus

## Install

1. Download `Lumora_x.y.z_x64-setup.exe` from [Releases](../../releases).
2. Run it. If Windows SmartScreen warns about an unknown publisher, choose **More info → Run anyway** (the installer is not code-signed yet).
3. Open Lumora. On a new PC it suggests the **setup wizard** — follow it once.

The installer puts the app in `Program Files`, bundles OpenRGB and installs the [PawnIO](https://pawnio.eu) driver if it is not present.
Lumora starts with Windows (quietly in the tray); you can turn that off in **Settings**.

> **Other lighting software.** Only one program should drive a device at a time. Lumora detects ASUS Aura and can turn it off
> (and back on) for you. For other suites (iCUE, Mystic Light, RGB Fusion, Synapse, G HUB…) turn their lighting off, or exclude
> their devices on the **Devices** page.

## Notifications from Craft Agent / Claude Code

**Settings → Notifications → “Craft Agent / Claude Code”** adds two hooks to `~/.claude/settings.json`:
the case flashes green when the agent finishes a reply and amber when it waits for you.
Any local script can do the same — see [docs/Notifications.md](docs/Notifications.md).

## Security & privacy

- No telemetry. The only outgoing request is the update check.
- Local listeners are locked down; the phone remote is off by default and only works on a Private network with a per-PC secret key.
- Updates are signed; settings files are sanitised on import.

Details and how to report a problem: [SECURITY.md](SECURITY.md).

## Building from source

Prerequisites: [Rust](https://rustup.rs) (MSVC toolchain), Visual Studio Build Tools with *Desktop development with C++*, [Node.js](https://nodejs.org).

```powershell
git clone https://github.com/xNamoRx/lumora
cd lumora
powershell -ExecutionPolicy Bypass -File scripts\fetch-vendor.ps1   # OpenRGB + PawnIO into .\vendor
cd app
npx @tauri-apps/cli@2 build                                         # installer in target\release\bundle\nsis
```

Signed update artifacts need `TAURI_SIGNING_PRIVATE_KEY` (and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`).

Releases are built by GitHub Actions (`.github/workflows/release.yml`): pushing a `v*` tag builds the installer and attaches it to a **draft** release, which is published after testing.
Without them, build with `--no-bundle` or set `bundle.createUpdaterArtifacts` to `false`.

```
crates/orgb     minimal OpenRGB SDK client (protocol v4)
crates/engine   settings, palettes, effects, layout, device runtime, audio/screen capture
app             Tauri shell: tray, window, updater, notifications, phone remote, installer hooks
ui              HTML/JS interface (desktop window, setup wizard, phone page, translations)
scripts         vendor download, OpenRGB version check, updater manifest
```

## Third-party software

| Component | License | Notes |
|---|---|---|
| [OpenRGB](https://openrgb.org) 1.1 | GPL-2.0 | bundled unmodified as a separate program, source at [codeberg.org/OpenRGB](https://codeberg.org/OpenRGB/OpenRGB) |
| [PawnIO](https://pawnio.eu) | see project | signed driver installer, installed only if missing |
| [Tauri](https://tauri.app) and Rust crates | MIT / Apache-2.0 | see `Cargo.lock` |

See [THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt).

## License

Lumora is released under the [MIT License](LICENSE).

Lumora is not affiliated with ASUS, Corsair, MSI, Gigabyte, Razer, Logitech, SteelSeries, HyperX or the OpenRGB project.
Changing device lighting is done at your own risk.
