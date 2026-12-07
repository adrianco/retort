/**
 * Normalization helpers for team names and dates.
 *
 * The datasets disagree on team naming ("Palmeiras-SP" vs "Palmeiras" vs
 * "Sport Club Corinthians Paulista"), state suffixes, accents, and date
 * formats ("2023-09-24", "2012-05-19 18:30:00", "29/03/2003"). Everything
 * query-facing goes through these helpers so matching is consistent.
 */

/** Remove accents and convert to lowercase for comparison. */
export function stripAccents(s: string): string {
  return s
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "");
}

const STATE_RE = "(ac|al|am|ap|ba|ce|df|es|go|ma|mg|ms|mt|pa|pb|pe|pi|pr|rj|rn|ro|rr|rs|sc|se|sp|to)";
const STATE_SUFFIX_RE = new RegExp(`^(.*?)(?:\\s*[-–—]\\s*|\\s+)${STATE_RE}$`, "i");

/** Base names that are ambiguous without their state (Atlético-MG vs Atlético-PR). */
const AMBIGUOUS_BASES = new Set(["atletico", "america"]);

/** Known alias -> canonical lowercase key. Checked by substring on normalized name. */
const TEAM_ALIASES: Array<[string, string]> = [
  ["sport club corinthians paulista", "corinthians"],
  ["corinthians paulista", "corinthians"],
  ["sao bernardo", "sao bernardo fc"],
  ["santo andre", "sao bernardo fc"],
  ["atletico paranaense", "atletico pr"],
  ["atletico mineiro", "atletico mg"],
  ["atletico goianiense", "atletico go"],
  ["atletico mineiro fc", "atletico mg"],
  ["cruzeiro esporte clube", "cruzeiro"],
  ["cruzeiro hc", "cruzeiro"],
  ["ec bahia", "bahia"],
  ["esporte clube bahia", "bahia"],
  ["se palmeiras", "palmeiras"],
  ["sao paulo fc", "sao paulo"],
  ["sao paulo futebol clube", "sao paulo"],
  ["flamengo racing club", "flamengo"],
  ["fluminense football club", "fluminense"],
  ["clube de regatas", "vasco"],
  ["clube do regatas", "vasco"],
  ["vasco da gama", "vasco"],
  ["vasco gama", "vasco"],
  ["gama e futebol clube", "vasco"],
  ["botafogo football club", "botafogo"],
  ["botafogo de futebol e regatas", "botafogo"],
  ["gremio foot-ball porto alegrense", "gremio"],
  ["gremio fbpa", "gremio"],
  ["sport club do recife", "sport"],
  ["sport club recife", "sport"],
  ["internacional sport club limitation", "internacional"],
  ["sport club internacional", "internacional"],
  ["red bull bragantino", "bragantino"],
  ["bragantino fc", "bragantino"],
  ["ca paranaense", "atletico pr"],
  ["america fc", "america mg"],
  ["america mineiro", "america mg"],
  ["america rio", "america rj"],
  ["goias", "goias ec"],
  ["goias esportive club", "goias ec"],
  ["fortaleza entretenimento", "fortaleza"],
  ["fortaleza ec", "fortaleza"],
  ["ceara sporting club", "ceara"],
  ["ceara", "ceara"],
];

/**
 * Canonical normalized key for a team name.
 * Strips accents, punctuation, parentheticals and state suffixes (keeping the
 * state only when the base name is ambiguous, e.g. Atlético-MG vs Atlético-PR),
 * and maps known aliases to a shared key so "Palmeiras-SP", "Palmeiras" and
 * "SE Palmeiras" all collapse to "palmeiras".
 */
export function normalizeTeamName(raw: string): string {
  if (!raw) return "";
  let s = stripAccents(String(raw).trim().toLowerCase());

  // Remove parenthetical notes, e.g. "Boavista Sport Club (antigo ... ) - RJ".
  s = s.replace(/\([^)]*\)/g, " ");

  // Split a trailing state suffix off, if present.
  let base = s;
  let state = "";
  const sm = s.match(STATE_SUFFIX_RE);
  if (sm) {
    base = sm[1].trim();
    state = sm[2].toLowerCase();
  }

  // Normalize separators and drop punctuation like "S.E. Palmeiras".
  base = base.replace(/[_]/g, " ").replace(/[.]/g, " ").replace(/\s+/g, " ").trim();

  // The datasets spell Atlético both ways ("Atlético-MG" and "Athletico-PR").
  base = base.replace(/\bathletico\b/g, "atletico");

  // Alias pass (substring based).
  for (const [needle, canonical] of TEAM_ALIASES) {
    if (base.includes(needle)) {
      // Aliases already encode disambiguation; only append a raw state if the
      // canonical key itself is ambiguous.
      return AMBIGUOUS_BASES.has(canonical) && state ? `${canonical} ${state}` : canonical;
    }
  }

  // Strip generic noise words that don't disambiguate.
  base = base
    .replace(/\b(futebol|futebol clube|f c|fc|foot-ball|sport club|clube|esporte clube|esportive|esportivo|association)\b/g, " ")
    .replace(/\s+/g, " ")
    .trim();

  // Ambiguous bases keep their state so Atlético-MG ≠ Atlético-PR ≠ Atlético-GO.
  if (AMBIGUOUS_BASES.has(base) && state) return `${base} ${state}`;

  return base;
}

/**
 * Does a match team string correspond to the queried team?
 * Uses the normalized key plus a containment fallback for messy names.
 */
export function teamMatches(matchTeamRaw: string, queryRaw: string): boolean {
  const q = normalizeTeamName(queryRaw);
  if (!q) return false;
  const t = normalizeTeamName(matchTeamRaw);
  if (!t) return false;
  if (t === q) return true;
  // Containment with word boundaries, e.g. query "sport" vs "sport recife",
  // or "atletico" queries against full names.
  const qWords = q.split(" ").filter(Boolean);
  const tWords = t.split(" ").filter(Boolean);
  // Every query word must exactly match a team word, or be a prefix of one
  // (>= 4 chars, to avoid "santos" matching "San Lorenzo"). The reverse
  // direction (query word longer than team word) is NOT allowed.
  const allQInT = qWords.every((qw) =>
    tWords.some((tw) => tw === qw || (qw.length >= 4 && tw.startsWith(qw)))
  );
  return allQInT && qWords.length > 0;
}

/** Parse dates in ISO ("2023-09-24"), ISO-with-time, or Brazilian ("29/03/2003") format to YYYY-MM-DD. */
export function normalizeDate(raw: string | null | undefined): string | null {
  if (!raw) return null;
  const s = String(raw).trim();
  if (!s) return null;

  // ISO with optional time: 2012-05-19 18:30:00 or 2023-09-24T18:30
  let m = s.match(/^(\d{4})-(\d{2})-(\d{2})/);
  if (m) {
    const iso = `${m[1]}-${m[2]}-${m[3]}`;
    return isValidDateParts(+m[1], +m[2], +m[3]) ? iso : null;
  }

  // Brazilian: DD/MM/YYYY or DD/MM/YY
  m = s.match(/^(\d{2})\/(\d{2})\/(\d{2,4})/);
  if (m) {
    let year = +m[3];
    if (year < 100) year += year < 70 ? 2000 : 1900;
    const iso = `${year}-${m[2]}-${m[1]}`;
    return isValidDateParts(year, +m[2], +m[1]) ? iso : null;
  }

  return null;
}

function isValidDateParts(y: number, mo: number, d: number): boolean {
  if (mo < 1 || mo > 12 || d < 1 || d > 31) return false;
  const dt = new Date(Date.UTC(y, mo - 1, d));
  return dt.getUTCMonth() === mo - 1 && dt.getUTCDate() === d;
}

/** Extract an HH:MM time component if present. */
export function normalizeTime(raw: string | null | undefined): string | null {
  if (!raw) return null;
  const m = String(raw).match(/(\d{1,2}):(\d{2})/);
  if (!m) return null;
  return `${m[1].padStart(2, "0")}:${m[2]}`;
}