"""Query engine over unified matches/players.

All methods return plain dicts/lists (JSON-serialisable) so the MCP
layer and CLI share one implementation. Matches are kept sorted by date.
"""
import re
from collections import Counter, defaultdict
from datetime import date

from .loaders import load_all, DEFAULT_DATA_DIR
from .normalize import competition_matches, normalize_name, parse_date, parse_int, strip_accents, team_matches, team_key

# Traditional derbies: pairs of team keys.
DERBIES = {
    frozenset({"flamengo", "fluminense"}): "Fla-Flu",
    frozenset({"palmeiras", "saopaulo", "sao paulo"}): "Clássico Paulista",
    frozenset({"corinthians", "palmeiras"}): "Clássico Alvinegro",
    frozenset({"corinthians", "saopaulo", "sao paulo"}): "Clássico do Povo",
    frozenset({"santos", "palmeiras"}): "Clássico Alvinegro",
    frozenset({"gremio", "internacional"}): "Gre-Nal",
    frozenset({"atletico mineiro", "cruzeiro"}): "Clássico Mineiro",
    frozenset({"botafogo", "flamengo"}): "Clássico Vovô",
    frozenset({"vasco", "flamengo"}): "Clássico dos Milhões",
}

FORWARD_POSITIONS = {"ST", "CF", "LW", "RW", "LF", "RF", "LS", "RS"}
_DEFENDER_POSITIONS = {"CB", "LB", "RB", "LCB", "RCB", "LWB", "RWB", "LDM", "CDM", "RDM"}


def _sorted(matches):
    return sorted(matches, key=lambda m: (m.date is None, m.date or date.min))


class SoccerStore:
    def __init__(self, matches, players, counts=None):
        self.matches = _sorted(matches)
        self.players = players
        self.file_counts = counts or {}
        self._team_keys = {team_key(m.home_team) for m in self.matches} | {team_key(m.away_team) for m in self.matches}

    @classmethod
    def from_data_dir(cls, data_dir=DEFAULT_DATA_DIR):
        matches, players, counts = load_all(data_dir)
        return cls(matches, players, counts)

    # ---- filtering -----------------------------------------------------
    def search_matches(self, team=None, opponent=None, home_team=None, away_team=None,
                       competition=None, season=None, date_from=None, date_to=None,
                       stage=None, round=None, limit=50):
        out = []
        df, dt = parse_date(date_from), parse_date(date_to)
        for m in self.matches:
            if team and not (team_matches(team, m.home_team) or team_matches(team, m.away_team)):
                continue
            if home_team and not team_matches(home_team, m.home_team):
                continue
            if away_team and not team_matches(away_team, m.away_team):
                continue
            if opponent and team and not (team_matches(opponent, m.home_team) or team_matches(opponent, m.away_team)):
                continue
            if team and opponent and not (
                (team_matches(team, m.home_team) and team_matches(opponent, m.away_team)) or
                (team_matches(team, m.away_team) and team_matches(opponent, m.home_team))):
                continue
            if competition and not competition_matches(competition, m.competition):
                continue
            if season is not None and m.season != parse_int(season):
                continue
            if df and (not m.date or m.date < df):
                continue
            if dt and (not m.date or m.date > dt):
                continue
            if stage and normalize_name(stage) != normalize_name(m.stage or ""):
                continue
            if round is not None and str(m.round) != str(round):
                continue
            out.append(m)
        return [m.to_dict() for m in out[:limit]] if limit else [m.to_dict() for m in out]

    def _filtered(self, **kw):
        # internal: Match objects (not dicts)
        limit = kw.pop("limit", None)
        return [m for m in self.matches
                if self._match_filter(m, **kw)]

    def _match_filter(self, m, team=None, opponent=None, home_team=None, away_team=None,
                      competition=None, season=None, date_from=None, date_to=None, stage=None, round=None):
        df, dt = parse_date(date_from), parse_date(date_to)
        if team and not (team_matches(team, m.home_team) or team_matches(team, m.away_team)):
            return False
        if home_team and not team_matches(home_team, m.home_team):
            return False
        if away_team and not team_matches(away_team, m.away_team):
            return False
        if team and opponent and not (
            (team_matches(team, m.home_team) and team_matches(opponent, m.away_team)) or
            (team_matches(team, m.away_team) and team_matches(opponent, m.home_team))):
            return False
        if competition and not competition_matches(competition, m.competition):
            return False
        if season is not None and m.season != parse_int(season):
            return False
        if df and (not m.date or m.date < df):
            return False
        if dt and (not m.date or m.date > dt):
            return False
        if stage and normalize_name(stage) != normalize_name(m.stage or ""):
            return False
        if round is not None and str(m.round) != str(round):
            return False
        return True

    # ---- team / competition analytics ---------------------------------
    def head_to_head(self, team_a, team_b, competition=None, season=None):
        ms = self._filtered(team=team_a, opponent=team_b, competition=competition, season=season)
        a_wins = b_wins = draws = 0
        for m in ms:
            if m.home_goals == m.away_goals:
                draws += 1
            elif team_matches(team_a, m.home_team):
                a_wins += 1
            else:
                b_wins += 1
        return {"team_a": team_a, "team_b": team_b, "matches": len(ms),
                "team_a_wins": a_wins, "team_b_wins": b_wins, "draws": draws,
                "matches_list": [m.to_dict() for m in ms]}

    def last_match_between(self, team_a, team_b, competition=None):
        ms = self._filtered(team=team_a, opponent=team_b, competition=competition)
        return ms[-1].to_dict() if ms else None

    def team_statistics(self, team, season=None, competition=None, home_only=False, away_only=False):
        ms = self._filtered(team=team, season=season, competition=competition)
        stats = {"team": team, "season": season, "competition": competition,
                 "home_only": home_only, "away_only": away_only,
                 "matches": 0, "wins": 0, "draws": 0, "losses": 0,
                 "goals_for": 0, "goals_against": 0}
        for m in ms:
            if home_only and not team_matches(team, m.home_team):
                continue
            if away_only and not team_matches(team, m.away_team):
                continue
            stats["matches"] += 1
            if team_matches(team, m.home_team):
                stats["goals_for"] += m.home_goals; stats["goals_against"] += m.away_goals
                outcome = (m.home_goals > m.away_goals) - (m.home_goals < m.away_goals)
            else:
                stats["goals_for"] += m.away_goals; stats["goals_against"] += m.home_goals
                outcome = (m.away_goals > m.home_goals) - (m.away_goals < m.home_goals)
            if outcome > 0: stats["wins"] += 1
            elif outcome < 0: stats["losses"] += 1
            else: stats["draws"] += 1
        if stats["matches"]:
            stats["win_rate"] = round(100 * stats["wins"] / stats["matches"], 1)
            stats["goals_per_match"] = round(stats["goals_for"] / stats["matches"], 2)
        else:
            stats["win_rate"] = 0.0; stats["goals_per_match"] = 0.0
        return stats

    def standings(self, season=None, competition="Brasileirão Serie A", limit=20):
        ms = self._filtered(season=season, competition=competition)
        table = {}
        for m in ms:
            for name, gf, ga in ((m.home_team, m.home_goals, m.away_goals),
                                 (m.away_team, m.away_goals, m.home_goals)):
                row = table.setdefault(team_key(name), {"team": name, "played": 0, "wins": 0, "draws": 0,
                                                         "losses": 0, "goals_for": 0, "goals_against": 0})
                row["played"] += 1; row["goals_for"] += gf; row["goals_against"] += ga
                if gf > ga: row["wins"] += 1
                elif gf < ga: row["losses"] += 1
                else: row["draws"] += 1
        rows = []
        for r in table.values():
            r["goal_difference"] = r["goals_for"] - r["goals_against"]
            r["points"] = 3 * r["wins"] + r["draws"]
            rows.append(r)
        rows.sort(key=lambda r: (-r["points"], -r["goal_difference"], -r["goals_for"], r["team"]))
        for i, r in enumerate(rows, 1):
            r["position"] = i
            if season and competition and i == 1:
                r["champion"] = True
        return {"season": season, "competition": competition, "matches": len(ms),
                "standings": rows[:limit] if limit else rows}

    def biggest_wins(self, competition=None, season=None, limit=10):
        ms = self._filtered(competition=competition, season=season)
        ranked = sorted(ms, key=lambda m: (-abs(m.home_goals - m.away_goals), -(m.home_goals + m.away_goals),
                                           m.date or date.min))
        return [m.to_dict() for m in ranked[:limit]]

    def competition_statistics(self, competition=None, season=None):
        ms = self._filtered(competition=competition, season=season)
        if not ms:
            return {"competition": competition, "season": season, "matches": 0}
        goals = sum(m.total_goals for m in ms)
        home_wins = sum(1 for m in ms if m.home_goals > m.away_goals)
        away_wins = sum(1 for m in ms if m.away_goals > m.home_goals)
        draws = len(ms) - home_wins - away_wins
        return {"competition": competition, "season": season, "matches": len(ms),
                "total_goals": goals, "average_goals_per_match": round(goals / len(ms), 2),
                "home_wins": home_wins, "away_wins": away_wins, "draws": draws,
                "home_win_rate": round(100 * home_wins / len(ms), 1),
                "draw_rate": round(100 * draws / len(ms), 1)}

    def best_team_by_record(self, season=None, competition=None, home_only=False, min_matches=5):
        totals = defaultdict(lambda: {"matches": 0, "wins": 0})
        for m in self._filtered(season=season, competition=competition):
            for name, gf, ga in ((m.home_team, m.home_goals, m.away_goals),
                                 (m.away_team, m.away_goals, m.home_goals)):
                if home_only and name != m.home_team:
                    continue
                row = totals[team_key(name)]
                row["matches"] += 1; row["wins"] += gf > ga
                row["team"] = name
        ranked = sorted((r for r in totals.values() if r["matches"] >= min_matches),
                        key=lambda r: (-r["wins"] / r["matches"], -r["wins"]))
        return ranked[0] if ranked else None

    def top_scoring_team(self, season=None, competition=None):
        gf = Counter(); played = Counter()
        for m in self._filtered(season=season, competition=competition):
            gf[team_key(m.home_team)] += m.home_goals; played[team_key(m.home_team)] += 1
            gf[team_key(m.away_team)] += m.away_goals; played[team_key(m.away_team)] += 1
        if not gf: return None
        key = max(gf, key=lambda k: gf[k])
        return {"team": next((m.home_team for m in self.matches if team_key(m.home_team) == key),
                             next(m.away_team for m in self.matches if team_key(m.away_team) == key)),
                "goals": gf[key], "matches": played[key]}

    def competitions_for_team(self, team):
        comps = {}
        for m in self._filtered(team=team):
            comps.setdefault(m.competition, 0)
            comps[m.competition] += 1
        return {"team": team, "competitions": [{"competition": k, "matches": v} for k, v in sorted(comps.items())]}

    def derbies(self, season=None, date_from=None, date_to=None, limit=50):
        out = []
        for m in self._filtered(season=season, date_from=date_from, date_to=date_to):
            pair = frozenset({team_key(m.home_team), team_key(m.away_team)})
            # Accept any key combination in DERBIES (e.g. sao paulo variant).
            name = next((v for k, v in DERBIES.items() if k & pair and len(k & pair) >= 1 and
                         (k == pair or pair <= k or k <= pair or len(k & pair) == 2)), None)
            if pair in DERBIES:
                name = DERBIES[pair]
            if name:
                d = m.to_dict(); d["derby"] = name; out.append(d)
        return out[:limit]

    def compare_seasons(self, season_a, season_b, competition=None):
        competition = competition or "Brasileirão Serie A"
        def agg(s):
            st = self.competition_statistics(competition=competition, season=s)
            top = self.top_scoring_team(season=s, competition=competition)
            return {**st, "top_scoring_team": top}
        return {"season_a": agg(season_a), "season_b": agg(season_b), "competition": competition}

    # ---- players --------------------------------------------------------
    def search_players(self, name=None, nationality=None, club=None, position=None,
                       min_overall=None, limit=50):
        out = []
        for p in self.players:
            if name and normalize_name(name) not in normalize_name(p.name):
                continue
            if nationality and normalize_name(nationality) != normalize_name(p.nationality or ""):
                continue
            if club and normalize_name(club) not in normalize_name(p.club or ""):
                continue
            if position and normalize_name(position) not in normalize_name(p.position or ""):
                continue
            if min_overall is not None and (p.overall is None or p.overall < min_overall):
                continue
            out.append(p)
        return [p.to_dict() for p in out[:limit]] if limit else [p.to_dict() for p in out]

    def top_players(self, nationality=None, club=None, position=None, limit=10):
        rows = [p for p in self.players
                if p.overall is not None
                and (not nationality or normalize_name(nationality) == normalize_name(p.nationality or ""))
                and (not club or normalize_name(club) in normalize_name(p.club or ""))
                and (not position or normalize_name(position) == normalize_name(p.position or ""))]
        rows.sort(key=lambda p: (-p.overall, -(p.potential or 0), p.name))
        return [p.to_dict() for p in rows[:limit]]

    def players_by_club(self, club, nationality=None, position=None, limit=50):
        return self.search_players(nationality=nationality, club=club, position=position, limit=limit)

    def brazilian_players_at_brazilian_clubs(self, limit=20):
        # Brazilian clubs = clubs appearing for Brazilian players in FIFA data
        # (the dataset's club labels for e.g. Palmeiras/Flamengo are absent in
        # this snapshot, so this is computed from the data itself).
        clubs = {}
        for p in self.players:
            if normalize_name(p.nationality or "") == "brazil" and p.club:
                clubs.setdefault(p.club, []).append(p)
        ranked = sorted(clubs.items(), key=lambda kv: (-len(kv[1]), kv[0]))
        return [{"club": c, "players": len(ps),
                 "average_overall": round(sum(p.overall for p in ps if p.overall) / max(1, sum(1 for p in ps if p.overall)), 1)}
                for c, ps in ranked[:limit]]

    def dataset_summary(self):
        by_comp = Counter(m.competition for m in self.matches)
        seasons = sorted({m.season for m in self.matches if m.season})
        return {"matches_loaded": len(self.matches), "players_loaded": len(self.players),
                "files": self.file_counts, "competitions": dict(by_comp),
                "seasons": [s for s in seasons if s],
                "date_range": [min(m.date.isoformat() for m in self.matches if m.date),
                               max(m.date.isoformat() for m in self.matches if m.date)]}

    def known_teams(self):
        seen = {}
        for m in self.matches:
            for name in (m.home_team, m.away_team):
                seen.setdefault(team_key(name), name)
        return sorted(seen.values(), key=lambda n: normalize_name(n))


_DEFAULT = None


def get_default_store():
    global _DEFAULT
    if _DEFAULT is None:
        _DEFAULT = SoccerStore.from_data_dir()
    return _DEFAULT
