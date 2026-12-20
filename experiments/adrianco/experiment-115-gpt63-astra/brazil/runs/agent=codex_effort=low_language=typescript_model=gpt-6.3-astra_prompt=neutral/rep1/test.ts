import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  searchMatches as matches,
  statistics as stats,
  searchPlayers as players,
  team,
} from "./soccer.js";

test("Given the six CSVs, all records are searchable by source", () => {
  for (const [source, count] of Object.entries({
    league: 4180,
    cup: 1337,
    libertadores: 1255,
    history: 6886,
    extended: 10296,
  }))
    assert.equal(matches({ source }).total, count);
  assert.equal(players({}).total, 18207);
});
test("When searching Fla-Flu, both home orders count, with scores and dates", () => {
  const q = {
    team: "Flamengo-RJ",
    opponent: "Fluminense",
    season: 2023,
    derby: true,
  };
  const rows = matches(q);
  assert.equal(rows.total, 4);
  assert.equal(new Set(rows.results.map((m) => m.h)).size, 2);
  for (const m of rows.results)
    assert.ok(
      m.date && m.competition && m.homeGoals !== null && m.awayGoals !== null,
    );
  assert.equal(stats(q).played, 4);
});
test("When filtering dates, venues, stages and aliases, results respect all criteria", () => {
  assert.equal(team("São Paulo FC"), team("Sao Paulo-SP"));
  assert.notEqual(team("Atletico-MG"), team("Atletico-PR"));
  assert.equal(
    matches({
      from: "29/03/2003",
      to: "2003-03-29",
      team: "Guarani",
      venue: "home",
    }).total,
    1,
  );
  assert.equal(
    matches({ competition: "Copa do Brasil", stage: "final", season: 2019 })
      .total,
    2,
  );
  assert.equal(
    matches({
      season: 2018,
      competition: "Copa Libertadores",
      stage: "round of 16",
    }).total,
    16,
  );
  assert.equal(
    stats({
      team: "Sport Club Corinthians Paulista",
      season: 2022,
      competition: "Brasileirão",
      venue: "home",
    }).played,
    19,
  );
});
test("When calculating standings, overlapping sources count once and absent scores are excluded", () => {
  const table = stats({ season: 2019, competition: "Serie A" });
  assert.equal(table.played, 380);
  assert.equal(stats({ season: 2009, competition: "Serie A" }).played, 380);
  const first = table.results[0];
  assert.deepEqual(
    [first.key, first.points, first.played],
    ["flamengo", 90, 38],
  );
  assert.equal(
    table.totalGoals,
    table.results.reduce((sum, r) => sum + r.goalsFor, 0),
  );
  assert.equal(table.goalsPerMatch, table.totalGoals / 380);
  assert.ok(stats({ source: "league", season: 2022 }).played < 380);
});
test("Palmeiras trends and biggest victories agree with individual results", () => {
  const q = { team: "Palmeiras", season: 2023 };
  const r = stats(q).results[0];
  assert.equal(r.wins + r.losses + r.draws, r.played);
  assert.equal(r.goalDifference, r.goalsFor - r.goalsAgainst);
  assert.equal(stats({ ...q, group: "venue" }).total, 2);
  assert.ok(stats({ ...q, group: "competition" }).total >= 2);
  assert.ok(stats({ team: q.team, group: "season" }).total > 10);
  const m = matches({ ...q, sort: "margin" }).results[0];
  assert.ok(Math.abs(Number(m.homeGoals) - Number(m.awayGoals)) >= 3);
});
test("FIFA ratings, skills and club links support cross-file queries", () => {
  const top = players({ nationality: "Brazil", limit: 1 }).results[0];
  assert.equal(top.Name, "Neymar Jr");
  assert.ok(
    "Dribbling" in players({ name: "Neymar", attributes: true }).results[0],
  );
  const p = players({ club: "Gremio", position: "forward" }).results[0];
  assert.ok(matches({ team: p.Club }).total > 0);
});
test("stdio negotiates MCP, lists tools, handles errors and returns a page", () => {
  const input =
    [
      ["initialize", { protocolVersion: "2025-03-26" }],
      ["notifications/initialized", {}],
      ["tools/list", {}],
      ["tools/call", { name: "matches", arguments: { limit: -1 } }],
      [
        "tools/call",
        { name: "matches", arguments: { team: "Flamengo", limit: 1 } },
      ],
    ]
      .map(([method, params], i) =>
        JSON.stringify({
          jsonrpc: "2.0",
          id: i === 1 ? undefined : i,
          method,
          params,
        }),
      )
      .join("\n") + "\n";
  const result = spawnSync(process.execPath, ["dist/server.js"], {
    input,
    encoding: "utf8",
    timeout: 5000,
  });
  assert.equal(result.status, 0, result.stderr);
  const [init, list, error, page] = result.stdout
    .trim()
    .split("\n")
    .map((line) => JSON.parse(line).result);
  assert.equal(init.protocolVersion, "2025-03-26");
  assert.equal(list.tools.length, 3);
  assert.ok(error.isError);
  assert.equal(JSON.parse(page.content[0].text).results.length, 1);
});
