/**
 * Feature: Parsing helpers
 * Scenario-style tests for CSV, date and team-name normalization.
 */
import { describe, it, expect } from "vitest";
import { parseCsv } from "../../src/csv.js";
import { parseDate } from "../../src/dates.js";
import { normalizeTeam, normalizeText } from "../../src/normalize.js";

describe("Feature: CSV parsing", () => {
  it("Scenario: quoted fields with commas, escaped quotes, CRLF and BOM", () => {
    // Given a CSV with a BOM, CRLF line endings and quoted commas/quotes
    const text = '﻿name,club\r\n"Smith, J","Club ""A"""\r\nDoe,Santos\r\n';
    // When parsed
    const rows = parseCsv(text);
    // Then each row is keyed by header and values are unquoted
    expect(rows).toEqual([
      { name: "Smith, J", club: 'Club "A"' },
      { name: "Doe", club: "Santos" },
    ]);
  });

  it("Scenario: empty input yields no rows", () => {
    expect(parseCsv("")).toEqual([]);
  });
});

describe("Feature: Date parsing", () => {
  it.each([
    ["2023-09-24", "2023-09-24"],
    ["2012-05-19 18:30:00", "2012-05-19"],
    ["29/03/2003", "2003-03-29"],
  ])("Scenario: %s is read as %s", (input, expected) => {
    expect(parseDate(input)).toBe(expected);
  });

  it("Scenario: impossible or malformed dates are rejected", () => {
    expect(parseDate("2023-02-30")).toBeNull();
    expect(parseDate("not a date")).toBeNull();
  });
});

describe("Feature: Team name normalization", () => {
  it.each([
    ["Palmeiras-SP", "palmeiras"],
    ["Palmeiras", "palmeiras"],
    ["Sociedade Esportiva Palmeiras", "palmeiras"],
    ["Sport Club Corinthians Paulista", "corinthians"],
    ["São Paulo", "sao paulo"],
    ["Sao Paulo", "sao paulo"],
    ["Grêmio", "gremio"],
    ["Boavista Sport Club (antigo Esporte Clube Barreira) - RJ", "boavista"],
    ["Vasco da Gama RJ", "vasco da gama"],
    ["Atlético Paranaense", "athletico"],
    ["Athletico-PR", "athletico"],
  ])("Scenario: '%s' resolves to '%s'", (raw, key) => {
    expect(normalizeTeam(raw)).toBe(key);
  });

  it("Scenario: text normalization strips accents and case", () => {
    expect(normalizeText("  Avaí FC ")).toBe("avai fc");
  });
});
