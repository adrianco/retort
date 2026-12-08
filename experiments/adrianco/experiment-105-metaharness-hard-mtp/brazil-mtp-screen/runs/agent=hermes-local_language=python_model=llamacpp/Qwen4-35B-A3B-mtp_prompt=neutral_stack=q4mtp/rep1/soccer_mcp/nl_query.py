"""Lightweight natural-language router on top of the query engine.

The MCP server's primary interface is its typed tools (an LLM client maps
natural language onto them). This module adds a convenience ``nl_query``
entry point that routes a free-form question — including the sample
questions from TASK.md — onto the right query function using rule-based
intent detection, team/year/competition extraction and formatted answers.

It is deliberately simple and transparent: every rule maps to exactly one
query-engine function, and the raw result is returned alongside the
formatted text so clients can ignore the prose if they want.
"""

from __future__ import annotations

import re
from typing import Callable

from . import queries
from .data_store import SoccerStore
from .normalization import (
    COMPETITION_BRASILEIRAO,
    COMPETITION_COPA_DO_BRASIL,
    COMPETITION_LIBERTADORES,
    DERBIES,
    normalize_competition,
    normalize_text,
)

_YEAR_RE = re.compile(r"\b(19|20)\d{2}\b")

_POSITION_WORDS = {
    "forward": "FW", "forwards": "FW", "striker": "FW", "strikers": "FW",
    "attacker": "FW", "attackers": "FW",
    "midfielder": "MF", "midfielders": "MF",
    "defender": "DF", "defenders": "DF",
    "goalkeeper": "GK", "goalkeepers": "GK",
}

_NAME_STOPWORDS = {
    "who", "is", "was", "were", "the", "a", "an", "player", "players",
    "footballer", "soccer", "tell", "me", "about", "info", "information",
    "name", "please", "profile", "details", "detail", "on", "for", "of",
    "in", "at", "from", "do", "does", "did",
}


# ---------------------------------------------------------------------------
# entity extraction
# ---------------------------------------------------------------------------

def _team_patterns(store: SoccerStore) -> list[tuple[re.Pattern, str, str]]:
    """Regexes for every known team (display, display+suffix, canonical id).

    Cached on the store object — building ~2k patterns costs more than the
    queries themselves.
    """
    cached = getattr(store, "_team_pattern_cache", None)
    if cached is not None:
        return cached
    patterns: list[tuple[re.Pattern, str, str]] = []
    for team_id in store.registry.all_ids():
        display = store.registry.display(team_id)
        nd = normalize_text(display)
        if not nd:
            continue
        variants = {nd, re.escape(nd) + r"(?: (?:fc|cf|sc|ec|club))?"}
        for v in variants:
            try:
                patterns.append((re.compile(r"\b" + v + r"\b"), team_id,
                                 display))
            except re.error:
                continue
    # longest variants first so "são paulo" wins over shorter overlaps
    patterns.sort(key=lambda p: -len(p[2]))
    store._team_pattern_cache = patterns
    return patterns


def extract_teams(store: SoccerStore, text_norm: str) -> list[dict]:
    """Find non-overlapping team mentions in normalised text."""
    found: list[dict] = []
    taken: list[tuple[int, int]] = []
    for pattern, team_id, display in _team_patterns(store):
        for m in pattern.finditer(text_norm):
            span = m.span()
            if any(not (span[1] <= s or span[0] >= e) for s, e in taken):
                continue
            taken.append(span)
            found.append({"id": team_id, "display": display,
                          "span": span, "text": m.group(0)})
    found.sort(key=lambda t: t["span"][0])
    return found


def _extract_year(text_norm: str) -> int | None:
    m = _YEAR_RE.search(text_norm)
    return int(m.group(0)) if m else None


def _extract_years(text_norm: str) -> list[int]:
    return [int(m.group(0)) for m in _YEAR_RE.finditer(text_norm)]


def _extract_position(text_norm: str) -> str | None:
    for word, group in _POSITION_WORDS.items():
        if re.search(r"\b" + word + r"\b", text_norm):
            return group
    return None


# ---------------------------------------------------------------------------
# answer formatting helpers
# ---------------------------------------------------------------------------

def _match_line(m: dict) -> str:
    date = m.get("date") or "date?"
    comp = m.get("competition") or ""
    extra = []
    if m.get("season"):
        extra.append(str(m["season"]))
    if m.get("round"):
        extra.append(f"round {m['round']}")
    if m.get("stage"):
        extra.append(str(m["stage"]))
    suffix = f" ({', '.join(extra)})" if extra else ""
    return (f"- {date}: {m['home_team']} {m['score']} {m['away_team']}"
            f" [{comp}]{suffix}")


def _record_line(rec: dict) -> str:
    played = rec["wins"] + rec["draws"] + rec["losses"]
    return (f"- Matches: {rec['matches']}\n"
            f"- Wins: {rec['wins']}, Draws: {rec['draws']}, "
            f"Losses: {rec['losses']}\n"
            f"- Goals For: {rec['goals_for']}, "
            f"Goals Against: {rec['goals_against']}\n"
            f"- Win rate: {rec['win_rate']}%")


# ---------------------------------------------------------------------------
# router
# ---------------------------------------------------------------------------

def _answer(question: str, intent: str, text: str, data,
            store: SoccerStore) -> dict:
    return {"question": question, "intent": intent, "answer": text,
            "data": data}


def nl_query(store: SoccerStore, question: str) -> dict:
    """Route a natural-language question to the query engine."""
    if not question or not question.strip():
        raise queries.QueryError("Question is required")
    qn = normalize_text(question)
    teams = extract_teams(store, qn)
    years = _extract_years(qn)
    year = years[0] if years else None
    comp = normalize_competition(qn)
    pos_group = _extract_position(qn)

    def Q(fn: Callable, *args, **kwargs):
        return fn(store, *args, **kwargs)

    # 1. "When did X last play Y?" / most recent meeting
    if (re.search(r"\b(last|most recent)\b", qn)
            and re.search(r"\b(play|played|met|faced|game|match|encounter)\b", qn)
            and len(teams) >= 2):
        data = Q(queries.get_last_match, teams[0]["display"],
                 teams[1]["display"])
        if data.get("found"):
            m = data["match"]
            text = (f"{teams[0]['display']} last played "
                    f"{teams[1]['display']} on {m['date']}: "
                    f"{m['home_team']} {m['score']} {m['away_team']} "
                    f"[{m['competition']}]")
        else:
            text = data.get("message", "No match found")
        return _answer(question, "last_match", text, data, store)

    # 2. "Compare the 2018 and 2019 seasons"
    if re.search(r"\bcompare\b", qn) and len(years) >= 2:
        data = Q(queries.season_comparison, years[0], years[1],
                 competition=comp or COMPETITION_BRASILEIRAO)
        sa, sb = data["season_a"], data["season_b"]
        text = (f"Season comparison ({data['competition']}):\n"
                f"- {sa['season']}: {sa['matches']} matches, "
                f"{sa['total_goals']} goals "
                f"(avg {sa['avg_goals_per_match']}), "
                f"champion: {sa['champion']}\n"
                f"- {sb['season']}: {sb['matches']} matches, "
                f"{sb['total_goals']} goals "
                f"(avg {sb['avg_goals_per_match']}), "
                f"champion: {sb['champion']}")
        return _answer(question, "season_comparison", text, data, store)

    # 3. head-to-head / "X vs Y"
    if (re.search(r"head[- ]?to[- ]?head|\bcompare\b|\bvs\.?\b|\bversus\b", qn)
            and len(teams) >= 2):
        data = Q(queries.head_to_head, teams[0]["display"],
                 teams[1]["display"], competition=comp)
        r = data["record_from_a_perspective"]
        lines = [f"{data['perspective']} — {data['total_matches']} matches "
                 f"in dataset:"]
        lines.append(f"- {data['team_a']['display']} wins: {r['team_a_wins']}")
        lines.append(f"- {data['team_b']['display']} wins: {r['team_b_wins']}")
        lines.append(f"- Draws: {r['draws']}")
        for m in data["matches"][:10]:
            lines.append(_match_line(m))
        if data["total_matches"] > 10:
            lines.append(f"- ... ({data['total_matches'] - 10} more in dataset)")
        return _answer(question, "head_to_head", "\n".join(lines), data, store)

    # 4. "Who won the 2019 Brasileirao?"
    if re.search(r"\bwho won\b|\bchampion\b|\bwinner\b|\bcampe", qn) and year:
        data = Q(queries.standings,
                 competition=comp or COMPETITION_BRASILEIRAO, season=year)
        table = data["table"]
        if table:
            top = table[0]
            text = (f"{top['team']} won the {year} "
                    f"{data['competition'].split(' (')[0]} "
                    f"(calculated from {data['matches_counted']} matches): "
                    f"{top['points']} pts "
                    f"({top['wins']}W, {top['draws']}D, {top['losses']}L)")
        else:
            text = f"No matches found for {data['competition']} {year}"
        return _answer(question, "champion", text, data, store)

    # 5. relegation
    if re.search(r"relegat", qn):
        if not year:
            return _answer(question, "relegation",
                           "Please specify a season, e.g. "
                           "'Which teams were relegated in 2020?'",
                           None, store)
        data = Q(queries.standings,
                 competition=comp or COMPETITION_BRASILEIRAO, season=year)
        table = data["table"]
        bottom = [r for r in table if r.get("relegation_zone")]
        lines = [f"{year} {data['competition']} — bottom of the calculated "
                 f"table (relegation zone, bottom 4):"]
        for r in bottom:
            lines.append(f"- {r['rank']}. {r['team']} — {r['points']} pts "
                         f"({r['wins']}W, {r['draws']}D, {r['losses']}L)")
        lines.append("(Relegation zones are inferred from league position; "
                     "the datasets contain no official relegation table.)")
        return _answer(question, "relegation", "\n".join(lines), data, store)

    # 6. cup finals
    if re.search(r"\bfinal", qn) and comp in {COMPETITION_COPA_DO_BRASIL,
                                              COMPETITION_LIBERTADORES}:
        data = Q(queries.search_matches, competition=comp, finals_only=True,
                 season=year, limit=200)
        matches = data["matches"]
        lines = [f"{comp} finals in the dataset"
                 + (f" ({year})" if year else "") + ":"]
        if comp == COMPETITION_COPA_DO_BRASIL:
            # group two-legged finals and compute the aggregate score
            by_season: dict = {}
            for m in matches:
                by_season.setdefault(m["season"], []).append(m)
            for seas in sorted(by_season, key=lambda s: (s is None, s)):
                legs = by_season[seas]
                agg: dict = {}
                for leg in legs:
                    agg[leg["home_team"]] = agg.get(leg["home_team"], 0) + \
                        (leg["home_goals"] or 0)
                    agg[leg["away_team"]] = agg.get(leg["away_team"], 0) + \
                        (leg["away_goals"] or 0)
                scores = sorted(agg.values(), reverse=True)
                if len(scores) == 2 and scores[0] != scores[1]:
                    winner = max(agg, key=lambda t: agg[t])
                    headline = f"{seas}: {winner} win the final"
                else:
                    headline = f"{seas}: aggregate level"
                lines.append(f"- {headline} "
                             f"({', '.join(f'{t} {g}' for t, g in agg.items())})")
                for leg in legs:
                    lines.append("  " + _match_line(leg))
        else:
            for m in matches:
                lines.append(_match_line(m))
        if not matches:
            lines.append("- (none found)")
        return _answer(question, "cup_finals", "\n".join(lines), data, store)

    # 7. Libertadores bracket / stages
    if re.search(r"\bbracket\b|\bstages?\b", qn) and \
            comp == COMPETITION_LIBERTADORES:
        data = Q(queries.search_matches, competition=comp, season=year,
                 limit=1000)
        by_stage: dict = {}
        for m in data["matches"]:
            by_stage.setdefault(m.get("stage") or "unknown", []).append(m)
        order = ["group stage", "round of 16", "quarterfinals", "semifinals",
                 "final"]
        lines = [f"{comp}" + (f" {year}" if year else "") +
                 " — stages in the dataset:"]
        for stage in order + [s for s in by_stage if s not in order]:
            if stage not in by_stage:
                continue
            lines.append(f"- {stage}: {len(by_stage[stage])} matches")
            if stage == "final":
                for m in by_stage[stage][:4]:
                    lines.append("  " + _match_line(m))
        return _answer(question, "bracket", "\n".join(lines), data, store)

    # 8. standings / table
    if re.search(r"\bstandings?\b|\btable\b|classif", qn):
        data = Q(queries.standings,
                 competition=comp or COMPETITION_BRASILEIRAO, season=year)
        lines = [f"{data['season'] or 'all seasons'} "
                 f"{data['competition']} — calculated standings:"]
        for r in data["table"][:10]:
            lines.append(f"- {r['rank']}. {r['team']} — {r['points']} pts "
                         f"({r['wins']}W, {r['draws']}D, {r['losses']}L, "
                         f"GD {r['goal_difference']})")
        return _answer(question, "standings", "\n".join(lines), data, store)

    # 9. averages / goals per match
    if re.search(r"average goals|goals per match|\baverage\b", qn):
        if comp:
            data = Q(queries.competition_summary, comp, season=year)
            text = (f"{data['competition']}"
                    + (f" {data['season']}" if data["season"] else "")
                    + f": average {data['avg_goals_per_match']} goals per "
                    f"match ({data['total_goals']} goals in "
                    f"{data['matches_with_result']} matches); home win rate "
                    f"{data['home_win_rate']}%, draws {data['draw_rate']}%, "
                    f"away win rate {data['away_win_rate']}%")
        else:
            data = {c: Q(queries.competition_summary, c)
                    for c in (COMPETITION_BRASILEIRAO,
                              COMPETITION_COPA_DO_BRASIL,
                              COMPETITION_LIBERTADORES)}
            lines = ["Average goals per match by competition (all seasons):"]
            for c, d in data.items():
                lines.append(f"- {c}: {d['avg_goals_per_match']} "
                             f"({d['matches_with_result']} matches)")
            text = "\n".join(lines)
        return _answer(question, "averages", text, data, store)

    # 10. biggest wins
    if re.search(r"biggest win|goleada|biggest victory|most dominant|"
                 r"crushing|heaviest", qn):
        data = Q(queries.biggest_wins, competition=comp, season=year,
                 limit=10)
        lines = ["Biggest victories"
                 + (f" in {comp}" if comp else " in the dataset")
                 + (f" ({year})" if year else "") + ":"]
        for i, m in enumerate(data["wins"], 1):
            lines.append(f"{i}. {m['date']}: {m['home_team']} {m['score']} "
                         f"{m['away_team']} ({m['competition']}, margin "
                         f"{m['margin']})")
        return _answer(question, "biggest_wins", "\n".join(lines), data, store)

    # 11. best home/away record (no specific team)
    if re.search(r"best (home|away) record|which team.*(home|away)", qn) \
            and not teams:
        venue = "away" if "away" in qn else "home"
        data = Q(queries.record_rankings, venue=venue, competition=comp,
                 season=year, limit=10)
        lines = [f"Best {venue} records"
                 + (f" in {comp}" if comp else "")
                 + (f" ({year})" if year else "")
                 + f" (min {data['min_matches']} matches):"]
        for i, r in enumerate(data["rankings"], 1):
            lines.append(f"{i}. {r['team']} — {r['win_rate']}% win rate "
                         f"({r['wins']}W in {r['matches']} {venue} matches)")
        return _answer(question, f"best_{venue}_record",
                       "\n".join(lines), data, store)

    # 12. which team scored the most goals
    if re.search(r"most goals|scored the most|top scor", qn):
        if comp and year:
            data = Q(queries.teams_by_goals, comp, year, limit=10)
            lines = [f"Teams by goals scored — {comp} {year}:"]
            for i, r in enumerate(data["teams"], 1):
                lines.append(f"{i}. {r['team']} — {r['goals_scored']} goals "
                             f"in {r['matches']} matches")
            return _answer(question, "teams_by_goals",
                           "\n".join(lines), data, store)

    # 13. team record
    if re.search(r"\brecord\b|\bhow has .* done\b|\bhow did .* do\b", qn) \
            and teams:
        venue = "home" if re.search(r"\bhome\b", qn) else \
            ("away" if re.search(r"\baway\b", qn) else "any")
        data = Q(queries.get_team_record, teams[0]["display"],
                 competition=comp, season=year, venue=venue)
        rec = data[venue] if venue in ("home", "away") else data["overall"]
        label = f"{data['team']['display']}"
        if venue != "any":
            label += f" {venue} record"
        if comp:
            label += f" in {comp}"
        if year:
            label += f" ({year})"
        text = f"{label}:\n" + _record_line(rec)
        return _answer(question, "team_record", text, data, store)

    # 14. competitions a team played in / team network
    if re.search(r"competitions?|where has|which leagues", qn) and teams:
        data = Q(queries.team_network, teams[0]["display"])
        lines = [f"{data['team']['display']} — {data['total_matches']} "
                 f"matches in the dataset:"]
        for c, info in data["competitions"].items():
            seasons = info["seasons"]
            span = (f"{seasons[0]}-{seasons[-1]}" if seasons else "?")
            lines.append(f"- {c}: {info['matches']} matches ({span})")
        if data["rivals"]:
            names = ", ".join(r["team"] for r in data["rivals"][:6])
            lines.append(f"- Traditional rivals: {names}")
        return _answer(question, "team_network", "\n".join(lines), data, store)

    # 15. matches of a team
    if re.search(r"\bmatches\b|\bgames\b|\bplayed\b|\bfixtures?\b|\bresults\b", qn) \
            and teams:
        data = Q(queries.search_matches, team=teams[0]["display"],
                 competition=comp, season=year, limit=50)
        lines = [f"{teams[0]['display']} matches"
                 + (f" in {comp}" if comp else "")
                 + (f" ({year})" if year else "")
                 + f" — {data['total_count']} found:"]
        for m in data["matches"][:15]:
            lines.append(_match_line(m))
        if data["total_count"] > 15:
            lines.append(f"- ... ({data['total_count'] - 15} more; use the "
                         f"search_matches tool for full results)")
        return _answer(question, "team_matches", "\n".join(lines), data, store)

    # 16. derbies / classics
    named_derby = next((d for d in DERBIES
                        if normalize_text(d["nickname"]) in qn), None)
    if re.search(r"\bderb|\bclassic|rivalr", qn) or named_derby:
        data = Q(queries.derby_matches, year=year,
                 derby=named_derby["nickname"] if named_derby else None)
        derbies = data["derbies"]
        if teams:
            # e.g. "What classics did Flamengo play in 2019?" — keep only
            # derbies involving the mentioned team
            derbies = [d for d in derbies
                       if any(t["display"] in d["teams"] for t in teams)]
        lines = ["Derbies"
                 + (f" involving {teams[0]['display']}" if teams else "")
                 + (f" in {year}" if year else "") + ":"]
        shown = 0
        for d in derbies:
            if d["matches_in_filter"] == 0:
                continue
            lines.append(f"- {d['derby']} "
                         f"({d['teams'][0]} vs {d['teams'][1]}): "
                         f"{d['matches_in_filter']} matches")
            for m in d["matches"][:3]:
                lines.append("  " + _match_line(m))
                shown += 1
            if shown > 20:
                break
        if len(lines) == 1:
            lines.append("- (no derby matches in the selected filters)")
        data["derbies"] = derbies
        return _answer(question, "derbies", "\n".join(lines), data, store)

    # 17. players at a club / squad
    if re.search(r"\bplayers?\b|\bsquad\b|\bwho plays\b", qn) and teams:
        data = Q(queries.search_players, club=teams[0]["display"],
                 sort_by="overall", limit=15)
        lines = [f"Players at {teams[0]['display']} "
                 f"(FIFA dataset, by rating):"]
        for i, p in enumerate(data["players"], 1):
            lines.append(f"{i}. {p['name']} — Overall: {p['overall']}, "
                         f"Position: {p['position']}, Club: {p['club']}")
        if not data["players"]:
            lines.append("- (none found)")
        lines.extend(f"Note: {n}" for n in data["notes"])
        return _answer(question, "players_at_club", "\n".join(lines), data,
                       store)

    # 18. players by position (and optionally club)
    if pos_group and teams:
        data = Q(queries.search_players, club=teams[0]["display"],
                 position_group=pos_group, sort_by="overall", limit=15)
        group_name = {"FW": "forwards", "MF": "midfielders",
                      "DF": "defenders", "GK": "goalkeepers"}[pos_group]
        lines = [f"{group_name.capitalize()} at {teams[0]['display']} "
                 f"(FIFA dataset):"]
        for i, p in enumerate(data["players"], 1):
            lines.append(f"{i}. {p['name']} — {p['position']}, "
                         f"Overall: {p['overall']}")
        if not data["players"]:
            lines.append("- (none found)")
        lines.extend(f"Note: {n}" for n in data["notes"])
        return _answer(question, "players_by_position", "\n".join(lines),
                       data, store)

    # 19. Brazilian players
    if re.search(r"brazilian|brasileir", qn) and \
            re.search(r"\bplayers?\b|\bnationals?\b", qn):
        if re.search(r"brazilian clubs|clubs in brazil|in brazil", qn):
            data = Q(queries.players_at_brazilian_clubs)
            lines = ["Brazilian players at Brazilian clubs "
                     "(FIFA dataset):"]
            for r in data["clubs"][:12]:
                lines.append(f"- {r['club']}: {r['players']} players "
                             f"(avg rating: {r['avg_overall']}, top: "
                             f"{r['top_player']['name']} {r['top_player']['overall']})")
            lines.extend(f"Note: {n}" for n in data["notes"])
            return _answer(question, "brazilians_at_clubs",
                           "\n".join(lines), data, store)
        data = Q(queries.search_players, nationality="Brazil",
                 sort_by="overall", limit=10)
        total = data["total_matched"]
        lines = [f"Top-rated Brazilian players in the dataset "
                 f"({total} total):"]
        for i, p in enumerate(data["players"], 1):
            lines.append(f"{i}. {p['name']} — Overall: {p['overall']}, "
                         f"Position: {p['position']}, Club: {p['club']}")
        return _answer(question, "brazilian_players", "\n".join(lines), data,
                       store)

    # 20. player identity ("Who is Gabriel Barbosa?")
    if re.search(r"\bwho is\b|\bwho was\b|tell me about|\binfo\b", qn):
        residue = qn
        for t in teams:
            residue = residue.replace(t["text"], " ")
        residue = _YEAR_RE.sub(" ", residue)
        words = [w for w in residue.split() if w not in _NAME_STOPWORDS]
        name = " ".join(words).strip() or question
        data = Q(queries.get_player, name)
        if data.get("found"):
            p = data["player"]
            text = (f"{p['name']} — {p.get('nationality')}, age "
                    f"{p.get('age')}, Overall: {p.get('overall')}, "
                    f"Potential: {p.get('potential')}, Position: "
                    f"{p.get('position')}, Club: {p.get('club')}")
            if data.get("note"):
                text += f"\nNote: {data['note']}"
            return _answer(question, "player", text, data, store)
        if not data.get("found"):
            # Name-like residue (capitalised in the question, short, and an
            # explicit "who is"-style query) -> report the miss with the
            # closest candidates; otherwise fall through to the fallback
            # (e.g. "tell me about quantum football theories").
            residue_words = [w for w in name.split() if w]
            name_like = (1 <= len(residue_words) <= 3
                         and all(w[0].isupper() for w in residue_words)
                         and re.search(r"\bwho is\b|\bwho was\b|\binfo\b",
                                       qn) is not None)
            if name_like:
                text = data.get("message", "Player not found")
                return _answer(question, "player", text, data, store)

    # 21. score follow-up without context
    if re.search(r"\bscore\b", qn) and not teams:
        return _answer(question, "needs_context",
                       "Which match's score do you mean? Name the two teams "
                       "(e.g. 'What was the score of Flamengo vs Fluminense "
                       "on 2023-09-03?') or use search_matches.",
                       None, store)

    # fallback
    data = Q(queries.dataset_overview)
    text = ("I couldn't map that question to a specific query. Available "
            "data: "
            f"{data['matches_total']} matches across "
            f"{len(data['competitions'])} competitions, "
            f"{data['players_total']} players. Try questions like 'Who won "
            "the 2019 Brasileirao?', 'Show me all Flamengo vs Fluminense "
            "matches' or call the typed tools directly (see list_tools).")
    return _answer(question, "fallback", text, None, store)