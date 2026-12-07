//! Plain-text rendering of query results for LLM consumption.

use crate::model::{Match, Player};
use crate::query_matches::{HeadToHead, LeagueStats, StandingRow, Tally, TeamRecord};

fn pct(value: f64) -> String {
    format!("{:.1}%", value * 100.0)
}

/// `2023-09-03: Flamengo 2-1 Fluminense (Brasileirão Série A, round 22)`.
pub fn match_line(m: &Match) -> String {
    let detail = match (&m.round, &m.stage) {
        (Some(round), _) => format!(", round {round}"),
        (None, Some(stage)) => format!(", {stage}"),
        (None, None) => String::new(),
    };
    format!(
        "{}: {} {}-{} {} ({}{})",
        m.date, m.home, m.home_goals, m.away_goals, m.away, m.competition, detail
    )
}

pub fn match_list(title: &str, matches: &[&Match], limit: usize) -> String {
    let mut out = format!("{title}\nMatches found: {}\n", matches.len());
    for m in matches.iter().take(limit) {
        out.push_str(&format!("- {}\n", match_line(m)));
    }
    if matches.len() > limit {
        out.push_str(&format!(
            "... ({} more matches in dataset)\n",
            matches.len() - limit
        ));
    }
    out
}

fn tally_line(tally: &Tally) -> String {
    format!(
        "Matches: {}, Wins: {}, Draws: {}, Losses: {}, Goals For: {}, Goals Against: {}, Win rate: {}",
        tally.played,
        tally.wins,
        tally.draws,
        tally.losses,
        tally.goals_for,
        tally.goals_against,
        pct(tally.win_rate())
    )
}

pub fn team_record(title: &str, record: &TeamRecord) -> String {
    format!(
        "{title}\n- {}\n- Home: {}\n- Away: {}\n",
        tally_line(&record.total),
        tally_line(&record.home),
        tally_line(&record.away)
    )
}

pub fn head_to_head(h: &HeadToHead, limit: usize) -> String {
    let t = &h.team_a_tally;
    let mut out = format!(
        "Head-to-head {} vs {} in dataset: {} wins {}, {} draws, {} wins {} (goals {}-{}) over {} matches\n",
        h.team_a,
        h.team_b,
        h.team_a,
        t.wins,
        t.draws,
        h.team_b,
        t.losses,
        t.goals_for,
        t.goals_against,
        t.played
    );
    for m in h.matches.iter().take(limit) {
        out.push_str(&format!("- {}\n", match_line(m)));
    }
    if h.matches.len() > limit {
        out.push_str(&format!(
            "... ({} more matches in dataset)\n",
            h.matches.len() - limit
        ));
    }
    out
}

pub fn standings(title: &str, rows: &[StandingRow]) -> String {
    let mut out = format!("{title}\n");
    if rows.is_empty() {
        out.push_str("No matches found for this competition and season.\n");
        return out;
    }
    for (i, row) in rows.iter().enumerate() {
        let t = &row.tally;
        out.push_str(&format!(
            "{}. {} - {} pts ({}W, {}D, {}L, GF {}, GA {}, GD {:+})\n",
            i + 1,
            row.team,
            t.points(),
            t.wins,
            t.draws,
            t.losses,
            t.goals_for,
            t.goals_against,
            t.goal_difference()
        ));
    }
    out
}

pub fn league_stats(title: &str, s: &LeagueStats) -> String {
    format!(
        "{title}\nMatches: {}\nAverage goals per match: {:.2}\nAverage home goals: {:.2}, average away goals: {:.2}\nHome win rate: {}, draw rate: {}, away win rate: {}\n",
        s.matches,
        s.avg_goals_per_match,
        s.avg_home_goals,
        s.avg_away_goals,
        pct(s.home_win_rate),
        pct(s.draw_rate),
        pct(s.away_win_rate)
    )
}

pub fn player_list(title: &str, players: &[&Player]) -> String {
    let mut out = format!("{title}\nPlayers found: {}\n", players.len());
    for (i, p) in players.iter().enumerate() {
        out.push_str(&format!(
            "{}. {} - Overall: {}, Potential: {}, Position: {}, Club: {}, Nationality: {}, Age: {}\n",
            i + 1,
            p.name,
            p.overall,
            p.potential,
            p.position,
            if p.club.is_empty() { "none" } else { &p.club },
            p.nationality,
            p.age
        ));
    }
    out
}
