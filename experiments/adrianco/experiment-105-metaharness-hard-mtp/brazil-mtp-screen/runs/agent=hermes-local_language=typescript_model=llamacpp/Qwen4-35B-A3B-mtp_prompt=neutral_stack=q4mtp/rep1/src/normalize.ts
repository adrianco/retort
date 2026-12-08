/**
 * Name and date normalisation.
 *
 * The datasets spell the same club in many ways:
 *   "Palmeiras-SP", "Palmeiras", "palmeiras"
 *   "Atlético-MG", "Atletico Mineiro", "America MG" (América), "Atlético - MG"
 *   "Sport Club Corinthians Paulista", "Corinthians-SP"
 *   "Grêmio" vs "Gremio", "São Paulo" vs "Sao Paulo" (accent folding)
 *   "Ceará Sporting Club" (FIFA club field) vs "Ceara-CE"
 *
 * normalizeTeam() reduces all of these to a canonical key plus an optional
 * state/region code, and teamsMatch() compares a stored team against a query
 * with soft state handling ("Botafogo-RJ" matches "Botafogo-RJ" exactly;
 * a bare "Botafogo" matches any Botafogo).
 *
 * Date handling covers the three formats in the data:
 *   "2012-05-19 18:30:00", "2023-09-24", "29/03/2003".
 */

import type { CompetitionFamily, PositionFamily, TeamRef } from './types.ts';

/** Brazilian state codes (UF) plus the foreign region codes seen in Libertadores data. */
const REGIONS = new Set([
  'ac', 'al', 'am', 'ap', 'ba', 'ce', 'df', 'es', 'go', 'ma', 'mt', 'ms', 'mg',
  'pa', 'pb', 'pr', 'pe', 'pi', 'rj', 'rn', 'rs', 'ro', 'rr', 'sc', 'sp', 'se',
  'to',
  // Foreign codes appearing in Copa Libertadores team names:
  'uru', 'par', 'equ', 'chi', 'arg', 'col', 'ven',
]);

/** Trailing club-type tokens/phrases stripped from team names. */
const TRAIL_PHRASES = [
  'esporte clube', 'sport club', 'sporting club', 'futebol clube',
  'clube de futebol', 'football club', 'de futebol', 'esporte club',
];
const TRAIL_TOKENS = new Set([
  'fc', 'ec', 'sc', 'se', 'adb', 'futebol', 'clube', 'esporte', 'saf', 'sa',
]);

/** Leading club-type tokens/phrases stripped from team names. */
const LEAD_PHRASES = [
  'sport club', 'sporting club', 'esporte clube', 'clube de futebol',
  'football club', 'clube',
];
const LEAD_TOKENS = new Set(['ec', 'sc', 'se', 'ac', 'ca', 'ad', 'aa', 'cr', 'cd', 'ge', 'as']);

/**
 * Base-name aliases: different surface forms of the same club that survive
 * tokenisation (e.g. "Atlético Paranaense" vs "Atlético-PR").
 */
const ALIASES: Record<string, string> = {
  'vasco da gama': 'vasco',
  'corinthians paulista': 'corinthians',
  'atletico paranaense': 'atletico-paranaense',
  'atletico mineiro': 'atletico-mineiro',
  'atletico goianiense': 'atletico-goianiense',
  'america mineiro': 'america-mineiro',
  'america de natal': 'america-rn',
  'america fc natal': 'america-rn',
  'sport recife': 'sport',
  'red bull bragantino': 'bragantino',
  'atletico cearense': 'atletico-ce',
  'fc atletico cearense': 'atletico-ce',
  'clube do remo': 'remo',
  'ceara sporting': 'ceara',
};

/**
 * Bases that carry a state which changes the club's identity in a known way:
 * Atlético-PR = Atlético Paranaense, América-MG = América Mineiro, etc.
 */
const STATEFUL_BASES: Record<string, Record<string, string>> = {
  atletico: { pr: 'paranaense', mg: 'mineiro', go: 'goianiense' },
  america: { mg: 'mineiro' },
};

/** Remove accents/diacritics: "Grêmio" -> "Gremio", "São Paulo" -> "Sao Paulo". */
export function stripAccents(s: string): string {
  return s.normalize('NFD').replace(/[\u0300-\u036f]/g, '');
}

/** Lowercase + accent-fold + collapse whitespace, for loose comparisons. */
export function foldText(s: string): string {
  return stripAccents(s).toLowerCase().replace(/\s+/g, ' ').trim();
}

/**
 * Normalise a team name (or a user query) into a canonical reference.
 * Works for stored names and query strings alike.
 */
export function normalizeTeam(raw: string): TeamRef {
  const original = (raw ?? '').trim();
  if (original === '') {
    return { raw: '', display: '', key: '', state: null };
  }

  // 1. Pull out parentheticals. Short region codes become the state
  //    ("Nacional (URU)"); annotations are dropped ("...(antigo ...) - RJ").
  let state: string | null = null;
  let s = original.replace(/\(([^)]*)\)/g, (_m, inner: string) => {
    const code = inner.trim().toLowerCase();
    if (REGIONS.has(code)) {
      state = code;
      return ' ';
    }
    return ' ';
  });

  // 2. Fold accents, lowercase, strip punctuation (dots, hyphens, quotes).
  s = stripAccents(s).toLowerCase();
  s = s.replace(/[^a-z0-9\s]/g, ' ');
  s = s.replace(/\s+/g, ' ').trim();

  // 3. Tokenise.
  let tokens = s.split(' ').filter((t) => t !== '');

  // 4. Strip leading club-type prefixes (keep at least one token).
  while (tokens.length > 1) {
    const head = tokens[0] as string;
    const joined2 = `${head} ${tokens[1] ?? ''}`;
    const phrase = LEAD_PHRASES.find(
      (p) => p === head || (p.split(' ').length === 2 && p === joined2),
    );
    if (phrase !== undefined || LEAD_TOKENS.has(head)) {
      if (phrase !== undefined && phrase.includes(' ')) tokens = tokens.slice(2);
      else tokens = tokens.slice(1);
    } else {
      break;
    }
  }

  // 5. Extract a trailing state/region code ("palmeiras sp" -> state "sp").
  //    Done before suffix stripping so that "Boavista Sport Club - RJ" works.
  if (tokens.length > 1) {
    const last = tokens[tokens.length - 1] as string;
    if (REGIONS.has(last)) {
      if (state === null) state = last;
      tokens = tokens.slice(0, -1);
    }
  }

  // 6. Strip trailing club-type suffixes (phrases first, then single tokens).
  let stripped = true;
  while (stripped && tokens.length > 1) {
    stripped = false;
    for (const phrase of TRAIL_PHRASES) {
      const words = phrase.split(' ');
      if (tokens.length >= words.length) {
        const tail = tokens.slice(-words.length).join(' ');
        if (tail === phrase) {
          tokens = tokens.slice(0, -words.length);
          stripped = true;
          break;
        }
      }
    }
    if (stripped) continue;
    const tail = tokens[tokens.length - 1] as string;
    if (TRAIL_TOKENS.has(tail)) {
      tokens = tokens.slice(0, -1);
      stripped = true;
    }
  }

  // 7. Fold "athletico" -> "atletico" (both spellings are used historically).
  tokens = tokens.map((t) => (t === 'athletico' ? 'atletico' : t));

  // 8. Join initial-style names: "c r b" -> "crb", "a s a" -> "asa".
  if (tokens.length > 1 && tokens.every((t) => t.length === 1)) {
    tokens = [tokens.join('')];
  }

  let base = tokens.join(' ');
  base = ALIASES[base] ?? base;

  // 9. Stateful bases: "atletico" + "pr" -> "atletico-paranaense".
  let key = base;
  if (state !== null && Object.hasOwn(STATEFUL_BASES, base)) {
    const slug = (STATEFUL_BASES[base] as Record<string, string>)[state] ?? state;
    key = `${base}-${slug}`;
  }

  // Display name: original with parenthetical annotations removed.
  const display = original.replace(/\([^)]*\)/g, '').replace(/\s+/g, ' ').trim();

  return { raw: original, display, key, state };
}

/**
 * Compare a stored team against a query reference.
 * Keys must match exactly; states are matched softly — a query without a
 * state matches any state, and a query with a state only matches the same
 * state (or teams whose state is unknown).
 */
export function teamsMatch(team: TeamRef, query: TeamRef): boolean {
  if (query.key === '') return true;
  if (team.key !== query.key) return false;
  if (query.state === null) return true;
  if (team.state === null) return true;
  return team.state === query.state;
}

/** True when the team reference is a real (non-empty) entity. */
export function isValidTeam(team: TeamRef): boolean {
  return team.key !== '';
}

/** Parsed date components. */
export interface ParsedDate {
  /** ISO "YYYY-MM-DD" or null. */
  date: string | null;
  /** "HH:MM" or null. */
  time: string | null;
}

const pad2 = (n: number): string => String(n).padStart(2, '0');

/**
 * Parse the date formats found in the datasets:
 *   "2012-05-19 18:30:00" | "2023-09-24" | "29/03/2003" | "" | "NA"
 */
export function parseDate(value: string | null | undefined): ParsedDate {
  const s = (value ?? '').trim();
  if (s === '' || s === 'NA' || s === '-' || s === 'null') return { date: null, time: null };

  // ISO-like: YYYY-MM-DD optionally followed by a time.
  let m = /^(\d{4})-(\d{2})-(\d{2})(?:[ T]+(\d{2}):(\d{2})(?::\d{2})?)?$/.exec(s);
  if (m) {
    const [, y, mo, d, hh, mi] = m;
    if (!validDate(y as string, mo as string, d as string)) return { date: null, time: null };
    return { date: `${y}-${mo}-${d}`, time: hh && mi ? `${hh}:${mi}` : null };
  }

  // Brazilian: DD/MM/YYYY (also tolerate DD/MM/YY and DD-MM-YYYY).
  m = /^(\d{1,2})[/-](\d{1,2})[/-](\d{2,4})$/.exec(s);
  if (m) {
    let [, d, mo, y] = m;
    if ((y as string).length === 2) y = `20${y}`;
    d = (d as string).padStart(2, '0');
    mo = (mo as string).padStart(2, '0');
    if (!validDate(y as string, mo, d)) return { date: null, time: null };
    return { date: `${y}-${mo}-${d}`, time: null };
  }

  return { date: null, time: null };
}

function validDate(y: string, mo: string, d: string): boolean {
  const year = Number(y);
  const month = Number(mo);
  const day = Number(d);
  if (!Number.isFinite(year) || month < 1 || month > 12 || day < 1 || day > 31) return false;
  if (year < 1900 || year > 2100) return false;
  const daysInMonth = new Date(Date.UTC(year, month, 0)).getUTCDate();
  return day <= daysInMonth;
}

/** Parse an integer, returning null for "NA", "-", "", or non-numeric values. */
export function parseNullableInt(value: string | null | undefined): number | null {
  const s = (value ?? '').trim();
  if (s === '' || s === 'NA' || s === '-' || s === 'null') return null;
  const n = Number(s);
  if (!Number.isFinite(n)) return null;
  return Math.trunc(n);
}

/** Parse a float, returning null for missing/invalid values. */
export function parseNullableFloat(value: string | null | undefined): number | null {
  const s = (value ?? '').trim();
  if (s === '' || s === 'NA' || s === '-' || s === 'null') return null;
  const n = Number(s);
  return Number.isFinite(n) ? n : null;
}

/** Parse a season year; "NA" and friends become null. */
export function parseSeason(value: string | null | undefined): number | null {
  const s = (value ?? '').trim();
  if (!/^\d{4}$/.test(s)) return null;
  return Number(s);
}

/**
 * Map a free-text competition query onto a competition family.
 * Returns 'all' for empty/"all" input, null when the value is not recognised
 * (callers should then report the unknown competition rather than guess).
 */
export function resolveCompetitionFamily(input: string | null | undefined): CompetitionFamily | 'all' | null {
  const s = foldText(input ?? '');
  if (s === '' || s === 'all' || s === '*' || s === 'any') return 'all';
  const compact = s.replace(/[^a-z0-9]/g, '');
  const exact: Record<string, CompetitionFamily> = {
    brasileirao: 'brasileirao',
    seriea: 'brasileirao',
    brasileiraoseriea: 'brasileirao',
    serieadobr: 'brasileirao',
    campeonatobrasileiro: 'brasileirao',
    a: 'brasileirao',
    copadobrasil: 'copa-do-brasil',
    copa: 'copa-do-brasil',
    cup: 'copa-do-brasil',
    braziliancup: 'copa-do-brasil',
    libertadores: 'libertadores',
    copalibertadores: 'libertadores',
    conmebollibertadores: 'libertadores',
    liberators: 'libertadores',
    copalibertadoresdaamericasul: 'libertadores',
    serieb: 'serie-b',
    b: 'serie-b',
    seriec: 'serie-c',
    c: 'serie-c',
  };
  if (Object.hasOwn(exact, compact)) return exact[compact] as CompetitionFamily;
  if (compact.includes('brasileirao') || compact.includes('seriea')) return 'brasileirao';
  if (compact.includes('copadobrasil')) return 'copa-do-brasil';
  if (compact.includes('libertadores') || compact.includes('liberators')) return 'libertadores';
  if (compact.includes('serieb')) return 'serie-b';
  if (compact.includes('seriec')) return 'serie-c';
  return null;
}

/** Human-readable label for a competition family. */
export const FAMILY_LABELS: Record<CompetitionFamily, string> = {
  brasileirao: 'Brasileirao (Serie A)',
  'copa-do-brasil': 'Copa do Brasil',
  libertadores: 'Copa Libertadores',
  'serie-b': 'Série B',
  'serie-c': 'Série C',
};

/** Map a FIFA position code onto a position family. */
export function positionFamily(pos: string): PositionFamily {
  const p = (pos ?? '').trim().toUpperCase();
  if (p === 'GK') return 'GK';
  if (['LB', 'RB', 'CB', 'LCB', 'RCB', 'LWB', 'RWB', 'SW'].includes(p)) return 'DF';
  if (['LM', 'RM', 'CM', 'CDM', 'CAM', 'LCM', 'RCM', 'LDM', 'RDM', 'LAM', 'RAM'].includes(p)) return 'MF';
  return 'FW'; // LW, RW, ST, CF, SS, LS, RS, LF, RF and anything else attack-ish
}

/** Traditional rivalries present across the datasets (for derby queries). */
export const DERBIES: Array<{ a: string; b: string; name: string }> = [
  { a: 'flamengo', b: 'fluminense', name: 'Fla-Flu' },
  { a: 'gremio', b: 'internacional', name: 'Gre-Nal' },
  { a: 'vasco', b: 'flamengo', name: 'Clássico dos Milhões' },
  { a: 'atletico-mineiro', b: 'cruzeiro', name: 'Clássico Mineiro' },
];

/** True when the pair of team keys is one of the traditional rivalries. */
export function isDerby(homeKey: string, awayKey: string): { derby: boolean; name: string } {
  for (const d of DERBIES) {
    if (
      (homeKey === d.a && awayKey === d.b) ||
      (homeKey === d.b && awayKey === d.a)
    ) {
      return { derby: true, name: d.name };
    }
  }
  return { derby: false, name: '' };
}