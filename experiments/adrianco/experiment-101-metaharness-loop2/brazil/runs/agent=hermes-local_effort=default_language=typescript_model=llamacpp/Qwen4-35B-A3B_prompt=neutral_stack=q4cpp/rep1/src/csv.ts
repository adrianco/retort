/**
 * Minimal CSV parser tuned for the Kaggle datasets used by this project.
 *
 * Handles:
 *  - quoted fields (including escaped double quotes "" inside quotes)
 *  - embedded commas/newlines inside quoted fields
 *  - UTF-8 BOM on the first header cell
 *  - CRLF and LF line endings
 *  - blank trailing lines
 */

export interface CsvTable {
  headers: string[];
  rows: string[][];
}

export function parseCsv(text: string): CsvTable {
  // Strip BOM if present.
  if (text.charCodeAt(0) === 0xfeff) text = text.slice(1);

  const rows: string[][] = [];
  let field = "";
  let record: string[] = [];
  let inQuotes = false;
  let i = 0;

  const pushField = () => {
    record.push(field);
    field = "";
  };
  const pushRecord = () => {
    pushField();
    // Skip completely empty lines.
    if (record.length > 1 || record[0] !== "") rows.push(record);
    record = [];
  };

  while (i < text.length) {
    const ch = text[i];
    if (inQuotes) {
      if (ch === '"') {
        if (text[i + 1] === '"') {
          field += '"';
          i += 2;
          continue;
        }
        inQuotes = false;
        i++;
        continue;
      }
      field += ch;
      i++;
      continue;
    }

    if (ch === '"') {
      inQuotes = true;
      i++;
      continue;
    }
    if (ch === ",") {
      pushField();
      i++;
      continue;
    }
    if (ch === "\r") {
      if (text[i + 1] === "\n") i++;
      pushRecord();
      i++;
      continue;
    }
    if (ch === "\n") {
      pushRecord();
      i++;
      continue;
    }
    field += ch;
    i++;
  }

  // Flush any trailing field/record (file not ending in newline).
  if (field !== "" || record.length > 0) pushRecord();

  if (rows.length === 0) return { headers: [], rows: [] };
  const headers = rows[0].map((h) => h.trim());
  return { headers, rows: rows.slice(1) };
}

/** Parse a CSV file path into a table (synchronous). */
export function loadCsv(path: string): CsvTable {
  // Lazy import to keep this module test-friendly without fs in odd contexts.
  // eslint-disable-next-line @typescript-eslint/no-var-requires
  const fs = require("node:fs") as typeof import("node:fs");
  return parseCsv(fs.readFileSync(path, "utf8"));
}

/**
 * Build a lookup object mapping header name -> value for one row.
 * Missing/short rows yield undefined for absent columns.
 */
export function rowToObject(headers: string[], row: string[]): Record<string, string> {
  const obj: Record<string, string> = {};
  for (let c = 0; c < headers.length; c++) obj[headers[c]] = row[c] ?? "";
  return obj;
}

export function toInt(v: string | undefined): number | null {
  if (v === undefined || v === null) return null;
  const s = String(v).trim();
  if (s === "") return null;
  const n = parseInt(s, 10);
  return Number.isFinite(n) ? n : null;
}

export function toFloat(v: string | undefined): number | null {
  if (v === undefined || v === null) return null;
  const s = String(v).trim();
  if (s === "") return null;
  const n = parseFloat(s);
  return Number.isFinite(n) ? n : null;
}