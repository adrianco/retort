# Flow

```mermaid
sequenceDiagram
    Client->>soccer.c rpc(): {"method":"tools/call","params":{"name":"soccer_query","arguments":{"sql":"SELECT ..."}}}
    rpc()->>SQLite: json_extract to pull id/method/name/sql
    rpc()->>query(): sql
    query()->>SQLite: set_authorizer + progress_handler, prepare_v2(sql)
    SQLite-->>query(): rows (SELECT only; non-SELECT denied)
    query()-->>rpc(): JSON array text (<=200 rows / ~250KB, else truncated marker)
    rpc()-->>Client: {"result":{"isError":false,"content":[{"type":"text","text":"[...]"}]}}
```

At startup `init()` opens an in-memory SQLite DB, registers the `key()` normalizer, imports all six `data/kaggle/*.csv` files into `raw`/`players`, runs `graph.sql` to build the derived `matches`/`games` tables and `records`/`standings`/`derbies` views, then sets `PRAGMA query_only=on`. The main loop reads one JSON-RPC message per line; `tools/call` for `soccer_query` routes the SQL through `query()`, which installs an authorizer (SELECT/READ only) and a progress-handler instruction budget before executing and serializing rows to JSON.

Deviations from common patterns worth noting: a **single generic SQL tool** stands in for discrete per-capability MCP tools — the connected LLM composes SQL against a documented schema rather than calling typed endpoints. Error handling is present throughout (import failures `exit(1)`; query failures return `isError:true`). The code is extremely terse (dense single-character identifiers, magic byte constants in `key()`), which is a readability cost but not a correctness one.
