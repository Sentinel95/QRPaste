# QR Paste

Scan a QR code from a screenshot or create one from text. QR Paste is a portable Windows 11 x64 app written in Rust. Both operations work offline.

| Scan QR | Create QR |
| --- | --- |
| [![QR Paste scanning a link in light mode](docs/images/scan.png)](docs/images/scan.png) | [![QR Paste creating a code from a multiline message in dark mode](docs/images/create.png)](docs/images/create.png) |

## Run on Windows

In **Releases**, choose the Windows x64 ZIP under **Assets**. Extract it and run `QRPaste.exe`. The portable build is unsigned. GitHub's automatic source archives are for building the app yourself.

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
| [src/main.rs](src/main.rs) | Windows message loop, shortcuts and background scan jobs |
| [src/scan.rs](src/scan.rs), [src/encode.rs](src/encode.rs) | QR detection, decoding and generation |
| [src/symbol.rs](src/symbol.rs), [src/ecc.rs](src/ecc.rs) | QR structure and error correction |
| [src/input.rs](src/input.rs), [src/create.rs](src/create.rs) | Clipboard, file input, draft and PNG export |
| [src/ui.rs](src/ui.rs), [src/layout.rs](src/layout.rs), [src/theme.rs](src/theme.rs) | Native controls, layout and Windows appearance |
| [build.rs](build.rs), [assets](assets) | App icon and Windows version resources |
| [tests](tests) | Reader integration tests and reference data |

[Version history](CHANGELOG.md) · [Third-party notices](THIRD-PARTY-NOTICES.txt)
