#!/bin/sh
# Watchdog for the fishlock-build unit, run every 5 min by the transient timer scripts/build-start.sh makes.
# Tells Israel once per problem: the build stopped early, or it runs but wrote no log for 45 min.
# A laptop notification plus a phone alarm, only 08:00-21:59; a problem at night is told in the morning.
# A normal end gets only the notification. After the build ends the watchdog stops its own timer.
cd "$(dirname "$0")/.." || exit 1
state=logs/build-watch.state
hour=$(date +%-H)

tell() { # key text alarm|quiet
  [ "$(cat "$state" 2>/dev/null)" = "$1" ] && return 0
  notify-send "fishlock build" "$2" 2>/dev/null || true
  if [ "$3" = alarm ]; then
    REMIND_ID="fishlock-build-$(date +%s)" "$HOME/bin/remind" --alarm +1m "fishlock: $2" || echo "watch: remind failed"
  fi
  echo "$1" > "$state"
}

if [ "$hour" -lt 8 ] || [ "$hour" -ge 22 ]; then exit 0; fi

if systemctl --user is-active -q fishlock-build; then
  # A usage-limit or outage wait writes to build.log every 5-20 min, so it does not look like a stall.
  newest=$(find logs -maxdepth 1 \( -name '*.jsonl' -o -name build.log \) -printf '%T@\n' | sort -n | tail -n 1)
  age=$(( $(date +%s) - ${newest%.*} ))
  if [ "$age" -gt 2700 ]; then tell stall "a correr mas sem escrever há $((age / 60)) min" alarm; else rm -f "$state"; fi
  exit 0
fi

last=$(grep -E '^(build|orchestrate):' logs/build.log | tail -n 1)
case "$last" in
  "build: every plan is done") tell end "terminou: tudo feito" quiet ;;
  "build: stopped on request"*) tell end "parou, como pediste" quiet ;;
  *) tell end "parou antes do fim: ${last#*: }" alarm ;;
esac
systemctl --user stop fishlock-build-watch.timer
