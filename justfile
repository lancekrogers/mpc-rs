#!/usr/bin/env just --justfile
# mpc-rs: pad sampler with a touch interface. Run `just` for the recipes.

set dotenv-load := false

[doc('Checks: fmt, clippy, core without devices')]
mod check '.justfiles/check.just'

import '.justfiles/dev.just'
import '.justfiles/chop.just'

[private]
@default:
    just --list --unsorted
