#!/usr/bin/env bash
# Builds crates/phone, which the app carries and starts.  Usage: apps/android/native.sh
# Wants the Android NDK, and a Rust with the two targets below (rustup target add ...).
set -euo pipefail
cd "$(dirname "$0")/../.."
NDK="${ANDROID_NDK_HOME:-$(ls -d "${ANDROID_HOME:-$HOME/Android/Sdk}"/ndk/* | sort -V | tail -1)}"
BIN="$(echo "$NDK"/toolchains/llvm/prebuilt/*/bin)"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$BIN/aarch64-linux-android29-clang"
export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$BIN/x86_64-linux-android29-clang"
# One of the libraries is partly assembly, and wants the NDK's compiler too.
export CC_aarch64_linux_android="$BIN/aarch64-linux-android29-clang" CC_x86_64_linux_android="$BIN/x86_64-linux-android29-clang" AR_aarch64_linux_android="$BIN/llvm-ar" AR_x86_64_linux_android="$BIN/llvm-ar"
for ONE in aarch64:arm64-v8a x86_64:x86_64; do
    cargo build --release -p erle-phone --target "${ONE%%:*}-linux-android"
    TO="apps/android/app/src/main/jniLibs/${ONE##*:}"
    mkdir -p "$TO"
    # Android unpacks, and lets an app start, only what is named as a library.
    cp "${CARGO_TARGET_DIR:-target}/${ONE%%:*}-linux-android/release/erle-phone" "$TO/liberle-phone.so"
done
# The model for typing goes in beside it, if there is one here. Without it the rules still work.
TYPING="${ERLE_TYPING:-$HOME/.cache/erle/typing-1}"
if [ -d "$TYPING" ]; then
    mkdir -p apps/android/app/src/main/assets/typing
    cp "$TYPING"/{layers.onnx,table.bin,words.json} apps/android/app/src/main/assets/typing/
fi
