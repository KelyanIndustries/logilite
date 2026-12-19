# logilite

[Version française](README.fr.md)

A lightweight Logitech G HUB replacement for Windows, written in Rust. A single exe under 1 MB, a tray icon, and that's it.

> [!WARNING]
> **This app is vibe coded.** The code was written by an AI (Claude) from my requests, for my own hardware. It works for me, but it has not been tested on other setups. Use it at your own risk.

## Supported devices

| Device | What you can set |
|---|---|
| G502 HERO mouse (wired) | DPI (shown on the indicator lights), polling rate, buttons G6 to G9, wheel tilt, lighting |
| G213 keyboard | Fixed color, 5 zones, color cycle, breathing |
| G29 wheel | Rotation angle (not tested on a real wheel yet) |

Other Logitech devices are ignored, but **you can add yours**, even if you can't code: the [guide](docs/ADDING_A_DEVICE.md) includes a prompt to give to an AI. There are no complex macros and no per-game profiles.

Windows 10 (1703 or later) or Windows 11. There is no Mac or Linux version: the app uses Windows functions directly.

## Installation

1. Download the exe from the [latest release](https://github.com/KelyanIndustries/logilite/releases/latest): `x64` for almost every PC, `arm64` for ARM PCs (Snapdragon).
2. Put it in a folder where it will stay.
3. Quit G HUB from its tray icon. Both control the same devices, so logilite refuses to start while G HUB is running.
4. Start logilite.

The exe is not signed: Windows may show a SmartScreen warning the first time.

To keep it at startup, check **Start with Windows** in the tray menu, and disable G HUB in Task Manager, **Startup apps** tab.

## Settings

Click the tray icon, then **Settings…**. Starting the exe again while logilite is running also opens this window.

The app is in French if Windows is in French, otherwise in English. Set the `LOGILITE_LANG` environment variable to `en` or `fr` to choose.

Everything is saved in `%APPDATA%\logilite\logilite.conf`, a commented text file you can also edit by hand (**Open settings file** in the menu, then **Reload**).

For a button, pick an action from the list or type a shortcut, such as `ctrl+c`, `f13`, `mute` or `volume_up`.

Nothing is written to the devices' permanent memory: when you quit logilite, the mouse and keyboard go back to their onboard memory.

## Command line

```
logilite --status      shows the detected devices and the current DPI
logilite --apply       applies the settings, then exits
logilite --diagnostic  describes the connected Logitech hardware, without changing anything
logilite --buttons     prints the number of the mouse buttons you press
```

## Building

With [Rust](https://rustup.rs) and no other dependency:

```
cargo test
cargo build --release
```

The exe is `target/release/logilite.exe`.

## Contributing

The `main` branch is protected: fork the project, then open a pull request. For a new device, follow the [guide](docs/ADDING_A_DEVICE.md).

## Publishing a version

1. Change `version` in `Cargo.toml`, run `cargo build` to update `Cargo.lock`, then commit and push.
2. Create the tag with the same number and push it:

```
git tag v0.3.0
git push origin v0.3.0
```

GitHub Actions runs the tests, builds the x64 and ARM64 exes, then publishes the release with their SHA-256 checksums.

## License

[MIT](LICENSE)

---

Independent project, not affiliated with Logitech. Logitech, G HUB and the device names belong to Logitech.
