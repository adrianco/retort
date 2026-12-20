import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { loadDataset } from "../src/data.js";
import { SoccerQuery } from "../src/query.js";
import { normalizeTeam, parseDate, foldText, positionGroup } from "../src/normalize.js";
import { parseCsv } from "../src/csv.js";

function fixtureDir(): string {
  const d = mkdtempSync(join(tmpdir(), "soccer-fixture-"));
  writeFileSync(join(d, "Brasileirao_Matches.csv"),
    '"datetime","home_team","home_team_state","away_team","away_team_state","home_goal","away_goal","season","round"\n' +
    '2023-05-28 16:00:00,"Fluminense-RJ","RJ","Flamengo-RJ","RJ",1,0,2023,8\n' +
    '2023-09-03 18:30:00,"Flamengo-RJ","RJ","Fluminense-RJ","RJ",2,1,2023,22\n' +
    '2023-01-15 16:00:00,"Palmeiras-SP","SP","Corinthians-SP","SP",3,0,2023,1\n' +
    '2023-01-16 16:00:00,"Corinthians-SP","SP","Palmeiras-SP","SP",0,0,2023,2\n');
  writeFileSync(join(d, "Brazilian_Cup_Matches.csv"),
    '"round","datetime","home_team","away_team","home_goal","away_goal","season"\n' +
    '"6",2023-09-24 20:00:00,"Sao Paulo","Flamengo",1,1,2023\n');
  writeFileSync(join(d, "Libertadores_Matches.csv"),
    '"datetime","home_team","away_team","home_goal","away_goal","season","stage"\n' +
    '2023-09-27 21:30:00,"Palmeiras","Barcelona-EQU",4,0,2023,"quarterfinals"\n' +
    '2023-10-04 21:30:00,"Barcelona-EQU","Palmeiras",0,3,2023,"quarterfinals"\n');
  writeFileSync(join(d, "BR-Football-Dataset.csv"),
    'tournament,home,home_goal,away_goal,away,home_corner,away_corner,home_attack,away_attack,home_shots,away_shots,time,date,ht_diff,at_diff,ht_result,at_result,total_corners\n' +
    'Serie A,Flamengo,3.0,1.0,Fluminense,3.0,4.0,80.0,90.0,8.0,5.0,20:00:00,2023-11-01,0.0,0.0,DRAW,DRAW,7.0\n');
  writeFileSync(join(d, "novo_campeonato_brasileiro.csv"),
    'ID,Data,Ano,Rodada,Equipe_mandante,Equipe_visitante,Gols_mandante,Gols_visitante,Mandante_UF,Visitante_UF,Vencedor,Arena,OBS\r\n' +
    '2023.01.0001,15/01/2023,2023,1,Palmeiras,Corinthians,3,0,SP,SP,Mandante,Allianz Park,\r\n');
  writeFileSync(join(d, "fifa_data.csv"),
    'ID,Name,Age,Nationality,Overall,Potential,Club,Position,Jersey Number,Height,Weight\n' +
    '1,Gabriel Barbosa,28,Brazil,81,83,Flamengo,ST,9,6\'0,170lbs\n' +
    '2,Neymar Jr,31,Brazil,92,94,Paris Saint-Germain,LW,10,5\'9,170lbs\n' +
    '3,Alisson,29,Brazil,89,90,Liverpool,GK,1,6\'4,190lbs\n' +
    '4,Erling Haaland,22,Norway,89,94,Manchester City,ST,9,6\'4,200lbs\n' +
    '5,Endrick,17,Brazil,68,95,Palmeiras,ST,9,5\'8,150lbs\n');
  return d;
}

describe("normalization", () => {
  it("strips accents, case and state suffixes", () => {
    assert.equal(normalizeTeam("Palmeiras-SP"), "palmeiras");
    assert.equal(normalizeTeam("São Paulo"), "sao paulo");
    assert.equal(normalizeTeam("Sao Paulo FC"), "sao paulo");
    assert.equal(normalizeTeam("Flamengo - RJ"), "flamengo");
    assert.equal(normalizeTeam("Sport Club Corinthians Paulista"), "corinthians");
    assert.equal(normalizeTeam("Atlético-MG"), "atletico-mineiro");
    assert.equal(normalizeTeam("Athletico Paranaense"), "athletico-paranaense");
    assert.equal(normalizeTeam("Barcelona-EQU"), "barcelona");
    assert.equal(normalizeTeam("Nacional (URU)"), "nacional");
    assert.equal(normalizeTeam("América - MG"), "america-mg");
    assert.equal(normalizeTeam("América - RN"), "america-rn");
    assert.equal(foldText("Grêmio"), "gremio");
  });
  it("parses all date formats", () => {
    assert.equal(parseDate("2023-09-24")?.getFullYear(), 2023);
    assert.equal(parseDate("2012-05-19 18:30:00")?.getDate(), 19);
    assert.equal(parseDate("29/03/2003")?.getDate(), 29);
    assert.equal(parseDate("29/03/2003")?.getMonth(), 2);
    assert.equal(parseDate("nonsense"), null);
  });
  it("maps position groups", () => {
    assert.equal(positionGroup("GK"), "goalkeeper");
    assert.equal(positionGroup("CB"), "defender");
    assert.equal(positionGroup("CDM"), "midfielder");
    assert.equal(positionGroup("LW"), "forward");
  });
  it("parses quoted CSV with embedded commas/quotes and BOM", () => {
    const rows = parseCsv('\uFEFFa,b\n"1,2","say ""hi"""\n3,4\n');
    assert.deepEqual(rows, [{ a: "1,2", b: 'say "hi"' }, { a: "3", b: "4" }]);
  });
});

describe("fixture query engine", () => {
  const q = new SoccerQuery(...(() => { const l = loadDataset(fixtureDir()); return [l.matches, l.players] as const; })());

  it("loads all six files", () => {
    const l = loadDataset(fixtureDir());
    assert.equal(l.filesLoaded.length, 6);
    assert.deepEqual(l.errors, []);
    assert.equal(l.matches.length, 8); // novo Palmeiras-Corinthians duplicates Brasileirao row
    assert.equal(l.players.length, 5);
  });

  it("finds matches between two teams across files, both orientations", () => {
    const ms = q.searchMatches({ team: "Flamengo", opponent: "Fluminense" });
    assert.equal(ms.length, 3); // 2 Brasileirao + 1 BR-Football Serie A
    const h = q.headToHead("Flamengo", "Fluminense");
    assert.equal(h.aWins, 2); assert.equal(h.bWins, 1); assert.equal(h.draws, 0);
    assert.equal(h.aGoals, 5); assert.equal(h.bGoals, 3);
  });

  it("matches team variants: suffix, full name, unaccented", () => {
    assert.equal(q.searchMatches({ team: "Palmeiras-SP" }).length, q.searchMatches({ team: "Palmeiras" }).length);
    assert.ok(q.searchMatches({ team: "São Paulo" }).some((m) => m.competition === "Copa do Brasil"));
  });

  it("filters by competition and season and date range", () => {
    assert.ok(q.searchMatches({ competition: "Copa Libertadores" }).every((m) => m.competition === "Copa Libertadores"));
    assert.equal(q.searchMatches({ competition: "Libertadores", from: "2023-09-27", to: "2023-09-27" }).length, 1);
    assert.equal(q.searchMatches({ season: 2023 }).length, 8);
  });

  it("team stats home/away/all are correct", () => {
    const all = q.teamStats("Flamengo");
    assert.equal(all.matches, 4); // incl. Copa 1-1 and BR-Football 2-1
    assert.equal(all.wins, 2); assert.equal(all.draws, 1); assert.equal(all.losses, 1);
    assert.equal(all.goalsFor, 6); assert.equal(all.goalsAgainst, 4);
    const home = q.teamStats("Palmeiras", { venue: "home" });
    assert.equal(home.wins, 2); assert.equal(home.matches, 2); // Libertadores + Brasileirao (novo row deduped)
    assert.equal(q.teamStats("Corinthians", { venue: "away" }).losses, 1); // novo row deduped
  });

  it("standings use 3/1/0 and GD tiebreak", () => {
    const t = q.standings("Brasileirão", 2023);
    assert.equal(t[0].teamId, "flamengo");
    assert.equal(t[0].points, 6); // 2W 1L
    assert.ok(t.every((r, i) => r.rank === i + 1));
  });

  it("biggest wins and averages", () => {
    assert.equal(q.biggestWins({ limit: 1 })[0].homeId, "palmeiras");
    const avg = q.averageGoals("Copa Libertadores");
    assert.equal(avg.matches, 2); assert.equal(avg.averageGoalsPerMatch, 3.5);
  });

  it("derbies finds rival pairs", () => {
    const d = q.derbies();
    assert.ok(d.length >= 4);
    assert.ok(d.every((m) => ["flamengo|fluminense", "corinthians|palmeiras"].includes([m.homeId, m.awayId].sort().join("|"))));
  });

  it("latest match", () => {
    assert.equal(q.latestMatch("Flamengo", "Fluminense")?.dateIso, "2023-11-01");
  });

  it("player search by name/nationality/club/position group", () => {
    assert.equal(q.searchPlayers({ name: "gabriel" })[0].name, "Gabriel Barbosa");
    assert.deepEqual(q.searchPlayers({ nationality: "Brazil", limit: 2 }).map((p) => p.name), ["Neymar Jr", "Alisson"]);
    assert.equal(q.searchPlayers({ club: "Palmeiras" })[0].name, "Endrick");
    assert.equal(q.searchPlayers({ positionGroup: "forward", nationality: "Brazil" }).length, 3);
    assert.equal(q.searchPlayers({ club: "Flamengo-SP" })[0].club, "Flamengo");
  });

  it("playersByClub groups Brazilians by club", () => {
    const groups = q.playersByClub();
    assert.ok(groups.some((g) => g.club === "Flamengo" && g.count === 1));
  });

  it("formatters produce spec-shaped text", () => {
    assert.match(q.formatHeadToHead("Flamengo", "Fluminense"), /Head-to-head in dataset: Flamengo 2 wins/);
    assert.match(q.formatTeamStats(q.teamStats("Palmeiras")), /Win rate: /);
    assert.match(q.formatStandings("Brasileirão", 2023), /Champion/);
  });
});

describe("real data (integration)", () => {
  it("loads the real datasets and answers sample questions", () => {
    const l = loadDataset("data/kaggle");
    assert.equal(l.filesLoaded.length, 6, `errors: ${l.errors.join("; ")}`);
    assert.ok(l.matches.length > 17000, `matches=${l.matches.length}`); // deduped across overlapping files
    assert.ok(l.players.length > 18000, `players=${l.players.length}`);
    const q = new SoccerQuery(l.matches, l.players);
    assert.ok(q.searchMatches({ team: "Flamengo", opponent: "Fluminense" }).length >= 10);
    assert.ok(q.searchPlayers({ nationality: "Brazil" }).length > 500);
    assert.ok(q.searchPlayers({ club: "Fluminense" }).length >= 1); // FIFA file has no Flamengo/Palmeiras club rows
    assert.ok(q.searchPlayers({ club: "Santos" }).length >= 1);
    assert.equal(q.searchMatches({ competition: "Libertadores", stage: "final" }).length, 15);
    const st = q.teamStats("Palmeiras", { competition: "Brasileirão" });
    assert.ok(st.matches > 100);
    const table = q.standings("Brasileirão", 2019);
    assert.ok(table.length >= 20);
    assert.equal(table[0].teamId, "flamengo", `2019 champion: ${table[0].team}`);
    assert.ok(q.averageGoals("Brasileirão").averageGoalsPerMatch > 1.5);
    assert.ok(q.biggestWins({ limit: 5 }).length === 5);
    assert.ok(q.derbies({ season: 2019 }).length >= 1);
  });
});
