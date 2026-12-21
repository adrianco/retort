# Summary: typescript · llamacpp/Muse-Glimmer-1.5-30B · q4cpp · neutral · rep 1

- **Shape:** Official MCP SDK stdio server (TypeScript/ESM) over an in-memory query engine, fed by a hand-rolled CSV loader — no runtime DB, no external APIs.
- **Structure:** 7 source modules + 1 test file (~589 LOC src, 128 LOC tests); dependency-free CSV parsing and team-name canonicalization are the bulk of the work.
- **Interfaces:** 10 MCP tools (`ask`, `search_matches`, `head_to_head`, `last_match`, `team_stats`, `standings`, `search_players`, `biggest_wins`, `competition_stats`, `dataset_info`); 0 HTTP routes / 0 CLI subcommands; ~30 exported functions/types.
- **Notable:** Cross-source fixture de-duplication (same match in 3 files, dates offset by a day) so 2019 Brasileirão standings reconcile to the real 90-pt champion; accent/suffix/alias-insensitive team matching (Atlético-MG/-GO/-PR kept distinct); a rule-based natural-language `ask` router layered over the typed tools. One dependency-hygiene gap: `zod` is imported directly but not declared in package.json (resolves transitively via the MCP SDK).

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
