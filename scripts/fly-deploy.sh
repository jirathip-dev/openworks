#!/bin/sh
set -eu
app=$1
: "${FLY_API_TOKEN:?the deploy step sets FLY_API_TOKEN to its own app token}"
label=$(git rev-parse --short=12 HEAD)
fly deploy . --config "fly/$app.toml" --app "$app" --dockerfile Dockerfile --remote-only --ha=false --image-label "$label"
old=$(fly machine list --app "$app" --json | python3 -I -c '
import json, sys
print(" ".join(m["id"] for m in json.load(sys.stdin) or [] if m.get("name") == "nightly-reset"))
')
for id in $old; do
  fly machine destroy "$id" --app "$app" --force
done
fly machine run "registry.fly.io/$app:$label" openworks-server demo-reset \
  --app "$app" --name nightly-reset --schedule daily --region sin
echo "deploy: $app at $label, nightly reset scheduled"
