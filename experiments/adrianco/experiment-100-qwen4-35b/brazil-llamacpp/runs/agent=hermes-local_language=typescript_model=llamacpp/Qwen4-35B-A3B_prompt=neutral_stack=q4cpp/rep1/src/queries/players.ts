/**
 * Player queries against the FIFA database.
 *
 * Club filtering uses the same team registry as match data, so "Santos"
 * matches club "Santos" but not "Santos Laguna", and "Atlético Mineiro"
 * matches the FIFA spelling directly. Name search is accent-insensitive and
 * token-based ("gabriel barbosa" finds "Gabriel Barbosa", "Neymar Jr" finds
 * "Neymar Jr").
 */

import type { DataStore } from '../store.js';
import { BRAZILIAN_CLUBS } from '../registry.js';
import { resolveTeam } from '../normalize.js';
import type { Player, PlayerFilters, PositionGroup } from '../types.js';

const DEFAULT_LIMIT = 25;

/** Search players with optional filters; results sorted by the chosen sort. */
export function searchPlayers(store: DataStore, filters: PlayerFilters): Player[] {
  const {
    name,
    nationality,
    club,
    position,
    positionGroup: posGroup,
    minOverall,
    sort = 'overall',
    limit = DEFAULT_LIMIT,
  } = filters;

  let players = store.players;
  if (name) {
    const tokens = name
      .toLowerCase()
      .normalize('NFKD')
      .replace(/[\u0300-\u036f]/g, '')
      .split(/\s+/)
      .filter((t) => t.length > 0);
    let matched = players.filter((p) => tokens.every((t) => p.nameKey.includes(t)));
    if (matched.length === 0 && tokens.length > 1) {
      // No player contains every token (e.g. "Gabriel Barbosa" when only
      // "Gabriel"-named players exist): fall back to any-token partials so
      // callers still get useful suggestions.
      matched = players.filter((p) => tokens.some((t) => p.nameKey.includes(t)));
    }
    players = matched;
  }
  if (nationality) {
    const nat = normalizeToken(nationality);
    players = players.filter((p) => normalizeToken(p.nationality) === nat);
  }
  if (club) {
    players = players.filter((p) => clubMatches(p, club));
  }
  if (position) {
    const pos = position.trim().toUpperCase();
    players = players.filter((p) => p.position.toUpperCase() === pos);
  }
  if (posGroup) {
    const group = String(posGroup).toUpperCase();
    players = players.filter((p) => p.positionGroup === group);
  }
  if (minOverall !== undefined) {
    players = players.filter((p) => p.overall !== null && p.overall >= minOverall);
  }

  const sorted = [...players];
  sorted.sort((a, b) => {
    switch (sort) {
      case 'name':
        return a.name.localeCompare(b.name, 'pt-BR');
      case 'age':
        return (a.age ?? 0) - (b.age ?? 0);
      case 'potential':
        return (b.potential ?? 0) - (a.potential ?? 0) || (b.overall ?? 0) - (a.overall ?? 0);
      default:
        return (b.overall ?? 0) - (a.overall ?? 0) || (b.potential ?? 0) - (a.potential ?? 0);
    }
  });
  return limit > 0 ? sorted.slice(0, limit) : sorted;
}

/** Exact player lookup by name (accent-insensitive); best match first. */
export function findPlayer(store: DataStore, name: string): Player | null {
  const results = searchPlayers(store, { name, sort: 'overall', limit: 0 });
  if (results.length === 0) return null;
  // Prefer an exact nameKey match.
  const target = normalizeToken(name);
  const exact = results.find((p) => p.nameKey === target);
  return exact ?? results[0] ?? null;
}

/**
 * Does player's club satisfy a club query? Uses the team registry:
 * canonical clubs must match exactly; otherwise exact folded equality, or a
 * MORE SPECIFIC query containing the club name ("São Paulo FC" query vs
 * "São Paulo" club). The reverse containment is deliberately absent so
 * "Santos" never matches "Santos Laguna".
 */
export function clubMatches(player: Player, query: string): boolean {
  const q = normalizeToken(query);
  const pClub = normalizeToken(player.club);
  if (!q) return true;
  if (pClub === q) return true;
  const qCanon = resolveTeam(query).canonical;
  if (qCanon && player.clubCanonical === qCanon) return true;
  if (pClub.length >= 4 && q.includes(pClub)) return true;
  return false;
}

/** Aggregate Brazilian players by Brazilian club: count + average rating. */
export function braziliansAtBrazilianClubs(
  store: DataStore,
  opts: { minOverall?: number; limit?: number } = {},
): Array<{ club: string; players: number; avgOverall: number; topPlayer: string }> {
  const groups = new Map<string, Player[]>();
  for (const p of store.players) {
    if (normalizeToken(p.nationality) !== 'brazil') continue;
    if (opts.minOverall !== undefined && (p.overall ?? 0) < opts.minOverall) continue;
    const canon = p.clubCanonical;
    if (!canon || !BRAZILIAN_CLUBS.has(canon)) continue;
    const list = groups.get(canon) ?? [];
    list.push(p);
    groups.set(canon, list);
  }
  const rows = [...groups.entries()].map(([club, list]) => {
    const ratings = list.map((p) => p.overall ?? 0);
    const avg = ratings.reduce((s, r) => s + r, 0) / (ratings.length || 1);
    const top = [...list].sort((a, b) => (b.overall ?? 0) - (a.overall ?? 0))[0];
    return {
      club,
      players: list.length,
      avgOverall: Math.round(avg * 10) / 10,
      topPlayer: top ? `${top.name} (${top.overall ?? '?'})` : '?',
    };
  });
  rows.sort((a, b) => b.players - a.players || b.avgOverall - a.avgOverall);
  return opts.limit ? rows.slice(0, opts.limit) : rows;
}

function normalizeToken(value: string): string {
  return value
    .toLowerCase()
    .normalize('NFKD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/[^\w]+/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}

export type { PositionGroup };
