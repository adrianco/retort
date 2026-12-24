"""Human-readable formatting + a small natural-language front door.

``ask()`` covers the sample questions in TASK.md by detecting known team
names, seasons and intent keywords. It is intentionally transparent:
anything it cannot parse falls back to a broad match search rather than
guessing an answer.
"""
import re

from .normalize import strip_accents


def format_match(m):
    d = m.get("date") or "????-??-??"
    label = m.get("competition") or ""
    if m.get("stage"):
        label += f" ({m['stage']})"
    elif m.get("round"):
        label += f" Round {m['round']}"
    return f"- {d}: {m['home_team']} {m['home_goals']}-{m['away_goals']} {m['away_team']} ({label})"


def format_head_to_head(h):
    return (f"Head-to-head: {h['team_a']} {h['team_a_wins']} wins, "
            f"{h['team_b']} {h['team_b_wins']} wins, {h['draws']} draws "
            f"({h['matches']} matches in dataset)")


def _detect_teams(text, teams):
    """Longest known-team names appearing (accent-insensitively) in text."""
    norm = strip_accents(text).lower()
    found = []
    for name in sorted(teams, key=len, reverse=True):
        needle = strip_accents(name).lower()
        if needle in norm and name not in found:
            found.append(name)
    return found


def _seasons(text):
    return [int(y) for y in re.findall(r"\b(?:19|20)\d\d\b", text)]


def _competition(text):
    t = text.lower()
    if "libertadores" in t: return "Copa Libertadores"
    if "copa do brasil" in t or "copa brasil" in t: return "Copa do Brasil"
    if "serie b" in t: return "Serie B"
    if "serie c" in t: return "Serie C"
    if "brasileir" in t or "serie a" in t: return "Brasileirão Serie A"
    return None


def ask(store, question):
    """Answer a natural-language question; returns formatted text."""
    q = question.strip()
    low = q.lower()
    teams = _detect_teams(q, store.known_teams())
    seasons = _seasons(q)
    comp = _competition(q)
    season = seasons[0] if seasons else None

    if "biggest win" in low or "largest win" in low or "biggest victories" in low:
        rows = store.biggest_wins(competition=comp, season=season, limit=10)
        return "Biggest victories:\n" + "\n".join(format_match(r) for r in rows) or "No matches found."

    if "average goals" in low or "goals per match" in low:
        st = store.competition_statistics(competition=comp, season=season)
        return (f"Average goals per match: {st.get('average_goals_per_match', 'n/a')} "
                f"({st.get('matches', 0)} matches, {st.get('total_goals', 0)} goals, "
                f"home win rate {st.get('home_win_rate', 'n/a')}%)")

    if ("top" in low and "player" in low) or "highest-rated" in low or "highest rated" in low:
        nat = "Brazil" if "brazil" in low else None
        rows = store.top_players(nationality=nat, club=teams[0] if teams else None, limit=10)
        if not rows: return "No players found."
        lines = [f"{i}. {p['name']} - Overall: {p['overall']}, Position: {p['position']}, Club: {p['club']}"
                 for i, p in enumerate(rows, 1)]
        return "Top-rated players:\n" + "\n".join(lines)

    if "who is" in low or "who are" in low:
        # Player lookup: take the words after "who is/are"
        m = re.search(r"who (?:is|are)\s+(.+?)\?*$", q, re.I)
        if m:
            hits = store.search_players(name=m.group(1).strip(), limit=5)
            if hits:
                return "\n".join(f"{p['name']} - Overall: {p['overall']}, Position: {p['position']}, "
                                  f"Club: {p['club']}, Nationality: {p['nationality']}, Age: {p['age']}"
                                  for p in hits)
            return f"No player found matching '{m.group(1).strip()}'."
        if teams:
            return f"{teams[0]}: {store.competition_statistics(competition=comp, season=season)}"

    if "players play for" in low or "players at" in low or "players from" in low:
        if teams:
            rows = store.players_by_club(teams[0], limit=20)
            return (f"Players at {teams[0]} ({len(rows)} in FIFA dataset):\n" +
                    "\n".join(f"- {p['name']} - Overall: {p['overall']}, {p['position']}" for p in rows)
                    if rows else f"No players found for {teams[0]} in the FIFA dataset.")

    if "won" in low and "brasileir" in low and season:
        st = store.standings(season=season, competition="Brasileirão Serie A", limit=1)
        if st["standings"]:
            top = st["standings"][0]
            return f"{season} Brasileirão champion: {top['team']} - {top['points']} pts ({top['wins']}W, {top['draws']}D, {top['losses']}L)"
        return f"No {season} Brasileirão data."

    if "standings" in low and season:
        st = store.standings(season=season, competition=comp or "Brasileirão Serie A", limit=10)
        return (f"{season} {st['competition']} standings:\n" +
                "\n".join(f"{r['position']}. {r['team']} - {r['points']} pts ({r['wins']}W, {r['draws']}D, {r['losses']}L)"
                          for r in st["standings"]) or "No data.")

    if "last play" in low or "last played" in low or "most recent" in low:
        if len(teams) >= 2:
            last = store.last_match_between(teams[0], teams[1], competition=comp)
            return f"Most recent {teams[0]} vs {teams[1]}: {format_match(last)}" if last else "No matches found between these teams."
        if teams:
            ms = store.search_matches(team=teams[0], competition=comp, season=season, limit=1)
            return format_match(ms[-1]) if ms else f"No matches found for {teams[0]}."

    if "home record" in low or "away record" in low:
        if teams:
            st = store.team_statistics(teams[0], season=season, competition=comp,
                                        home_only="home" in low, away_only="away" in low)
            return (f"{teams[0]} {'home' if 'home' in low else 'away' if 'away' in low else ''} record "
                    f"({season or 'all seasons'}): {st['matches']} matches, "
                    f"{st['wins']}W {st['draws']}D {st['losses']}L, "
                    f"GF {st['goals_for']}, GA {st['goals_against']}, win rate {st['win_rate']}%")

    if "best home record" in low or "best away record" in low or "best record" in low:
        row = store.best_team_by_record(season=season, competition=comp, home_only="home" in low)
        return (f"Best {'home' if 'home' in low else ''} record: {row['team']} "
                f"({row['wins']}/{row['matches']} wins)") if row else "No data."

    if "most goals" in low or "top scor" in low:
        if season:
            top = store.top_scoring_team(season=season, competition=comp)
            return (f"Top-scoring team in {season}: {top['team']} ({top['goals']} goals in {top['matches']} matches)"
                    if top else "No data.")
        return "Please specify a season, e.g. 'Which team scored the most goals in Serie A 2023?'"

    if "compare" in low and len(seasons) >= 2:
        return str(store.compare_seasons(seasons[0], seasons[1], competition=comp))

    if "competitions has" in low or "played in" in low and teams:
        return str(store.competitions_for_team(teams[0]))

    if "derby" in low or "derbies" in low:
        rows = store.derbies(season=season, limit=20)
        return "Derbies:\n" + "\n".join(format_match(r) + f" [{r.get('derby','')}]" for r in rows) or "No derbies found."

    if len(teams) >= 2:
        h = store.head_to_head(teams[0], teams[1], competition=comp, season=season)
        return (format_head_to_head(h) + "\n" +
                "\n".join(format_match(r) for r in h["matches_list"][:20]))

    if teams:
        ms = store.search_matches(team=teams[0], competition=comp, season=season, limit=20)
        if ms:
            return f"Matches for {teams[0]}:\n" + "\n".join(format_match(r) for r in ms)
        return f"No matches found for {teams[0]}."

    if "brazilian players" in low:
        rows = store.top_players(nationality="Brazil", limit=10)
        return "Top-rated Brazilian players:\n" + "\n".join(
            f"{i}. {p['name']} - Overall: {p['overall']}, {p['position']}, {p['club']}" for i, p in enumerate(rows, 1))

    return ("I could not parse that question. Try e.g. 'Show me all Flamengo vs Fluminense matches', "
            "'What is Corinthians' home record in 2022?', 'Who are the highest-rated Brazilian players?', "
            "or 'What was the average goals per match in the Brasileirão?'")
