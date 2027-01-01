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
# What is handed out says nothing of the computer it was built on.
export RUSTFLAGS="--remap-path-prefix=$PWD=erle --remap-path-prefix=$HOME=build" CARGO_PROFILE_RELEASE_STRIP=true
for ONE in aarch64:arm64-v8a x86_64:x86_64; do
    cargo build --release -p erle-phone --target "${ONE%%:*}-linux-android"
    TO="apps/android/app/src/main/jniLibs/${ONE##*:}"
    mkdir -p "$TO"
    # Android unpacks, and lets an app start, only what is named as a library.
    cp "${CARGO_TARGET_DIR:-target}/${ONE%%:*}-linux-android/release/erle-phone" "$TO/liberle-phone.so"
done
# The model for typing goes in beside it. It is fetched once, and only this very file is taken.
# ERLE_TYPING is a folder with another.
TYPING="${ERLE_TYPING:-${XDG_CACHE_HOME:-$HOME/.cache}/erle/typing-2}"
if [ ! -d "$TYPING" ]; then
    mkdir -p "$(dirname "$TYPING")"
    curl -fL --retry 3 -o "$TYPING.zip" https://github.com/mmichelli/erle/releases/download/typing-2/erle-typing-2.zip
    echo "d4aea942c930e0537798ae47f2e143fd208754a1869abe6c103b6d5f1182d258  $TYPING.zip" | sha256sum -c -
    unzip -qo "$TYPING.zip" -d "$TYPING.half"
    mv "$TYPING.half" "$TYPING"
fi
mkdir -p apps/android/app/src/main/assets/typing
cp "$TYPING"/{layers.onnx,table.bin,words.json} apps/android/app/src/main/assets/typing/
# Whose the models, words and drawings are.
cp crates/tidy/NOTICE.md apps/android/app/src/main/assets/NOTICE.md; cp crates/writing/NOTICE.md apps/android/app/src/main/assets/NOTICE-words.md
