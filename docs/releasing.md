# Making a release

GitHub builds every download (`.github/workflows/release.yml`) when a version tag is pushed, and
puts them in a draft release. Nobody sees it until you publish it.

1. Set `version` in `Cargo.toml`, run `just check all`, and merge that. The tag has to match it.
2. From an up to date `main`:

   ```sh
   git tag v0.1.0
   git push origin v0.1.0
   ```
3. When the workflow is done, read the draft on the Releases page, say what is new above the
   table, and publish it as the latest release. `just install mac`, `windows`, `linux` and
   `android` download the latest one.

Pull requests that touch the packaging build the same files, install them on macOS, Linux and
Windows, and release nothing.

## The Android key

Android updates an app only if the new one is signed with the same key. `just release android-key`
makes that key once, in `~/.mpc-rs-release`, and stores a copy in the repository's Actions
secrets (`ANDROID_KEYSTORE`, `ANDROID_KEYSTORE_PASSWORD`). Back that folder up and never commit
it: if it is lost, everyone has to delete the app, and its projects, to get a newer one.

## What is not signed

The Mac app has no Apple Developer ID and the Windows one no certificate, so both systems warn
about a copy downloaded in a browser. `just install` avoids that. The iPad app cannot be
downloaded at all without Apple's TestFlight or App Store.

[Back to the README](../README.md)
