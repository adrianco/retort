# Architecture summary — brazilian-soccer-mcp (rep1)

> Generated inline by `evaluate-run` (the `run-summary` skill was not delegated
> to stay within the per-run time budget). Based on static reading of the
> sources plus the stored coverage map.

## Package layout (`brazilian_soccer_mcp/`)

| Module | LOC | Covered | Role |
|--------|----:|--------:|------|
| `store.py` | 1282 | 927 | In-memory query engine — all query logic (search, H2H, team records, computed league tables, finals, goal stats, player search). The hub every tool delegates to. |
| `loaders.py` | 539 | 376 | One tolerant CSV loader per dataset (float goals, `NA`/`-` scores, CRLF, Brazilian dates) + two-pass cross-source dedup (~24k rows → ~17k unique matches). |
| `normalize.py` | 387 | 259 | Accent/punctuation folding, ~200-entry team alias table, UF/country qualifiers, multi-format date parsing, competition registry, 12 rivalries. |
| `server.py` | 381 | 215 | MCP server: 21 tools, 3 resources, 1 prompt. Thin `@server.tool`-decorated wrappers over `store`, with a `_guard` that turns `QueryError`/`ValueError` into retryable error payloads. |
| `models.py` | 144 | 111 | Dataclasses for Match / Player / Rivalry etc. |
| `demo.py` | 192 | 0 | 25 sample-question driver (not imported by tests). |
| `__main__.py` | 5 | 0 | `python -m brazilian_soccer_mcp` entrypoint. |

## Flow

CSV files in `data/kaggle/` → `loaders.py` (parse + dedup) → `SoccerStore` (one
session-scoped in-memory instance) → `server.py` tools (MCP surface) → MCP
client / LLM. Team-name resolution runs through `normalize.py` on every query so
"Palmeiras-SP", "Palmeiras" and the full club name all resolve to one canonical label.

## Interfaces exercised by tests

`tests/` (123 test functions, 0 skips) covers: `normalize` units, loader quirks +
dedup counts, `store` ground-truth assertions (league tables checked against the
historical record for 2019–2022), end-to-end MCP tests via the SDK's in-process
`Client`, and BDD-style scenarios mirroring TASK.md's Gherkin examples.
