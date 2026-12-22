#!/bin/sh
# Runs headless Claude orchestrators over one plan, one phase per run, until the
# plan is done, blocked, asked to stop, or the run limit is hit.
# Usage: scripts/orchestrate.sh <plan> [max-runs]
#   <plan> is a folder name under docs/superpowers/plans/
# Stop cleanly after the running phase: touch logs/stop-after-phase
set -eu
plan=$1
max=${2:-12}
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
mkdir -p logs docs/superpowers/progress
progress="docs/superpowers/progress/$plan.md"
[ -f "$progress" ] || { echo "orchestrate: no progress file $progress"; exit 1; }

i=1
waits=0
nets=0
while [ "$i" -le "$max" ]; do
  if [ -f logs/stop-after-phase ]; then
    echo "orchestrate: stop requested; not starting another phase"
    break
  fi
  if grep -Eq '^\| *[0-9]+ *\|[^|]*\| *blocked *\|' "$progress"; then
    echo "orchestrate: $plan is blocked; see the progress file"
    break
  fi
  next=$(grep -E '^\| *[0-9]+ *\|[^|]*\| *(todo|in-progress) *\|' "$progress" | head -n 1 || true)
  if [ -z "$next" ]; then
    echo "orchestrate: $plan has no todo/in-progress phases left"
    break
  fi
  # Token policy (2026-12-22): the orchestrator only dispatches and keeps books, so sonnet at medium effort. As opus it
  # was most of a phase's cost ($35.6 of $38.8 in residents 01). Judgement happens in the opus subagents the prompt
  # names. A row whose notes say "orchestrator opus" (spec phases) runs on opus.
  model=${MODEL:-sonnet}
  case "$next" in *"orchestrator opus"*) model=opus ;; esac
  log="logs/$plan-$(date +%Y%m%d-%H%M%S).jsonl"
  echo "orchestrate: run $i of $max ($model) → $log"
  before=$(git rev-parse HEAD)
  # No MCP servers: a build needs none, and their tools cost tokens in every agent.
  claude -p "$(sed "s|{{PLAN}}|$plan|g" scripts/orchestrator-prompt.md)" \
    --model "$model" --effort "${EFFORT:-medium}" --strict-mcp-config --permission-mode bypassPermissions \
    --output-format stream-json --verbose > "$log" 2>&1 || true
  after=$(git rev-parse HEAD)
  result=$(grep '"type":"result"' "$log" | tail -n 1 || true)
  if ! printf '%s' "$result" | grep -q '"is_error":false'; then
    # A usage/session limit: wait for the reset and retry the same run number.
    if tail -n 3 "$log" | grep -Eqi 'hit your (session|usage|weekly) limit|usage limit|rate.?limit'; then
      waits=$((waits + 1))
      if [ "$waits" -gt 24 ]; then echo "orchestrate: still limited after 24 waits; stopping"; break; fi
      echo "orchestrate: usage limit; sleeping 20 min (wait $waits)"
      sleep 1200
      continue
    fi
    # A network or API outage is not "no progress": wait 5 min and retry.
    if tail -n 3 "$log" | grep -Eqi '"api_error":"(connection_failed|overloaded|server_error|timeout)"|EAI_AGAIN|ECONNRESET|ETIMEDOUT|overloaded_error|Can.t reach the API'; then
      nets=$((nets + 1))
      if [ "$nets" -gt 36 ]; then echo "orchestrate: API unreachable for 3 h; stopping"; break; fi
      echo "orchestrate: API unreachable; retrying in 5 min (try $nets)"
      sleep 300
      continue
    fi
  fi
  waits=0
  nets=0
  cost=$(printf '%s' "$result" | jq -r '.total_cost_usd // empty | . * 100 | round / 100' 2>/dev/null || true)
  echo "orchestrate: run $i ended (cost \$${cost:-unknown})"
  if [ "$before" = "$after" ]; then
    echo "orchestrate: run $i made no commit; stopping so a human can look ($log)"
    break
  fi
  i=$((i + 1))
done
echo "orchestrate: finished $plan after $((i - 1)) run(s)"
