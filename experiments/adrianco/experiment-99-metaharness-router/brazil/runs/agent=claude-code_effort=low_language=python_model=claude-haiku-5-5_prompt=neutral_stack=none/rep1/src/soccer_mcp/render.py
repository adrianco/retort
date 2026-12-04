"""Plain-text formatting of query results for LLM and human consumption."""

from __future__ import annotations

from .dataset import HeadToHead, StandingRow, TeamRecord
from .loaders import Match, Player


def _match_line(match: Match) -> str:
    stage = f" ({match.competition}{', ' + match.stage if match.stage else ''})"
    return (f"- {match.date.isoformat()}: {match.home} {match.home_goals}-{match.away_goals} "
            f"{match.away}{stage}")


def format_matches(matches: list[Match], total: int | None = None) -> str:
    if not matches:
        return "No matches found in the dataset."
    lines = [_match_line(m) for m in matches]
    if total is not None and total > len(matches):
        lines.append(f"... ({total - len(matches)} more matches in dataset)")
    return "\n".join(lines)


def format_team_record(record: TeamRecord, label: str = "") -> str:
    title = f"{record.team} record{(' ' + label) if label else ''}:"
    if record.matches == 0:
        return f"{title}\n- No matches found in the dataset."
    return "\n".join([
        title,
        f"- Matches: {record.matches}",
        f"- Wins: {record.wins}, Draws: {record.draws}, Losses: {record.losses}",
        f"- Goals For: {record.goals_for}, Goals Against: {record.goals_against}",
        f"- Win rate: {record.win_rate}%",
    ])


def format_head_to_head(h2h: HeadToHead, limit: int = 10) -> str:
    total = len(h2h.matches)
    header = f"{h2h.team_a} vs {h2h.team_b}:"
    if total == 0:
        return f"{header}\n- No matches between these teams in the dataset."
    lines = [header] + [_match_line(m) for m in h2h.matches[:limit]]
    if total > limit:
        lines.append(f"... ({total - limit} more matches in dataset)")
    lines.append(
        f"\nHead-to-head in dataset: {h2h.team_a} {h2h.a_wins} wins, "
        f"{h2h.team_b} {h2h.b_wins} wins, {h2h.draws} draws "
        f"(goals {h2h.a_goals}-{h2h.b_goals})"
    )
    return "\n".join(lines)


def format_standings(rows: list[StandingRow], competition: str, season: int) -> str:
    if not rows:
        return f"No {competition} {season} matches in the dataset."
    lines = [f"{season} {competition} standings (calculated from matches):"]
    for row in rows:
        lines.append(
            f"{row.position}. {row.team} - {row.points} pts "
            f"({row.wins}W, {row.draws}D, {row.losses}L, GF {row.goals_for}, GA {row.goals_against})"
        )
    return "\n".join(lines)


def format_season_stats(stats: dict, label: str) -> str:
    if stats["matches"] == 0:
        return f"No matches found for {label}."
    return "\n".join([
        f"Statistics for {label}:",
        f"- Matches: {stats['matches']}",
        f"- Total goals: {stats['goals']}",
        f"- Average goals per match: {stats['goals_per_match']}",
        f"- Home win rate: {stats['home_win_pct']}%",
        f"- Draw rate: {stats['draw_pct']}%",
        f"- Away win rate: {stats['away_win_pct']}%",
    ])


def format_ranking(records: list[TeamRecord], label: str) -> str:
    if not records:
        return f"No teams meet the criteria for {label}."
    lines = [f"Teams ranked by {label}:"]
    for i, r in enumerate(records, start=1):
        lines.append(f"{i}. {r.team} - {r.win_rate}% wins ({r.wins}W, {r.draws}D, {r.losses}L "
                     f"in {r.matches} matches)")
    return "\n".join(lines)


def format_players(players: list[Player]) -> str:
    if not players:
        return "No players found in the dataset."
    lines = []
    for i, p in enumerate(players, start=1):
        lines.append(f"{i}. {p.name} - Overall: {p.overall}, Position: {p.position or 'n/a'}, "
                     f"Club: {p.club or 'n/a'}, Nationality: {p.nationality or 'n/a'}")
    return "\n".join(lines)


def format_clubs(rows: list[dict], label: str) -> str:
    if not rows:
        return f"No clubs found for {label}."
    lines = [f"Clubs by number of {label} players:"]
    for row in rows:
        lines.append(f"- {row['club']}: {row['players']} players (avg rating: {row['avg_overall']})")
    return "\n".join(lines)
