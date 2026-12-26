# QR Paste

Scan a QR code from a screenshot or create one from text. QR Paste is written in Rust for Windows 11 x64 and Apple silicon Macs. Both operations work offline.

[Download for Mac · Apple silicon](https://github.com/Sentinel95/QRPaste/releases/download/v1.3.2/QRPaste-v1.3.2-macOS-arm64.dmg) · [Download for Windows 11 · x64](https://github.com/Sentinel95/QRPaste/releases/download/v1.3.0/QRPaste-v1.3.0-Win11-x64.zip) · [Release notes](https://github.com/Sentinel95/QRPaste/releases)

| Scan QR | Create QR |
| --- | --- |
| [![QR Paste scanning a link in light mode](docs/images/scan.png)](docs/images/scan.png) | [![QR Paste creating a code from a multiline message in dark mode](docs/images/create.png)](docs/images/create.png) |

## Run on Mac

The Mac build requires Apple silicon and macOS 12 or later. Quit any older copy, open the DMG and drag **QR Paste** into **Applications**. The app is ad hoc signed and has no Apple notarization. macOS may block it when first opened.

- **Scan QR** with **⌘1**. Copy a screenshot with **Control + Shift + Command + 4**, then press **⌘V**. You can also drop an image on the window or press **⌘O**. Use **⌘C** to copy a result.
- **Create QR** with **⌘2**. Enter text or select **Use scan**, then press **⌘S** to save a PNG.
- Resize the window to switch between side-by-side and stacked panels. AppKit follows the system appearance.

## Run on Windows

Download the Windows x64 ZIP, extract it and run `QRPaste.exe`. The portable build is unsigned. GitHub's automatic source archives are for building the app yourself.

### Scan an image

1. Press **Win + Shift + S** and capture a QR code with a small margin around it.
2. In **Scan QR**, press **Ctrl + V**. You can also drop an image on the window or open it with **Ctrl + O**.
3. Review the result and choose **Copy text**. Use the arrows to move between codes in the same image.

The reader accepts PNG, JPEG, BMP, GIF and WebP. It reads standard Model 2 QR codes, versions 1–40, with up to 16 results per image.

### Create an image

1. Switch to **Create QR** with **Ctrl + 2**.
2. Type or paste a message, or select **Use scan** to reuse the current result. The preview updates as you type.
3. Choose **Save PNG** or press **Ctrl + S**. The output is a 1024 × 1024 black-and-white PNG with a white margin.

**Ctrl + Tab** switches between tabs. Your draft and scan are separate and stay in memory until you clear them or close the app. Resize the window to put the preview above the text or alongside it. QR Paste follows the Windows app theme, accent color and display scaling.

See the [portable app guide](docs/portable-guide.txt) for shortcuts, limits and troubleshooting.

## Privacy

QR Paste reads the clipboard when you paste. It has no clipboard watcher, scan history, analytics or network client. It displays decoded links without opening them. Windows clipboard history and other clipboard managers can retain items you copy. Anyone with a saved QR image can read the data it contains.

## Build and test

### macOS

On an Apple silicon Mac with stable Rust and the Xcode command line tools installed, run `bash macos/build.sh` from the repository root. This runs the tests, builds the app, generates its icon, ad hoc signs the bundle and creates a disk image in `dist/`. The script leaves existing disk images untouched. Move an older image aside before rebuilding the same version.

To check startup focus on its own, run `cargo test --release --locked --test mac_focus` in a logged-in Mac desktop session. This test opens a window, checks the native focus rings and switches between Scan QR and Create QR. Other platforms skip this check.

The **macOS checks** workflow in GitHub Actions runs the full test and packaging script on Apple silicon. Start it manually from the Actions tab.

### Windows

Use a Windows x64 machine with a recent stable Rust MSVC toolchain, Visual Studio C++ Build Tools and the Windows SDK. The first build fetches the dependencies pinned in `Cargo.lock`.

```powershell
cargo build --release --locked
cargo test --release --locked
.\target\release\QRPaste.exe
```

For a formatting and lint check, run `cargo fmt --check` and `cargo clippy --locked --all-targets -- -D warnings`. You can also start **Windows checks** manually from the GitHub Actions tab.

Tests cover reference QR patterns, scan and save round trips, clipboard formats, keyboard input, window resizing and theme changes. The test suite includes the reference data. Python and ReportLab are only used if you choose to regenerate those fixtures with [make_vectors.py](tests/make_vectors.py).

## Project layout

| Path | Purpose |
| --- | --- |
| [src/main.rs](src/main.rs) | Platform entry points |
| [src/windows.rs](src/windows.rs) | Windows message loop, shortcuts and background scan jobs |
| [macos](macos) | AppKit window, clipboard, image handling and packaging |
| [src/scan.rs](src/scan.rs), [src/encode.rs](src/encode.rs) | QR detection, decoding and generation |
| [src/symbol.rs](src/symbol.rs), [src/ecc.rs](src/ecc.rs) | QR structure and error correction |
| [src/input.rs](src/input.rs), [src/create.rs](src/create.rs) | Clipboard, file input, draft and PNG export |
| [src/desktop.rs](src/desktop.rs), [src/paint.rs](src/paint.rs) | Shared layout, colors and drawing code |
| [src/ui.rs](src/ui.rs), [src/layout.rs](src/layout.rs), [src/theme.rs](src/theme.rs) | Windows controls, layout and appearance |
| [build.rs](build.rs), [assets](assets) | App icon and Windows version resources |
| [tests](tests) | Reader integration tests and reference data |

[Version history](CHANGELOG.md) · [Third-party notices](THIRD-PARTY-NOTICES.txt)
