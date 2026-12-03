#!/bin/sh
# SPDX-License-Identifier: GPL-2.0-or-later
# Builds a judge model for glassine-predict rerank from the pinned sources in LANG.sources:
#   tools/judge-model/build.sh LANG [OUTDIR]
# Downloads go to .cache/predict (shared with the base models, checked against their sha256),
# the corpus is extracted and the model built in an Alpine container (Docker), the result is
# OUTDIR/LANG.gjm (default judge-models/) with LANG.gjm.license beside it. The sentences listed
# in holdout.sha256 (and in $JUDGE_HOLDOUT, when set) are not trained on. The same sources give the same bytes.
set -eu
lang=${1:?usage: build.sh LANG [OUTDIR]}
T=$(cd "$(dirname "$0")" && pwd)
R=$(cd "$T/../.." && pwd)
out=${2:-$R/judge-models}
src=$T/$lang.sources
[ -f "$src" ] || { echo "no $src" >&2; exit 1; }
cache=$R/.cache/predict
mkdir -p "$cache" "$out"
out=$(cd "$out" && pwd)

contributors() {
	printf 'Tatoeba contributors whose %s sentences were counted (user name, sentences), by name:\n' "$1"
	grep -v '^$' | LC_ALL=C sort | uniq -c | awk '{ n = $1; sub(/^ *[0-9]+ /, ""); print $0 "\t" n }' | LC_ALL=C sort -f -t "$(printf '\t')" -k1,1
}

rm -f "$cache/$lang.judge-extract.new"
opts=$(sed -n 's/^options //p' "$src")
corpora=
while read -r kind what file sum url args; do
	[ "$kind" = source ] || continue
	if ! echo "$sum  $cache/$file" | sha256sum -c - >/dev/null 2>&1; then
		echo "fetching $file"
		timeout 1800 curl -fsSL --retry 3 -o "$cache/$file.part" "$url"
		echo "$sum  $cache/$file.part" | sha256sum -c - >/dev/null ||
			{ echo "$file: checksum differs from $lang.sources (upstream changed?)" >&2; rm -f "$cache/$file.part"; exit 1; }
		mv "$cache/$file.part" "$cache/$file"
	fi
	echo "$what /c/$file /c/$lang-judge-$file.txt $args" >> "$cache/$lang.judge-extract.new"
	corpora="$corpora /c/$lang-judge-$file.txt"
done < "$src"
mv "$cache/$lang.judge-extract.new" "$cache/$lang.judge-extract"

img=$(timeout 900 docker build -q -t glassine-predict-model "$T/../predict-model")
# JUDGE_HOLDOUT: one more file of hashes (a local test's private texts), never in the repository
# shellcheck disable=SC2086
timeout 3600 docker run --rm --user "$(id -u):$(id -g)" -v "$cache":/c -v "$T":/t:ro -v "$T/../predict-model":/p:ro \
	-v "$out":/o -v "${JUDGE_HOLDOUT:-/dev/null}":/h:ro "$img" sh -euc '
	while read -r what in txt args; do python3 -I /p/extract.py "$what" "$in" "$txt" $args; done < /c/'"$lang"'.judge-extract
	python3 -I /t/build.py '"$opts"' -x /t/holdout.sha256 -x /h '"$lang"' /o/'"$lang"'.gjm '"$corpora"
sed -n 's/^licence //p' "$src" > "$out/$lang.gjm.license"
# the contributors of the sentences counted: user name and number of sentences, by name
for u in "$cache/$lang"-judge-*.txt.users; do cat "$u"; done | contributors "$lang" > "$out/$lang.gjm.contributors"
sha256sum "$out/$lang.gjm"
