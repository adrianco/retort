# Brazilian soccer MCP

Build with .NET 11 using `dotnet build --disable-build-servers`. Run the dataset scenarios with `dotnet test --disable-build-servers` or `dotnet run --no-build -- --test`. For a desktop MCP client, configure a stdio server with absolute paths like these.

```json
{
  "mcpServers": {
    "brazil": {
      "command": "dotnet",
      "args": ["/path/to/bin/Debug/net11.0/Soccer.dll", "/path/to/data/kaggle"]
    }
  }
}
```

The client's LLM translates questions into calls to `soccer` and retains context for follow-ups. No API key or external database is needed by the server. For example, ask when Flamengo last played Corinthians. The client can call with `{"mode":"matches","team":"Flamengo","opponent":"Corinthians","limit":1}`. Use stats with the same pair for the first team's complete record. Use standings with competition and season for a league table. Use group season, competition or venue for performance splits. Use profile for a team's results and FIFA players. Use club for normalized matching with substring fallback or team for normalized club identity. Inspect tools/list for all filters. Increase offset by limit to page through results.

Team keys join player and match records. Raw fields retain original spellings. League tables use historical results through 2011, season-labelled results through 2022 and extended data thereafter. Extended results also fill missing scores and extend cup coverage after August 5, 2021. January and February 2021 extended fixtures count toward 2020. Later cup finals use date labels inferred from the last two legs. Select a source to inspect its own rows including missing scores and extended statistics.

Coverage varies. Série A 2023 has 377 rows. Tables calculate points, wins, goal difference and goals scored without disciplinary adjustments or official relegation decisions. Cup stages show individual legs. Scorer events are unavailable. FIFA clubs reflect a single snapshot and some clubs have no players. Aliases and derby groups are curated and incomplete. See TASK.md for dataset links and licenses.
