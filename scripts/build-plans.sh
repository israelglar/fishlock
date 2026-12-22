#!/bin/sh
# Builds several plans in order with scripts/orchestrate.sh; stops at the first one that is not finished.
# Usage: scripts/build-plans.sh <plan>...
# Launch it with scripts/build-start.sh, which gives it its own systemd unit and a watchdog.
cd "$(dirname "$0")/.." || exit 1
for plan in "$@"; do
  scripts/orchestrate.sh "$plan" 12
  if [ -f logs/stop-after-phase ]; then
    rm -f logs/stop-after-phase
    echo "build: stopped on request during $plan"
    exit 0
  fi
  if grep -Eq '^\| *[0-9]+ *\|[^|]*\| *(todo|in-progress|blocked) *\|' "docs/superpowers/progress/$plan.md"; then
    echo "build: $plan not finished; stopping"
    exit 1
  fi
done
echo "build: every plan is done"
