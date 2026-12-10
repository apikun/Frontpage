#!/usr/bin/env bash
# Build KompoZer for Android APK without Gradle.
# Pipeline: cargo (cdylib) -> aapt2 (manifest+res) -> zip (native lib)
#           -> zipalign -> apksigner
set -euo pipefail

ROOT=/home/z/my-project/kompozer-mobile
SDK=/home/z/my-project/android-sdk
BT=$SDK/build-tools-34
JAVAC=$SDK/jdk/bin/javac
KEYTOOL=$SDK/jdk/bin/keytool
PLATFORM=$SDK/android-34-ext11/android.jar
OUT=/tmp/kzrsbuild
APK=$ROOT/KompoZer-Android.apk
ABI=arm64-v8a

echo "-- cargo build ($ABI)"
( cd "$ROOT" && PATH=/home/z/.cargo/bin:$PATH cargo build --release --lib --target aarch64-linux-android )
SO=$ROOT/target/aarch64-linux-android/release/libkompozer.so
test -f "$SO" || { echo "missing $SO"; exit 1; }

rm -rf "$OUT"; mkdir -p "$OUT/lib/$ABI"

echo "-- aapt2 compile+link"
"$BT/aapt2" compile --dir "$ROOT/res" -o "$OUT/res.zip"
"$BT/aapt2" link -o "$OUT/base.apk" -I "$PLATFORM" \
  --manifest "$ROOT/AndroidManifest.xml" \
  -R "$OUT/res.zip" \
  --min-sdk-version 24 --target-sdk-version 34 \
  --auto-add-overlay

echo "-- package native lib"
cp "$OUT/base.apk" "$OUT/unsigned.apk"
cp "$SO" "$OUT/lib/$ABI/libkompozer.so"
( cd "$OUT" && zip -q -u "$OUT/unsigned.apk" "lib/$ABI/libkompozer.so" )

echo "-- zipalign + sign"
"$BT/zipalign" -f 4 "$OUT/unsigned.apk" "$OUT/aligned.apk"
if [ ! -f "$ROOT/debug.keystore" ]; then
  "$KEYTOOL" -genkeypair -v -keystore "$ROOT/debug.keystore" \
    -storepass android -alias androiddebugkey -keypass android \
    -keyalg RSA -keysize 2048 -validity 10000 \
    -dname "CN=KompoZer Debug,O=KompoZer,C=US" >/dev/null 2>&1
fi
"$BT/apksigner" sign --ks "$ROOT/debug.keystore" --ks-pass pass:android \
  --key-pass pass:android --out "$APK" "$OUT/aligned.apk"

"$BT/apksigner" verify --print-certs "$APK" | head -4
echo "-- OK: $APK ($(du -h "$APK" | cut -f1))"
