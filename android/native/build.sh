#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")"
bin="${ANDROID_NDK_HOME:?Set ANDROID_NDK_HOME}/toolchains/llvm/prebuilt/linux-x86_64/bin"
for spec in aarch64-linux-android:arm64-v8a armv7-linux-androideabi:armeabi-v7a x86_64-linux-android:x86_64 i686-linux-android:x86; do
    target=${spec%:*}
    abi=${spec#*:}
    linker="$bin/${target/armv7-/armv7a-}24-clang"
    key=${target^^}
    export "CARGO_TARGET_${key//-/_}_LINKER=$linker"
    cargo rustc --locked --release --target "$target" -- -C link-arg=-Wl,-z,max-page-size=16384
    mkdir -p "$1/lib/$abi"
    cp "target/$target/release/libnuvio_android.so" "$1/lib/$abi/"
done
