# Brazilian soccer MCP

Build with `make` using C++17, pkg-config and json-c. Run `make test` with Python 3.
Run `./soccer` in this directory or configure an MCP stdio client with absolute paths.

```json
{
  "mcpServers": {
    "soccer": {
      "command": "/path/to/soccer",
      "args": ["/path/to/data/kaggle"]
    }
  }
}
```

The client LLM interprets questions and summarizes JSON text results. The server runs offline.
For example, for the last Fla-Flu result, call matches with
`{"team":"Flamengo","opponent":"Fluminense","played_only":true,"limit":1}`.
For a player's club record, search players by name and use Club as team in statistics.
The FIFA snapshot does not establish participation in a particular game.
Use offset and limit to page through rows. Totals cover all pages.

## Interpretation

* The in-memory graph links players to normalized clubs and fixtures to two clubs, a competition and a season. Set details to true for original fields. Set source to a CSV basename to bypass merging.
* Série A uses historical results through 2011, dedicated seasons through 2022, and extended scores for missing 2022 results and later games. Each ordered pair plays once per league season. The 2023 file contains only 377 games. Cup coverage switches to extended records in July 2021. The last two legs in each 2021–23 cup season are labeled as finals from their dates. Extended dates retain the source timezone. Other competitions use date and ordered teams for matching.
* Statistics ignore missing scores. Home and away totals describe the actual venues. Grouping by season or competition without a team counts each fixture once from the home perspective. Points use 3/1/0, with ties ordered by wins, goal difference, goals scored and then name. These are calculated tables without disciplinary adjustments. Use the bottom four for inferred 2020 Série A relegation. Knockout rounds are available as fixtures by stage. Individual goal scorers and penalty shootout winners cannot be inferred reliably.
* Club aliases and derby groups are curated and incomplete. FIFA omits some clubs including Flamengo. Empty searches reflect dataset coverage.
* See TASK.md for the six Kaggle sources, authors and licenses. This demo normalizes and combines their data.
