#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
tools="${BUILD_TOOLS:-$ANDROID_HOME/build-tools/35.0.0}"
jar="${ANDROID_JAR:-$ANDROID_HOME/platforms/android-35/android.jar}"
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
mkdir -p build "$out/classes" "$HOME/.android"
"$tools/aapt2" compile --dir res -o "$out/res.zip"
"$tools/aapt2" link -I "$jar" --manifest AndroidManifest.xml --java "$out" -o "$out/app.apk" "$out/res.zip"
bash native/build.sh "$out"
javac -encoding UTF-8 -source 8 -target 8 -bootclasspath "$jar:$tools/core-lambda-stubs.jar" -d "$out/classes" src/*.java "$out/app/nuvio/nativeplayer/R.java"
"$tools/d8" --lib "$jar" --min-api 24 --output "$out" $(find "$out/classes" -name '*.class')
(cd "$out" && zip -qr app.apk classes.dex lib)
"$tools/zipalign" -f 4 "$out/app.apk" "$out/aligned.apk"
key="$HOME/.android/nuvio-debug.keystore"
if [[ ! -e "$key" ]]; then
  keytool -genkeypair -keystore "$key" -alias androiddebugkey -storepass android -keypass android -keyalg RSA -keysize 2048 -validity 10000 -dname 'CN=Android Debug'
fi
apk=build/Nuvio-Native.apk
"$tools/apksigner" sign --ks "$key" --ks-pass pass:android --out "$apk" "$out/aligned.apk"
"$tools/apksigner" verify --verbose "$apk"
