#!/usr/bin/env bash
# Builds LeonidaRustB.apk without Gradle: cargo for the code, aapt2 for manifest and
# resources, zip for the native libraries, then zipalign and apksigner.
# Needs ANDROID_HOME (build-tools, a platform, an NDK) and the Rust Android targets.
set -euo pipefail
cd "$(dirname "$0")/.."

SDK=${ANDROID_HOME:?set ANDROID_HOME to the Android SDK}
NDK=${ANDROID_NDK_HOME:-$(ls -d "$SDK"/ndk/* | sort -V | tail -1)}
TOOLS=$(ls -d "$SDK"/build-tools/* | sort -V | tail -1)
PLATFORM=$(ls -d "$SDK"/platforms/android-* | sort -V | tail -1)/android.jar
CLANG=$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin
MIN_SDK=26
TARGET_DIR=${CARGO_TARGET_DIR:-target}
OUT=$TARGET_DIR/apk
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' app/Cargo.toml)

cargo run -p bake

rm -rf "$OUT" && mkdir -p "$OUT/assets"
cp baked/map.bin "$OUT/assets/"
for target in aarch64-linux-android:arm64-v8a x86_64-linux-android:x86_64; do
    triple=${target%%:*} abi=${target##*:}
    env_triple=$(echo "$triple" | tr 'a-z-' 'A-Z_')
    # 16 KiB alignment so the library also loads on devices with 16 KiB pages.
    env "CARGO_TARGET_${env_triple}_LINKER=$CLANG/${triple}${MIN_SDK}-clang" \
        "CARGO_TARGET_${env_triple}_RUSTFLAGS=-C link-arg=-Wl,-z,max-page-size=16384" \
        cargo build --release -p leonida --lib --target "$triple"
    mkdir -p "$OUT/lib/$abi"
    cp "$TARGET_DIR/$triple/release/libleonida.so" "$OUT/lib/$abi/"
done

"$TOOLS/aapt2" compile --dir android/res -o "$OUT/res.zip"
"$TOOLS/aapt2" link -o "$OUT/unaligned.apk" --manifest android/AndroidManifest.xml -I "$PLATFORM" -A "$OUT/assets" \
    --min-sdk-version $MIN_SDK --target-sdk-version 34 \
    --version-code "${VERSION_CODE:-1}" --version-name "$VERSION" "$OUT/res.zip"
(cd "$OUT" && zip -q -r -9 unaligned.apk lib)
"$TOOLS/zipalign" -f 4 "$OUT/unaligned.apk" "$OUT/aligned.apk"
"$TOOLS/apksigner" sign --ks android/leonida.jks --ks-pass pass:leonida --ks-key-alias leonida --key-pass pass:leonida \
    --out LeonidaRustB.apk "$OUT/aligned.apk"
"$TOOLS/apksigner" verify --verbose LeonidaRustB.apk | head -4
ls -l LeonidaRustB.apk
