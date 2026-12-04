# Architecture summary

> The `run-summary` skill was not registered as an invocable skill in this
> session; this summary was produced inline by `evaluate-run` from a direct read
> of the sources.

## Overview

A single-module Maven (Java 21) project implementing a **Brazilian soccer MCP
server**. It speaks the Model Context Protocol over newline-delimited JSON-RPC
2.0 on stdio, exposing nine tools backed by a read-only query layer over six
Kaggle CSV datasets loaded into memory at startup.

## Modules (`src/main/java/brazilsoccer/`)

| Class | Role |
|-------|------|
| `Main` | Entrypoint. Loads `data/kaggle` (or `argv[0]`), prints load diagnostics to **stderr** (keeps stdout clean for the protocol), then runs the server on stdio. |
| `McpServer` | JSON-RPC 2.0 dispatch: `initialize`, `ping`, `tools/list`, `tools/call`. Notifications (no `id`) produce no response; unknown methods → `-32601`; bad args → `-32602`. Protocol version `2024-11-05`. |
| `McpTools` | Tool catalogue (JSON input schemas for `tools/list`) + the `tools/call` execution path that formats results as text. Delegates all logic to `Queries`. 9 tools; row caps (`MAX_ROWS=50`). |
| `Queries` | Read-only query service over `Dataset`. Optional (nullable) filters. Provides `findMatches`, `teamRecord`, `headToHead`, `standings`, `biggestWins`, `goalStats`, `searchPlayers`, `brazilianPlayersByClub`. |
| `DataLoader` | Parses the six CSVs (Brasileirão, historical, Cup, Libertadores, extended BR dataset, FIFA players), tolerant of ISO/Brazilian dates and `"2.0"`-style goal counts; **de-duplicates** matches across overlapping sources by identity. |
| `Dataset` | Immutable record: matches, players, Brazilian-club key set, per-source row counts. |
| `TeamNames` | Normalization: accent-insensitive, strips state suffixes (`-RJ`), canonical keys for loose team matching. |
| `Csv` / `Json` | Hand-written CSV reader and JSON parser/writer (no third-party runtime deps). |
| `Match` / `Player` / `TeamRecord` | Domain records; `TeamRecord` derives `points`, `goalDifference`, `winRate`. |

## Data flow

`Main` → `DataLoader.load(dir)` → `Dataset` → `McpTools(Queries)` → `McpServer`
→ stdio JSON-RPC loop. A `tools/call` resolves to a `Queries` method, whose
result `McpTools` renders as human-readable text wrapped in an MCP `content`
block.

## Dependencies

Zero runtime dependencies (JDK only). Test scope: JUnit Jupiter 5.11.4.
Build: maven-compiler/surefire/jar plugins; executable jar with
`Main-Class: brazilsoccer.Main`.

## Tests (`src/test/java/brazilsoccer/`)

42 `@Test` methods across 6 classes, incl. a `RealData` suite that loads the
actual `data/kaggle` files and asserts known facts (Flamengo are 2019 champions
with 90 pts / 28-6-4; overlapping sources are not double-counted). No skipped or
disabled tests.
