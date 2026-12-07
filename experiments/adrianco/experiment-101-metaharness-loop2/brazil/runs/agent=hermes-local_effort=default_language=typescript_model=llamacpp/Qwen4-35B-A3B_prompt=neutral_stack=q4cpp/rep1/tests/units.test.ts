/**
 * Unit tests for CSV parsing and normalization helpers.
 */

import { test, describe } from "node:test";
import assert from "node:assert/strict";
import { parseCsv, rowToObject, toInt, toFloat } from "../src/csv.js";
import { normalizeTeamName, teamMatches, normalizeDate, normalizeTime } from "../src/normalize.js";

describe("Feature: CSV parsing", () => {
  test("Scenario: quoted fields with embedded commas and escaped quotes", () => {
    const table = parseCsv('a,b\n"Sport Club (antigo ""Boavista"") - RJ",42\n');
    assert.deepEqual(table.headers, ["a", "b"]);
    assert.equal(table.rows[0][0], 'Sport Club (antigo "Boavista") - RJ');
    assert.equal(table.rows[0][1], "42");
  });

  test("Scenario: BOM and CRLF handling", () => {
    const table = parseCsv("\uFEFFname,age\r\nNeymar,31\r\n");
    assert.deepEqual(table.headers, ["name", "age"]);
    assert.equal(table.rows.length, 1);
    assert.equal(table.rows[0][0], "Neymar");
  });

  test("Scenario: newlines inside quoted fields", () => {
    const table = parseCsv('a,b\n"line1\nline2",x\n');
    assert.equal(table.rows[0][0], "line1\nline2");
  });

  test("rowToObject maps headers to values with defaults", () => {
    const obj = rowToObject(["x", "y"], ["1"]);
    assert.equal(obj.x, "1");
    assert.equal(obj.y, "");
  });

  test("numeric coercion handles decimals and blanks", () => {
    assert.equal(toInt("3"), 3);
    assert.equal(toInt("2.0"), 2);
    assert.equal(toFloat("1.5"), 1.5);
    assert.equal(toInt(""), null);
    assert.equal(toFloat(undefined), null);
  });
});

describe("Feature: Team name normalization", () => {
  test("Scenario: state suffixes are stripped", () => {
    assert.equal(normalizeTeamName("Palmeiras-SP"), "palmeiras");
    assert.equal(normalizeTeamName("Flamengo-RJ"), "flamengo");
    assert.equal(normalizeTeamName("América - MG"), "america mg");
    assert.equal(normalizeTeamName("Botafogo-PB"), "botafogo");
  });

  test("Scenario: accents are stripped", () => {
    assert.equal(normalizeTeamName("Grêmio"), "gremio");
    assert.equal(normalizeTeamName("São Paulo"), "sao paulo");
    assert.equal(normalizeTeamName("Atlético-MG"), "atletico mg");
  });

  test("Scenario: full club names map to canonical keys", () => {
    assert.equal(normalizeTeamName("Sport Club Corinthians Paulista"), "corinthians");
    assert.equal(normalizeTeamName("Corinthians"), "corinthians");
    assert.equal(normalizeTeamName("Corinthians-SP"), "corinthians");
    assert.equal(normalizeTeamName("Clube de Regatas do Vasco"), "vasco");
    assert.equal(normalizeTeamName("S.E. Palmeiras".replace(".", "")), "palmeiras");
  });

  test("Scenario: parenthetical aliases removed", () => {
    assert.equal(
      normalizeTeamName("Boavista Sport Club (antigo Esporte Clube Barreira) - RJ"),
      "boavista"
    );
  });

  test("Scenario: ambiguous bases keep their state", () => {
    assert.equal(normalizeTeamName("Atlético-MG"), "atletico mg");
    assert.equal(normalizeTeamName("Atlético-PR"), "atletico pr");
    assert.equal(normalizeTeamName("Atlético-GO"), "atletico go");
    assert.equal(normalizeTeamName("América-MG"), "america mg");
    assert.equal(normalizeTeamName("América-RJ"), "america rj");
    assert.notEqual(normalizeTeamName("Atlético-MG"), normalizeTeamName("Atlético-PR"));
  });

  test("Scenario: fuzzy team matching handles variations", () => {
    assert.ok(teamMatches("Palmeiras-SP", "palmeiras"));
    assert.ok(teamMatches("Palmeiras", "Palmeiras-SP"));
    assert.ok(teamMatches("São Paulo FC", "sao paulo"));
    assert.ok(teamMatches("Club Athletico Paranaense", "atletico pr"));
    assert.ok(!teamMatches("Flamengo-RJ", "fluminense"));
    assert.ok(!teamMatches("Palmeiras-SP", ""));
  });
});

describe("Feature: Date normalization", () => {
  test("Scenario: multiple date formats normalize to ISO", () => {
    assert.equal(normalizeDate("2023-09-24"), "2023-09-24");
    assert.equal(normalizeDate("2012-05-19 18:30:00"), "2012-05-19");
    assert.equal(normalizeDate("29/03/2003"), "2003-03-29");
    assert.equal(normalizeDate(""), null);
    assert.equal(normalizeDate(null), null);
    assert.equal(normalizeDate("not a date"), null);
  });

  test("Scenario: invalid calendar dates rejected", () => {
    assert.equal(normalizeDate("2023-02-30"), null);
    assert.equal(normalizeDate("32/01/2003"), null);
  });

  test("Scenario: time extraction", () => {
    assert.equal(normalizeTime("2012-05-19 18:30:00"), "18:30");
    assert.equal(normalizeTime("20:00:00"), "20:00");
    assert.equal(normalizeTime(""), null);
  });
});