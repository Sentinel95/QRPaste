#!/bin/bash
# Run with bash macos/build.sh on an Apple silicon Mac with Rust and Xcode tools.
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=12.0
target=aarch64-apple-darwin
export CARGO_TARGET_DIR="$PWD/target"
cargo test --release --locked
cargo build --release --locked --target "$target"
mkdir -p dist
stage=$(mktemp -d "$PWD/target/qr-paste.XXXXXXXX")
app="$stage/QR Paste.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
install -m 755 "$CARGO_TARGET_DIR/$target/release/QRPaste" "$app/Contents/MacOS/QRPaste"
cp macos/Info.plist "$app/Contents/"
cp THIRD-PARTY-NOTICES.txt "$app/Contents/Resources/"
cp "macos/Read Me.txt" "$stage/"
cargo run --release --locked --example icns -- "$app/Contents/Resources/QRPaste.icns"
ln -s /Applications "$stage/Applications"
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - --timestamp=none "$app"
codesign --verify --deep --strict --verbose=2 "$app"
version=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Contents/Info.plist")
dmg="$PWD/dist/QRPaste-v$version-macOS-arm64.dmg"
hdiutil create -volname "QR Paste" -format UDZO -fs HFS+ -srcfolder "$stage" "$dmg"
hdiutil verify "$dmg"
shasum -a 256 "$dmg"
