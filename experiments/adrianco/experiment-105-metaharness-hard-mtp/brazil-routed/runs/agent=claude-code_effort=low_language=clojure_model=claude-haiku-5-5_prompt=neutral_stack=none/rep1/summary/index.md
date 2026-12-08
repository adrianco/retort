# Summary: agent=claude-code effort=low language=clojure model=claude-haiku-5-5 prompt=neutral stack=none · rep 1

- **Shape:** Clojure MCP server (JSON-RPC 2.0 over stdio) over in-memory Kaggle CSV data, with pure query functions and 7 registered tools.
- **Structure:** 6 source modules, 5 test namespaces (+ runner + support), 79 test functions / 181 assertions.
- **Interfaces:** 4 JSON-RPC methods / 7 MCP tools / 1 CLI entry point.
- **Notable:** Thorough data-cleaning layer (accent folding, state-suffix inference from a club's dominant state, cross-file fixture de-duplication with ±1-day tolerance, Copa do Brasil final labelling). Clean separation: protocol (mcp) ⟂ tools/formatting (tools) ⟂ pure queries (queries) ⟂ loading (data) ⟂ normalization (normalize).

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
