/**
 * Minimal RFC 4180 CSV parser.
 *
 * Handles the quirks present in the Kaggle datasets: UTF-8 BOM, CRLF and LF
 * line endings, quoted fields containing commas / newlines / escaped quotes,
 * and rows with missing or extra trailing columns.
 */

import { readFileSync } from 'node:fs';

/** Parse CSV text into a table of string arrays. */
export function parseCsv(text: string): string[][] {
  // Strip UTF-8 BOM if present (fifa_data.csv starts with one).
  if (text.charCodeAt(0) === 0xfeff) text = text.slice(1);

  const rows: string[][] = [];
  let row: string[] = [];
  let field = '';
  let inQuotes = false;
  let i = 0;

  const pushField = (): void => {
    row.push(field);
    field = '';
  };
  const pushRow = (): void => {
    pushField();
    rows.push(row);
    row = [];
  };

  while (i < text.length) {
    const ch = text[i] as string;
    if (inQuotes) {
      if (ch === '"') {
        if (text[i + 1] === '"') {
          // Escaped quote ("") -> literal quote.
          field += '"';
          i += 2;
          continue;
        }
        inQuotes = false;
        i += 1;
        continue;
      }
      field += ch;
      i += 1;
      continue;
    }
    if (ch === '"' && field === '') {
      inQuotes = true;
      i += 1;
      continue;
    }
    if (ch === ',') {
      pushField();
      i += 1;
      continue;
    }
    if (ch === '\r') {
      // Treat CRLF and lone CR as line endings.
      if (text[i + 1] === '\n') i += 1;
      pushRow();
      i += 1;
      continue;
    }
    if (ch === '\n') {
      pushRow();
      i += 1;
      continue;
    }
    field += ch;
    i += 1;
  }
  // Flush a final row that is not newline-terminated.
  if (field !== '' || row.length > 0) pushRow();

  return rows;
}

/** A parsed CSV file: header names plus one object per data row. */
export interface CsvTable {
  headers: string[];
  rows: Array<Record<string, string>>;
}

/**
 * Parse CSV text into { headers, rows } objects keyed by header name.
 * Short rows are padded with empty strings; extra columns are ignored.
 */
export function parseCsvTable(text: string): CsvTable {
  const table = parseCsv(text);
  const headerRow = table.shift() ?? [];
  const headers = headerRow.map((h) => h.trim());
  const rows: Array<Record<string, string>> = [];
  for (const cells of table) {
    // Skip completely blank lines.
    if (cells.length === 1 && (cells[0] ?? '').trim() === '') continue;
    const obj: Record<string, string> = {};
    headers.forEach((h, idx) => {
      obj[h] = (cells[idx] ?? '').trim();
    });
    rows.push(obj);
  }
  return { headers, rows };
}

/** Read a CSV file from disk (UTF-8) and parse it into a table. */
export function readCsvTable(path: string): CsvTable {
  return parseCsvTable(readFileSync(path, 'utf8'));
}