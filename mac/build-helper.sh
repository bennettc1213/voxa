#!/bin/sh
set -eu
cd "$(dirname "$0")"
mkdir -p bin build
for a in arm64 x86_64; do
  xcrun swiftc -O -swift-version 5 -target "$a-apple-macos13" -o "build/voxa-helper-$a" voxa-helper.swift \
    -Xlinker -sectcreate -Xlinker __TEXT -Xlinker __info_plist -Xlinker helper-Info.plist
done
lipo -create -output bin/voxa-helper build/voxa-helper-arm64 build/voxa-helper-x86_64
codesign --force --sign - --identifier app.voxa.helper bin/voxa-helper
echo "built mac/bin/voxa-helper"
