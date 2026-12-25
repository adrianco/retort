#!/bin/zsh
# Driver for exp-124 (rerun of exp-122's rust stage with the machine AWAKE).
# exp-122's rust stage ran while the laptop slept: lid closed on battery -> clamshell sleep, which the long-running
# `caffeinate` (PreventUserIdleSystemSleep) does not stop. Guards added here:
#   - start only on AC power; hold `caffeinate -s -i` (PreventSystemSleep, honoured on AC only) for the whole run
#   - log any change of power source while running
#   - afterwards count pmset Sleep events inside the run window; any sleep -> exit 3 and the timings are invalid
# ONE experiment at a time (CLAUDE.md): waits for 08:30 local (the ~08:06 daily scan) and an idle machine.
set -u
cd ~/code/retort
X=experiments/adrianco
D=experiment-124-metaharness-develop-plausibility-muse-rust-awake
LOG=$X/drive-exp124.log
busy() { pgrep -u "$(id -u)" -fl "retort run|retort metaharness|claude -p|codex exec|llama-server|omlx-cli|hermes chat" | grep -v grep; }
log() { echo "$(date -u +%FT%TZ) $*" >> $LOG; }
power() { pmset -g batt | head -1 | sed -E "s/.*'(.*)'.*/\1/"; }
log "DRIVER START (waiting for 08:30 local, AC power and an idle machine)"
until [ "$(date +%H%M)" -ge 0830 ] && [ "$(date +%H%M)" -lt 1200 ]; do sleep 60; done
for i in {1..120}; do b=$(busy); [ -z "$b" ] && [ "$(power)" = "AC Power" ] && break; log "waiting: power=$(power) busy=$b"; sleep 60; done
[ -n "$(busy)" ] && { log "STOP: still busy before $D"; exit 2; }
[ "$(power)" != "AC Power" ] && { log "STOP: not on AC power ($(power))"; exit 2; }
T0=$(date "+%Y-%m-%d %H:%M:%S")
log "START $D (local $T0, power=$(power))"
python3 scripts/netwatch.py $X/$D/netwatch.jsonl & NW=$!
( last=$(power); while sleep 60; do p=$(power); [ "$p" != "$last" ] && log "POWER CHANGE: $p"; last=$p; done ) & PW=$!
(cd $X/$D && caffeinate -s -i ~/code/retort/.venv/bin/retort metaharness develop --dir . > develop.log 2>&1)
rc=$?
kill $NW $PW 2>/dev/null
T1=$(date "+%Y-%m-%d %H:%M:%S")
log "END $D exit=$rc (local $T1)"
pkill -f "llama-server -m .*Muse-Glimmer" 2>/dev/null
n=$(pmset -g log | awk -v a="$T0" -v b="$T1" '{t=$1" "$2} t>=a && t<=b && $4=="Sleep"' | tee $X/$D/sleep-events.txt | wc -l | tr -d ' ')
log "SLEEP CHECK: $n sleep event(s) between $T0 and $T1"
[ "$n" != "0" ] && { log "INVALID: the machine slept during the run; wall-clock timings are not usable"; exit 3; }
log "DONE"
exit $rc
