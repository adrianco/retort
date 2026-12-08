/**
 * Normalization helpers: team names, dates, numbers.
 *
 * Team-name normalization is the heart of cross-file matching. The six
 * datasets use wildly different conventions for the same club:
 *   "Palmeiras-SP" / "Palmeiras" / "Palmeiras - SP"
 *   "São Paulo" / "Sao Paulo-SP" / "Sao Paulo"
 *   "Atlético-MG" / "Atletico Mineiro" / "Atlético Mineiro - MG"
 *   "América FC (Minas Gerais)" (FIFA dataset)
 *
 * Algorithm:
 *   1. Strip accents, lowercase, remove parenthetical content (country-code
 *      parentheticals like "(URU)" are kept as tokens), dots/hyphens to spaces.
 *   2. Extract a trailing Brazilian state abbreviation (except ambiguous "AC",
 *      which is also a corporate suffix) or a trailing country code.
 *   3. Cut at "antigo" ("formerly") to collapse renamed-club variants.
 *   4. Strip leading/trailing corporate tokens (FC, EC, SC, Clube, ...).
 *   5. Alias lookup: the full normalized string (including state) is checked
 *      first; a state-less canonical is only ever produced through an explicit
 *      alias, so Botafogo-RJ / Botafogo-PB / Botafogo-SP stay distinct while
 *      "Botafogo-RJ" and bare "Botafogo" merge.
 *
 * Date parsing handles ISO ("2023-09-24"), ISO-with-time ("2012-05-19 18:30:00")
 * and Brazilian ("29/03/2003") formats; "NA"/"-"/empty become null.
 */

/** Brazilian state abbreviations (AC excluded from auto-detection: ambiguous). */
const STATE_ABBREVS = new Set([
  'al', 'ap', 'am', 'ba', 'ce', 'df', 'es', 'go', 'ma', 'mt', 'ms', 'mg',
  'pa', 'pb', 'pr', 'pe', 'pi', 'rj', 'rn', 'rs', 'ro', 'rr', 'sc', 'se', 'sp', 'to',
]);

/** Country suffixes seen in Libertadores team names. */
const COUNTRY_SUFFIXES = new Set(['uru', 'par', 'per', 'equ', 'ven', 'bol', 'chi']);

/** Tokens stripped from the end of a club name. */
const TRAILING_CORPORATE = new Set([
  'fc', 'cf', 'ec', 'ac', 'adc', 'aa', 'sc', 'sa', 'sd', 'ad', 'sport',
  'clube', 'club', 'futebol', 'esporte', 'desportos',
  // single-letter initials produced by dot removal ("Vitoria F. C.")
  'f', 'c', 'e', 's', 'd', 'g', 'l', 'm', 'p', 'r', 't', 'u', 'v',
]);

/** Phrases/tokens stripped from the start of a club name. */
const LEADING_PHRASES = ['sport club', 'esporte clube'];
const LEADING_TOKENS = new Set([
  'sport', 'esporte', 'clube', 'club', 'ec', 'fc', 'cf', 'sc', 'ca', 'aa', 'ad', 'adc',
]);

/**
 * Explicit alias table: normalized variant -> canonical key.
 * Keys are produced by steps 1-4 above (state included where extracted).
 * Entries are grouped: major-club merges first, then disambiguation guards.
 */
const ALIASES: Record<string, string> = {
  // --- major clubs: merge state-suffixed variants into the bare canonical ---
  'flamengo rj': 'flamengo',
  'palmeiras sp': 'palmeiras',
  'corinthians sp': 'corinthians',
  'corinthians paulista': 'corinthians',
  'sport club corinthians paulista': 'corinthians',
  'sao paulo sp': 'sao paulo',
  'sao paulo fc': 'sao paulo',
  'santos sp': 'santos',
  'vasco da gama rj': 'vasco',
  'vasco da gama': 'vasco',
  'botafogo rj': 'botafogo',
  'fluminense rj': 'fluminense',
  'gremio rs': 'gremio',
  'internacional rs': 'internacional',
  'cruzeiro mg': 'cruzeiro',
  'atletico mg': 'atletico-mg',
  'atletico mineiro': 'atletico-mg',
  'atletico mineiro mg': 'atletico-mg',
  'atletico pr': 'atletico-pr',
  'atletico paranaense': 'atletico-pr',
  'atletico paranaense pr': 'atletico-pr',
  'athletico paranaense': 'atletico-pr',
  'athletico paranaense pr': 'atletico-pr',
  'athletico pr': 'atletico-pr',
  'athletico': 'atletico-pr', // bare "Athletico" in Libertadores data = Athletico-PR
  'atletico go': 'atletico-go',
  'atletico goianiense': 'atletico-go',
  'america mg': 'america-mg',
  'america fc minas gerais': 'america-mg',
  'america rn': 'america-rn',
  'america fc natal': 'america-rn',
  'america de natal': 'america-rn',
  'america de natal rn': 'america-rn',
  'ceara ce': 'ceara',
  'ceara sporting club': 'ceara',
  'sport pe': 'sport',
  'sport recife': 'sport',
  'sport club do recife': 'sport',
  'do recife': 'sport',
  'recife': 'sport',
  'vitoria ba': 'vitoria',
  'parana pr': 'parana',
  'ca parana': 'parana',
  'chapecoense sc': 'chapecoense',
  'criciuma sc': 'criciuma',
  'avai sc': 'avai',
  'coritiba pr': 'coritiba',
  'figueirense sc': 'figueirense',
  'goias go': 'goias',
  'cuiaba mt': 'cuiaba',
  'ponte preta sp': 'ponte preta',
  'portuguesa sp': 'portuguesa',
  'portuguesa desportos': 'portuguesa',
  'juventude rs': 'juventude',
  'nautico pe': 'nautico',
  'nautico capibaribe': 'nautico',
  'csa al': 'csa',
  'c s a': 'csa',
  'abc rn': 'abc',
  'a b c': 'abc',
  'crb al': 'crb',
  'c r b': 'crb',
  'asa al': 'asa',
  'a s a': 'asa',
  'fortaleza ce': 'fortaleza',
  'bahia ba': 'bahia',
  'bragantino sp': 'bragantino',
  'red bull bragantino': 'bragantino',
  'red bull bragantino sp': 'bragantino',
  'guarani sp': 'guarani',
  'remo pa': 'remo',
  'clube do remo': 'remo',
  'paysandu pa': 'paysandu',
  'tupi mg': 'tupi',
  'tombense mg': 'tombense',
  'joinville sc': 'joinville',
  'brasiliense df': 'brasiliense',
  'vila nova go': 'vila nova',
  'sampaio correa ma': 'sampaio correa',
  'luverdense mt': 'luverdense',
  'ferroviaria sp': 'ferroviaria',
  'operario pr': 'operario-pr',
  'operario mt': 'operario-mt',
  'operario ms': 'operario-ms',
  'operario fc ms': 'operario-ms',
  'operario ferroviario esporte c pr': 'operario-pr',
  'ypiranga rs': 'ypiranga-rs',
  'ypiranga ap': 'ypiranga-ap',
  'santa cruz pe': 'santa cruz',
  'santa cruz fc': 'santa cruz',
  'santa cruz rn': 'santa cruz-rn',
  'santa cruz rs': 'santa cruz-rs',
  'atletico ac': 'atletico-ac',
  'atletico cearense': 'atletico-cearense',
  'atletico cearense ce': 'atletico-cearense',
  'fc atletico cearense': 'atletico-cearense',
  'ae altos': 'altos',
  'altos pi': 'altos',
  'ad confianca': 'confianca',
  'confianca se': 'confianca',
  'ec vitoria': 'vitoria',
  'ec bahia': 'bahia',
  'ec juventude': 'juventude',
  'moto club': 'moto club',
  'moto club ma': 'moto club',
  'moto clube': 'moto club',
  'moto club de sao luis': 'moto club',
  'river': 'river-pi',
  'river pi': 'river-pi',
  'boavista rj': 'boavista',
  'cr flamengo': 'flamengo',

  // --- São Paulo-state clubs: merge "X - SP" variants with bare spellings ---
  'santo andre sp': 'santo andre',
  'red bull brasil sp': 'red bull brasil',
  'novorizontino sp': 'novorizontino',
  'ituano sp': 'ituano',
  'mirassol sp': 'mirassol',
  'linense sp': 'linense',
  'noroeste sp': 'noroeste',
  'oeste sp': 'oeste',
  'sao bento sp': 'sao bento',
  'sao caetano sp': 'sao caetano',
  'votuporanguense sp': 'votuporanguense',
  'xv de piracicaba sp': 'xv de piracicaba',
  'inter de limeira sp': 'inter de limeira',
  'gremio barueri sp': 'gremio barueri',
  'paulista sp': 'paulista',
  'sao bernardo sp': 'sao bernardo',
  'audax sp': 'audax',
  'capivariano sp': 'capivariano',
  'guarulhos sp': 'guarulhos',
  'suzano sp': 'suzano',

  // --- variants that must stay DISTINCT from similar names ---
  'flamengo pi': 'flamengo-pi',
  'flamengo do piaui': 'flamengo-pi',
  'flamengo do piaui pi': 'flamengo-pi',
  'santos ap': 'santos-ap',
  'botafogo pb': 'botafogo-pb',
  'botafogo sp': 'botafogo-sp',
  'fluminense de feira': 'fluminense-de-feira',
  'fluminense de feira ba': 'fluminense-de-feira',
  'fluminense pi': 'fluminense-pi',
  'gremio novorizontino': 'novorizontino',
  'internacional sc': 'internacional-sc',
  'vitoria es': 'vitoria-es',
  'vitoria f c es': 'vitoria-es',
  'vitoria da conquista': 'vitoria-da-conquista',
  'vitoria da conquista ba': 'vitoria-da-conquista',
  'juventude ma': 'juventude-ma',
  'nautico rr': 'nautico-rr',
  'guarani ce': 'guarani-ce',
  'guarany de sobral': 'guarany-de-sobral',
  'guarany de sobral ce': 'guarany-de-sobral',
  'bragantino pa': 'bragantino-pa',
  'bahia de feira': 'bahia-de-feira',
  'bahia de feira ba': 'bahia-de-feira',
  'rio branco ac': 'rio branco',
  'rio branco es': 'rio-branco-es',
  'rio branco vn es': 'rio-branco-es',
  'portuguesa rj': 'portuguesa-rj',

  // --- FIFA-dataset club spellings ---
  'se palmeiras': 'palmeiras',
};

/** Curated display names for canonical keys that need accents/spelling care. */
const DISPLAY_OVERRIDES: Record<string, string> = {
  'atletico-mg': 'Atlético-MG',
  'atletico-pr': 'Atlético-PR',
  'atletico-go': 'Atlético-GO',
  'america-mg': 'América-MG',
  'america-rn': 'América-RN',
  'sao paulo': 'São Paulo',
  'gremio': 'Grêmio',
  'ceara': 'Ceará',
  'vitoria': 'Vitória',
  'vitoria-da-conquista': 'Vitória da Conquista',
  'parana': 'Paraná',
  'nautico': 'Náutico',
  'avai': 'Avaí',
  'criciuma': 'Criciúma',
  'cuiaba': 'Cuiabá',
  'goias': 'Goiás',
  'sampaio correa': 'Sampaio Corrêa',
  'foz do iguacu': 'Foz do Iguaçu',
  'vasco': 'Vasco da Gama',
  'sport': 'Sport Recife',
  'remo': 'Clube do Remo',
  'bragantino': 'Red Bull Bragantino',
};

/** Remove combining diacritical marks ("São Paulo" -> "Sao Paulo"). */
export function stripAccents(s: string): string {
  return s.normalize('NFD').replace(/[\u0300-\u036f]/g, '');
}

/** Lowercase + accent-strip + trim, for loose comparisons. */
export function foldText(s: string): string {
  return stripAccents(s).toLowerCase().trim();
}

interface NormalizedTeam {
  /** Canonical key used for matching (e.g. "flamengo", "atletico-mg"). */
  key: string;
  /** State abbreviation extracted from the name, if any. */
  state: string | null;
}

/**
 * Normalize a raw team/club name to a canonical matching key.
 * Empty input (e.g. FIFA free agents) yields an empty key.
 */
export function normalizeTeamName(raw: string): NormalizedTeam {
  if (!raw) return { key: '', state: null };
  let s = stripAccents(raw).toLowerCase();
  // Parentheticals: keep the content as tokens ("(Minas Gerais)" is meaningful,
  // "(antigo ...)" is handled by the antigo cut below, "(URU)" by country extraction).
  s = s.replace(/\(([^)]*)\)/g, ' $1 ');
  s = s.replace(/\./g, ' ');
  s = s.replace(/[-/_]/g, ' ');
  s = s.replace(/\s+/g, ' ').trim();
  if (!s) return { key: '', state: null };

  let tokens = s.split(' ');
  let state: string | null = null;
  let country: string | null = null;
  const last = tokens[tokens.length - 1] as string;
  if (tokens.length > 1 && last !== 'ac' && STATE_ABBREVS.has(last)) {
    state = tokens.pop() as string;
  } else if (tokens.length > 1 && COUNTRY_SUFFIXES.has(last)) {
    country = tokens.pop() as string;
  }

  // "Boavista Sport Club (antigo Esporte Clube Barreira)" -> cut at "antigo".
  const antigoIdx = tokens.indexOf('antigo');
  if (antigoIdx > 0) tokens = tokens.slice(0, antigoIdx);
  if (tokens.length === 0) return { key: '', state: null };

  const full = tokens.join(' ') + (state ? ` ${state}` : '') + (country ? ` ${country}` : '');
  if (Object.hasOwn(ALIASES, full)) return { key: ALIASES[full] as string, state };

  // Leading corporate phrases/tokens.
  while (tokens.length > 1) {
    const two = `${tokens[0]} ${tokens[1]}`;
    if (LEADING_PHRASES.includes(two)) {
      tokens = tokens.slice(2);
      continue;
    }
    if (LEADING_TOKENS.has(tokens[0] as string)) {
      tokens = tokens.slice(1);
      continue;
    }
    break;
  }
  // Trailing corporate tokens. Pure-initial names ("A.b.c.", "C.r.b.") are
  // skipped: their letters are the name itself and the alias table joins them.
  const allInitials = tokens.every((t) => t.length === 1);
  if (!allInitials) {
    while (tokens.length > 0 && TRAILING_CORPORATE.has(tokens[tokens.length - 1] as string)) {
      tokens.pop();
    }
  }
  if (tokens.length === 0) {
    // Safety: never return empty for non-empty input.
    return { key: full.replace(/\s+/g, ' ').trim(), state };
  }

  const base = tokens.join(' ');
  // Re-check aliases after corporate-token stripping: lets dotted initials
  // ("A.b.c. - RN" -> base "a b c" -> "abc") and renamed clubs ("Boavista
  // Sport Club (antigo ...) - RJ" -> "boavista rj") merge correctly.
  const suffix = state ?? country;
  const postFull = suffix ? `${base} ${suffix}` : base;
  if (Object.hasOwn(ALIASES, postFull)) return { key: ALIASES[postFull] as string, state };
  if (Object.hasOwn(ALIASES, base)) return { key: ALIASES[base] as string, state: null };
  if (suffix) return { key: `${base}-${suffix}`, state };
  return { key: base, state: null };
}

/** Convenience: canonical key only. */
export function teamKey(raw: string): string {
  return normalizeTeamName(raw).key;
}

/** Best-effort display name for a canonical key. */
export function displayTeamName(key: string): string {
  if (Object.hasOwn(DISPLAY_OVERRIDES, key)) return DISPLAY_OVERRIDES[key] as string;
  if (!key) return 'Unknown';
  return key
    .split(/[\s-]+/)
    .map((w) => (w.length > 0 ? (w[0] as string).toUpperCase() + w.slice(1) : w))
    .join(' ');
}

/** Parsed date/time from any of the dataset date formats. */
export interface ParsedDate {
  /** ISO YYYY-MM-DD or null. */
  date: string | null;
  /** HH:MM or null. */
  time: string | null;
}

const MISSINGS = new Set(['', 'na', '-', 'n/a', 'null']);

/**
 * Parse a date string in ISO ("2023-09-24"), ISO-with-time
 * ("2012-05-19 18:30:00") or Brazilian ("29/03/2003") format.
 */
export function parseDate(raw: string | null | undefined): ParsedDate {
  if (!raw) return { date: null, time: null };
  const s = raw.trim();
  if (MISSINGS.has(s.toLowerCase())) return { date: null, time: null };

  const valid = (y: string, m: string, d: string): boolean => {
    const mm = Number(m);
    const dd = Number(d);
    return mm >= 1 && mm <= 12 && dd >= 1 && dd <= 31 && Number(y) >= 1900 && Number(y) <= 2100;
  };
  const hhmm = (h?: string, mi?: string): string | null =>
    h !== undefined && mi !== undefined ? `${h.padStart(2, '0')}:${mi.padStart(2, '0')}` : null;

  // ISO: YYYY-MM-DD([ T]HH:MM[:SS])?
  let m = s.match(/^(\d{4})-(\d{2})-(\d{2})(?:[ T](\d{2}):(\d{2})(?::(\d{2}))?)?$/);
  if (m) {
    const [, y, mo, d, h, mi] = m;
    if (valid(y as string, mo as string, d as string)) {
      return { date: `${y}-${mo}-${d}`, time: hhmm(h, mi) };
    }
    return { date: null, time: null };
  }
  // Brazilian: DD/MM/YYYY([ HH:MM[:SS]])?
  m = s.match(/^(\d{2})\/(\d{2})\/(\d{4})(?:[ T](\d{2}):(\d{2})(?::(\d{2}))?)?$/);
  if (m) {
    const [, d, mo, y, h, mi] = m;
    if (valid(y as string, mo as string, d as string)) {
      return { date: `${y}-${mo}-${d}`, time: hhmm(h, mi) };
    }
    return { date: null, time: null };
  }
  // ISO with slashes: YYYY/MM/DD
  m = s.match(/^(\d{4})\/(\d{2})\/(\d{2})$/);
  if (m) {
    const [, y, mo, d] = m;
    if (valid(y as string, mo as string, d as string)) {
      return { date: `${y}-${mo}-${d}`, time: null };
    }
  }
  return { date: null, time: null };
}

/** Parse an integer; "NA", "-", "" and garbage become null. */
export function parseIntOrNull(raw: string | null | undefined): number | null {
  if (raw === null || raw === undefined) return null;
  const s = raw.trim();
  if (MISSINGS.has(s.toLowerCase())) return null;
  const n = Number(s);
  return Number.isFinite(n) ? Math.trunc(n) : null;
}

/** Parse a float; "NA", "-", "" and garbage become null. */
export function parseFloatOrNull(raw: string | null | undefined): number | null {
  if (raw === null || raw === undefined) return null;
  const s = raw.trim();
  if (MISSINGS.has(s.toLowerCase())) return null;
  const n = Number(s);
  return Number.isFinite(n) ? n : null;
}

/** Parse a 4-digit season year; anything else becomes null. */
export function parseSeason(raw: string | null | undefined): number | null {
  const n = parseIntOrNull(raw);
  if (n === null) return null;
  return n >= 1900 && n <= 2100 ? n : null;
}

/** Normalize a time like "20:00:00" to "20:00". */
export function normalizeTime(raw: string | null | undefined): string | null {
  if (!raw) return null;
  const m = raw.trim().match(/^(\d{1,2}):(\d{2})/);
  if (!m) return null;
  return `${(m[1] as string).padStart(2, '0')}:${m[2] as string}`;
}