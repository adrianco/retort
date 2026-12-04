/**
 * Parses the date formats present in the datasets into ISO "YYYY-MM-DD".
 * Supported: "2023-09-24", "2012-05-19 18:30:00", "29/03/2003".
 * Returns null for anything unparseable or an impossible calendar date.
 */
export function parseDate(raw: string): string | null {
  const s = raw.trim();
  let m = /^(\d{4})-(\d{1,2})-(\d{1,2})(?:$|[ T])/.exec(s);
  if (m) return toIsoIfValid(m[1], m[2], m[3]);
  m = /^(\d{1,2})\/(\d{1,2})\/(\d{4})/.exec(s);
  if (m) return toIsoIfValid(m[3], m[2], m[1]);
  return null;
}

export function yearOf(isoDate: string): number {
  return Number(isoDate.slice(0, 4));
}

function toIsoIfValid(y: string, mo: string, d: string): string | null {
  const iso = `${y}-${mo.padStart(2, "0")}-${d.padStart(2, "0")}`;
  const dt = new Date(`${iso}T00:00:00Z`);
  if (Number.isNaN(dt.getTime()) || dt.toISOString().slice(0, 10) !== iso) return null;
  return iso;
}
