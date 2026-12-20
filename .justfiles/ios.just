# The iPad app (docs/ipad.md): mpc-mobile inside an Xcode project made by xcodegen.

set working-directory := '..'

app := 'crates/mpc-mobile/ios'
products := 'target/xcode/Build/Products'
bundle := 'org.example.mpc-rs'

# Lint the iPad app for the device and the simulator
check:
    cargo clippy -p mpc-mobile --target aarch64-apple-ios -- -D warnings
    cargo clippy -p mpc-mobile --target aarch64-apple-ios-sim -- -D warnings

# Write the Xcode project from project.yml (needs xcodegen)
project:
    xcodegen generate --quiet --spec {{app}}/project.yml

# Build for the simulator, without signing
sim-build: project
    xcodebuild -project {{app}}/mpc-rs.xcodeproj -scheme mpc-rs -sdk iphonesimulator \
        -configuration Debug -derivedDataPath target/xcode -quiet CODE_SIGNING_ALLOWED=NO build

# Build, install and start in a simulator (name or udid; default: the booted one, else the first iPad)
sim-run device="": sim-build
    #!/usr/bin/env bash
    set -euo pipefail
    want={{quote(device)}}
    list="$(xcrun simctl list devices available)"
    if [[ "$want" =~ ^[0-9A-F-]{36}$ ]]; then
        udid="$want"
    elif [ -n "$want" ]; then
        udid="$(grep -F "    $want (" <<< "$list" | head -1 | grep -oE '[0-9A-F-]{36}' || true)"
    else
        udid="$(grep -F '(Booted)' <<< "$list" | grep -m1 -oE '[0-9A-F-]{36}' || true)"
        [ -n "$udid" ] || udid="$(grep -F '    iPad' <<< "$list" | head -1 | grep -oE '[0-9A-F-]{36}' || true)"
    fi
    [ -n "$udid" ] || { echo "sim-run: no simulator named '$want' (xcrun simctl list devices available)"; exit 1; }
    xcrun simctl bootstatus "$udid" -b > /dev/null
    xcrun simctl install "$udid" {{products}}/Debug-iphonesimulator/mpc-rs.app
    xcrun simctl launch --terminate-running-process "$udid" {{bundle}}
    echo "log: xcrun simctl spawn $udid log stream --predicate 'process == \"mpc-rs\"'"
    echo "see: open -a Simulator"

# Screenshot of a simulator (default: the booted one)
sim-shot file device="booted":
    xcrun simctl io {{quote(device)}} screenshot {{quote(file)}}

# Build signed and run on an iPad: MPC_IOS_TEAM=<team id> MPC_IOS_BUNDLE=<your bundle id>, device from `xcrun devicectl list devices`
device-run device: project
    #!/usr/bin/env bash
    set -euo pipefail
    : "${MPC_IOS_TEAM:?set MPC_IOS_TEAM to your Apple team id (docs/ipad.md)}"
    : "${MPC_IOS_BUNDLE:?set MPC_IOS_BUNDLE to a bundle id of your own (docs/ipad.md)}"
    xcodebuild -project {{app}}/mpc-rs.xcodeproj -scheme mpc-rs -destination 'generic/platform=iOS' \
        -configuration Release -derivedDataPath target/xcode -quiet -allowProvisioningUpdates \
        DEVELOPMENT_TEAM="$MPC_IOS_TEAM" PRODUCT_BUNDLE_IDENTIFIER="$MPC_IOS_BUNDLE" build
    xcrun devicectl device install app --device {{quote(device)}} {{products}}/Release-iphoneos/mpc-rs.app
    xcrun devicectl device process launch --device {{quote(device)}} --terminate-existing "$MPC_IOS_BUNDLE"

# Build for a device without signing, to check that it links
device-build: project
    xcodebuild -project {{app}}/mpc-rs.xcodeproj -scheme mpc-rs -sdk iphoneos -configuration Release \
        -derivedDataPath target/xcode -quiet CODE_SIGNING_ALLOWED=NO build
