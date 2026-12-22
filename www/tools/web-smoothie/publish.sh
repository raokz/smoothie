#!/bin/sh
set -e
W=$(cd "$(dirname "$0")" && pwd)
TRY=${TRY:-$W/../../packages/web/public/try}
REPO=${REPO:-raokz/smoothie}
TAG=web-demo
ASSET=try.tar.zst

test -f "$TRY/index.html" || { echo "$TRY is empty: run package.sh first" >&2; exit 1; }

dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
tar -C "$TRY" -cf - . | zstd -19 -T0 -q -o "$dir/$ASSET"

gh release view "$TAG" --repo "$REPO" >/dev/null 2>&1 ||
	gh release create "$TAG" --repo "$REPO" --prerelease --title "Website demo" \
		--notes "The files of raokz.github.io/smoothie/try, built by www/tools/web-smoothie. The website's deploy downloads them."
gh release upload "$TAG" "$dir/$ASSET" --repo "$REPO" --clobber

du -h "$dir/$ASSET"
