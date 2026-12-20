# Brazilian soccer MCP

Use Java 17 or newer, GNU Make. Run `make build`, `make test` and
`make run` here. Make uses the bundled Gson 2.13.2 jar (Apache 2.0, see GSON-LICENSE.txt) offline.
Alternatively, run `mvn test` to execute the same scenarios via JUnit.
The server reads one UTF-8 JSON-RPC message per line on stdin and writes replies to stdout.

Configure a stdio MCP host with the absolute project directory substituted below.
The connected model interprets questions, chooses tools and summarizes results.

```json
{
  "mcpServers": {
    "soccer": {
      "command": "make",
      "args": ["-s", "--no-print-directory", "-C", "/absolute/project/directory", "run"]
    }
  }
}
```

## Examples of tool arguments

| Question | Tool | Arguments |
|---|---|---|
| When did Flamengo last play Corinthians? | matches | `{"team":"Flamengo","opponent":"Corinthians","limit":1}` |
| How did Palmeiras fare against Santos? | statistics | `{"team":"Palmeiras","opponent":"Santos"}` |
| Who won the 2019 league? | statistics | `{"competition":"Serie A","season":2019}` |
| Who had the best away win rate over 20 or more games? | statistics | `{"venue":"away","minPlayed":20,"sort":"winRate"}` |
| How did Santos perform by season? | statistics | `{"team":"Santos","groupBy":"season"}` |
| Who played for Grêmio and how did the club perform? | club | `{"team":"Grêmio"}` |
| Which Brazilian forwards have the highest ratings? | players | `{"nationality":"Brazil","position":"forward"}` |
| What was the 2018 Libertadores bracket? | matches | `{"competition":"Libertadores","season":2018,"stage":"quarterfinals","sort":"oldest"}` |

For brackets repeat with each knockout stage. For relegation examine the bottom
of a complete league table. For tournament averages read homeSideTotals.averageTotalGoals.
Pages default to 20 rows. Advance offset by limit (maximum 100) until total is reached.
Use tools/list for all filters. Match details retain original fields and accents.

## Coverage and assumptions

The in-memory graph links normalized club names to home and away fixtures and
uses the same names for FIFA searches. Club searches allow substrings, so check
the returned club name. FIFA is a single snapshot with gaps including Flamengo.
There are no individual match scorers or penalty shootout records to aggregate.

Source filters select unmerged rows. league uses Brasileirão, history uses novo,
cup uses Brazilian Cup, lib uses Libertadores and extended uses BR-Football.
See README.md and TASK.md for attribution and licenses.

Merged Série A uses one home fixture per pairing per season. Through 2022 the
league and historical schedules determine inclusion. Extended scores fill gaps
and supply 377 fixtures in 2023. Early 2021 games through March 7 in extended
are assigned to 2020. Cup duplicates use matching home and away clubs within
one day. Name variants and rescheduled games can still affect totals.
Cup finals use season-specific round numbers through 2020. Later finals are
inferred from reciprocal closing legs. Missing scores are excluded from records.
The undated Libertadores final is available without a season filter.
Standings use points, wins, goal difference and goals scored. They exclude
administrative rulings. Derby filters use the selected rival groups in Soccer.java.
