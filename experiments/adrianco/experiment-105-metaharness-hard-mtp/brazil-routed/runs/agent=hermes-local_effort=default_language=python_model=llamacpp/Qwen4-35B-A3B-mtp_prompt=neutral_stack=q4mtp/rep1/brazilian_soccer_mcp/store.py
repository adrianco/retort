"""In-memory query engine over the Brazilian soccer datasets.

:class:`SoccerStore` loads all six CSV files once and answers every query
category required by the specification:

* match queries (by team, opponent, date range, competition, season)
* head-to-head records
* team records (overall / home / away / by competition / by season)
* league tables and season summaries computed from match results
* aggregated statistics (goals per match, win rates, biggest wins, best
  home/away records)
* player queries against the FIFA database
* traditional-rivalry (derby) queries

Cross-file behaviour
--------------------
The five match files overlap: the same game can appear in up to three of
them, sometimes with different dates or scores. The store therefore keeps

* ``matches``         - a deduplicated union (same date + canonical teams +
  score) used for search / head-to-head / statistics, and
* ``matches_by_source`` - the raw per-file lists, used to compute league
  tables from a single authoritative source per (competition, season), with
  missing scores backfilled from secondary sources.
"""

from __future__ import annotations

import dataclasses
from collections import defaultdict
from datetime import date
from pathlib import Path

from .loaders import DATASETS, DEFAULT_DATA_DIR, LoadResult, load_all
from .models import Match, Player
from .normalize import (
    AMBIGUOUS_BASES,
    COMPETITIONS,
    RIVALRIES,
    TEAM_ALIASES,
    UF_CODES,
    COUNTRY_CODES,
    akey,
    competition_suggestions,
    label_for_raw,
    parse_date_time,
    resolve_competition,
    split_qualifier,
)

# Which file to trust for league tables, per competition. Explicit-season
# sources come first; BR-Football derives "season" from the calendar year of
# the match date, so it is only used when nothing better covers the season
# (e.g. 2023 Brasileirão, 2022-23 Copa do Brasil, Série B/C).
SOURCE_PRIORITY: dict[str, list[str]] = {
    "brasileirao": [
        "Brasileirao_Matches.csv",
        "novo_campeonato_brasileiro.csv",
        "BR-Football-Dataset.csv",
    ],
    "copa_do_brasil": [
        "Brazilian_Cup_Matches.csv",
        "BR-Football-Dataset.csv",
    ],
    "libertadores": ["Libertadores_Matches.csv"],
    "serie_b": ["BR-Football-Dataset.csv"],
    "serie_c": ["BR-Football-Dataset.csv"],
}


class TeamResolution:
    """Outcome of resolving a user-supplied team name."""

    def __init__(
        self,
        status: str,
        team: str | None = None,
        candidates: list[str] | None = None,
        suggestions: list[str] | None = None,
    ):
        self.status = status  # "ok" | "ambiguous" | "not_found"
        self.team = team
        self.candidates = candidates or []
        self.suggestions = suggestions or []

    def to_dict(self) -> dict:
        return {
            "status": self.status,
            "team": self.team,
            "candidates": self.candidates,
            "suggestions": self.suggestions,
        }


class QueryError(Exception):
    """A user-facing query problem (unknown team/competition, bad date...).

    The payload is a JSON-serializable dict suitable for an MCP tool response;
    the MCP server layer catches it and returns the payload to the client.
    """

    def __init__(self, payload: dict):
        super().__init__(payload.get("error", "query error"))
        self.payload = payload


def _pct(numerator: int, denominator: int) -> float:
    return round(100.0 * numerator / denominator, 1) if denominator else 0.0


class SoccerStore:
    def __init__(self, data_dir: str | Path | None = None):
        directory = Path(data_dir) if data_dir else DEFAULT_DATA_DIR
        self.data_dir = directory
        self.load_result: LoadResult = load_all(directory)
        self.matches: list[Match] = self.load_result.matches
        self.matches_by_source: dict[str, list[Match]] = self.load_result.matches_by_source
        self.players: list[Player] = self.load_result.players
        self.skipped = self.load_result.skipped
        self.reports = self.load_result.reports

        self._build_indexes()

    # ------------------------------------------------------------------
    # Indexes
    # ------------------------------------------------------------------

    def _build_indexes(self) -> None:
        self._team_index: dict[str, set[str]] = defaultdict(set)
        self._by_team_key: dict[str, list[Match]] = defaultdict(list)
        major: set[str] = set()
        for m in self.matches:
            for raw, label, key in (
                (m.home_team, m.home_label, m.home_key),
                (m.away_team, m.away_label, m.away_key),
            ):
                raw_key = akey(raw)
                self._team_index[raw_key].add(label)
                self._team_index[key].add(label)
                base, qual = split_qualifier(raw_key)
                if qual is not None:
                    self._team_index[base].add(label)
            self._by_team_key[m.home_key].append(m)
            self._by_team_key[m.away_key].append(m)
            if m.competition == "brasileirao":
                major.add(m.home_label)
                major.add(m.away_label)
        self.major_labels = major

        # Pre-folded player fields for fast searching.
        self._player_fold = [
            (p, akey(p.name), akey(p.club), akey(p.nationality), akey(p.position))
            for p in self.players
        ]

    # ------------------------------------------------------------------
    # Resolution helpers
    # ------------------------------------------------------------------

    def _narrow(self, candidates: set[str] | list[str]) -> TeamResolution:
        cands = sorted(candidates)
        if not cands:
            return TeamResolution("not_found")
        if len(cands) == 1:
            return TeamResolution("ok", team=cands[0])
        majors = [c for c in cands if c in self.major_labels]
        if len(majors) == 1:
            return TeamResolution("ok", team=majors[0])
        return TeamResolution("ambiguous", candidates=cands)

    def _suggest_teams(self, key: str) -> list[str]:
        out: set[str] = set()
        if key:
            for k, labels in self._team_index.items():
                if key in k or k in key:
                    out.update(labels)
                if len(out) >= 8:
                    break
        return sorted(out)[:8]

    def resolve_team(self, query: str) -> TeamResolution:
        """Resolve a user-supplied team name to a canonical label."""
        q = (query or "").strip()
        if not q:
            return TeamResolution("not_found")
        key = akey(q)
        if key in TEAM_ALIASES:
            return TeamResolution("ok", team=TEAM_ALIASES[key])
        base, qual = split_qualifier(key)
        if qual in COUNTRY_CODES:
            return self._narrow(self._team_index.get(key, set()))
        if qual in UF_CODES:
            if base in TEAM_ALIASES and base not in AMBIGUOUS_BASES:
                return TeamResolution("ok", team=TEAM_ALIASES[base])
            cands = self._team_index.get(key, set()) or self._team_index.get(base, set())
            res = self._narrow(cands)
            if res.status == "not_found":
                res.suggestions = self._suggest_teams(key)
            return res
        res = self._narrow(self._team_index.get(key, set()))
        if res.status == "not_found":
            res.suggestions = self._suggest_teams(key)
        return res

    def resolve_team_strict(self, query: str) -> str:
        """Resolve a team name or raise :class:`QueryError`."""
        res = self.resolve_team(query)
        if res.status == "ok" and res.team is not None:
            return res.team
        if res.status == "ambiguous":
            raise QueryError({
                "error": f"Ambiguous team name '{query}'.",
                "candidates": res.candidates,
                "hint": "Re-query with the state qualifier, e.g. 'Botafogo (PB)'.",
            })
        raise QueryError({
            "error": f"Team '{query}' not found in the datasets.",
            "suggestions": res.suggestions,
        })

    def resolve_competition_strict(self, query: str | None) -> str | None:
        """Resolve a competition name; ``None`` when not provided.

        Raises :class:`QueryError` for unknown names.
        """
        if query is None or not query.strip():
            return None
        key = resolve_competition(query)
        if key is None:
            raise QueryError({
                "error": f"Unknown competition '{query}'.",
                "suggestions": competition_suggestions(query),
                "known": [c.label for c in COMPETITIONS.values()],
            })
        return key

    @staticmethod
    def _parse_date_arg(value: str | date | None, name: str) -> date | None:
        if value is None:
            return None
        if isinstance(value, date):
            return value
        parsed, _ = parse_date_time(str(value))
        if parsed is None:
            raise ValueError(
                f"Invalid {name} '{value}'. Use ISO format YYYY-MM-DD or DD/MM/YYYY."
            )
        return parsed

    # ------------------------------------------------------------------
    # Match queries
    # ------------------------------------------------------------------

    def search_matches(
        self,
        team: str | None = None,
        home: str | None = None,
        away: str | None = None,
        opponent: str | None = None,
        competition: str | None = None,
        season: int | None = None,
        date_from: str | date | None = None,
        date_to: str | date | None = None,
        limit: int | None = 50,
    ) -> dict:
        """Search matches by team(s), competition, season and date range."""
        comp_key = self.resolve_competition_strict(competition)
        df = self._parse_date_arg(date_from, "date_from")
        dt = self._parse_date_arg(date_to, "date_to")

        home_key = away_key = pair = None
        if home and away:
            hk = self.resolve_team_strict(home)
            ak = self.resolve_team_strict(away)
            home_key, away_key = akey(hk), akey(ak)
        elif team and opponent:
            tk = self.resolve_team_strict(team)
            op = self.resolve_team_strict(opponent)
            pair = (akey(tk), akey(op))
        elif team:
            tk = self.resolve_team_strict(team)
            home_key = away_key = akey(tk)  # special: matches either side

        results = self.matches
        if home_key and away_key and home_key != away_key and not pair:
            results = [m for m in results if m.home_key == home_key and m.away_key == away_key]
        elif pair:
            ka, kb = pair
            results = [
                m for m in results
                if (m.home_key == ka and m.away_key == kb)
                or (m.home_key == kb and m.away_key == ka)
            ]
        elif home_key:
            k = home_key
            results = [m for m in results if m.home_key == k or m.away_key == k]
        if comp_key:
            results = [m for m in results if m.competition == comp_key]
        if season is not None:
            results = [m for m in results if m.season == season]
        if df:
            results = [m for m in results if m.date is not None and m.date >= df]
        if dt:
            results = [m for m in results if m.date is not None and m.date <= dt]

        results = sorted(
            results,
            key=lambda m: (m.date is None, -(m.date.toordinal()) if m.date else 0, m.uid),
        )
        total = len(results)
        if limit is not None and limit > 0:
            results = results[:limit]
        return {
            "total": total,
            "returned": len(results),
            "truncated": total > len(results),
            "filters": {
                "team": team, "home": home, "away": away, "opponent": opponent,
                "competition": COMPETITIONS[comp_key].label if comp_key else None,
                "season": season,
                "date_from": df.isoformat() if df else None,
                "date_to": dt.isoformat() if dt else None,
            },
            "matches": [m.to_dict() for m in results],
            "note": (
                "Matches are deduplicated across source files; the same game may "
                "still appear twice if sources disagree on date or score."
            ),
        }

    def head_to_head(
        self,
        team_a: str,
        team_b: str,
        competition: str | None = None,
        limit: int = 20,
    ) -> dict:
        """Head-to-head record between two clubs across the datasets."""
        ka = self.resolve_team_strict(team_a)
        kb = self.resolve_team_strict(team_b)
        key_a, key_b = akey(ka), akey(kb)
        if key_a == key_b:
            return {"error": "Please provide two different teams."}
        comp_key = self.resolve_competition_strict(competition)

        matches = [
            m for m in self.matches
            if (
                (m.home_key == key_a and m.away_key == key_b)
                or (m.home_key == key_b and m.away_key == key_a)
            )
            and (comp_key is None or m.competition == comp_key)
        ]
        wins_a = wins_b = draws = goals_a = goals_b = 0
        by_comp: dict[str, dict] = defaultdict(lambda: {"matches": 0, "wins_a": 0, "wins_b": 0, "draws": 0})
        for m in matches:
            assert m.has_score
            hg, ag = m.home_goals, m.away_goals
            a_home = m.home_key == key_a
            a_goals = hg if a_home else ag
            b_goals = ag if a_home else hg
            goals_a += a_goals
            goals_b += b_goals
            label = m.competition_label
            by_comp[label]["matches"] += 1
            if a_goals > b_goals:
                wins_a += 1
                by_comp[label]["wins_a"] += 1
            elif a_goals < b_goals:
                wins_b += 1
                by_comp[label]["wins_b"] += 1
            else:
                draws += 1
                by_comp[label]["draws"] += 1
        matches_sorted = sorted(
            matches,
            key=lambda m: (m.date is None, -(m.date.toordinal()) if m.date else 0, m.uid),
        )
        return {
            "team_a": ka,
            "team_b": kb,
            "competition": COMPETITIONS[comp_key].label if comp_key else "all competitions",
            "total_matches": len(matches),
            "summary": {
                f"{ka} wins": wins_a,
                f"{kb} wins": wins_b,
                "draws": draws,
                f"{ka} goals": goals_a,
                f"{kb} goals": goals_b,
            },
            "by_competition": dict(by_comp),
            "recent_matches": [m.to_dict() for m in matches_sorted[:limit]],
            "matches_shown": min(len(matches), limit),
        }

    def _record_from(
        self, matches: list[Match], key: str
    ) -> dict:
        """Win/draw/loss record for team ``key`` over ``matches``."""
        wins = draws = losses = gf = ga = 0
        for m in matches:
            if not m.has_score:
                continue
            hg, ag = m.home_goals, m.away_goals
            if m.home_key == key:
                team_goals, opp_goals = hg, ag
            else:
                team_goals, opp_goals = ag, hg
            gf += team_goals
            ga += opp_goals
            if team_goals > opp_goals:
                wins += 1
            elif team_goals == opp_goals:
                draws += 1
            else:
                losses += 1
        played = wins + draws + losses
        return {
            "matches": played,
            "wins": wins,
            "draws": draws,
            "losses": losses,
            "goals_for": gf,
            "goals_against": ga,
            "goal_difference": gf - ga,
            "points": wins * 3 + draws,
            "win_rate_pct": _pct(wins, played),
        }

    def team_record(
        self,
        team: str,
        season: int | None = None,
        competition: str | None = None,
        venue: str | None = None,
    ) -> dict:
        """Record for a team, optionally filtered and split by venue."""
        label = self.resolve_team_strict(team)
        comp_key = self.resolve_competition_strict(competition)
        if venue is not None and akey(venue) not in ("home", "away"):
            return {"error": "venue must be 'home' or 'away'."}
        key = akey(label)
        matches = [
            m for m in self.matches
            if (m.home_key == key or m.away_key == key)
            and (comp_key is None or m.competition == comp_key)
            and (season is None or m.season == season)
            and (
                venue is None
                or (venue == "home" and m.home_key == key)
                or (venue == "away" and m.away_key == key)
            )
        ]
        result = {
            "team": label,
            "filters": {
                "season": season,
                "competition": COMPETITIONS[comp_key].label if comp_key else None,
                "venue": venue,
            },
            "record": self._record_from(matches, key),
        }
        if venue is None:
            home_matches = [m for m in matches if m.home_key == key]
            away_matches = [m for m in matches if m.away_key == key]
            result["as_home"] = self._record_from(home_matches, key)
            result["as_away"] = self._record_from(away_matches, key)
        by_comp: dict[str, list[Match]] = defaultdict(list)
        for m in matches:
            by_comp[m.competition_label].append(m)
        if len(by_comp) > 1:
            result["by_competition"] = {
                comp: self._record_from(ms, key) for comp, ms in sorted(by_comp.items())
            }
        return result

    def list_teams(self, competition: str | None = None, season: int | None = None) -> dict:
        comp_key = self.resolve_competition_strict(competition)
        counts: dict[str, dict] = {}
        for m in self.matches:
            if comp_key and m.competition != comp_key:
                continue
            if season is not None and m.season != season:
                continue
            for label in (m.home_label, m.away_label):
                entry = counts.setdefault(label, {"team": label, "matches": 0, "competitions": set()})
                entry["matches"] += 1
                entry["competitions"].add(m.competition_label)
        teams = sorted(
            (
                {**v, "competitions": sorted(v["competitions"])}
                for v in counts.values()
            ),
            key=lambda t: (-t["matches"], t["team"]),
        )
        return {"total": len(teams), "teams": teams}

    def team_competitions(self, team: str) -> dict:
        label = self.resolve_team_strict(team)
        key = akey(label)
        by_comp: dict[str, dict] = {}
        for m in self.matches:
            if m.home_key != key and m.away_key != key:
                continue
            entry = by_comp.setdefault(m.competition, {
                "competition": m.competition_label,
                "matches": 0,
                "seasons": set(),
                "sources": set(),
            })
            entry["matches"] += 1
            if m.season is not None:
                entry["seasons"].add(m.season)
            entry["sources"].add(m.source)
        out = []
        for entry in sorted(by_comp.values(), key=lambda e: -e["matches"]):
            seasons = sorted(entry["seasons"])
            out.append({
                "competition": entry["competition"],
                "matches": entry["matches"],
                "seasons": seasons,
                "season_range": f"{seasons[0]}-{seasons[-1]}" if seasons else None,
                "sources": sorted(entry["sources"]),
            })
        return {"team": label, "competitions": out}

    # ------------------------------------------------------------------
    # Competition / league-table queries
    # ------------------------------------------------------------------

    def latest_season(self, competition: str) -> int | None:
        seasons = [
            m.season for m in self.matches
            if m.competition == competition and m.season is not None
        ]
        return max(seasons) if seasons else None

    def season_matches(
        self, competition: str, season: int
    ) -> tuple[list[Match], str | None, int]:
        """Authoritative matches for one (competition, season).

        Uses the highest-priority source that covers the season and backfills
        matches whose scores are missing there from secondary sources.
        Returns ``(matches, primary_source, backfilled_count)``.
        """
        priority = SOURCE_PRIORITY[competition]
        primary: str | None = None
        primary_matches: list[Match] = []
        for src in priority:
            ms = [
                m for m in self.matches_by_source.get(src, [])
                if m.competition == competition and m.season == season
            ]
            if ms:
                primary, primary_matches = src, ms
                break
        if primary is None:
            return [], None, 0

        secondary: list[Match] = []
        for src in priority:
            if src != primary:
                secondary.extend(
                    m for m in self.matches_by_source.get(src, [])
                    if m.competition == competition and m.season == season
                )
        secondary_by_slot: dict[tuple, Match] = {}
        for m in secondary:
            if m.date is not None:
                secondary_by_slot[(m.date.isoformat(), m.home_key, m.away_key)] = m

        filled = 0
        for skip in self.skipped:
            if skip.source != primary or not skip.context:
                continue
            ctx = skip.context
            if ctx.get("competition") != competition or ctx.get("season") != season:
                continue
            iso = ctx.get("date")
            if not iso:
                continue
            cand = secondary_by_slot.get((iso, ctx.get("home_key"), ctx.get("away_key")))
            if cand is not None and cand.has_score:
                primary_matches.append(
                    dataclasses.replace(cand, extras={**cand.extras, "backfilled_from": cand.source})
                )
                filled += 1
        return primary_matches, primary, filled

    def _table_rows(self, matches: list[Match]) -> list[dict]:
        table: dict[str, dict] = {}
        for m in matches:
            if not m.has_score:
                continue
            hg, ag = m.home_goals, m.away_goals
            for label, key, gf, ga in (
                (m.home_label, m.home_key, hg, ag),
                (m.away_label, m.away_key, ag, hg),
            ):
                row = table.setdefault(key, {
                    "team": label, "played": 0, "wins": 0, "draws": 0, "losses": 0,
                    "goals_for": 0, "goals_against": 0, "points": 0,
                })
                row["played"] += 1
                row["goals_for"] += gf
                row["goals_against"] += ga
                if gf > ga:
                    row["wins"] += 1
                    row["points"] += 3
                elif gf == ga:
                    row["draws"] += 1
                    row["points"] += 1
                else:
                    row["losses"] += 1
        rows = sorted(
            table.values(),
            key=lambda r: (-r["points"], -(r["goals_for"] - r["goals_against"]),
                           -r["goals_for"], r["team"]),
        )
        for i, row in enumerate(rows, start=1):
            row["pos"] = i
            row["goal_difference"] = row["goals_for"] - row["goals_against"]
        return rows

    def league_table(self, competition: str = "Brasileirão Série A", season: int | None = None) -> dict:
        """League standings computed from match results (3 pts win / 1 pt draw)."""
        comp_key = self.resolve_competition_strict(competition)
        if comp_key is None:
            comp_key = "brasileirao"
        comp = COMPETITIONS[comp_key]
        if not comp.is_league:
            return {
                "error": f"{comp.label} is not a league competition; standings cannot be computed.",
                "hint": "Use find_finals for cup finals or season_summary for aggregate stats.",
            }
        if season is None:
            season = self.latest_season(comp_key)
        if season is None:
            return {"error": f"No matches found for {comp.label}."}
        matches, source, filled = self.season_matches(comp_key, season)
        if not matches:
            return {"error": f"No match data for {comp.label} season {season}."}
        rows = self._table_rows(matches)
        champion = rows[0] if rows else None
        note = (
            f"Computed from {len(matches)} matches in {source} "
            "(3 points per win, 1 per draw)."
        )
        if filled:
            note += (
                f" {filled} matches backfilled from secondary sources "
                "because the primary file lacked scores."
            )
        if source == "BR-Football-Dataset.csv":
            note += " Season derived from the calendar year of the match date."
        return {
            "competition": comp.label,
            "season": season,
            "source_file": source,
            "matches_count": len(matches),
            "backfilled_matches": filled,
            "note": note,
            "table": rows,
            "champion": champion,
        }

    def _finals(self, competition: str, season: int | None = None) -> dict:
        comp = COMPETITIONS[competition]
        if comp.final_round:
            selector = lambda m: m.round == comp.final_round  # noqa: E731
        elif comp.final_stage:
            selector = lambda m: akey(m.stage or "") == comp.final_stage  # noqa: E731
        else:
            return {"error": f"{comp.label} has no identifiable final in the data."}
        finals: dict[int, list[Match]] = defaultdict(list)
        for m in self.matches:
            if m.competition != competition or not selector(m):
                continue
            if season is not None and m.season != season:
                continue
            finals[m.season].append(m)
        out = []
        for seas in sorted(finals, key=lambda s: (s is None, s)):
            legs = sorted(finals[seas], key=lambda m: (m.date is not None, m.date or date.min, m.uid))
            entry: dict = {"season": seas, "legs": [m.to_dict() for m in legs]}
            if len(legs) == 2 and all(m.has_score for m in legs):
                # Aggregate per team across both legs.
                goals: dict[str, int] = defaultdict(int)
                for m in legs:
                    goals[m.home_label] += m.home_goals
                    goals[m.away_label] += m.away_goals
                (t1, g1), (t2, g2) = sorted(goals.items(), key=lambda kv: -kv[1])
                if g1 > g2:
                    entry["winner"] = t1
                    entry["aggregate"] = f"{t1} {g1}-{g2} {t2}"
                elif g2 > g1:
                    entry["winner"] = t2
                    entry["aggregate"] = f"{t2} {g2}-{g1} {t1}"
                else:
                    entry["note"] = "Aggregate level after two legs; champion not determinable from scores alone."
                    entry["aggregate"] = f"{t1} {g1}-{g2} {t2}"
            elif len(legs) == 1 and legs[0].has_score:
                m = legs[0]
                entry["note"] = "Single-leg final."
                if m.result() == "home":
                    entry["winner"] = m.home_label
                elif m.result() == "away":
                    entry["winner"] = m.away_label
                else:
                    entry["note"] += " Finished level in regular time."
                entry["aggregate"] = f"{m.home_label} {m.home_goals}-{m.away_goals} {m.away_label}"
            # Guarantee a stable payload shape: winner/aggregate always present
            # (winner is None when the data cannot determine a champion).
            entry.setdefault("winner", None)
            entry.setdefault("aggregate", None)
            out.append(entry)
        return {"competition": comp.label, "finals": out}

    def find_finals(self, competition: str, season: int | None = None) -> dict:
        comp_key = self.resolve_competition_strict(competition)
        if comp_key is None:
            return {"error": "Please specify a competition."}
        result = self._finals(comp_key, season)
        if "error" in result:
            return result
        if comp_key == "copa_do_brasil":
            result["note"] = (
                "Finals identified by round 8 in Brazilian_Cup_Matches.csv; "
                "BR-Football-Dataset.csv rows carry no round information."
            )
        if "finals" in result and not result["finals"]:
            result["note"] = result.get("note", "") + " No finals found for the given filters."
        return result

    def season_summary(self, competition: str, season: int | None = None) -> dict:
        """Aggregate statistics for one competition-season."""
        comp_key = self.resolve_competition_strict(competition)
        if comp_key is None:
            comp_key = "brasileirao"
        if season is None:
            season = self.latest_season(comp_key)
        if season is None:
            return {"error": f"No matches found for {COMPETITIONS[comp_key].label}."}
        matches, source, filled = self.season_matches(comp_key, season)
        if not matches:
            return {"error": f"No match data for {COMPETITIONS[comp_key].label} season {season}."}
        scored = [m for m in matches if m.has_score]
        total_goals = sum(m.home_goals + m.away_goals for m in scored)
        hw = sum(1 for m in scored if m.result() == "home")
        dr = sum(1 for m in scored if m.result() == "draw")
        aw = sum(1 for m in scored if m.result() == "away")
        n = len(scored)
        result: dict = {
            "competition": COMPETITIONS[comp_key].label,
            "season": season,
            "source_file": source,
            "matches": len(matches),
            "scored_matches": n,
            "backfilled_matches": filled,
            "total_goals": total_goals,
            "avg_goals_per_match": round(total_goals / n, 2) if n else 0,
            "home_wins": hw,
            "draws": dr,
            "away_wins": aw,
            "home_win_rate_pct": _pct(hw, n),
            "draw_rate_pct": _pct(dr, n),
            "away_win_rate_pct": _pct(aw, n),
        }
        if scored:
            biggest = max(scored, key=lambda m: (m.margin(), m.home_goals + m.away_goals))
            result["biggest_win"] = biggest.to_dict()
            result["biggest_win"]["margin"] = biggest.margin()
        comp = COMPETITIONS[comp_key]
        if comp.is_league:
            rows = self._table_rows(matches)
            result["table_top5"] = rows[:5]
            result["champion"] = rows[0] if rows else None
            if rows:
                top_attack = max(rows, key=lambda r: r["goals_for"])
                result["most_goals_scored"] = {
                    "team": top_attack["team"], "goals": top_attack["goals_for"]
                }
        else:
            finals = self._finals(comp_key, season)
            if "finals" in finals and finals["finals"]:
                result["final"] = finals["finals"][0]
        return result

    def compare_seasons(self, competition: str, season_a: int, season_b: int) -> dict:
        """Side-by-side comparison of two seasons of one competition."""
        comp_key = self.resolve_competition_strict(competition)
        if comp_key is None:
            comp_key = "brasileirao"
        out: dict = {"competition": COMPETITIONS[comp_key].label}
        summaries = {}
        for name, season in (("a", season_a), ("b", season_b)):
            s = self.season_summary(comp_key, season)
            if "error" in s:
                return s
            summaries[name] = s
        out["season_a"] = {
            "season": season_a,
            "matches": summaries["a"]["matches"],
            "avg_goals_per_match": summaries["a"]["avg_goals_per_match"],
            "home_win_rate_pct": summaries["a"]["home_win_rate_pct"],
            "champion": (summaries["a"].get("champion") or {}).get("team"),
            "final_winner": (summaries["a"].get("final") or {}).get("winner"),
        }
        out["season_b"] = {
            "season": season_b,
            "matches": summaries["b"]["matches"],
            "avg_goals_per_match": summaries["b"]["avg_goals_per_match"],
            "home_win_rate_pct": summaries["b"]["home_win_rate_pct"],
            "champion": (summaries["b"].get("champion") or {}).get("team"),
            "final_winner": (summaries["b"].get("final") or {}).get("winner"),
        }
        out["changes"] = {
            "matches_delta": summaries["b"]["matches"] - summaries["a"]["matches"],
            "avg_goals_delta": round(
                summaries["b"]["avg_goals_per_match"] - summaries["a"]["avg_goals_per_match"], 2
            ),
        }
        return out

    def list_competitions(self) -> dict:
        out = []
        for key, comp in COMPETITIONS.items():
            matches = [m for m in self.matches if m.competition == key]
            seasons = sorted({m.season for m in matches if m.season is not None})
            sources = sorted({m.source for m in matches})
            out.append({
                "key": key,
                "label": comp.label,
                "is_league": comp.is_league,
                "matches": len(matches),
                "seasons": seasons,
                "season_range": f"{seasons[0]}-{seasons[-1]}" if seasons else None,
                "sources": sources,
            })
        return {"competitions": out}

    def competition_info(self, competition: str) -> dict:
        comp_key = self.resolve_competition_strict(competition)
        if comp_key is None:
            return {"error": "Please specify a competition."}
        listing = next(c for c in self.list_competitions()["competitions"] if c["key"] == comp_key)
        comp = COMPETITIONS[comp_key]
        info = dict(listing)
        if comp.is_league and listing["seasons"]:
            champions = {}
            for season in listing["seasons"]:
                table = self.league_table(comp_key, season)
                if "champion" in table and table["champion"]:
                    champions[str(season)] = {
                        "team": table["champion"]["team"],
                        "points": table["champion"]["points"],
                    }
            info["champions_by_season"] = champions
            info["note"] = "Champions computed from match results (top of the calculated table)."
        elif not comp.is_league:
            finals = self._finals(comp_key)
            if "finals" in finals:
                info["final_winners_by_season"] = {
                    str(f["season"]): f.get("winner") for f in finals["finals"]
                }
        return info

    # ------------------------------------------------------------------
    # Statistical analysis
    # ------------------------------------------------------------------

    def goal_statistics(
        self,
        competition: str | None = None,
        season: int | None = None,
        date_from: str | date | None = None,
        date_to: str | date | None = None,
    ) -> dict:
        comp_key = self.resolve_competition_strict(competition)
        df = self._parse_date_arg(date_from, "date_from")
        dt = self._parse_date_arg(date_to, "date_to")
        matches = [
            m for m in self.matches
            if m.has_score
            and (comp_key is None or m.competition == comp_key)
            and (season is None or m.season == season)
            and (df is None or (m.date is not None and m.date >= df))
            and (dt is None or (m.date is not None and m.date <= dt))
        ]
        n = len(matches)
        if n == 0:
            return {"error": "No matches found for the given filters."}
        total_goals = sum(m.home_goals + m.away_goals for m in matches)
        hw = sum(1 for m in matches if m.result() == "home")
        dr = sum(1 for m in matches if m.result() == "draw")
        aw = n - hw - dr
        highest = max(matches, key=lambda m: m.home_goals + m.away_goals)
        result = {
            "scope": {
                "competition": COMPETITIONS[comp_key].label if comp_key else "all competitions",
                "season": season,
                "date_from": df.isoformat() if df else None,
                "date_to": dt.isoformat() if dt else None,
            },
            "matches": n,
            "total_goals": total_goals,
            "avg_goals_per_match": round(total_goals / n, 2),
            "home_wins": hw,
            "draws": dr,
            "away_wins": aw,
            "home_win_rate_pct": _pct(hw, n),
            "draw_rate_pct": _pct(dr, n),
            "away_win_rate_pct": _pct(aw, n),
            "highest_scoring_match": {**highest.to_dict(), "total_goals": highest.home_goals + highest.away_goals},
            "note": "Computed over the deduplicated union of all match files.",
        }
        if comp_key is None:
            by_comp: dict[str, list[Match]] = defaultdict(list)
            for m in matches:
                by_comp[m.competition_label].append(m)
            result["by_competition"] = {
                label: {
                    "matches": len(ms),
                    "avg_goals_per_match": round(
                        sum(m.home_goals + m.away_goals for m in ms) / len(ms), 2
                    ),
                    "home_win_rate_pct": _pct(sum(1 for m in ms if m.result() == "home"), len(ms)),
                }
                for label, ms in sorted(by_comp.items())
            }
        return result

    def biggest_wins(
        self,
        competition: str | None = None,
        season: int | None = None,
        limit: int = 10,
    ) -> dict:
        comp_key = self.resolve_competition_strict(competition)
        matches = [
            m for m in self.matches
            if m.has_score
            and (comp_key is None or m.competition == comp_key)
            and (season is None or m.season == season)
        ]
        matches.sort(
            key=lambda m: (-(m.margin() or 0), -(m.home_goals + m.away_goals), m.uid)
        )
        top = matches[:limit]
        return {
            "scope": {
                "competition": COMPETITIONS[comp_key].label if comp_key else "all competitions",
                "season": season,
            },
            "total_matches_considered": len(matches),
            "wins": [
                {**m.to_dict(), "margin": m.margin()} for m in top
            ],
        }

    def best_records(
        self,
        venue: str = "home",
        competition: str | None = None,
        season: int | None = None,
        metric: str = "win_rate",
        min_matches: int = 10,
        limit: int = 10,
    ) -> dict:
        """Rank teams by their record at a given venue."""
        if akey(venue) not in ("home", "away"):
            return {"error": "venue must be 'home' or 'away'."}
        venue = akey(venue)
        # akey() turns underscores into spaces; restore them for metric names.
        metric = akey(metric).replace(" ", "_")
        if metric not in ("win_rate", "points", "points_per_match", "goals_for"):
            return {
                "error": f"Unknown metric '{metric}'.",
                "allowed": ["win_rate", "points", "points_per_match", "goals_for"],
            }
        comp_key = self.resolve_competition_strict(competition)
        records: dict[str, dict] = {}
        for m in self.matches:
            if not m.has_score:
                continue
            if comp_key and m.competition != comp_key:
                continue
            if season is not None and m.season != season:
                continue
            if venue == "home":
                key = m.home_key
                label = m.home_label
            else:
                key = m.away_key
                label = m.away_label
            entry = records.setdefault(key, {"team": label, **self._empty_record()})
            rec = self._record_from([m], key)
            for field_name in ("matches", "wins", "draws", "losses", "goals_for",
                               "goals_against", "points"):
                entry[field_name] += rec[field_name]
        rows = [r for r in records.values() if r["matches"] >= min_matches]
        for r in rows:
            r["win_rate_pct"] = _pct(r["wins"], r["matches"])
            r["points_per_match"] = round(r["points"] / r["matches"], 2) if r["matches"] else 0
            r["goal_difference"] = r["goals_for"] - r["goals_against"]
        sort_key = {
            "win_rate": lambda r: (-r["win_rate_pct"], -r["points"], -r["goal_difference"]),
            "points": lambda r: (-r["points"], -r["win_rate_pct"], -r["goal_difference"]),
            "points_per_match": lambda r: (-r["points_per_match"], -r["points"], -r["goal_difference"]),
            "goals_for": lambda r: (-r["goals_for"], -r["points"], -r["goal_difference"]),
        }[metric]
        rows.sort(key=sort_key)
        return {
            "venue": venue,
            "metric": metric,
            "min_matches": min_matches,
            "scope": {
                "competition": COMPETITIONS[comp_key].label if comp_key else "all competitions",
                "season": season,
            },
            "teams_ranked": len(rows),
            "ranking": rows[:limit],
            "note": "Computed over the deduplicated union of all match files.",
        }

    @staticmethod
    def _empty_record() -> dict:
        return {
            "matches": 0, "wins": 0, "draws": 0, "losses": 0,
            "goals_for": 0, "goals_against": 0, "points": 0,
        }

    # ------------------------------------------------------------------
    # Player queries
    # ------------------------------------------------------------------

    def search_players(
        self,
        name: str | None = None,
        nationality: str | None = None,
        club: str | None = None,
        position: str | None = None,
        min_overall: int | None = None,
        max_overall: int | None = None,
        sort_by: str = "overall",
        limit: int = 25,
    ) -> dict:
        name_k = akey(name) if name else None
        nat_k = akey(nationality) if nationality else None
        if nat_k == "brazilian":
            nat_k = "brazil"
        club_k = akey(club) if club else None
        # When the club query resolves to a canonical label (e.g. "América-MG"
        # -> "América FC (Minas Gerais)" in the FIFA file), match by label so
        # dataset-specific club spellings are found; otherwise fall back to a
        # substring match on the folded name.
        club_label = TEAM_ALIASES.get(club_k) if club_k else None
        pos_k = akey(position) if position else None
        sort_by = akey(sort_by)

        matched = []
        for p, f_name, f_club, f_nat, f_pos in self._player_fold:
            if name_k and name_k not in f_name:
                continue
            if nat_k and f_nat != nat_k:
                continue
            if club_k:
                if club_label is not None:
                    if f_club != club_k and TEAM_ALIASES.get(f_club) != club_label:
                        continue
                elif club_k not in f_club:
                    continue
            if pos_k and f_pos != pos_k:
                continue
            if min_overall is not None and (p.overall is None or p.overall < min_overall):
                continue
            if max_overall is not None and (p.overall is None or p.overall > max_overall):
                continue
            matched.append(p)

        if sort_by == "name":
            matched.sort(key=lambda p: p.name.lower())
        elif sort_by == "age":
            matched.sort(key=lambda p: (p.age is None, p.age or 0, p.name))
        elif sort_by == "potential":
            matched.sort(key=lambda p: (-(p.potential or 0), -(p.overall or 0), p.name))
        else:  # overall (default)
            matched.sort(key=lambda p: (-(p.overall or 0), -(p.potential or 0), p.name))
        limit = min(max(limit, 1), 200)
        return {
            "total_matched": len(matched),
            "returned": min(len(matched), limit),
            "sort_by": sort_by,
            "players": [p.summary() for p in matched[:limit]],
        }

    def get_player(self, name: str) -> dict:
        name_k = akey(name)
        if not name_k:
            return {"error": "Please provide a player name."}
        exact = [p for p, f_name, _, _, _ in self._player_fold if f_name == name_k]
        partial = [p for p, f_name, _, _, _ in self._player_fold if name_k in f_name]
        candidates = exact or partial
        if not candidates:
            # Fall back to token overlap so "Gabriel Barbosa" still surfaces
            # the closest Gabriel*/Barbosa* players. Single-character tokens
            # only count as exact matches (they would otherwise match inside
            # unrelated names, e.g. "l" in "gabriel").
            tokens = [t for t in name_k.split() if len(t) > 1]
            suggestions: list[dict] = []
            if tokens:
                scored = []
                for p, f_name, _, _, _ in self._player_fold:
                    name_tokens = f_name.split()
                    if any(
                        t == nt
                        or (len(t) > 2 and len(nt) > 2 and (t in nt or nt in t))
                        for t in tokens
                        for nt in name_tokens
                    ):
                        scored.append(p)
                scored.sort(key=lambda p: (-(p.overall or 0), p.name))
                suggestions = [p.summary() for p in scored[:5]]
            return {
                "error": f"No player matching '{name}' found.",
                "suggestions": suggestions,
                "hint": "Try search_players with a name fragment.",
            }
        if len(candidates) > 5:
            return {
                "error": f"'{name}' matches {len(candidates)} players; please be more specific.",
                "candidates": [p.summary() for p in candidates[:10]],
            }
        if len(candidates) > 1:
            return {
                "error": f"Multiple players match '{name}'.",
                "candidates": [p.summary() for p in candidates],
            }
        return {"player": candidates[0].to_dict()}

    def top_players(
        self,
        nationality: str | None = None,
        club: str | None = None,
        position: str | None = None,
        limit: int = 10,
    ) -> dict:
        result = self.search_players(
            nationality=nationality, club=club, position=position,
            sort_by="overall", limit=limit,
        )
        result["description"] = (
            "Highest-rated players"
            + (f" of {nationality}" if nationality else "")
            + (f" at clubs matching '{club}'" if club else "")
        )
        return result

    def players_at_brazilian_clubs(self, nationality: str | None = None) -> dict:
        """Group players by Brazilian club (club names resolved via aliases)."""
        nat_k = akey(nationality) if nationality else None
        if nat_k == "brazilian":
            nat_k = "brazil"
        groups: dict[str, dict] = {}
        for p, _, f_club, f_nat, _ in self._player_fold:
            if nat_k and f_nat != nat_k:
                continue
            canonical = TEAM_ALIASES.get(f_club)
            if canonical is None:
                continue
            entry = groups.setdefault(canonical, {"club": canonical, "players": 0, "overall_sum": 0, "overall_count": 0, "top": None})
            entry["players"] += 1
            if p.overall is not None:
                entry["overall_sum"] += p.overall
                entry["overall_count"] += 1
                if entry["top"] is None or p.overall > (entry["top"].get("overall") or 0):
                    entry["top"] = {"name": p.name, "overall": p.overall, "position": p.position}
        out = []
        for entry in groups.values():
            avg = (
                round(entry["overall_sum"] / entry["overall_count"], 1)
                if entry["overall_count"] else None
            )
            out.append({
                "club": entry["club"],
                "players": entry["players"],
                "avg_overall": avg,
                "top_player": entry["top"],
            })
        out.sort(key=lambda e: (-e["players"], e["club"]))
        return {
            "nationality_filter": nationality,
            "total_players": sum(e["players"] for e in out),
            "clubs": out,
            "note": (
                "FIFA clubs matched against the Brazilian club alias map. "
                "The FIFA 19 dataset only includes a subset of Brazilian clubs."
            ),
        }

    # ------------------------------------------------------------------
    # Rivalries / derbies
    # ------------------------------------------------------------------

    def list_rivalries(self) -> dict:
        return {
            "rivalries": [
                {"team_a": r.team_a, "team_b": r.team_b, "name": r.name, "region": r.region}
                for r in RIVALRIES
            ]
        }

    def derby_matches(
        self,
        rivalry: str | None = None,
        season: int | None = None,
        competition: str | None = None,
        limit: int = 100,
    ) -> dict:
        comp_key = self.resolve_competition_strict(competition)
        rivalry_k = akey(rivalry) if rivalry else None
        out = []
        total = 0
        for r in RIVALRIES:
            if rivalry_k and rivalry_k not in akey(r.name) and rivalry_k not in akey(r.team_a) and rivalry_k not in akey(r.team_b):
                continue
            ka, kb = akey(r.team_a), akey(r.team_b)
            matches = [
                m for m in self.matches
                if (
                    (m.home_key == ka and m.away_key == kb)
                    or (m.home_key == kb and m.away_key == ka)
                )
                and (comp_key is None or m.competition == comp_key)
                and (season is None or m.season == season)
            ]
            total += len(matches)
            for m in matches:
                out.append({**m.to_dict(), "rivalry": r.name})
        out.sort(key=lambda d: (d["date"] is None, -(date.fromisoformat(d["date"]).toordinal() if d["date"] else 0)))
        limit = min(max(limit, 1), 500)
        return {
            "rivalry_filter": rivalry,
            "season": season,
            "competition": COMPETITIONS[comp_key].label if comp_key else None,
            "total": total,
            "returned": min(total, limit),
            "derby_matches": out[:limit],
        }

    # ------------------------------------------------------------------
    # Metadata
    # ------------------------------------------------------------------

    def list_datasets(self) -> dict:
        out = []
        for file_name, meta in DATASETS.items():
            report = self.reports.get(file_name)
            entry = {
                "file": file_name,
                "description": meta["description"],
                "source": meta["source"],
                "license": meta["license"],
            }
            if report:
                entry.update({
                    "rows_read": report.rows_read,
                    "matches_loaded": report.matches_loaded,
                    "players_loaded": report.players_loaded,
                    "rows_skipped": report.rows_skipped,
                    "duplicates_removed": report.duplicates_removed,
                    "available": report.rows_skipped != -1,
                })
            out.append(entry)
        return {
            "data_dir": str(self.data_dir),
            "datasets": out,
            "total_matches_deduplicated": len(self.matches),
            "total_players": len(self.players),
            "skipped_rows": len(self.skipped),
            "novo_vencedor_mismatches": self.load_result.novo_vencedor_mismatches,
        }