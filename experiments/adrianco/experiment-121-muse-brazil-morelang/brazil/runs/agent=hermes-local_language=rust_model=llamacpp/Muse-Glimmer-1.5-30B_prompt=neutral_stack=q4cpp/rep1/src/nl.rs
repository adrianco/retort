//! Natural-language query handling: heuristic intent detection over the
//! query engine. Deterministic and offline (no LLM call).

use crate::data::*;
use crate::query::*;

const RIVALS: &[(&str, &str)] = &[
    ("Flamengo", "Fluminense"),
    ("Flamengo", "Botafogo"),
    ("Flamengo", "Vasco"),
    ("Palmeiras", "Sao Paulo"),
    ("Palmeiras", "Corinthians"),
    ("Corinthians", "Sao Paulo"),
    ("Corinthians", "Palmeiras"),
    ("Corinthians", "Santos"),
    ("Santos", "Sao Paulo"),
    ("Gremio", "Internacional"),
    ("Atletico Mineiro", "Cruzeiro"),
    ("Athletico Paranaense", "Coritiba"),
];

fn first_year(text: &str) -> Option<i32> {
    text.split(|c: char| !c.is_ascii_digit())
        .find(|tok| tok.len() == 4 && (1900..=2100).contains(&tok.parse::<i32>().unwrap_or(0)))
        .and_then(|tok| tok.parse::<i32>().ok())
}

fn detected_competition(text: &str) -> Option<&'static str> {
    let n = normalize_text(text);
    if n.contains("copa do brasil") {
        Some("Copa do Brasil")
    } else if n.contains("libertadores") {
        Some("Copa Libertadores")
    } else if n.contains("serie b") {
        Some("Serie B")
    } else if n.contains("serie c") {
        Some("Serie C")
    } else if n.contains("brasileirao")
        || n.contains("serie a")
        || n.contains("campeonato brasileiro")
    {
        Some("Brasileirao Serie A")
    } else {
        None
    }
}

/// Find teams mentioned in `text`, longest alias first, de-duplicated by canon.
pub fn detect_teams(text: &str) -> Vec<String> {
    let n = normalize_text(text);
    let mut found: Vec<(usize, String, String)> = Vec::new(); // (pos, canon, display)
    for (needle, canon, display) in TEAM_ALIASES {
        if n.contains(needle) && !found.iter().any(|(_, c, _)| c == canon) {
            found.push((
                n.find(needle).unwrap_or(usize::MAX),
                canon.to_string(),
                display.to_string(),
            ));
        }
    }
    // Also detect bare state-suffixed forms, e.g. "Palmeiras-SP".
    found.sort_by_key(|(pos, _, _)| *pos);
    found.into_iter().map(|(_, _, d)| d).collect()
}

fn contains(text_norm: &str, words: &[&str]) -> bool {
    words.iter().any(|w| text_norm.contains(w))
}

pub fn answer_query(store: &Store, question: &str) -> String {
    let norm = normalize_text(question);
    let year = first_year(question);
    let teams = detect_teams(question);
    let competition = detected_competition(question);

    // Head-to-head / most recent meeting between two teams.
    if teams.len() >= 2
        && (norm.contains(" vs ")
            || norm.contains(" versus ")
            || norm.contains("head to head")
            || norm.contains("head-to-head")
            || norm.contains("last play")
            || norm.contains("most recent")
            || norm.contains("compare"))
    {
        let h = head_to_head(store, &teams[0], &teams[1]);
        if norm.contains("last play") || norm.contains("most recent") || norm.contains("when did") {
            if let Some(last) = h.matches.last() {
                return format!("Most recent {} vs {} match:\n- {}\n\nHead-to-head in dataset: {} wins: {}, {} wins: {}, draws: {} ({} matches total)",
                    display_team(&teams[0]), display_team(&teams[1]), format_match(last),
                    display_team(&teams[0]), h.a_wins, display_team(&teams[1]), h.b_wins, h.draws, h.total());
            }
            return format!(
                "No matches between {} and {} found in the dataset.",
                teams[0], teams[1]
            );
        }
        return format_h2h(&h);
    }

    // Who won / standings for a season.
    if contains(
        &norm,
        &["who won", "winner", "champion", "standings", "table"],
    ) && year.is_some()
    {
        let (season, rows) = standings(store, year, competition);
        let mut out = format_standings(season, competition.unwrap_or("Brasileirao Serie A"), &rows);
        if let Some(first) = rows.first() {
            out.push_str(&format!(
                "Winner: {} ({} points)\n",
                first.team,
                first.points()
            ));
        }
        return out;
    }

    // Derbies.
    if norm.contains("derby") || norm.contains("derbies") {
        let mut all = Vec::new();
        for (a, b) in RIVALS {
            let mut ms = search_matches(
                store,
                &MatchQuery {
                    team: Some(a.to_string()),
                    opponent: Some(b.to_string()),
                    season: year,
                    ..Default::default()
                },
            );
            all.append(&mut ms);
        }
        sort_by_date(&mut all);
        return format_matches(
            &format!(
                "Derbies{}",
                year.map(|y| format!(" in {}", y)).unwrap_or_default()
            ),
            &all,
        );
    }

    // Average goals / competition aggregates.
    if norm.contains("average goals")
        || norm.contains("goals per match")
        || norm.contains("home win rate")
    {
        let stats = competition_stats(store, competition, year);
        return format_competition_stats(&stats);
    }

    // Biggest wins.
    if norm.contains("biggest") && norm.contains("win") {
        let wins = biggest_wins(store, competition, year, 10);
        return format_matches(
            &format!(
                "Biggest wins{}",
                competition
                    .map(|c| format!(" in {}", c))
                    .unwrap_or_default()
            ),
            &wins,
        );
    }

    // Best home / away record.
    if contains(&norm, &["best home", "best away"]) {
        let venue = if norm.contains("best home") {
            "home"
        } else {
            "away"
        };
        let mut rows: Vec<TeamStats> = all_team_stats(store, year, competition)
            .into_iter()
            .filter(|r| {
                if venue == "home" {
                    r.home_played >= 5
                } else {
                    r.away_played >= 5
                }
            })
            .collect();
        rows.sort_by(|a, b| {
            let (ra, rb) = if venue == "home" {
                (a.home_win_rate(), b.home_win_rate())
            } else {
                (a.away_win_rate(), b.away_win_rate())
            };
            rb.partial_cmp(&ra).unwrap_or(std::cmp::Ordering::Equal)
        });
        rows.truncate(10);
        let mut out = format!(
            "Teams with the best {} record{}\n",
            venue,
            year.map(|y| format!(" in {}", y)).unwrap_or_default()
        );
        for r in &rows {
            out.push_str(&format!(
                "- {}: {:.1}% ({}W {}D {}L)\n",
                r.team,
                if venue == "home" {
                    r.home_win_rate()
                } else {
                    r.away_win_rate()
                } * 100.0,
                if venue == "home" {
                    r.home_wins
                } else {
                    r.away_wins
                },
                if venue == "home" {
                    r.home_draws
                } else {
                    r.away_draws
                },
                if venue == "home" {
                    r.home_losses
                } else {
                    r.away_losses
                }
            ));
        }
        return out;
    }

    // Most goals by a team (season / competition).
    if contains(&norm, &["most goals", "scored the most", "top scorers"])
        && !norm.contains("player")
    {
        let mut rows = all_team_stats(store, year, competition);
        rows.sort_by(|a, b| b.goals_for.cmp(&a.goals_for));
        rows.truncate(10);
        let mut out = format!(
            "Teams by goals scored{}\n",
            year.map(|y| format!(" in {}", y)).unwrap_or_default()
        );
        for r in &rows {
            out.push_str(&format!(
                "- {}: {} goals in {} matches\n",
                r.team, r.goals_for, r.played
            ));
        }
        return out;
    }

    // Players for a club / top-rated at a club / forwards etc.
    if contains(
        &norm,
        &[
            "players",
            "player",
            "forwards",
            "highest rated",
            "top rated",
            "top-rated",
            "highest-rated",
        ],
    ) {
        if let Some(club) = teams.first() {
            // Teams detected are match teams; club search uses the raw
            // question's team display name as a club substring.
            let group = if contains(&norm, &["forward"]) {
                Some("forward")
            } else if contains(&norm, &["midfielder"]) {
                Some("midfielder")
            } else if contains(&norm, &["defender"]) {
                Some("defender")
            } else if contains(&norm, &["goalkeeper"]) {
                Some("goalkeeper")
            } else {
                None
            };
            let players = search_players(
                store,
                &PlayerQuery {
                    club: Some(club.clone()),
                    position_group: group.map(|g| g.to_string()),
                    limit: Some(20),
                    ..Default::default()
                },
            );
            return format_players(
                &format!("Players at {} (FIFA dataset, sorted by Overall)", club),
                &players,
            );
        }
        if norm.contains("brazilian") {
            let players = search_players(
                store,
                &PlayerQuery {
                    nationality: Some("Brazil".into()),
                    limit: Some(20),
                    ..Default::default()
                },
            );
            return format_players("Top-rated Brazilian players in dataset", &players);
        }
        if norm.contains("highest rated")
            || norm.contains("top rated")
            || norm.contains("top-rated")
        {
            let players = search_players(
                store,
                &PlayerQuery {
                    limit: Some(20),
                    ..Default::default()
                },
            );
            return format_players("Highest-rated players in dataset", &players);
        }
        // Fallback: name search over words after "who is" / "find".
        let needle: String = question
            .split_whitespace()
            .skip(2)
            .take(3)
            .collect::<Vec<_>>()
            .join(" ");
        if !needle.is_empty() {
            let players = search_players(
                store,
                &PlayerQuery {
                    name: Some(needle.clone()),
                    limit: Some(10),
                    ..Default::default()
                },
            );
            return format_players(&format!("Player search: {}", needle), &players);
        }
    }

    // "Who is <name>?"
    if norm.starts_with("who is") {
        let needle = question
            .split_whitespace()
            .skip(2)
            .collect::<Vec<_>>()
            .join(" ");
        if !needle.is_empty() {
            let players = search_players(
                store,
                &PlayerQuery {
                    name: Some(needle.clone()),
                    limit: Some(10),
                    ..Default::default()
                },
            );
            return format_players(&format!("Player: {}", needle), &players);
        }
    }

    // Competitions a team played in.
    if norm.contains("competitions has")
        || norm.contains("competitions did")
        || norm.contains("what competitions")
    {
        if let Some(team) = teams.first() {
            let comps = competitions_played_by(store, team);
            return format!(
                "{} has played in: {}",
                team,
                if comps.is_empty() {
                    "no competitions in the dataset".to_string()
                } else {
                    comps.join(", ")
                }
            );
        }
    }

    // Team home/away record or team stats in a season.
    if let Some(team) = teams.first() {
        if contains(&norm, &["home record", "away record"]) {
            let venue = if norm.contains("home") {
                Some("home")
            } else {
                Some("away")
            };
            let stats = team_stats(store, team, year, competition);
            return format_stats(
                &format!(
                    "{} {} record{}",
                    team,
                    venue.unwrap_or(""),
                    year.map(|y| format!(" ({})", y)).unwrap_or_default()
                ),
                &stats,
                venue,
            );
        }
        if contains(
            &norm,
            &["stats", "record", "performance", "matches did", "played in"],
        ) || year.is_some()
        {
            let matches = search_matches(
                store,
                &MatchQuery {
                    team: Some(team.clone()),
                    season: year,
                    competition: competition.map(|c| c.to_string()),
                    limit: Some(20),
                    ..Default::default()
                },
            );
            let stats = team_stats(store, team, year, competition);
            let mut out = format_stats(
                &format!(
                    "{} stats{}",
                    team,
                    year.map(|y| format!(" ({})", y)).unwrap_or_default()
                ),
                &stats,
                None,
            );
            out.push_str(&format_matches(
                &format!("Recent / sample matches ({} shown)", matches.len()),
                &matches,
            ));
            return out;
        }
        let matches = search_matches(
            store,
            &MatchQuery {
                team: Some(team.clone()),
                limit: Some(20),
                ..Default::default()
            },
        );
        return format_matches(&format!("Matches involving {}", team), &matches);
    }

    if year.is_some() {
        let matches = search_matches(
            store,
            &MatchQuery {
                season: year,
                limit: Some(20),
                ..Default::default()
            },
        );
        return format_matches(&format!("Matches in {}", year.unwrap()), &matches);
    }

    format!("I could not determine the intent of \"{}\".\nTry e.g. \"Show me all Flamengo vs Fluminense matches\", \"What is Palmeiras' home record in 2019?\", \"Who are the top Brazilian players?\", or \"Who won the 2019 Brasileirao?\"\n\n{}", question, dataset_info(store))
}
