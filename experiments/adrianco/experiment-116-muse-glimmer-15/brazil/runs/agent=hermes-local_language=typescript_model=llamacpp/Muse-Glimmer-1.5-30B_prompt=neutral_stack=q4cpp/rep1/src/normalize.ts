/**
 * Text normalisation: accents, case, state suffixes, aliases, dates.
 * All matching in the query engine goes through these helpers so that
 * "São Paulo", "Sao Paulo", "Sao Paulo FC" and "São Paulo-SP" coincide.
 */

/** Lower-case, strip accents/diacritics, collapse whitespace. */
export function foldText(value: string): string {
  return value
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, " ")
    .trim()
    .replace(/\s+/g, " ");
}

const BRAZILIAN_STATES = new Set([
  "ac", "al", "am", "ap", "ba", "ce", "df", "es", "go", "ma", "mg", "ms",
  "mt", "pa", "pb", "pe", "pi", "pr", "rj", "rn", "ro", "rr", "rs", "sc",
  "se", "sp", "to",
]);

/** Bases that occur under several states (America-MG vs America-RN, Atlético-MG vs Atlético-PR...). */
const AMBIGUOUS_BASES = new Set(["america", "atletico"]);

/** Foreign country tags used as suffixes ("Barcelona-EQU", "Nacional-URU"). */
const COUNTRY_SUFFIXES = new Set([
  "arg", "bol", "bra", "chi", "col", "equ", "par", "per", "uru", "ven",
  "esp", "ita", "fra", "ger", "eng", "por", "nld", "usa", "mex", "jap",
  "kor", "chn", "aus", "can", "rus", "tur", "ukr", "sui", "swe", "nor",
]);

/** Folded name -> canonical team id. */
const ALIASES: Record<string, string> = {
  "palmeiras": "palmeiras",
  "sao paulo": "sao paulo", "sao paulo fc": "sao paulo",
  "atletico mineiro": "atletico-mineiro", "atletico mg": "atletico-mineiro",
  "athletico paranaense": "athletico-paranaense", "athletico pr": "athletico-paranaense",
  "atletico paranaense": "athletico-paranaense",
  "sport club corinthians paulista": "corinthians", "corinthians": "corinthians",
  "ec bahia": "bahia", "bahia": "bahia",
  "club de regatas do flamengo": "flamengo", "flamengo": "flamengo",
  "fluminense fc": "fluminense", "fluminense": "fluminense",
  "gremio": "gremio", "gremio fbpa": "gremio",
  "botafogo": "botafogo", "botafogo de futebol e regatas": "botafogo",
  "cruzeiro": "cruzeiro",
  "santos": "santos", "santos fc": "santos",
  "vasco": "vasco", "vasco da gama": "vasco", "club de regatas vasco da gama": "vasco",
  "internacional": "internacional", "sport club internacional": "internacional",
  "atletico goianiense": "atletico-goianiense", "atletico go": "atletico-goianiense",
  "atletico goiaba": "atletico-goianiense",
  "esporte clube bahia": "bahia",
  "fortaleza": "fortaleza", "fortaleza esporte clube": "fortaleza",
  "sport recife": "sport-recife", "sport": "sport-recife",
  "nautico": "nautico", "nautico capibaribe": "nautico",
  "america mg": "america-mg", "america mineiro": "america-mg",
  "america rn": "america-rn", "america natal": "america-rn",
  "gama": "gama", "goias": "goias", "goias esporte clube": "goias",
  "coritiba": "coritiba", "criciuma": "criciuma",
  "esporte clube figueirense": "figueirense", "figueirense": "figueirense",
  "ponte preta": "ponte preta",
  "sport club recife": "sport-recife", "sport club do recife": "sport-recife",
  "ceara sporting club": "ceara", "ceara": "ceara",
  "esporte clube vitoria": "vitoria", "vitoria": "vitoria",
  "athletico": "athletico-paranaense",
};

/**
 * Canonical team id for a raw name from any of the six files.
 * Strips parenthetical country tags ("Barcelona-EQU", "Nacional (URU)"),
 * trailing state suffixes ("Palmeiras-SP", "Flamengo - RJ"), and maps
 * known aliases. Ambiguous bases keep their state code.
 */
export function normalizeTeam(raw: string | null | undefined): string {
  if (!raw) return "";
  let s = raw.trim();
  // Parenthetical tags: "(URU)", "(antigo ...)" - drop parenthetical part.
  s = s.replace(/\s*\([^)]*\)\s*$/, "").trim();
  const folded = foldText(s);
  if (!folded) return "";
  // Split off a trailing two-letter state code, e.g. "palmeiras sp" / "flamengo rj".
  const parts = folded.split(" ");
  const last = parts[parts.length - 1];
  let base = folded;
  let state = "";
  if (parts.length > 1 && BRAZILIAN_STATES.has(last)) {
    state = last;
    base = parts.slice(0, -1).join(" ");
  } else if (parts.length > 1 && COUNTRY_SUFFIXES.has(last)) {
    base = parts.slice(0, -1).join(" ");
  }
  if (ALIASES[base]) {
    const canon = ALIASES[base];
    if (state && AMBIGUOUS_BASES.has(base) && !canon.includes("-") && canon !== "sport-recife") {
      return `${canon}-${state}`;
    }
    return canon;
  }
  // State-suffixed short names that need a state-specific canonical id.
  if (state && base === "atletico") {
    return { mg: "atletico-mineiro", pr: "athletico-paranaense", go: "atletico-goianiense", ba: "atletico-bahia" }[state] ?? `atletico-${state}`;
  }
  if (state && AMBIGUOUS_BASES.has(base)) return `${base}-${state}`;
  // Generic fallback: drop trailing club-type words.
  const cleaned = base
    .replace(/\b(esporte clube|futebol clube|sport club|club de regatas|fc|ec|sport|esporte)\b/g, "")
    .trim()
    .replace(/\s+/g, " ");
  if (ALIASES[cleaned]) return ALIASES[cleaned];
  if (state && AMBIGUOUS_BASES.has(cleaned)) return `${cleaned}-${state}`;
  return cleaned || base;
}

/** True if `query` (any variant) refers to the team identified by `id`. */
export function teamMatches(query: string, id: string): boolean {
  const q = normalizeTeam(query);
  return q.length > 0 && q === id;
}

/** Parse ISO ("2023-09-24"), datetime ("2012-05-19 18:30:00"), DD/MM/YYYY. */
export function parseDate(raw: string | null | undefined): Date | null {
  if (!raw) return null;
  const s = raw.trim();
  let m = s.match(/^(\d{4})-(\d{2})-(\d{2})/);
  if (m) return new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]));
  m = s.match(/^(\d{1,2})\/(\d{1,2})\/(\d{4})/);
  if (m) return new Date(Number(m[3]), Number(m[2]) - 1, Number(m[1]));
  const d = new Date(s);
  return Number.isNaN(d.getTime()) ? null : d;
}

export function isoDate(d: Date | null | undefined): string | null {
  if (!d) return null;
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

/** Season year from a match date, falling back to an explicit season field. */
export function seasonOf(date: Date | null, explicit?: string | null): number | null {
  if (explicit) {
    const y = Number.parseInt(explicit, 10);
    if (Number.isInteger(y) && y > 1900 && y < 2200) return y;
  }
  return date ? date.getFullYear() : null;
}

export function parseNumber(raw: string | null | undefined): number | null {
  if (raw == null || String(raw).trim() === "") return null;
  const n = Number(raw);
  return Number.isFinite(n) ? n : null;
}

/** Map a free-form competition label to the canonical competition name. */
export function normalizeCompetition(raw: string | null | undefined): string {
  const f = foldText(raw ?? "");
  if (f.includes("brasileirao") || f.includes("serie a") || f.includes("campeonato brasileiro")) return "Brasileirão";
  if (f.includes("serie b")) return "Serie B";
  if (f.includes("serie c")) return "Serie C";
  if (f.includes("copa do brasil") || f.includes("brazilian cup")) return "Copa do Brasil";
  if (f.includes("libertadores")) return "Copa Libertadores";
  if (f.includes("recopa")) return "Recopa Sudamericana";
  if (f.includes("sudamericana")) return "Copa Sudamericana";
  if (f.includes("copa")) return "Copa do Brasil";
  return raw?.trim() || "Unknown";
}

export type PositionGroup = "goalkeeper" | "defender" | "midfielder" | "forward";

export function positionGroup(position: string | null | undefined): PositionGroup | null {
  const p = (position ?? "").trim().toUpperCase();
  if (!p) return null;
  if (p === "GK") return "goalkeeper";
  if (/(^|_)(LB|LCB|CB|RCB|RB|LWB|RWB)/.test(p) || ["LB", "LCB", "CB", "RCB", "RB", "LWB", "RWB"].includes(p)) return "defender";
  if (["LS", "ST", "RS", "LW", "LF", "CF", "RF", "RW", "LAM", "CAM", "RAM"].includes(p)) return "forward";
  if (["LM", "LCM", "CM", "RCM", "RM", "LDM", "CDM", "RDM"].includes(p)) return "midfielder";
  return null;
}

/** Traditional Brazilian rival pairs, as canonical team ids. */
export const DERBIES: ReadonlyArray<readonly [string, string]> = [
  ["flamengo", "fluminense"],
  ["palmeiras", "corinthians"],
  ["sao paulo", "palmeiras"],
  ["sao paulo", "corinthians"],
  ["atletico-mineiro", "cruzeiro"],
  ["gremio", "internacional"],
  ["botafogo", "flamengo"],
  ["vasco", "fluminense"],
  ["athletico-paranaense", "coritiba"],
  ["bahia", "vitoria"],
  ["santos", "palmeiras"],
];
