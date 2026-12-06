/**
 * Normalization utilities: team names, dates, and numbers.
 *
 * Team names are the hardest part of this dataset. The same club appears with
 * and without state suffixes ("Palmeiras-SP", "Palmeiras - SP", "Palmeiras"),
 * with and without accents ("São Paulo"/"Sao Paulo", "Grêmio"/"Gremio"), and
 * with full names ("Sport Club Corinthians Paulista"). Meanwhile distinct
 * clubs share base names ("Atletico-MG" vs "Atletico-PR" vs "Atletico-GO"),
 * so normalization must not collapse them.
 *
 * State extraction deliberately REQUIRES a separator (hyphen or whitespace)
 * before the two-letter UF token: "Internacional" must not lose its final
 * "al" to a greedy last-two-letters rule, and "Atletico Mineiro" must not
 * lose "ro".
 */

import { lookupTeamAlias } from './aliasLookup.js';
import type { TeamRef } from './types.js';

/** Brazilian state (UF) abbreviations. */
export const BRAZILIAN_STATES: ReadonlySet<string> = new Set([
  'AC', 'AL', 'AP', 'AM', 'BA', 'CE', 'DF', 'ES', 'GO', 'MA', 'MG', 'MT',
  'MS', 'PA', 'PB', 'PE', 'PI', 'PR', 'RJ', 'RN', 'RO', 'RR', 'RS', 'SC',
  'SE', 'SP', 'TO',
]);

/** Fold accents/diacritics: "São Paulo" -> "Sao Paulo", "Grêmio" -> "Gremio". */
export function foldAccents(value: string): string {
  return value.normalize('NFKD').replace(/[\u0300-\u036f]/g, '');
}

/** Lowercase + accent-fold + trim, for loose comparisons. */
export function foldText(value: string): string {
  return foldAccents(value).toLowerCase().trim();
}

/**
 * Split a trailing state suffix off a raw team string.
 *
 * Recognized forms (separator required before the UF token):
 *   "Palmeiras-SP", "Palmeiras - SP", "Flamengo - RJ", "Santos AP",
 *   "Botafogo RJ", "Vasco da Gama-RJ"
 *
 * Returns the core name (suffix removed) and the UF, or the untouched string
 * with a null state when no valid, separator-delimited UF is present.
 */
export function extractState(raw: string): { core: string; state: string | null } {
  const text = raw.trim();
  // Hyphen/dash separated: "Palmeiras-SP", "Atlético - MG"
  const hyphen = text.match(/^(.*\S)\s*[-–—]\s*([A-Za-z]{2})\s*$/);
  if (hyphen && BRAZILIAN_STATES.has((hyphen[2] as string).toUpperCase())) {
    return { core: (hyphen[1] as string).trim(), state: (hyphen[2] as string).toUpperCase() };
  }
  // Whitespace separated 2-letter uppercase token: "Santos AP", "Botafogo RJ"
  const spaced = text.match(/^(.*\S)\s+([A-Z]{2})$/);
  if (spaced && BRAZILIAN_STATES.has(spaced[2] as string)) {
    return { core: (spaced[1] as string).trim(), state: spaced[2] as string };
  }
  return { core: text, state: null };
}

/**
 * Clean a core team name for matching:
 *  - remove parentheticals ("Boavista ... (antigo ...)" -> "Boavista ...")
 *  - fold accents, lowercase
 *  - replace runs of non-alphanumerics with single spaces, collapse, trim
 */
export function cleanCore(core: string): string {
  const withoutParens = core.replace(/\([^)]*\)/g, ' ');
  return foldAccents(withoutParens)
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}

/**
 * Produce a display name: keeps accents and original casing, removes
 * parenthetical noise, collapses whitespace.
 */
export function displayName(raw: string): string {
  const { core } = extractState(raw);
  const cleaned = core.replace(/\([^)]*\)/g, ' ').replace(/\s*[-–—]\s*$/, '');
  return cleaned.replace(/\s+/g, ' ').trim() || raw.trim();
}

/**
 * Resolve a raw team string (or a user query) into a TeamRef.
 *
 * @param raw       team name as found in data or supplied by the user
 * @param stateHint UF to use when the name carries none (e.g. the
 *                  Mandante_UF column of the historical dataset)
 */
export function resolveTeam(raw: string, stateHint?: string | null): TeamRef {
  const trimmed = (raw ?? '').trim();
  let { core, state } = extractState(trimmed);
  if (!state && stateHint && BRAZILIAN_STATES.has(stateHint.toUpperCase())) {
    state = stateHint.toUpperCase();
  }
  const coreClean = cleanCore(core);
  const canonical = lookupTeamAlias(coreClean, state);
  const key = canonical ?? (state ? `${coreClean}|${state}` : coreClean);
  return {
    raw: trimmed,
    name: canonical ?? displayName(trimmed),
    canonical,
    state,
    core: coreClean,
    key,
  };
}

/**
 * Does `ref` (a match side) satisfy a user-supplied team query?
 *
 * Matching rules, in order:
 *  1. The query resolves to a known canonical club -> the ref must resolve to
 *     the same canonical club. This keeps "Flamengo" from matching
 *     "Flamengo-PI" and "Vasco" matching "Vasco da Gama-RJ".
 *  2. Otherwise match on folded core; if the query carries a state, the ref
 *     must carry the same state ("Atletico MG" matches "Atletico-MG" only).
 */
export function teamMatchesQuery(ref: TeamRef, query: string): boolean {
  const q = resolveTeam(query);
  if (q.canonical) {
    if (ref.canonical === q.canonical) return true;
    // A minor club with the same core text still counts (e.g. query
    // "Boavista" vs data "Boavista Sport Club").
    if (ref.canonical === null && ref.core === q.core) return true;
    return false;
  }
  if (ref.core !== q.core) return false;
  if (q.state === null) return true;
  return ref.state === q.state;
}

/** Parse a date in any of the formats found in the datasets. */
export function parseDate(raw: string | null | undefined): string | null {
  if (!raw) return null;
  const text = raw.trim();
  // ISO with optional time: "2019-04-27", "2019-04-27 21:00:00", ISO-T
  const iso = text.match(/^(\d{4})-(\d{2})-(\d{2})(?:[T ](\d{2}:\d{2}(?::\d{2})?))?/);
  if (iso) {
    const [, y, m, d] = iso;
    const date = `${y}-${m}-${d}`;
    if (isValidDateParts(y as string, m as string, d as string)) return date;
    return null;
  }
  // Brazilian format: "29/03/2003" optionally with time
  const br = text.match(/^(\d{2})\/(\d{2})\/(\d{4})/);
  if (br) {
    const [, dd, mm, yyyy] = br;
    if (isValidDateParts(yyyy as string, mm as string, dd as string)) {
      return `${yyyy}-${mm}-${dd}`;
    }
    return null;
  }
  return null;
}

/** Parse a datetime string; returns ISO date and (when present) ISO datetime. */
export function parseDateTime(raw: string | null | undefined): {
  date: string | null;
  dateTime: string | null;
} {
  if (!raw) return { date: null, dateTime: null };
  const text = raw.trim();
  const withTime = text.match(
    /^(\d{4})-(\d{2})-(\d{2})[T ](\d{2}:\d{2})(?::(\d{2}))?/,
  );
  if (withTime) {
    const [, y, mo, d, hh, mm] = withTime;
    const ss = mm === undefined ? '00' : (mm as string);
    const date = `${y}-${mo}-${d}`;
    if (isValidDateParts(y as string, mo as string, d as string)) {
      return { date, dateTime: `${date}T${hh}:${ss.padStart(2, '0')}` };
    }
    return { date: null, dateTime: null };
  }
  return { date: parseDate(text), dateTime: null };
}

function isValidDateParts(year: string, month: string, day: string): boolean {
  const y = Number(year);
  const m = Number(month);
  const d = Number(day);
  if (!Number.isFinite(y) || !Number.isFinite(m) || !Number.isFinite(d)) return false;
  if (m < 1 || m > 12 || d < 1 || d > 31) return false;
  const dt = new Date(Date.UTC(y, m - 1, d));
  return (
    dt.getUTCFullYear() === y &&
    dt.getUTCMonth() === m - 1 &&
    dt.getUTCDate() === d
  );
}

/** Parse numbers that may arrive as "3", "3.0", " 12 " or "". */
export function toNumber(raw: string | null | undefined): number | null {
  if (raw === null || raw === undefined) return null;
  const text = raw.trim();
  if (text === '' || text.toUpperCase() === 'NA') return null;
  const n = Number(text);
  return Number.isFinite(n) ? n : null;
}

/** Map FIFA position codes to broad groups. */
export function positionGroup(position: string): 'GK' | 'DF' | 'MF' | 'FW' | null {
  const p = (position ?? '').trim().toUpperCase();
  if (p === 'GK') return 'GK';
  if (['CB', 'LB', 'RB', 'LWB', 'RWB'].includes(p)) return 'DF';
  if (['CDM', 'CM', 'CAM', 'LM', 'RM', 'LDM', 'RDM', 'LAM', 'RAM'].includes(p)) return 'MF';
  if (['LS', 'ST', 'RS', 'LW', 'LF', 'CF', 'RF', 'RW'].includes(p)) return 'FW';
  return null;
}
