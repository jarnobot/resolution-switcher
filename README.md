# Resolution Switcher

Two Windows utilities:

- **ResolutionSwitcher.exe** — settings UI to configure two display profiles (native + custom resolution per monitor)
- **ResolutionToggle.exe** — silent one-click toggle between native and custom; pin this to your taskbar

Config is stored at `%APPDATA%\ResolutionSwitcher\profiles.json`. If that file is damaged, saving moves it to `profiles.damaged.json` first.

## Prerequisites

- [Rust](https://rustup.rs/) (stable)
- [Node.js](https://nodejs.org/) 18+
- [WebView2](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) (pre-installed on Windows 11)
- Microsoft C++ Build Tools (via Visual Studio Installer)

## Setup

```powershell
npm install
```

## Generate icons (optional)

Icons are pre-included. Only needed if you want to replace them — create a 1024×1024 PNG at `app-icon.png`, then:

```powershell
npx tauri icon app-icon.png
```

## Dev mode

```powershell
npm run dev
```

## Build

```powershell
.\build.ps1
```

Outputs, all under `target\release\`:

- `bundle\` has the installers, which include both programs
- `resolution-switcher-app.exe` is the settings app
- `ResolutionToggle.exe` is the toggle

## Test

```powershell
npm test

# Also ask the real graphics driver (never changes the resolution)
cargo test -p resolution-core -- --ignored
```

## Taskbar setup

1. Open Resolution Switcher, set up your profiles and save. **Test** shows a resolution for 10 seconds, then goes back unless you press **Keep**.
2. Right-click `ResolutionToggle.exe` → **Pin to taskbar**
3. One click toggles between your saved native and custom resolution

Right-click the pinned icon for **Switch to native**, **Switch to custom** and **Open settings** (listed after the first click).

## Command line

For shortcuts, Stream Deck, game launch scripts and so on:

```powershell
ResolutionToggle.exe            # toggle
ResolutionToggle.exe --native   # always go to native
ResolutionToggle.exe --custom   # always go to custom
```

If a switch fails, a message says why, and it is added to `%APPDATA%\ResolutionSwitcher\toggle.log`.

Only the primary display is switched.
