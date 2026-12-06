/**
 * Feature: CSV parsing
 *
 * The parser must cope with the quirks of the real datasets: BOMs, quoted
 * fields containing commas/quotes/newlines, CRLF endings and trailing
 * empty lines.
 */

import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { join } from 'node:path';
import { parseCsv, parseCsvRecords } from '../src/csv.js';
import { DATA_DIR } from './helpers.js';

test('Scenario: parses simple rows', () => {
  const rows = parseCsv('a,b,c\n1,2,3\n4,5,6\n');
  assert.deepEqual(rows, [
    ['a', 'b', 'c'],
    ['1', '2', '3'],
    ['4', '5', '6'],
  ]);
});

test('Scenario: strips a UTF-8 BOM', () => {
  const rows = parseCsv('\uFEFFname,age\nAlice,30\n');
  assert.equal(rows[0]?.[0], 'name');
  assert.equal(rows[1]?.[0], 'Alice');
});

test('Scenario: handles quoted fields with commas, quotes and newlines', () => {
  const rows = parseCsv('a,b\n"x, y","he said ""hi"""\n"line1\nline2",plain\n');
  assert.equal(rows[1]?.[0], 'x, y');
  assert.equal(rows[1]?.[1], 'he said "hi"');
  assert.equal(rows[2]?.[0], 'line1\nline2');
  assert.equal(rows[2]?.[1], 'plain');
});

test('Scenario: handles CRLF line endings', () => {
  const rows = parseCsv('a,b\r\n1,2\r\n');
  assert.deepEqual(rows[1], ['1', '2']);
});

test('Scenario: does not emit a phantom row for a trailing newline', () => {
  const rows = parseCsv('a,b\n1,2\n');
  assert.equal(rows.length, 2);
});

test('Scenario: parseCsvRecords keys rows by header and trims values', () => {
  const records = parseCsvRecords(' name , age \n Alice , 30 \n');
  assert.deepEqual(records, [{ name: 'Alice', age: '30' }]);
});

test('Scenario: parseCsvRecords skips fully empty records', () => {
  const records = parseCsvRecords('a,b\n1,2\n,,\n3,4\n');
  assert.equal(records.length, 2);
});

test('Scenario: parseCsvRecords names empty header cells positionally', () => {
  const records = parseCsvRecords(',ID,Name\n0,158023,L. Messi\n');
  assert.equal(records[0]?.['__col0'], '0');
  assert.equal(records[0]?.['ID'], '158023');
  assert.equal(records[0]?.['Name'], 'L. Messi');
});

test('Scenario: the real FIFA file parses with the expected row count', () => {
  const text = readFileSync(join(DATA_DIR, 'fifa_data.csv'), 'utf8');
  const records = parseCsvRecords(text);
  assert.equal(records.length, 18207);
  assert.ok(records[0]?.['Name']);
  assert.ok(records[0]?.['Nationality']);
});

test('Scenario: every match CSV parses to its documented row count', () => {
  const expected: Record<string, number> = {
    'Brasileirao_Matches.csv': 4180,
    'Brazilian_Cup_Matches.csv': 1337,
    'Libertadores_Matches.csv': 1255,
    'BR-Football-Dataset.csv': 10296,
    'novo_campeonato_brasileiro.csv': 6886,
  };
  for (const [file, count] of Object.entries(expected)) {
    const text = readFileSync(join(DATA_DIR, file), 'utf8');
    const records = parseCsvRecords(text);
    assert.equal(records.length, count, `${file} row count`);
  }
});
