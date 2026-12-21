import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { parseCsv } from "../src/csv.js";
import { canonicalTeam, teamKey, parseDate, canonicalCompetition, positionInGroup } from "../src/normalize.js";
import { loadAll } from "../src/loaders.js";
import { SoccerStore } from "../src/store.js";
import { answerQuestion, fmtMatch } from "../src/format.js";

function fixtureDir() {
  const dir = mkdtempSync(join(tmpdir(), "soccer-"));
  writeFileSync(join(dir, "Brasileirao_Matches.csv"), `"datetime","home_team","home_team_state","away_team","away_team_state","home_goal","away_goal","season","round"\n2023-09-03 18:30:00,"Flamengo-RJ","RJ","Fluminense-RJ","RJ",2,1,2023,22\n2023-05-28 16:00:00,"Fluminense-RJ","RJ","Flamengo-RJ","RJ",1,0,2023,8\n2023-10-01 19:00:00,"Palmeiras-SP","SP","Flamengo-RJ","RJ",3,3,2023,24\n`);
  writeFileSync(join(dir, "novo_campeonato_brasileiro.csv"), `ID,Data,Ano,Rodada,Equipe_mandante,Equipe_visitante,Gols_mandante,Gols_visitante,Mandante_UF,Visitante_UF,Vencedor,Arena,OBS\n2003.01.0001,29/03/2003,2003,1,Guarani,Vasco,4,2,SP,RJ,Mandante,Brinco de Ouro,\n`);
  writeFileSync(join(dir, "fifa_data.csv"), `,ID,Name,Age,Nationality,Overall,Potential,Club,Position,"Jersey Number",Height,Weight,"Preferred Foot"\n0,1,Gabriel Barbosa,30,Brazil,82,84,CR Flamengo,ST,9,6'0,180lbs,Right\n1,2,Jane Doe,25,Brazil,75,80,Sao Paulo,CM,8,5'6,140lbs,Left\n`);
  return dir;
}

describe("csv parser", () => {
  it("handles quoted fields and escaped quotes", () => {
    assert.deepEqual(parseCsv('a,b\n"hello, world","say ""hi"""\n'), [{ a: "hello, world", b: 'say "hi"' }]);
  });
});
describe("normalization", () => {
  it("strips state suffixes, country codes, accents", () => {
    assert.equal(canonicalTeam("Palmeiras-SP"), "Palmeiras");
    assert.equal(canonicalTeam("América - MG"), "América");
    assert.equal(canonicalTeam("Nacional (URU)"), "Nacional");
    assert.equal(teamKey("São Paulo"), teamKey("Sao Paulo"));
    assert.equal(canonicalTeam("Sport Club Corinthians Paulista"), "Corinthians");
    assert.equal(canonicalTeam("Atletico-MG"), "Atlético Mineiro");
    assert.equal(canonicalTeam("Atletico-GO"), "Atlético Goianiense");
    assert.equal(canonicalTeam("Vasco Da Gama RJ"), "Vasco");
  });
  it("parses ISO and Brazilian dates", () => {
    assert.equal(parseDate("2023-09-24 18:30:00"), "2023-09-24");
    assert.equal(parseDate("29/03/2003"), "2003-03-29");
    assert.equal(parseDate("nonsense"), null);
  });
  it("maps competitions and position groups", () => {
    assert.equal(canonicalCompetition("Serie A"), "Brasileirão");
    assert.equal(canonicalCompetition("libertadores"), "Copa Libertadores");
    assert.ok(positionInGroup("ST", "forward") && !positionInGroup("ST", "defender"));
  });
});
describe("store on fixtures", () => {
  const data = loadAll(fixtureDir());
  const s = new SoccerStore(data.matches, data.players);
  it("loads all present files", () => { assert.equal(s.matches.length, 4); assert.equal(s.players.length, 2); });
  it("head-to-head normalizes suffixes", () => {
    const h = s.headToHead("Flamengo", "Fluminense");
    assert.equal(h.matches.length, 2); assert.equal(h.aWins, 1); assert.equal(h.bWins, 1);
  });
  it("team stats home venue", () => {
    const t = s.teamStats("Flamengo", { venue: "home" });
    assert.equal(t.matches, 1); assert.equal(t.wins, 1); assert.equal(t.goalsFor, 2);
  });
  it("standings sorts by points then goal difference", () => {
    const rows = s.standings("Brasileirão", 2023);
    assert.equal(rows[0].team, "Flamengo"); // 1 win + 1 draw = 4 pts
    assert.ok(rows.length >= 3);
  });
  it("search players by nationality / club / group", () => {
    assert.equal(s.searchPlayers({ nationality: "Brazil" }).length, 2);
    assert.equal(s.searchPlayers({ club: "Flamengo" })[0].name, "Gabriel Barbosa");
    assert.equal(s.searchPlayers({ positionGroup: "forward" }).length, 1);
  });
  it("biggest wins and averages", () => {
    assert.equal(s.biggestWins()[0].homeGoal! - s.biggestWins()[0].awayGoal!, 2);
    assert.ok(s.competitionStats().averageGoalsPerMatch > 0);
  });
  it("answerQuestion handles sample questions", () => {
    assert.match(answerQuestion(s, "Show me all Flamengo vs Fluminense matches"), /Head-to-head/);
    assert.match(answerQuestion(s, "Who is Gabriel Barbosa?"), /Gabriel Barbosa/);
    assert.match(answerQuestion(s, "When did Flamengo last play Fluminense?"), /2023-09-03/);
    assert.match(answerQuestion(s, "garbage question zzz"), /couldn't interpret/);
  });
});
describe("real data", () => {
  const data = loadAll("data/kaggle");
  const s = new SoccerStore(data.matches, data.players);
  it("loads all 6 files with expected scale", () => {
    assert.equal(data.sources.length, 6);
    assert.ok(data.matches.length > 8000, `matches=${data.matches.length}`); // after cross-source dedup
    assert.ok(data.players.length > 18000, `players=${data.players.length}`);
  });
  it("Flamengo vs Fluminense head-to-head is non-empty and consistent", () => {
    const h = s.headToHead("Flamengo", "Fluminense");
    assert.ok(h.matches.length > 5);
    assert.equal(h.aWins + h.bWins + h.draws, h.matches.length);
    assert.ok(h.matches.every(m => fmtMatch(m).includes("Flamengo")));
  });
  it("2019 Brasileirao standings champion exists with most points", () => {
    const rows = s.standings("Brasileirão", 2019);
    assert.ok(rows.length >= 10);
    // Real 2019: Flamengo champion, 90 pts from 38 matches (not triple-counted across sources).
    assert.equal(rows[0].team, "Flamengo");
    assert.equal(rows[0].points, 90); assert.equal(rows[0].played, 38);
    assert.match(answerQuestion(s, "Who won the 2019 Brasileirão?"), /2019 Brasileirão/);
  });
  it("Brazilian players and top-rated Brazilians", () => {
    const br = s.searchPlayers({ nationality: "Brazil", limit: 5 });
    assert.ok(br.length === 5 && br.every(p => p.nationality === "Brazil"));
    assert.ok((br[0].overall ?? 0) >= (br[1].overall ?? 0));
  });
  it("at least 20 sample questions return substantive answers", () => {
    const qs = [
      "Show me all Flamengo vs Fluminense matches", "What matches did Palmeiras play in 2023?",
      "Find all Copa do Brasil matches", "What is Corinthians' home record in 2022?",
      "Who won the 2019 Brasileirão?", "Show the 2018 Copa Libertadores standings",
      "Which team scored the most goals in Serie A 2023?", "Compare Palmeiras and Santos head-to-head",
      "Find all Brazilian players", "Who are the highest-rated players at Flamengo?",
      "Show me all forwards from São Paulo FC", "When did Flamengo last play Corinthians?",
      "What was the score?", "Who is Gabriel Barbosa?", "Which players play for Flamengo?",
      "Show me all derbies in 2023", "What competitions has Palmeiras played in?",
      "Which team has the best home record?", "Who are the top Brazilian players?",
      "Compare the 2018 and 2019 seasons", "What's the average goals per match in the Brasileirão?",
      "Which team has the best away record?", "Show me the biggest wins in the dataset",
      "Find matches between Flamengo and Corinthians", "Show Flamengo matches in 2019",
    ];
    for (const q of qs) {
      const a = answerQuestion(s, q);
      assert.ok(a.length > 20, `${q} -> ${a}`);
      assert.doesNotMatch(a, /No matches found for .*garbage/i);
    }
  });
});
