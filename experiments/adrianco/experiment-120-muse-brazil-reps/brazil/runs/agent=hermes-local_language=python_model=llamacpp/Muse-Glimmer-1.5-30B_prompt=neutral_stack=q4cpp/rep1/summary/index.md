# Summary: Muse-Glimmer-1.5-30B python q4cpp (neutral) · rep 1

- **Shape:** Stdlib-only Python MCP server (stdio JSON-RPC) + CLI over six Brazilian-soccer Kaggle CSVs loaded into in-memory dataclasses.
- **Structure:** 9 source modules + 1 test file (27 functions → 48 parametrized cases).
- **Interfaces:** 15 MCP tools / 3 CLI subcommands / `SoccerStore` library API.
- **Notable:** No third-party dependencies (no MCP SDK, no pandas); cross-file fixture deduplication; team-name normalization handling state suffixes, accents, aliases and legal names; standings/stats computed from match results, reproducing the spec's 2019 Brasileirão example exactly (Flamengo 90 pts).

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
