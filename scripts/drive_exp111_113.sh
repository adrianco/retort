#!/bin/zsh
# Driver for exp-111 -> exp-112 -> exp-113 (metaharness develop), ONE AT A TIME (CLAUDE.md).
# Before each: refuse to start while any retort run / agent / local server is alive. After each:
# reap the experiment's own leftovers (llama-server / agentdb npx servers it started).
set -u
cd ~/code/retort
X=experiments/adrianco
LOG=$X/drive-exp111-113.log
busy() { pgrep -fl "retort run|retort metaharness|claude -p|codex exec|llama-server|omlx-cli|hermes chat|agentdb@3.10.1" | grep -v grep; }
for d in experiment-111-metaharness-develop-plausibility-repair \
         experiment-112-metaharness-develop-go-qwen4-delegate \
         experiment-113-metaharness-develop-go-agentdb; do
  for i in {1..60}; do b=$(busy); [ -z "$b" ] && break; echo "$(date -u +%FT%TZ) waiting, busy: $b" >> $LOG; sleep 60; done
  [ -n "$(busy)" ] && { echo "$(date -u +%FT%TZ) STOP: still busy before $d" >> $LOG; exit 2; }
  echo "$(date -u +%FT%TZ) START $d" >> $LOG
  (cd $X/$d && ~/code/retort/.venv/bin/retort metaharness develop --dir . > develop.log 2>&1)
  rc=$?
  echo "$(date -u +%FT%TZ) END $d exit=$rc" >> $LOG
  pkill -f "agentdb@3.10.1 mcp start" 2>/dev/null
  pkill -f "llama-server.*Qwen4-35B-A3B-Q4_K_M" 2>/dev/null
  sleep 20
done
echo "$(date -u +%FT%TZ) ALL DONE" >> $LOG
