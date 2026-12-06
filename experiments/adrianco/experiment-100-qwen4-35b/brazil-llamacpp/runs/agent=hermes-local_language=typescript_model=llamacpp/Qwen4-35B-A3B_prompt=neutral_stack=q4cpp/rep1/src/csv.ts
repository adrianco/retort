/**
 * Minimal, dependency-free RFC 4180-style CSV parser.
 *
 * Handles the quirks present in the provided Kaggle datasets:
 *  - UTF-8 byte-order marks (fifa_data.csv starts with a BOM)
 *  - Quoted fields containing commas, escaped double quotes (""), and
 *    embedded newlines
 *  - CRLF and LF line endings
 *  - Trailing newlines producing empty final records
 */

/** Parse CSV text into a matrix of raw string cells. */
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
        if (text[i + 1] === '"') {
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
    if (c === '"') {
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
  if (field.length > 0 || row.length > 0) {
    row.push(field);
    rows.push(row);
  }
  return rows;
}

/**
 * Parse CSV text into objects keyed by header name.
 *
 * Empty header cells (e.g. the unnamed index column in fifa_data.csv) become
 * `__col<index>`. Whitespace is trimmed from headers and values; records that
 * are entirely empty are skipped.
 */
export function parseCsvRecords(text: string): Record<string, string>[] {
  const rows = parseCsv(text);
  if (rows.length === 0) return [];
  const headerRow = rows[0] as string[];
  const header = headerRow.map((h, idx) => (h.trim() === '' ? `__col${idx}` : h.trim()));
  const out: Record<string, string>[] = [];
  for (let r = 1; r < rows.length; r++) {
    const cells = rows[r] as string[];
    if (cells.every((c) => c.trim() === '')) continue;
    const obj: Record<string, string> = {};
    for (let c = 0; c < header.length; c++) {
      obj[header[c] as string] = (cells[c] ?? '').trim();
    }
    out.push(obj);
  }
  return out;
}
