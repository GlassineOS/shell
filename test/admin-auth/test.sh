#!/bin/sh
# The administrator tiers of the root helpers, in a container: real accounts and hashes.
# test.sh DIR     DIR: with the built glassine-checkpass (rust/target/release)
set -eu
D=$(cd "$(dirname "$0")" && pwd)
docker run --rm -v "$D/../../rootfs":/o:ro -v "$D":/t:ro -v "$(cd "$1" && pwd)":/b:ro alpine:3.24 sh -c 'apk add -q libgcc >/dev/null 2>&1; sh /t/inner.sh'
