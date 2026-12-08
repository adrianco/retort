/**
 * CSV parser unit tests (synthetic data — no files needed).
 */

import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { parseCsv, parseCsvTable } from '../src/csv.ts';

describe('CSV parser', () => {
  it('parses a simple table', () => {
    const rows = parseCsv('a,b,c\n1,2,3\n4,5,6\n');
    assert.deepEqual(rows, [
      ['a', 'b', 'c'],
      ['1', '2', '3'],
      ['4', '5', '6'],
    ]);
  });

  it('handles quoted fields with commas, quotes and newlines', () => {
    const rows = parseCsv('a,b\n"x, y","he said ""hi"""\n"line1\nline2",plain\n');
    assert.equal(rows[1]?.[0], 'x, y');
    assert.equal(rows[1]?.[1], 'he said "hi"');
    assert.equal(rows[2]?.[0], 'line1\nline2');
    assert.equal(rows[2]?.[1], 'plain');
  });

  it('strips a UTF-8 BOM', () => {
    const rows = parseCsv('\uFEFFname,age\nBob,30\n');
    assert.equal(rows[0]?.[0], 'name');
    assert.equal(rows[1]?.[0], 'Bob');
  });

  it('handles CRLF line endings', () => {
    const rows = parseCsv('a,b\r\n1,2\r\n');
    assert.deepEqual(rows[1], ['1', '2']);
  });

  it('handles a final row without trailing newline', () => {
    const rows = parseCsv('a,b\n1,2');
    assert.deepEqual(rows[1], ['1', '2']);
  });

  it('parseCsvTable keys rows by header and trims headers', () => {
    const table = parseCsvTable(' a , b \n1,2\n');
    assert.deepEqual(table.headers, ['a', 'b']);
    assert.deepEqual(table.rows[0], { a: '1', b: '2' });
  });

  it('parseCsvTable pads short rows and skips blank lines', () => {
    const table = parseCsvTable('a,b,c\n1\n\n2,3,4\n');
    assert.equal(table.rows.length, 2);
    assert.deepEqual(table.rows[0], { a: '1', b: '', c: '' });
    assert.deepEqual(table.rows[1], { a: '2', b: '3', c: '4' });
  });

  it('handles Brazilian accented text (UTF-8)', () => {
    const table = parseCsvTable('time,team\n20:00,"São Paulo"\n');
    assert.equal(table.rows[0]?.['team'], 'São Paulo');
  });
});