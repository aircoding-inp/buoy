#!/bin/sh
# Makes the .apk, not yet signed: android/build.sh <processor> <file.apk> [--release] [--near]. sign.sh signs it.
# The processors are arm64-v8a, that of phones, and x86_64, that of emulators.
# --near: one for trying out, whose plaza is the folder /data/local/tmp/shop of the device, as `buoy-dev stock` has made it; never for players.
# Needs cargo with the target, a JDK, and in the environment: ANDROID_JAR (the platform), ANDROID_TOOLS (the build-tools) and the
# compiler of the NDK as cargo's linker.
set -e
abi=$1; to=$2; shift 2; how=; near=
while [ $# -gt 0 ]; do case $1 in --release) how=--release ;; --near) near=1 ;; *) echo "what is $1?"; exit 1 ;; esac; shift; done
case $abi in arm64-v8a) target=aarch64-linux-android ;; x86_64) target=x86_64-linux-android ;; *) echo "which processor?"; exit 1 ;; esac
cd "$(dirname "$0")"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
# What is not for players says so, and a release refuses it.
name=$version$([ -z "$near" ] || echo -near)
number=$(echo "$version" | awk -F. '{ print $1 * 10000 + $2 * 100 + $3 }')
# 16 KB pages, as newer phones have.
RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384" cargo build $how $([ -z "$near" ] || echo --features near) --target $target
out=target/apk-$abi
rm -rf $out
mkdir -p $out/classes $out/dex $out/lib/$abi
cp target/$target/$([ -n "$how" ] && echo release || echo debug)/libbuoy_android.so $out/lib/$abi/
"$ANDROID_TOOLS/aapt2" compile --dir res -o $out/res.zip
"$ANDROID_TOOLS/aapt2" link $([ -n "$how" ] || echo --debug-mode) -I "$ANDROID_JAR" --manifest AndroidManifest.xml --min-sdk-version 29 --target-sdk-version 34 --version-name "$name" --version-code "$number" -o $out/bare.apk $out/res.zip
javac -nowarn -Xlint:-options -Xlint:-deprecation --release 17 -encoding utf-8 -cp "$ANDROID_JAR" -d $out/classes java/buoy/*.java
java -cp "$ANDROID_TOOLS/lib/d8.jar" com.android.tools.r8.D8 --release --min-api 29 --lib "$ANDROID_JAR" --output $out/dex $(find $out/classes -name '*.class')
# The library stays unpacked in it: Android maps it from there.
(cd $out && jar -uf0M bare.apk -C dex classes.dex lib/$abi/libbuoy_android.so)
"$ANDROID_TOOLS/zipalign" -f -P 16 4 $out/bare.apk "$to"
