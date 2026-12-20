# Installing mpc-rs on a device of your own.

set working-directory := '..'

[private]
@default:
    just --list install

# Build mpc-rs and put it on your iPad, with your own Apple account (docs/ipad.md); name the iPad if you have several
[positional-arguments]
ipad *args:
    @python3 crates/mpc-mobile/ios/install.py "$@"
