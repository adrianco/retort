# Brazilian soccer MCP

Run from this directory with Clojure CLI and Java 17 or newer.

- Start the stdio server with `clojure -M -m soccer`.
- Run the tests with `clojure -M -m soccer-test`.

For an MCP client, set the working directory to this folder, command to
`clojure` and args to `["-M","-m","soccer"]`. The client LLM translates
natural language to tool calls and renders the JSON text returned by the server.
No remote services or API keys are needed for the data queries.

| Question | Tool | Arguments |
|---|---|---|
| When did Flamengo last play Corinthians? | matches | `{"team":"Flamengo","opponent":"Corinthians","limit":1}` |
| How did Palmeiras perform by competition? | analysis | `{"team":"Palmeiras","groupBy":"competition"}` |
| Who scored most in the 2023 league data? | standings | `{"competition":"Serie A","season":2023,"order":"goals"}` |
| Who were the top Brazilian forwards? | players | `{"nationality":"Brazil","position":"forward"}` |
| Who plays for Grêmio and how did the club do in 2019? | club | `{"team":"Grêmio","season":2019}` |

Use limit and offset to page through results. Rates are fractions. Standings
use three points for a win, then wins, goal difference, goals scored and
alphabetical order to break ties. Official sanctions and knockout tiebreaks
are unavailable. The data can be incomplete, including 377 Serie A games in
2023. Avoid claiming official final positions from incomplete results.
The FIFA snapshot has no Flamengo roster or match-level scorers. Club links
use normalized names and do not establish historical lineups. Rivalries
are a curated subset in soccer.clj.

Combined queries use history through 2011, league for 2012–22, cup through
August 5, 2021 and extended coverage thereafter, plus Libertadores and
Serie B/C. Unique results matching competition, season and both ordered teams
fill missing scores with scoreSource attribution. Two unresolved Libertadores
fixtures are excluded from calculations. The undated final is assigned 2022
from its position after the semifinals. Cup finals use season-specific round
numbers and, for 2021–23, dates. Use source to inspect a single file without
score supplementation. See TASK.md for Kaggle author links and licenses.
