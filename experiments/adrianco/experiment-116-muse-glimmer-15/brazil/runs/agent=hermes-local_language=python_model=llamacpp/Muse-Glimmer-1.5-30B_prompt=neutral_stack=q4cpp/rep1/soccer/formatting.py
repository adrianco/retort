"""Human-readable rendering of query results (spec example formats)."""
from __future__ import annotations

from .models import Match, Player


def _match_line(m: Match) -> str:
    extra = f" ({m.competition}" + (f" Round {m.round}" if m.round else "") + \
            (f", {m.stage}" if m.stage else "") + ")"
    return f"- {m.date.isoformat() if m.date else '????-??-??'}: {m.home} {m.home_goal}-{m.away_goal} {m.away}{extra}"


def format_matches(matches: list[Match], title: str = "Matches") -> str:
    if not matches:
        return f"{title}\nNo matches found."
    shown = matches[:20]
    text = f"{title} ({len(matches)} total)\n" + "\n".join(_match_line(m) for m in shown)
    if len(matches) > 20:
        text += f"\n... ({len(matches) - 20} more matches in dataset)"
    return text


def format_h2h(h2h: dict) -> str:
    lines = [f"{h2h['team_a']} vs {h2h['team_b']} (head-to-head, {h2h['total']} matches)",
             f"Head-to-head in dataset: {h2h['team_a']} {h2h['a_wins']} wins, {h2h['team_b']} {h2h['b_wins']} wins, {h2h['draws']} draws"]
    if h2h["matches"]:
        lines.append("Recent:")
        lines.extend(_match_line(m) for m in h2h["matches"][:10])
    return "\n".join(lines)


def format_team_stats(s: dict) -> str:
    venue = "home" if s.get("home_only") else "away" if s.get("away_only") else "overall"
    header = f"{s['team']} {venue} record" + (f" ({s['competition']}{' ' + str(s['season']) if s.get('season') else ''})" if s.get("competition") else f" ({s['season']})" if s.get("season") else "")
    return (f"{header}\n- Matches: {s['matches']}\n- Wins: {s['wins']}, Draws: {s['draws']}, Losses: {s['losses']}\n"
            f"- Goals For: {s['goals_for']}, Goals Against: {s['goals_against']}\n"
            f"- Win rate: {s['win_rate']}%  Points: {s['points']}  Avg goals for: {s['avg_goals_for']}")


def format_standings(competition: str, season: int, rows: list[dict]) -> str:
    if not rows:
        return f"{season} {competition} standings\nNo data available."
    lines = [f"{season} {competition} Final Standings (calculated from matches):"]
    for r in rows:
        champion = " - Champion" if r["position"] == 1 else ""
        lines.append(f"{r['position']}. {r['team']} - {r['points']} pts "
                     f"({r['wins']}W, {r['draws']}D, {r['losses']}L) GF {r['goals_for']} GA {r['goals_against']}{champion}")
    return "\n".join(lines)


def format_averages(a: dict) -> str:
    scope = f" ({a['competition']}{' ' + str(a['season']) if a.get('season') else ''})" if a.get("competition") else ""
    return (f"Average goals per match{scope}: {a['avg_goals_per_match']} "
            f"({a['matches']} matches)\nHome win rate: {a['home_win_rate']}%, "
            f"Away win rate: {a['away_win_rate']}%, Draw rate: {a['draw_rate']}%")


def format_players(players: list[Player], title: str = "Players") -> str:
    if not players:
        return f"{title}\nNo players found."
    return title + "\n" + "\n".join(
        f"{i+1}. {p.name} - Overall: {p.overall}, Potential: {p.potential}, Position: {p.position}, "
        f"Club: {p.club}, Nationality: {p.nationality}, Age: {p.age}"
        for i, p in enumerate(players))


def format_season_comparison(cmp: dict) -> str:
    a, b = cmp["a"], cmp["b"]
    return (f"Season comparison ({cmp['competition']}): {cmp['season_a']} vs {cmp['season_b']}\n"
            f"{cmp['season_a']}: {a['matches']} matches, {a['avg_goals_per_match']} goals/match, "
            f"home win rate {a['home_win_rate']}%\n"
            f"{cmp['season_b']}: {b['matches']} matches, {b['avg_goals_per_match']} goals/match, "
            f"home win rate {b['home_win_rate']}%\n"
            f"Top scoring teams {cmp['season_a']}: " + ", ".join(f"{r['team']} ({r['goals_for']})" for r in cmp["top_scorer_teams_a"]) + "\n"
            f"Top scoring teams {cmp['season_b']}: " + ", ".join(f"{r['team']} ({r['goals_for']})" for r in cmp["top_scorer_teams_b"]))
