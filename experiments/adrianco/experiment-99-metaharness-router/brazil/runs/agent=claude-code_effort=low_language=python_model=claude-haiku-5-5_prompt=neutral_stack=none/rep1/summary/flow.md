# Flow

```mermaid
sequenceDiagram
    Client->>server.py: tools/call {name:"ask", arguments:{question}}
    server.py->>nl.py: ask(ds, question)
    nl.py->>nl.py: normalize_key / find_teams / find_competition / year regex
    nl.py->>dataset.py: dispatch to query (e.g. head_to_head / standings / search_players)
    dataset.py->>dataset.py: resolve_team, filter/aggregate matches
    dataset.py-->>nl.py: dataclass / list result
    nl.py->>render.py: format_* (plain text)
    render.py-->>nl.py: text
    nl.py-->>server.py: answer text
    server.py-->>Client: {content:[{type:"text",text}], isError:false}
```

A `tools/call` for `ask` is routed by `server.py:handle_message` to `call_tool`, which invokes `nl.ask`. The NL layer normalises the question, extracts team mentions (longest-phrase-wins, non-overlapping), competition aliases, and a year, then matches intent keywords (table/relegation, average goals, finals, biggest, best home/away, player, head-to-head, single-team) to the corresponding `Dataset` method. Results are formatted to plain text by `render.py` and returned as MCP text content. Structured tools (e.g. `search_matches`, `standings`) bypass the NL layer and call `Dataset` directly with typed, validated arguments.

Data is loaded once at startup by `__main__.main` via `Dataset.load` → `loaders.load_all`, which reads all six CSVs, picks one primary source per (competition, season), assigns stable team ids (state-aware for ambiguous names), and dedupes fixtures. Notable: no network/external API calls (stdlib only); unparseable rows are silently skipped at load; the NL front end is rule-based (no LLM), returning a helpful message rather than guessing on unrecognised questions.
