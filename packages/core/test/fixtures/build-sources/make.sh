#!/bin/sh
# Regenerates the test builds in ../expo-static with the real tools, so the readers are tested
# against the formats Xcode and Gradle actually produce:
#   glimpsed.ipa      binary-plist Info.plist + compiled ja.lproj/InfoPlist.strings + Expo.plist
#   app-release.aab   protobuf AndroidManifest.xml written by aapt2 (as in a real bundle)
# Needs macOS (plutil) and the Android SDK (aapt2, android.jar).
set -eu
here="$(cd "$(dirname "$0")" && pwd)"; out="$here/../expo-static"
sdk="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
aapt2="$(ls -d "$sdk"/build-tools/*/aapt2 | tail -1)"; jar="$(ls -d "$sdk"/platforms/*/android.jar | tail -1)"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT

app="$tmp/Payload/Glimpsed.app"; mkdir -p "$app/ja.lproj"
plutil -convert binary1 -o "$app/Info.plist" "$here/Info.plist"
plutil -convert binary1 -o "$app/Expo.plist" "$here/Expo.plist"
plutil -convert binary1 -o "$app/ja.lproj/InfoPlist.strings" "$here/ja.InfoPlist.strings"
(cd "$tmp" && rm -f "$out/glimpsed.ipa" && zip -qrX "$out/glimpsed.ipa" Payload)

"$aapt2" link --proto-format -o "$tmp/proto.apk" --manifest "$here/AndroidManifest.xml" -I "$jar"
mkdir -p "$tmp/aab/base/manifest"
(cd "$tmp/aab" && unzip -q "$tmp/proto.apk" AndroidManifest.xml -d base/manifest && rm -f "$out/app-release.aab" && zip -qrX "$out/app-release.aab" base)
echo "Wrote $out/glimpsed.ipa and $out/app-release.aab"
