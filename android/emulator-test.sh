#!/usr/bin/env bash
# Runs inside the CI emulator: installs the APK, drives the app with real input events
# and saves screenshots plus the log. Fails if the app is not alive at the end.
set -uo pipefail
APP=de.marlon.leonidamap.rustb
mkdir -p emulator
shot() { sleep "${2:-3}"; adb exec-out screencap -p > "emulator/$1.png"; }

adb install -r LeonidaRustB.apk
adb logcat -c
adb shell am start -W -n $APP/android.app.NativeActivity
shot 01-start 10
adb shell input tap 356 2159            # dock: filters
shot 02-filters
adb shell input keyevent BACK
adb shell input swipe 700 1300 300 900 250   # pan
shot 03-panned
adb shell input tap 540 1100; adb shell input tap 540 1100   # double tap: zoom in
shot 04-zoomed
adb shell input draganddrop 540 1000 540 740 1500   # hold, slide up to the first kind, release
shot 05-marker-dropped
adb shell am force-stop $APP
adb shell am start -W -n $APP/android.app.NativeActivity
shot 06-after-restart 8
adb shell dumpsys gfxinfo $APP > emulator/gfxinfo.txt 2>&1
adb logcat -d > emulator/logcat-full.txt
grep -E "LeonidaB|$APP|DEBUG|libc|AndroidRuntime" emulator/logcat-full.txt > emulator/logcat.txt
adb shell run-as $APP cat files/leonida.txt > emulator/userdata.txt 2>&1 || true
adb shell pidof $APP || { echo "app is not running"; tail -50 emulator/logcat.txt; exit 1; }
