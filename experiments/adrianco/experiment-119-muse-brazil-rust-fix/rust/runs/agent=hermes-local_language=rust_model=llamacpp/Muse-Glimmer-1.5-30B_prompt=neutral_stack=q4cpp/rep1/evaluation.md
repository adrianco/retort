# Evaluation: agent=hermes-local language=rust model=llamacpp/Muse-Glimmer-1.5-30B prompt=neutral stack=q4cpp · rep 1

## Summary

- **Factors:** language=rust, model=llamacpp/Muse-Glimmer-1.5-30B, agent=hermes-local, prompt=neutral, stack=q4cpp
- **Status:** ok
- **Requirements:** 12/12 implemented, 0 partial, 0 missing (pinned `REQUIREMENTS.json`, R1–R12)
- **Tests:** 8 passed / 0 failed / 0 skipped (8 effective) — 3 unit + 5 integration
- **Build:** pass (test_coverage=1.0 in scores.json ⇒ build + all tests passed)
- **Lint:** pass — code_quality=0.8333 (scores.json)
- **Architecture:** see `summary/index.md`
- **Findings:** 4 items in `findings.jsonl` (0 critical, 0 high, 0 medium, 2 low, 2 info)

Scores read from `scores.json` (inline gate run; not yet in retort.db): test_coverage=1.0, code_quality=0.8333, defect_rate=0.8962, maintainability=0.3499, idiomatic=0.68, token_efficiency=0.0045. **Build/tests/lint were NOT re-run** — stored scores are authoritative per the evaluate-run skill.

## Requirements

| ID | Requirement (short) | Status | Evidence |
|----|----|----|----|
| R1 | MCP server exposing tools/handlers | ✓ implemented | `src/main.rs:367` `handle` (initialize/ping/tools/list/tools/call), `src/main.rs:38` `tools_list` registers 9 tools |
| R2 | Loads provided datasets in data/kaggle/ | ✓ implemented | `src/lib.rs:523` `Store::load_from_dir` ingests all 6 CSVs; `data/kaggle/` holds all 6 files |
| R3 | Match query by team (home/away/either) | ✓ implemented | `src/lib.rs:633` filter checks `home_canonical` OR `away_canonical`; test `bdd_match_queries` |
| R4 | Filter by date range and/or season | ✓ implemented | `src/lib.rs:658-672` season + date_from/date_to filters |
| R5 | Filter by competition (Brasileirão/Copa/Libertadores) | ✓ implemented | `src/lib.rs:256` `competition_matches`; per-source tagging `src/lib.rs:542-573` |
| R6 | Team W/L/D record + goals for/against | ✓ implemented | `src/lib.rs:728` `team_stats` → `TeamStats`; test `bdd_team_stats_and_standings` |
| R7 | Player search by name | ✓ implemented | `src/lib.rs:842` `search_players` name filter; test `bdd_player_queries` |
| R8 | Filter players by nationality/club + ratings | ✓ implemented | `src/lib.rs:860-871` nationality/club filters; `Player.overall/potential` returned |
| R9 | Season standings computed from matches | ✓ implemented | `src/lib.rs:788` `standings` aggregates matches; test asserts Flamengo 90 pts (2019) and ≤38 games |
| R10 | Aggregate statistics | ✓ implemented | `src/lib.rs:913` `competition_stats` (avg goals, home/away win rate), `src/lib.rs:895` `biggest_wins` |
| R11 | Head-to-head between two teams | ✓ implemented | `src/lib.rs:700` `head_to_head`; test `bdd_match_queries` asserts 3/2/1 W/draw |
| R12 | Automated tests covering query capabilities | ✓ implemented | 8 tests (3 unit in `src/lib.rs:944`, 5 integration in `tests/integration.rs`); test_coverage=1.0 |

No prompt-factor (`P*`) requirements: `REQUIREMENTS.json` is the pinned, complete and only checklist.

## Build & Test

Not re-run — stored scores used (evaluate-run step 2):

```text
scores.json: {"test_coverage": 1.0, "code_quality": 0.8333, "defect_rate": 0.8962,
              "maintainability": 0.3499, "idiomatic": 0.68, "token_efficiency": 0.0045}
# test_coverage=1.0 ⇒ cargo build + cargo test both succeeded, all tests passed
```

Agent's own log (`_agent_stdout.log`) corroborates: "cargo test: 3 unit + 5 integration tests pass; cargo build --release succeeds; live smoke loads 18,780 deduped matches / 18,207 players; 2019 Brasileirão shows Flamengo first on 90 pts."

## Metrics

| Metric | Value |
|--------|-------|
| Lines of code (source only) | 1595 (lib 979, main 448, tests 168) |
| Files (excl. build artifacts) | 24 (incl. 6 data CSVs) |
| Dependencies | 3 (serde, serde_json, csv, unicode-normalization — 4 crates; 3 top-level `=` lines) |
| Tests total | 8 |
| Tests effective | 8 |
| Skip ratio | 0% (0 `#[ignore]`) |
| Build duration | not re-run (stored score) |

## Findings

Top items by severity (full list in `findings.jsonl`):

1. [low] lib.rs is a single 979-line module — maintainability=0.3499; `src/lib.rs:1-979`
2. [low] `alias_map()` rebuilt on every `canonical_team()` call — `src/lib.rs:98,120` allocate a fresh HashMap per call across all match rows
3. [info] `ask` tool routes NL heuristically, not via an LLM — `src/main.rs:257` (R1 only requires tool exposure)
4. [info] No top-scorers query — not inferable from provided match data (spec flags it as "if inferable")

No requirement is missing or partial; no build/test failures; no skipped tests.

## Reproduce

```bash
cd "experiments/adrianco/experiment-119-muse-brazil-rust-fix/rust/runs/agent=hermes-local_language=rust_model=llamacpp/Muse-Glimmer-1.5-30B_prompt=neutral_stack=q4cpp/rep1"
cat scores.json                                              # stored build/test/lint scores (authoritative)
grep -rE "#\[ignore\]|#\[cfg\(ignore\)\]" . --include="*.rs" | grep -v target   # skip detection → 0
grep -rE "#\[test\]" . --include="*.rs" | grep -v target | wc -l                # 8 tests
ls data/kaggle                                               # all 6 CSVs present
# Optional fresh verification (NOT required — scores exist): cargo test
```
