# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| soccer.cpp | Single-file MCP (JSON-RPC 2.0 over stdio) server for Brazilian soccer data: CSV loading, team-name normalization, match/statistics/player queries | `main()`, `dispatch()`, `call()`, `query()`, `searchPlayers()`, `load()`, `schema()` |
| tests.py | Executable BDD-style scenarios driving the compiled `./soccer` binary over stdio | 32 top-level `assert` scenarios (single script) |
| Makefile | Build (`soccer`) and test (`python3 tests.py`) targets | `soccer`, `test` |
| README.md / USAGE.md | Human docs | — |

All data CSVs live under `data/kaggle/` (6 files, provided, not generated).
