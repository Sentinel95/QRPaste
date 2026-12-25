QR Paste 1.2.0
Windows 11 x64  |  Native Rust application

Appearance

QR Paste follows the Windows app mode, accent color and contrast theme.
In Settings > Personalization > Colors, choose Light, Dark, or Custom.
With Custom, the default app mode controls the window. The app updates
while open and keeps your current scan. The icon stays black in both modes.
QR Paste does not change Windows settings.

Window size

QR Paste opens on the monitor under your pointer. Its starting size uses
the available space above or beside the taskbar and Windows display scaling.
Drag an edge or corner to resize, double-click the title bar to maximize
or restore, or use Windows Snap. Narrow windows stack the preview above
the result. The preview keeps its proportions, and long results wrap and
scroll. You can resize the window without having to scan the image again.

On launch the app calculates a fresh size. It does not store window positions.

Getting started

1. Extract the ZIP and open QRPaste.exe. No installation is needed.
2. Press Win + Shift + S and snip the entire QR code, including a little
   space around it. You can also copy an image from a browser or a file
   from File Explorer.
3. Switch to QR Paste and press Ctrl + V or click Paste image.
4. Review the result. Click Copy text or press Ctrl + C to copy it.
   If several codes appear in one image, use the arrow buttons to switch.

You can also drag a file onto the window or use Open image (Ctrl + O).
PNG, JPEG, BMP, GIF and WebP are supported. The first frame is used.
To start with a file you can also drop it on the executable.

Shortcuts

Ctrl + V or Shift + Insert     Paste and decode
Ctrl + O                       Choose an image
Ctrl + C                       Copy the selection or the full result
Ctrl + A                       Select all decoded text
Left / Right                   Previous or next code when outside the text box
Esc                            Clear the current result and preview

Privacy and behavior

All decoding runs locally. QR Paste has no clipboard listener, scan history,
global hotkeys, startup entry or network client. It does not open links, join
Wi-Fi networks, submit payments or act on any decoded content. It displays
the data encoded in the QR code. Some non-text data is shown in hexadecimal.

The app only requests clipboard input when you paste. Copy text replaces
the clipboard contents. Windows and other clipboard managers may keep their
own copies. Clear does not erase those copies. Closing the app discards its
current scan. It can run alongside Private Clipboard without changing Win + V.

If a code doesn't scan

Use a sharp, straight-on screenshot. Keep all three large corner squares
and the surrounding margin. Crop away unrelated graphics. For a dense code,
zoom in before taking the snip. Heavy blur, glare, extreme perspective,
damaged corners and decorative codes may prevent recognition.

The reader targets standard Model 2 QR codes, versions 1 through 40.
Micro QR, barcodes, Data Matrix and ordinary printed text are outside its scope.
Each scan is limited to 16 results. Files may be up to 128 MiB, 16,384 pixels
per side and 32 megapixels. Very large files can hit decoder memory limits.

Source and verification

The source folder contains the Rust project, locked dependencies, build script
and tests. To rebuild on Windows x64, use a recent stable Rust MSVC toolchain
(tested on 1.101.0), Visual Studio C++ Build Tools and the Windows SDK. From
the source folder run these commands.

    cargo build --locked --release
    cargo test --locked --release

The release executable is in target\release. The build statically links the
MSVC runtime. The first build needs access to the crates in Cargo.lock.
No Python installation is needed to run the program or its tests. The optional
fixture regeneration script uses ReportLab. The UI tests use an in-memory
clipboard to preserve the user's clipboard.

The included third-party notices cover the Rust dependencies. This portable
build is unsigned.
