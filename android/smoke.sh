#!/bin/sh
# Starts the app on the connected device, taps through the main screens and fails if it died.
set -eu
app=de.marlon.leonidamap.rust
adb install -r "$1"
adb logcat -c
adb shell am start -W -n $app/android.app.NativeActivity
shot() {
    sleep "$1"
    adb shell pidof $app >/dev/null || { adb logcat -d >logcat.txt; echo "app died before $2" >&2; exit 1; }
    adb exec-out screencap -p >"shot-$2.png"
}
size=$(adb shell wm size | sed 's/.*: //')
width=${size%x*} height=${size#*x}
shot 25 1-start
adb shell input tap $((width * 92 / 100)) $((height * 8 / 100)) # menu button
shot 5 2-menu
adb shell input keyevent BACK
adb shell input tap $((width / 2)) $((height / 2)) # a cluster or the open map
shot 5 3-tap
adb shell input tap $((width * 30 / 100)) $((height * 8 / 100)) # search field
adb shell input text hotel
shot 5 4-search
adb logcat -d >logcat.txt
! grep -E "panicked|FATAL EXCEPTION|Fatal signal" logcat.txt
