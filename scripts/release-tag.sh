#!/bin/sh
set -eu
version=$(python3 .gatekeeper/surface.py version)
tag="v$version"
sha=$(git rev-parse HEAD)
at=$(git rev-parse -q --verify "refs/tags/$tag^{commit}" || true)
if [ -z "$at" ]; then
  git tag -a "$tag" -m "openworks $tag" "$sha"
  echo "release: tagged $tag at $sha"
elif git merge-base --is-ancestor "$at" "$sha"; then
  echo "release: $tag is at $at already: no new tag"
else
  echo "release: $tag is at $at, not on the history of $sha" >&2
  exit 1
fi
