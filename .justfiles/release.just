# Releases on GitHub (docs/releasing.md).

set working-directory := '..'

[private]
@default:
    just --list release

# Make this computer's download in target/dist: mac or linux
[unix]
pack system=(if os() == 'macos' { 'mac' } else { 'linux' }):
    scripts/package.sh {{system}}

# Once ever: make the key Android updates are signed with, and give it to GitHub's builds
[unix]
android-key:
    #!/usr/bin/env bash
    set -euo pipefail
    umask 077
    dir="$HOME/.mpc-rs-release"
    [ ! -e "$dir/android.p12" ] || { echo "$dir/android.p12 is already there; a new key could not update installed apps."; exit 1; }
    mkdir -p "$dir"
    openssl rand -hex 24 > "$dir/android.password"
    keytool -genkeypair -keystore "$dir/android.p12" -storetype PKCS12 -alias mpc-rs -dname CN=mpc-rs \
        -keyalg RSA -keysize 4096 -validity 18250 -storepass:file "$dir/android.password"
    openssl base64 -A -in "$dir/android.p12" | gh secret set ANDROID_KEYSTORE
    tr -d '\n' < "$dir/android.password" | gh secret set ANDROID_KEYSTORE_PASSWORD
    echo "Back up $dir: without it, nobody can update the Android app without deleting it first."
