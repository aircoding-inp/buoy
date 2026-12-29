#!/bin/sh
# Tries on a phone or an emulator that the overlay leaves no window behind: android/try.sh <adb device> <processor> <keystore> [more for apksigner].
# The program must be there, built just now for this processor by build.sh and signed with the same key; it is ended. Nothing else is needed, no game either.
# Needs adb, and what build.sh needs.
set -e
device=$1; abi=$2; key=$3; shift 3
at=target/try
mkdir -p "$(dirname "$0")/$at"
from=$(cd "$(dirname "$0")" && pwd); key=$(cd "$(dirname "$key")" && pwd)/$(basename "$key"); cd "$from"
rm -rf $at; mkdir -p $at/classes $at/dex
"$ANDROID_TOOLS/aapt2" link -I "$ANDROID_JAR" --manifest try/AndroidManifest.xml --min-sdk-version 29 --target-sdk-version 34 -o $at/bare.apk
javac -nowarn --release 17 -encoding utf-8 -cp "$ANDROID_JAR$(java -XshowSettings:properties -version 2>&1 | sed -n 's/.*path.separator = //p' | tr -d '\r')target/apk-$abi/classes" -d $at/classes try/*.java
java -cp "$ANDROID_TOOLS/lib/d8.jar" com.android.tools.r8.D8 --release --min-api 29 --lib "$ANDROID_JAR" --classpath target/apk-$abi/classes --output $at/dex $(find $at/classes -name '*.class')
(cd $at && jar -uf0M bare.apk -C dex classes.dex)
"$ANDROID_TOOLS/zipalign" -f 4 $at/bare.apk $at/even.apk
sh sign.sh $at/even.apk $at/try.apk "$key" "$@" > /dev/null
adb -s "$device" install -r $at/try.apk > /dev/null
adb -s "$device" shell appops set io.github.aircoding_inp.buoy SYSTEM_ALERT_WINDOW allow
said=$(adb -s "$device" shell am instrument -w io.github.aircoding_inp.buoy.try_/buoy.Windows)
adb -s "$device" uninstall io.github.aircoding_inp.buoy.try_ > /dev/null
echo "$said"
[ "$(echo "$said" | tr -d '\r')" = ok ]
