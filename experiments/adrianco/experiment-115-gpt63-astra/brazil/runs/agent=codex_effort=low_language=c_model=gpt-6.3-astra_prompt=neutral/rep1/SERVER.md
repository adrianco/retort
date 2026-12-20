# Brazilian soccer MCP server

Run `make` with a C11 compiler and SQLite with JSON and window functions
(SQLite 3.38+ recommended). Run `make test` with Python 3 for integration tests.
Start `./soccer` from this directory. It loads the CSVs into memory and
reads one JSON-RPC message per line. No network or credentials are needed.

For a stdio MCP client, replace the example directory in both paths.

```json
{
  "mcpServers": {
    "brazil-soccer": {
      "command": "/absolute/path/to/project/soccer",
      "cwd": "/absolute/path/to/project"
    }
  }
}
```

The connected model interprets questions, calls `soccer_query` with
`{"sql":"SELECT ..."}`, and summarizes the JSON rows. The tool description
includes the schema. Use one read-only SQLite SELECT per call. Results stop
after 200 rows or roughly 250 KB with a truncation marker. Use ORDER BY,
LIMIT and OFFSET to page. An instruction budget interrupts costly queries.
Use with a trusted local client for demo purposes.

For direct inspection pass SQL as a single argument.

```sh
./soccer "SELECT * FROM standings WHERE season=2019 AND competition='Serie A' ORDER BY rank"
./soccer "SELECT date,venue,gf,ga,competition FROM games WHERE team=key('Flamengo') AND opponent=key('Fluminense') ORDER BY date DESC"
./soccer "SELECT name,position,overall FROM players WHERE nationality='Brazil' ORDER BY overall DESC LIMIT 10"
```

## Coverage

- See TASK.md for credits, sources and licenses. The importer expects the
  bundled column order and one physical line per record. All five match files
  are in `raw` with source stem and original fields in `data`. FIFA attributes
  are in `players.data`. Use json_extract(data,'$.Arena') for historical venues.
- Each match links two clubs to a season and competition. The games table
  exposes both directions. Join games.id to matches.id or games.team to
  players.club_key. FIFA membership cannot establish match participation or
  individual scorers. The snapshot has no Flamengo club entries.
- Combined Serie A fixtures use historical results before 2012, the dedicated
  league file through 2022 and extended statistics thereafter. Missing scores
  use extended results for the same ordered teams in the league season or
  within three days for cup matches. Cup overlap detection uses that date
  window. Source and data retain the base record. Extended seasons use calendar
  years. Aliases and overlap detection are approximate, especially for smaller clubs.
- Cup finals use season-specific rounds through 2020 and the last two reverse
  fixtures in each of 2021–23. The rivals table lists supported derby pairs.
  Unknown scores are NULL and excluded from records. Serie A has only 377
  games for 2023. Report coverage when interpreting rankings.
- Standings award three points for a win and one for a draw. Ties use wins,
  goal difference, goals scored and finally club key for stable ordering.
  Administrative rulings and historical rule changes are unavailable.
  For knockout tournaments use stage and fixtures.
