# Summary: brazil-mtp-screen · go · Qwen4-35B-A3B-mtp · q4mtp · rep 2

- **Shape:** Go MCP (Model Context Protocol) server using the official `modelcontextprotocol/go-sdk`, serving over stdio, backed by an in-memory store loaded from six Kaggle CSV datasets.
- **Structure:** 16 non-test source files across 4 internal packages (`store`, `query`, `mcpserver`, `textutil`) plus `main.go`; 6 test files (~69 test functions, incl. 2 BDD/Gherkin scenario tests).
- **Interfaces:** 15 MCP tools (matches, head-to-head, team/competition stats, standings, cup summaries, derbies, FIFA player search/details, cross-file club profile); CLI flags `-data`/`-check`/`-version`; no HTTP.
- **Notable:** Unusually complete for this task — dedicated `textutil` package for accent/state-suffix-insensitive team normalization and multi-format date parsing, impaired-row handling (`GoalsValid` flag, scores kept but excluded from stats), computed standings/champions, and a cross-file `club_profile` joining FIFA players with match data. Instructions string documents data caveats to the LLM (no goalscorer data, partial FIFA club coverage).

See [modules.md](modules.md), [interfaces.md](interfaces.md), [flow.md](flow.md).
