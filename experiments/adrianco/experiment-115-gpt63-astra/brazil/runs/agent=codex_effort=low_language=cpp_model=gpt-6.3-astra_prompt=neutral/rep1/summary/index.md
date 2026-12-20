# Summary: agent=codex effort=low language=cpp model=gpt-6.3-astra prompt=neutral · rep 1

- **Shape:** Single-file C++17 MCP server (JSON-RPC 2.0 over stdio) over local Kaggle CSVs, using `json-c`; three tools (matches, statistics, players).
- **Structure:** 1 source module (`soccer.cpp`, 575 lines), 1 test script (`tests.py`, 32 assertions), Makefile.
- **Interfaces:** 4 JSON-RPC methods (initialize, tools/list, tools/call, ping) exposing 3 MCP tools.
- **Notable:** Extremely dense/golfed style (single-letter helpers `obj/arr/get/put`, `using J = json_object*`) — idiomatic score 0.2 — yet fully functional: hand-rolled CSV+accent folding, team-alias normalization, cross-source fixture de-duplication, pagination, derby/group_by/sort extras beyond spec. All tests pass (test_coverage=1.0).

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
