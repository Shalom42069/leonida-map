#!/bin/sh
# Packs the signed APK without Gradle: ./android/build.sh <version code> <out.apk> <abi>...
# Needs ANDROID_HOME, ANDROID_NDK_HOME, the Rust targets and the assets (`cargo run -p prep`).
set -eu
code=$1 out=$2
shift 2
here=$(dirname "$0")
tools=$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)
platform=$(ls -d "$ANDROID_HOME"/platforms/android-* | sort -V | tail -1)
clang=$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
work=$(mktemp -d)

for abi; do
    case $abi in
        arm64-v8a) triple=aarch64-linux-android ;;
        x86_64) triple=x86_64-linux-android ;;
        *) echo "unknown ABI $abi" >&2; exit 1 ;;
    esac
    name=$(echo "$triple" | tr - _)
    env "CARGO_TARGET_$(echo "$name" | tr a-z A-Z)_LINKER=$clang/${triple}26-clang" \
        "CC_$name=$clang/${triple}26-clang" "AR_$name=$clang/llvm-ar" \
        cargo build --release --lib --target "$triple"
    mkdir -p "$work/lib/$abi"
    cp "${CARGO_TARGET_DIR:-target}/$triple/release/libleonida.so" "$work/lib/$abi/"
done

"$tools/aapt2" compile --dir "$here/res" -o "$work/res.zip"
"$tools/aapt2" link -o "$work/unaligned.apk" --manifest "$here/AndroidManifest.xml" -I "$platform/android.jar" \
    -A assets --version-code "$code" --version-name "$version" --min-sdk-version 26 --target-sdk-version 35 \
    "$work/res.zip"
(cd "$work" && zip -qr unaligned.apk lib)
"$tools/zipalign" -f 4 "$work/unaligned.apk" "$out"
"$tools/apksigner" sign --ks "$here/leonida.jks" --ks-pass pass:leonida --key-pass pass:leonida "$out"
rm -r "$work"
