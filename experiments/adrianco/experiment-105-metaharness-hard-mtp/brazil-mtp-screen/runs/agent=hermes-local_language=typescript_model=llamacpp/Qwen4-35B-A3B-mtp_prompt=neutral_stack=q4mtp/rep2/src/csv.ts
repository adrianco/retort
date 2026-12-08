/**
 * Minimal, dependency-free CSV parser.
 *
 * Handles the quirks present in the Kaggle datasets:
 *  - UTF-8 BOM (fifa_data.csv starts with ﻿)
 *  - CRLF and LF line endings (novo_campeonato_brasileiro.csv uses CRLF)
 *  - Quoted fields containing commas, quotes ("" escapes) and newlines
 *  - Embedded empty header names (fifa_data.csv has a leading unnamed column)
 *  - Trailing blank lines
 */

/** Parse CSV text into a matrix of raw string fields. */
export function parseCsv(text: string): string[][] {
  if (text.charCodeAt(0) === 0xfeff) text = text.slice(1); // strip BOM
  const rows: string[][] = [];
  let row: string[] = [];
  let field = '';
  let inQuotes = false;
  let i = 0;
  const n = text.length;

  while (i < n) {
    const c = text[i] as string;
    if (inQuotes) {
      if (c === '"') {
        if (i + 1 < n && text[i + 1] === '"') {
          field += '"';
          i += 2;
          continue;
        }
        inQuotes = false;
        i += 1;
        continue;
      }
      field += c;
      i += 1;
      continue;
    }
    if (c === '"' && field === '') {
      inQuotes = true;
      i += 1;
      continue;
    }
    if (c === ',') {
      row.push(field);
      field = '';
      i += 1;
      continue;
    }
    if (c === '\r') {
      // Treat CR as part of CRLF; a lone CR is ignored.
      i += 1;
      continue;
    }
    if (c === '\n') {
      row.push(field);
      rows.push(row);
      row = [];
      field = '';
      i += 1;
      continue;
    }
    field += c;
    i += 1;
  }
  if (field !== '' || row.length > 0) {
    row.push(field);
    rows.push(row);
  }
  // Drop rows that are entirely blank (e.g. trailing newline artefacts).
  return rows.filter((r) => !(r.length === 1 && r[0] === ''));
}

/** A CSV file parsed into header + row objects keyed by header name. */
export interface CsvTable {
  headers: string[];
  rows: Array<Record<string, string>>;
}

/** Parse CSV text into { headers, rows } with header-keyed row objects. */
export function parseCsvTable(text: string): CsvTable {
  const matrix = parseCsv(text);
  if (matrix.length === 0) return { headers: [], rows: [] };
  const headers = (matrix[0] as string[]).map((h) => h.trim());
  const rows: Array<Record<string, string>> = [];
  for (let r = 1; r < matrix.length; r += 1) {
    const cells = matrix[r] as string[];
    const obj: Record<string, string> = {};
    for (let c = 0; c < headers.length; c += 1) {
      const header = headers[c] as string;
      if (header === '') continue; // skip unnamed columns (fifa index column)
      obj[header] = cells[c] !== undefined ? (cells[c] as string) : '';
    }
    rows.push(obj);
  }
  return { headers, rows };
}