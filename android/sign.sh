#!/bin/sh
# Signs what build.sh has made: android/sign.sh <file.apk> <signed.apk> <keystore> [more for apksigner]. It asks for the password of
# the keystore; that of the release key is typed by its owner and stands in no file. Shows at the end whose signature it is.
set -e
from=$1; to=$2; key=$3; shift 3
java -jar "$ANDROID_TOOLS/lib/apksigner.jar" sign --ks "$key" "$@" --out "$to" "$from"
rm -f "$to.idsig"
java -jar "$ANDROID_TOOLS/lib/apksigner.jar" verify --print-certs "$to" | grep SHA-256
