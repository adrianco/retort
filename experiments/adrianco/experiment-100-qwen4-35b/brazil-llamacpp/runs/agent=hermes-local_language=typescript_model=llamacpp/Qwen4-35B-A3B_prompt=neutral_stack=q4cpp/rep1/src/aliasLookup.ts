/**
 * Builds the team-alias lookup over the registry tables.
 *
 * Lookup order for a (core, state) pair:
 *  1. Exact `core|state` entry in STATE_ALIASES (disambiguates "atletico").
 *  2. CORE_ALIASES entry for the bare core, honoring its state constraint
 *     (so "flamengo" only canonicalizes for RJ / no state, never for PI).
 */

import { CORE_ALIASES, STATE_ALIASES } from './registry.js';

/**
 * Resolve a cleaned core name (+ optional state) to a canonical club name,
 * or null when the name is not a known major club.
 */
export function lookupTeamAlias(core: string, state: string | null): string | null {
  if (!core) return null;
  const stateKey = `${core}|${state ?? ''}`;
  const stateAlias = STATE_ALIASES[stateKey];
  if (stateAlias) return stateAlias;

  const entry = CORE_ALIASES[core];
  if (entry) {
    if (!entry.states || state === null || entry.states.includes(state)) {
      return entry.canonical;
    }
  }
  return null;
}

/** All canonical club names known to the registry (for resource listings). */
export function knownCanonicalTeams(): string[] {
  const names = new Set<string>();
  for (const entry of Object.values(CORE_ALIASES)) names.add(entry.canonical);
  for (const canonical of Object.values(STATE_ALIASES)) names.add(canonical);
  return [...names].sort((a, b) => a.localeCompare(b, 'pt-BR'));
}
