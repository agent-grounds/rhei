#!/usr/bin/env bash
# The agent of the rhei.148 reproducer. It keeps reading its stdin, into
# $REPRO_OUT/stdin, and prints a line twice a second, so that a live TUI always
# has something new to draw. It ends by itself after $REPRO_AGENT_SECS seconds.
set -u
exec 3<&0             # bash gives a background command /dev/null as its stdin
cat <&3 >"$REPRO_OUT/stdin" &
reader=$!
echo "$reader" >"$REPRO_OUT/reader.pid"
trap 'kill "$reader" 2>/dev/null; wait "$reader" 2>/dev/null' EXIT
trap 'exit 0' TERM INT
echo "$$" >"$REPRO_OUT/agent.pid"
touch "$REPRO_OUT/agent.started"
end=$((SECONDS + REPRO_AGENT_SECS))
n=0
while [ "$SECONDS" -lt "$end" ]; do
  if [ -f "$REPRO_OUT/finish" ]; then
    mkdir -p runtime/results
    printf '## Result\n\nReading agent finished.\n' >runtime/results/plan.1.md
    break
  fi
  n=$((n + 1))
  echo "working, line $n"
  sleep 0.5 </dev/null
done
