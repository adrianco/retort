/** CSV parsing + team-name / date normalisation (UTF-8, accents, state suffixes). */
export function parseCsv(text: string): Record<string, string>[] {
  const rows: string[][] = [];
  let row: string[] = [], field = "", inQuotes = false;
  const clean = text.replace(/^\uFEFF/, "");
  for (let i = 0; i < clean.length; i++) {
    const c = clean[i];
    if (inQuotes) {
      if (c === '"') { if (clean[i + 1] === '"') { field += '"'; i++; } else inQuotes = false; }
      else field += c;
    } else if (c === '"') inQuotes = true;
    else if (c === ",") { row.push(field); field = ""; }
    else if (c === "\n") { row.push(field); field = ""; rows.push(row); row = []; }
    else if (c === "\r") { /* skip, \n handles row end */ }
    else field += c;
  }
  if (field !== "" || row.length) { row.push(field); rows.push(row); }
  const nonEmpty = rows.filter(r => r.some(f => f.trim() !== ""));
  if (!nonEmpty.length) return [];
  const header = nonEmpty[0].map(h => h.trim());
  return nonEmpty.slice(1).map(r => {
    const obj: Record<string, string> = {};
    header.forEach((h, idx) => { obj[h] = (r[idx] ?? "").trim(); });
    return obj;
  });
}

export function stripAccents(s: string): string {
  return s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/ß/g, "ss");
}

/** Alias map applied AFTER accent-stripping / suffix removal. */
const ALIASES: Record<string, string> = {
  "athletico-pr": "athletico",
  "atletico-pr": "athletico",
  "athletico paranaense": "athletico",
  "atletico mineiro": "atletico mineiro",
  "atletico-mg": "atletico mineiro",
  "atletico-go": "atletico goianiense",
  "athletico": "athletico",
  "vasco": "vasco da gama",
  "vasco da gama rj": "vasco da gama",
  "botafogo rj": "botafogo",
  "ec bahia": "bahia",
  "sport recife": "sport",
  "sao paulo fc": "sao paulo",
  "sport club corinthians paulista": "corinthians",
  "sociedade esportiva palmeiras": "palmeiras",
  "fluminense football club": "fluminense",
  "club de regatas do flamengo": "flamengo",
  "america mg": "america",
  "america-mg": "america",
  "olimpia-par": "olimpia",
  "olimpia par": "olimpia",
  "penarol": "penarol",
  "red bull bragantino": "bragantino",
  "associacao chapecoense de futebol": "chapecoense",
  "esporte clube vitoria": "vitoria",
};

/**
 * Canonical key for a team name: accent-free, lower-cased, state suffix
 * (`-SP`, `(URU)`, ` - RJ`) and parenthetical qualifiers removed, aliases folded.
 * "São Paulo", "Sao Paulo-SP", "Sao Paulo FC" -> "sao paulo".
 * Display names keep their original spelling; only matching uses this key.
 */
const normCache = new Map<string, string>();
export function normalizeTeamName(raw: string | undefined | null): string {
  if (!raw) return "";
  const cached = normCache.get(raw);
  if (cached !== undefined) return cached;
  const result = normalizeTeamNameUncached(raw);
  if (normCache.size > 20000) normCache.clear();
  normCache.set(raw, result);
  return result;
}
function normalizeTeamNameUncached(raw: string): string {
  let s = stripAccents(String(raw)).toLowerCase().trim();
  // State-suffixed names where the suffix disambiguates (Atlético-MG vs -PR vs -GO).
  const fullKey = ALIASES[s];
  if (fullKey) return fullKey;
  // Drop parenthetical qualifiers: "(antigo ...)", "(URU)", "(PAR)"...
  s = s.replace(/\([^)]*\)/g, " ");
  s = s.replace(/\s*-\s*[a-z]{2,3}\s*$/, ""); // trailing -SP / -RJ / -EQU / -PAR
  s = s.replace(/\s+/g, " ").trim();
  return ALIASES[s] ?? s;
}

export function teamMatches(query: string, team: string): boolean {
  const q = normalizeTeamName(query), t = normalizeTeamName(team);
  if (!q || !t) return false;
  return q === t || t.includes(q) || q.includes(t);
}

export function parseDate(raw: string | undefined | null): string | null {
  if (!raw) return null;
  const s = String(raw).trim();
  const iso = /^(\d{4})-(\d{2})-(\d{2})/.exec(s);
  if (iso) return `${iso[1]}-${iso[2]}-${iso[3]}`;
  const br = /^(\d{1,2})\/(\d{1,2})\/(\d{4})/.exec(s);
  if (br) return `${br[3]}-${br[2].padStart(2, "0")}-${br[1].padStart(2, "0")}`;
  return null;
}

export function parseIntOrNull(v: string | undefined | null): number | null {
  if (v === undefined || v === null || v === "") return null;
  const n = parseInt(String(v), 10);
  return Number.isNaN(n) ? null : n;
}
export function parseNumOrNull(v: string | undefined | null): number | null {
  if (v === undefined || v === null || v === "") return null;
  const n = Number(String(v));
  return Number.isNaN(n) ? null : n;
}
export const round2 = (n: number): number => Math.round(n * 100) / 100;
export const pct = (num: number, den: number): number => (den === 0 ? 0 : round2((num / den) * 100));
