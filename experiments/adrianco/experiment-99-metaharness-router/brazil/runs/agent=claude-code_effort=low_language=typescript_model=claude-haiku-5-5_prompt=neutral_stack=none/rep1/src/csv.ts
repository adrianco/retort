/**
 * Minimal RFC 4180 CSV parser (quoted fields, "" escapes, CRLF/LF, UTF-8 BOM).
 * Returns one object per data row keyed by the trimmed header names.
 */
export function parseCsv(text: string): Record<string, string>[] {
  const src = text.charCodeAt(0) === 0xfeff ? text.slice(1) : text;
  const rows: string[][] = [];
  let row: string[] = [];
  let field = "";
  let inQuotes = false;

  for (let i = 0; i < src.length; i++) {
    const c = src[i];
    if (inQuotes) {
      if (c === '"') {
        if (src[i + 1] === '"') {
          field += '"';
          i++;
        } else {
          inQuotes = false;
        }
      } else {
        field += c;
      }
    } else if (c === '"') {
      inQuotes = true;
    } else if (c === ",") {
      row.push(field);
      field = "";
    } else if (c === "\n" || c === "\r") {
      if (c === "\r" && src[i + 1] === "\n") i++;
      row.push(field);
      rows.push(row);
      row = [];
      field = "";
    } else {
      field += c;
    }
  }
  if (field !== "" || row.length > 0) {
    row.push(field);
    rows.push(row);
  }

  const nonBlank = rows.filter((r) => !(r.length === 1 && r[0] === ""));
  const [header, ...body] = nonBlank;
  if (!header) return [];
  const names = header.map((h) => h.trim());
  return body.map((r) =>
    Object.fromEntries(names.map((name, idx) => [name, (r[idx] ?? "").trim()])),
  );
}
