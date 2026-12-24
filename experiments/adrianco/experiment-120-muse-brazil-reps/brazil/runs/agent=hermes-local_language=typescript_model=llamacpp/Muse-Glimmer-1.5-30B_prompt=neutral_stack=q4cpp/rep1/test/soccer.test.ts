import { test, before } from "node:test";
import assert from "node:assert/strict";
import { SoccerData } from "../src/data";
import { normalizeTeamName, parseDate, parseCsv, teamMatches } from "../src/normalize";
import { answerQuestion } from "../src/query";
import { callTool, handleMessage, TOOLS } from "../src/server";

let data: SoccerData;
before(() => { data = SoccerData.load(); });

test("all 6 CSV files load (counts match spec within 1)", () => {
  const c = data.counts();
  assert.equal(c.brasileirao, 4180); assert.equal(c["copa-do-brasil"], 1337);
  assert.equal(c.libertadores, 1255); assert.equal(c["br-football"], 10296);
  assert.equal(c.historico, 6886); assert.equal(c.players, 18207);
  assert.equal(c.matches, 4180 + 1337 + 1255 + 10296 + 6886);
});

test("normalisation folds state suffixes, accents, aliases", () => {
  assert.equal(normalizeTeamName("Palmeiras-SP"), "palmeiras");
  assert.equal(normalizeTeamName("São Paulo"), normalizeTeamName("Sao Paulo-SP"));
  assert.equal(normalizeTeamName("Grêmio"), "gremio");
  assert.equal(normalizeTeamName("Vasco"), "vasco da gama");
  assert.equal(normalizeTeamName("Sport Club Corinthians Paulista"), "corinthians");
  assert.equal(normalizeTeamName("Athletico-PR"), "athletico");
  assert.equal(normalizeTeamName("Atlético-MG"), "atletico mineiro");
  assert.notEqual(normalizeTeamName("Athletico-PR"), normalizeTeamName("Atlético-MG"));
  assert.ok(teamMatches("Flamengo", "Flamengo-RJ"));
  assert.ok(!teamMatches("Flamengo", "Fluminense"));
});

test("date formats: ISO, ISO+time, DD/MM/YYYY", () => {
  assert.equal(parseDate("2023-09-24"), "2023-09-24");
  assert.equal(parseDate("2012-05-19 18:30:00"), "2012-05-19");
  assert.equal(parseDate("29/03/2003"), "2003-03-29");
  assert.equal(parseDate(""), null);
});

test("CSV parser handles quoted commas and doubled quotes", () => {
  const rows = parseCsv('"a","b"\n"1,2","say ""hi"""');
  assert.deepEqual(rows, [{ a: "1,2", b: 'say "hi"' }]);
});

test("GWT: find matches between two teams", () => {
  // Given the match data is loaded; When I search Flamengo vs Fluminense
  const rows = data.searchMatches({ team: "Flamengo", team2: "Fluminense", limit: 1000 });
  assert.ok(rows.length > 10, `expected many, got ${rows.length}`);
  assert.ok(rows.every(m => (m.homeTeam.includes("Flamengo") && m.awayTeam.includes("Fluminense")) || (m.homeTeam.includes("Fluminense") && m.awayTeam.includes("Flamengo"))));
  assert.ok(rows.every(m => m.date && m.homeGoals != null && m.competitionCanonical));
  const h = data.headToHead("Flamengo", "Fluminense");
  assert.equal(h.winsA + h.winsB + h.draws, h.matches.length);
  assert.ok(h.goalsA > 0 && h.goalsB > 0);
});

test("GWT: team statistics by season/competition, home only", () => {
  const s = data.teamStats("Corinthians", { competition: "Brasileirão", season: 2022, homeOnly: true });
  assert.ok(s.matches > 0 && s.wins + s.draws + s.losses === s.matches);
  assert.ok(s.winRate >= 0 && s.winRate <= 100);
  const all = data.teamStats("Palmeiras");
  assert.ok(all.matches > 100);
});

test("standings: 2019 Brasileirão champion is Flamengo, points consistent", () => {
  const rows = data.standings("Brasileirão", 2019);
  assert.ok(rows.length >= 20);
  assert.equal(rows[0].team, "Flamengo");
  assert.equal(rows[0].points, 90);
  for (const r of rows) assert.equal(r.points, r.wins * 3 + r.draws);
  assert.equal(rows[0].position, 1);
  // 2022 uses brasileirao source (season > 2019; data ends in 2022)
  assert.ok(data.standings("Brasileirão", 2022).length >= 20);
});

test("competition stats: average goals per match in plausible range", () => {
  const s = data.competitionStats("Brasileirão", 2019);
  assert.ok(s.matches > 0 && s.averageGoalsPerMatch > 1.5 && s.averageGoalsPerMatch < 4);
  assert.ok(s.homeWinRate > 0 && s.homeWinRate < 70);
});

test("biggest wins sorted by margin, at least one 5+ margin exists", () => {
  const rows = data.biggestWins({ limit: 10 });
  assert.equal(rows.length, 10);
  const margins = rows.map(m => Math.abs(m.homeGoals! - m.awayGoals!));
  assert.deepEqual(margins, [...margins].sort((a, b) => b - a));
  assert.ok(margins[0] >= 5);
});

test("players: Brazilian search, club filter, forwards, top-rated ordering", () => {
  const br = data.searchPlayers({ nationality: "Brazil", limit: 10 });
  assert.ok(br.length === 10 && br.every(p => p.nationality === "Brazil"));
  assert.ok(br[0].overall! >= br[1].overall!);
  const gab = data.searchPlayers({ name: "Gabriel" });
  assert.ok(gab.length >= 1 && gab[0].name.includes("Gabriel"));
  // Initial + surname resolves "L. Messi" (dataset stores initials)
  assert.equal(data.searchPlayers({ name: "Lionel Messi" })[0]?.name, "L. Messi");
  assert.ok(data.forwards("São Paulo").every(p => ["ST","CF","LW","RW","LF","RF","LS","RS","LAM","RAM"].includes(p.position)));
  assert.ok(data.brazilianAtBrazilianClubs().length > 0);
});

test("cross-file: competitions for a team and derbies", () => {
  const comps = data.competitionsForTeam("Palmeiras");
  assert.ok(comps.some(c => c.competition === "Brasileirão"));
  assert.ok(comps.some(c => c.competition === "Copa Libertadores"));
  assert.ok(data.derbies({ season: 2019 }).length > 0);
});

test("date-range and competition filters", () => {
  const rows = data.searchMatches({ competition: "Copa do Brasil", from: "2020-01-01", to: "2020-12-31", limit: 1000 });
  assert.ok(rows.length > 0 && rows.every(m => m.date! >= "2020-01-01" && m.date! <= "2020-12-31" && m.competitionCanonical === "Copa do Brasil"));
});

test("natural-language query: 20 sample questions return substantive answers", () => {
  const questions = [
    "When did Flamengo last play Corinthians?", "What was the score?",
    "Who is Gabriel Barbosa?", "Which players play for Flamengo?",
    "Show me all derbies in 2023", "What competitions has Palmeiras played in?",
    "Which team has the best home record?", "Who are the top Brazilian players?",
    "Show me all Flamengo vs Fluminense matches", "What matches did Palmeiras play in 2023?",
    "Find all Copa do Brasil finals", "What is Corinthians' home record in 2022?",
    "Which team scored the most goals in Serie A 2019?", "Compare Palmeiras and Santos head-to-head",
    "Who won the 2019 Brasileirão?", "Show the 2018 Copa Libertadores bracket",
    "What's the average goals per match in the Brasileirão?", "Which team has the best away record?",
    "Show me the biggest wins in the dataset", "Find all Brazilian players in the dataset",
  ];
  for (const q of questions) {
    const { text } = answerQuestion(data, q);
    assert.ok(text.length > 10, `empty answer for: ${q}`);
    assert.ok(!/could not determine/i.test(text), `unrecognised: ${q} -> ${text}`);
  }
  assert.match(answerQuestion(data, "Who won the 2019 Brasileirão?").text, /Flamengo/);
  assert.match(answerQuestion(data, "What matches did Palmeiras play in 2023?").text, /Palmeiras/);
});

test("MCP protocol: initialize, tools/list, tools/call, unknown method", () => {
  const init = handleMessage(data, { jsonrpc: "2.0", id: 1, method: "initialize", params: { protocolVersion: "2024-11-05" } });
  assert.equal((init!.result as any).serverInfo.name, "brazilian-soccer-mcp");
  const list = handleMessage(data, { jsonrpc: "2.0", id: 2, method: "tools/list" });
  assert.ok((list!.result as any).tools.length >= 18);
  assert.ok(TOOLS.every(t => t.inputSchema.type === "object"));
  const call = handleMessage(data, { jsonrpc: "2.0", id: 3, method: "tools/call", params: { name: "team_stats", arguments: { team: "Palmeiras", season: 2023 } } });
  assert.ok(!(call!.result as any).isError);
  assert.match((call!.result as any).content[0].text, /Palmeiras/);
  const bad = handleMessage(data, { jsonrpc: "2.0", id: 4, method: "nope" });
  assert.equal((bad!.error as any).code, -32601);
  assert.equal(handleMessage(data, { jsonrpc: "2.0", method: "notifications/initialized" }), null);
});

test("MCP tools: error on unknown tool, head_to_head via tool", () => {
  assert.equal(callTool(data, "nope").isError, true);
  const r = callTool(data, "head_to_head", { team_a: "Flamengo", team_b: "Fluminense" });
  assert.equal(r.isError, false);
  assert.match(r.content[0].text, /Flamengo/);
});
