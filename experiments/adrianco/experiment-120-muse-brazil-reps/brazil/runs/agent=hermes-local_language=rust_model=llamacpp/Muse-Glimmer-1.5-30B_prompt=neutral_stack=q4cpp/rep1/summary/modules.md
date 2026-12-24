# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/main.rs | MCP server over stdio (newline-delimited JSON-RPC 2.0); tool registry and dispatch | `main()`, `handle()`, `call_tool()`, `tools_list()` |
| src/lib.rs | Dataset model + loaders for all 6 CSVs, queries, deduped standings/H2H, formatters | `Dataset`, `Match`, `Player`, `TeamStats`, `Query`, `PlayerQuery`, `competition_key()`, `format_*()` |
| src/normalize.rs | Team-name normalization (accent/suffix), date parsing, case-insensitive matching | `normalize_team()`, `parse_date()`, `team_matches()`, `contains_ci()`, `strip_accents()`, `year_of()` |
| src/csv.rs | Hand-rolled CSV parser (quoted fields) and field helpers | `parse_csv()`, `header_index()`, `get()`, `parse_int()` |
| src/json.rs | Hand-rolled JSON value type, parser and serializer | `Json`, `parse()`, `stringify()` |
| tests/bdd.rs | BDD-style Given/When/Then tests over fixtures + real datasets | 11 `#[test]` functions |
