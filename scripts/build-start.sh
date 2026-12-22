#!/bin/sh
# Starts a build in the background, as its own systemd user unit: an Orca restart kills everything in Orca's cgroup,
# setsid or not (2026-12-19 09:37). Idle sleep is blocked while it runs, and a transient timer runs the watchdog.
# Usage: scripts/build-start.sh <plan>...
# Follow: tail -f logs/build.log.  Stop after the running phase: touch logs/stop-after-phase.
#         Stop now: systemctl --user stop fishlock-build
set -eu
cd "$(dirname "$0")/.."
[ $# -gt 0 ] || { echo "usage: scripts/build-start.sh <plan>..."; exit 2; }
if systemctl --user is-active -q fishlock-build; then echo "a build is already running"; exit 1; fi
mkdir -p logs
rm -f logs/stop-after-phase logs/build-watch.state
systemctl --user stop fishlock-build-watch.timer 2>/dev/null || true
systemd-run --user --unit=fishlock-build --collect -p WorkingDirectory="$PWD" --setenv=PATH="$PATH" \
  -p StandardOutput=append:"$PWD/logs/build.log" -p StandardError=append:"$PWD/logs/build.log" \
  systemd-inhibit --what=idle:sleep --who=fishlock-build --why="fishlock build" "$PWD/scripts/build-plans.sh" "$@"
systemd-run --user --unit=fishlock-build-watch --collect --on-active=5min --on-unit-active=5min \
  --setenv=PATH="$PATH" "$PWD/scripts/build-watch.sh"
