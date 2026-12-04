/**
 * Team-name and text normalization so that "Palmeiras-SP", "Palmeiras",
 * "Sociedade Esportiva Palmeiras" and "palmeiras" all resolve to one key.
 */

/** Lowercases and strips diacritics: "São Paulo" -> "sao paulo". */
export function normalizeText(s: string): string {
  return s
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .toLowerCase()
    .replace(/\s+/g, " ")
    .trim();
}

// Known collisions / full-name variants that generic stripping cannot resolve.
const ALIASES: Record<string, string> = {
  // State codes are stripped from keys, so state-distinguished clubs (Atlético-MG/PR/GO)
  // share the key "atletico" unless a full name is given; the paranaense club is special-cased.
  "atletico paranaense": "athletico",
  "athletico paranaense": "athletico",
  "gremio foot-ball porto alegrense": "gremio",
  "gremio foot ball porto alegrense": "gremio",
  "sport club do recife": "sport",
  "sport club corinthians paulista": "corinthians",
};

const PREFIXES = [
  "sport club ",
  "sociedade esportiva ",
  "clube de regatas do ",
  "clube atletico ",
  "associacao atletica ",
  "esporte clube ",
  "club ",
  "clube ",
];

const SUFFIXES = [
  " futebol clube",
  " football club",
  " foot-ball clube",
  " foot-ball",
  " esporte clube",
  " sport club",
  " paulista",
  " fc",
];

/** Removes "(antigo ...)" notes and trailing state suffixes, keeping the readable name. */
export function cleanTeamName(raw: string): string {
  return raw
    .replace(/\s*\([^)]*\)/g, "")
    .replace(/\s*-\s*[A-Z]{2}$/, "")
    .replace(/(\S)\s+[A-Z]{2}$/, "$1")
    .replace(/\s+/g, " ")
    .trim();
}

/** Canonical lowercase key used for all team matching. */
export function normalizeTeam(raw: string): string {
  const cleaned = normalizeText(cleanTeamName(raw));
  if (ALIASES[cleaned]) return ALIASES[cleaned];

  let key = cleaned;
  for (const p of PREFIXES) {
    if (key.startsWith(p)) {
      key = key.slice(p.length);
      break;
    }
  }
  let changed = true;
  while (changed) {
    changed = false;
    for (const s of SUFFIXES) {
      if (key.endsWith(s) && key.length > s.length) {
        key = key.slice(0, -s.length);
        changed = true;
      }
    }
  }
  return key.trim() || cleaned;
}
