/** Accent-insensitive normalization, team-name canonicalization, date parsing. */

export function stripAccents(s: string): string {
  return s.normalize("NFD").replace(/[\u0300-\u036f]/g, "");
}
export function normalizeText(s: string): string {
  return stripAccents(s).toLowerCase().replace(/[^a-z0-9]+/g, " ").trim().replace(/\s+/g, " ");
}

/** Long/official names -> short canonical display name. Keys are normalized. */
const TEAM_ALIASES: Record<string, string> = {
  "sport club corinthians paulista": "Corinthians",
  "sao paulo futebol clube": "São Paulo",
  "sao paulo fc": "São Paulo",
  "palmeiras": "Palmeiras",
  "athletico paranaense": "Athletico Paranaense",
  "athletico pr": "Athletico Paranaense",
  "atletico paranaense": "Athletico Paranaense",
  "club athletico paranaense": "Athletico Paranaense",
  "botafogo de futebol e regatas": "Botafogo",
  "botafogo fr": "Botafogo",
  "fluminense football club": "Fluminense",
  "fluminense fc": "Fluminense",
  "atletico mineiro": "Atlético Mineiro",
  "club atletico mineiro": "Atlético Mineiro",
  "cruzeiro esporte clube": "Cruzeiro",
  "gremio foot ball porto alegrense": "Grêmio",
  "gremio fbpa": "Grêmio",
  "sport club internacional": "Internacional",
  "santos fc": "Santos",
  "santos futebol clube": "Santos",
  "vasco da gama": "Vasco",
  "c r vasco da gama": "Vasco",
  "ec bahia": "Bahia",
  "esporte clube bahia": "Bahia",
  "fortaleza esporte clube": "Fortaleza",
  "sport recife": "Sport",
  "sport club do recife": "Sport",
  "criciuma ec": "Criciúma",
  "athletico": "Athletico Paranaense",
  "atletico mg": "Atlético Mineiro",
  "atletico go": "Atlético Goianiense",
  "atletico pr": "Athletico Paranaense",
  "atletico pa": "Atlético Acreano",
  "vasco rj": "Vasco",
  "botafogo rj": "Botafogo",
};

/** Strip " - SP", "-SP", " (URU)", "(ARG)", " FC" style suffixes; return canonical display. */
export function canonicalTeam(raw: string): string {
  let name = raw.trim().replace(/^\uFEFF/, "");
  name = name.replace(/\s*\([^)]*\)\s*$/, "");            // (URU), (antigo ...) handled below
  if (name.includes(" (antigo")) name = name.split(" (antigo")[0].trim();
  // State-qualified names where the suffix disambiguates (Atlético-MG vs -GO vs -PR).
  const stateMatch = /^(.+?)\s*-\s*([A-Z]{2})$/.exec(name);
  if (stateMatch) {
    const aliased = TEAM_ALIASES[normalizeText(`${stateMatch[1]} ${stateMatch[2]}`)];
    if (aliased) return aliased;
  }
  name = name.replace(/\s*-\s*[A-Z]{2}$/, "");            // Palmeiras-SP, América - MG
  name = name.replace(/\s*-\s*[A-Z]{2}\b.*$/, "");        // trailing state segment
  name = name.replace(/\s+(RJ|SP|MG|RS|PR|BA|PE|CE|GO|SC|ES|DF)$/, ""); // "Vasco Da Gama RJ"
  name = name.replace(/\s+/g, " ").trim();
  const key = normalizeText(name);
  if (TEAM_ALIASES[key]) return TEAM_ALIASES[key];
  // "X FC" -> X, but keep e.g. "São Paulo FC" via alias above; generic: drop trailing FC only if multiword
  if (/ fc$/i.test(name) && name.split(/\s+/).length > 1) name = name.replace(/\s*FC$/i, "").trim();
  return name;
}
export function teamKey(raw: string): string { return normalizeText(canonicalTeam(raw)); }

/** Parse ISO "2023-09-24 [18:30:00]", BR "29/03/2003", or "24/09/2023 20:00". Returns ISO yyyy-mm-dd or null. */
export function parseDate(raw: string | undefined): string | null {
  if (!raw) return null;
  const s = raw.trim();
  let m = /^(\d{4})-(\d{2})-(\d{2})/.exec(s);
  if (m) return `${m[1]}-${m[2]}-${m[3]}`;
  m = /^(\d{1,2})\/(\d{1,2})\/(\d{4})/.exec(s);
  if (m) return `${m[3]}-${m[2].padStart(2, "0")}-${m[1].padStart(2, "0")}`;
  const d = new Date(s);
  return Number.isNaN(d.getTime()) ? null : d.toISOString().slice(0, 10);
}
export function seasonOf(date: string | null, seasonField?: string | undefined): number | null {
  const n = seasonField ? Number.parseInt(seasonField, 10) : NaN;
  if (Number.isFinite(n)) return n;
  return date ? Number.parseInt(date.slice(0, 4), 10) : null;
}

/** Map a competition label/filter to a canonical competition name. */
export function canonicalCompetition(raw: string): string {
  const k = normalizeText(raw);
  if (k.includes("libertadores")) return "Copa Libertadores";
  if (k.includes("copa do brasil") || k === "brazilian cup" || k === "copa") return "Copa do Brasil";
  if (k.includes("serie b") || k === "serie b") return "Série B";
  if (k.includes("serie c")) return "Série C";
  if (k.includes("serie a") || k.includes("brasileirao") || k.includes("brasileiro")) return "Brasileirão";
  return raw.trim();
}
/** True if a match competition satisfies a (possibly partial) filter. */
export function competitionMatches(matchComp: string, filter: string): boolean {
  if (!filter) return true;
  return canonicalCompetition(matchComp) === canonicalCompetition(filter);
}

export const POSITION_GROUPS: Record<string, string[]> = {
  goalkeeper: ["GK"],
  defender: ["LB", "LCB", "CB", "RCB", "RB", "LWB", "RWB"],
  midfielder: ["LDM", "CDM", "RDM", "LM", "LCM", "CM", "RCM", "RM", "LAM", "CAM", "RAM"],
  forward: ["LS", "ST", "RS", "LW", "LF", "CF", "RF", "RW"],
};
export function positionInGroup(pos: string, group: string): boolean {
  const g = POSITION_GROUPS[group.toLowerCase()];
  return g ? g.includes(pos.toUpperCase()) : false;
}
