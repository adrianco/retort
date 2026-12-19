#!/bin/zsh
# Driver for exp-114 (metaharness develop, v0.1.0 plausibility-from-docs). ONE experiment at a time
# (CLAUDE.md): refuse to start while any retort run / agent / local server is alive; afterwards reap
# the llama-server the local rung started.
set -u
cd ~/code/retort
X=experiments/adrianco
D=experiment-114-metaharness-develop-plausibility-v010
LOG=$X/drive-exp114.log
busy() { pgrep -fl "retort run|retort metaharness|claude -p|codex exec|llama-server|omlx-cli|hermes chat|smoke_tooling_mcp" | grep -v grep; }
for i in {1..60}; do b=$(busy); [ -z "$b" ] && break; echo "$(date -u +%FT%TZ) waiting, busy: $b" >> $LOG; sleep 60; done
[ -n "$(busy)" ] && { echo "$(date -u +%FT%TZ) STOP: still busy before $D" >> $LOG; exit 2; }
echo "$(date -u +%FT%TZ) START $D" >> $LOG
(cd $X/$D && ~/code/retort/.venv/bin/retort metaharness develop --dir . > develop.log 2>&1)
rc=$?
echo "$(date -u +%FT%TZ) END $D exit=$rc" >> $LOG
pkill -f "llama-server.*Qwen4-35B-A3B-Q4_K_M" 2>/dev/null
echo "$(date -u +%FT%TZ) DONE" >> $LOG
exit $rc
