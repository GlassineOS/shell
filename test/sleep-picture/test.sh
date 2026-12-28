#!/bin/sh
# Host test of glassine-sleep-picture (spec 032, SC-002) in an Alpine container (BusyBox,
# as on the device): a stand-in shell (its socket and its answer). The hook against the
# real shell: test/shell/sleep.sh.
set -eu
R=$(cd "$(dirname "$0")/../.." && pwd)
docker run --rm -v "$R":/r:ro alpine:3.24 sh -c 'apk add --no-cache python3 >/dev/null && sh /r/test/sleep-picture/run.sh'
