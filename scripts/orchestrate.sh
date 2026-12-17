#!/bin/sh
# Runs headless Claude orchestrators over one plan, one phase per run, until the
# plan is done, blocked, or the run limit is hit.
# Usage: scripts/orchestrate.sh <plan> [max-runs]
#   <plan> is a folder name under docs/superpowers/plans/, e.g. 2026-10-23-store
set -eu
plan=$1
max=${2:-12}
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
mkdir -p logs docs/superpowers/progress
progress="docs/superpowers/progress/$plan.md"

i=1
while [ "$i" -le "$max" ]; do
  if [ -f "$progress" ] && ! grep -Eq '\| (todo|in-progress) \|' "$progress"; then
    echo "orchestrate: $plan has no todo/in-progress phases left"
    break
  fi
  if grep -q '| blocked |' "$progress"; then
    echo "orchestrate: $plan is blocked; see the progress file"
    break
  fi
  log="logs/$plan-$(date +%Y%m%d-%H%M%S).jsonl"
  echo "orchestrate: run $i of $max → $log"
  before=$(git rev-parse HEAD)
  claude -p "$(sed "s|{{PLAN}}|$plan|g" scripts/orchestrator-prompt.md)" \
    --model "${MODEL:-opus}" --permission-mode bypassPermissions --output-format stream-json --verbose > "$log" 2>&1 || true
  after=$(git rev-parse HEAD)
  # A usage/session limit ends the run early: wait for the reset and retry the same run number.
  result=$(grep '"type":"result"' "$log" | tail -n 1 || true)
  if printf '%s' "$result" | grep -Eqi 'hit your (session|usage|weekly) limit|usage limit|rate.?limit'; then
    waits=$(( ${waits:-0} + 1 ))
    if [ "$waits" -gt 24 ]; then echo "orchestrate: still limited after 24 waits; stopping"; break; fi
    echo "orchestrate: usage limit ($(printf '%s' "$result" | jq -r '.result // empty' 2>/dev/null)); sleeping 20 min (wait $waits)"
    sleep 1200
    continue
  fi
  if [ "$before" = "$after" ]; then
    echo "orchestrate: run $i made no commit; stopping so a human can look ($log)"
    break
  fi
  i=$((i + 1))
done
echo "orchestrate: finished $plan after $((i - 1)) run(s)"
