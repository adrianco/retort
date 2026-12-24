#!/bin/zsh
# Driver for exp-122 (metaharness develop on v0.1.0 plausibility-from-docs, Muse Glimmer 1.5 as the local rung).
# ONE experiment at a time (CLAUDE.md): waits for 08:30 local (a ~12 h develop run must not straddle the ~08:06
# daily scan) and for the machine to be idle; afterwards reaps the llama-server the local rung started.
set -u
cd ~/code/retort
X=experiments/adrianco
D=experiment-122-metaharness-develop-plausibility-muse
LOG=$X/drive-exp122.log
busy() { pgrep -fl "retort run|retort metaharness|claude -p|codex exec|llama-server|omlx-cli|hermes chat" | grep -v grep; }
log() { echo "$(date -u +%FT%TZ) $*" >> $LOG; }
log "DRIVER START (waiting for 08:30 local and an idle machine)"
until [ "$(date +%H%M)" -ge 0830 ] && [ "$(date +%H%M)" -lt 1200 ]; do sleep 60; done
for i in {1..120}; do b=$(busy); [ -z "$b" ] && break; log "waiting, busy: $b"; sleep 60; done
[ -n "$(busy)" ] && { log "STOP: still busy before $D"; exit 2; }
log "START $D"
python3 scripts/netwatch.py $X/$D/netwatch.jsonl & NW=$!
(cd $X/$D && ~/code/retort/.venv/bin/retort metaharness develop --dir . > develop.log 2>&1)
rc=$?
kill $NW 2>/dev/null
log "END $D exit=$rc"
pkill -f "llama-server -m .*Muse-Glimmer" 2>/dev/null
log "DONE"
exit $rc
