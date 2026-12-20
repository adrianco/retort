use serde_json::{json, Value as V};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, HashMap},
    io::{self, BufRead, Write},
};
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};
fn norm(s: &str) -> String {
    s.nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect::<String>()
        .to_lowercase()
        .replace(['-', '(', ')'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
fn team(s: &str) -> String {
    let n = norm(s);
    let mut t = n.as_str();
    if let Some((base, state)) = t.rsplit_once(' ') {
        if "ac al ap am ba ce df es go ma mt ms mg pa pb pr pe pi rj rn rs ro rr sc sp se to"
            .split_whitespace()
            .any(|x| x == state)
            && !matches!(base, "atletico" | "america" | "athletico" | "botafogo")
        {
            t = base;
        }
    }
    let t = t.strip_suffix(" fc").unwrap_or(t);
    match t {
        "atletico mg" | "atletico mineiro" | "clube atletico mineiro" => "atletico mg",
        "atletico goianiense" => "atletico go",
        "athletico"
        | "athletico pr"
        | "atletico pr"
        | "athletico paranaense"
        | "atletico paranaense" => "athletico pr",
        "america mineiro" => "america mg",
        "botafogo rj" => "botafogo",
        "sport club corinthians paulista" | "sc corinthians paulista" => "corinthians",
        "sociedade esportiva palmeiras" => "palmeiras",
        "clube de regatas do flamengo" | "cr flamengo" => "flamengo",
        "sao paulo futebol clube" => "sao paulo",
        "fortaleza esporte clube" => "fortaleza",
        "vasco da gama" | "cr vasco da gama" => "vasco",
        "ec bahia" => "bahia",
        "ec juventude" => "juventude",
        "sport recife" => "sport",
        "red bull bragantino" => "bragantino",
        _ => t,
    }
    .into()
}
fn competition(s: &str) -> String {
    match norm(s).as_str() {
        "brasileirao" | "brasileirao serie a" | "campeonato brasileiro" | "serie a" => {
            "Serie A".into()
        }
        "libertadores" | "copa libertadores" => "Libertadores".into(),
        "brazilian cup" | "copa do brasil" => "Copa do Brasil".into(),
        "serie b" => "Serie B".into(),
        "serie c" => "Serie C".into(),
        _ => s.into(),
    }
}
fn date(s: &str) -> String {
    let d = s.split_whitespace().next().unwrap_or("");
    if let [day, month, year] = d.split('/').collect::<Vec<_>>().as_slice() {
        format!("{year}-{month:0>2}-{day:0>2}")
    } else if d == "NA" {
        String::new()
    } else {
        d.into()
    }
}
#[derive(Clone)]
struct Game {
    home: String,
    away: String,
    date: String,
    season: i32,
    cup: String,
    stage: String,
    score: Option<(i32, i32)>,
    source: String,
    fields: V,
}
fn record(headers: &csv::StringRecord, row: &csv::StringRecord) -> V {
    V::Object(
        headers
            .iter()
            .zip(row)
            .filter(|(k, _)| !k.is_empty())
            .map(|(k, v)| (k.into(), json!(v)))
            .collect(),
    )
}
fn goal(s: &str) -> Option<i32> {
    s.strip_suffix(".0").unwrap_or(s).parse().ok()
}
struct Db {
    raw: Vec<Game>,
    games: Vec<Game>,
    players: Vec<V>,
}
const FILES: [&str; 6] = [
    "novo_campeonato_brasileiro",
    "Brasileirao_Matches",
    "Brazilian_Cup_Matches",
    "Libertadores_Matches",
    "BR-Football-Dataset",
    "fifa_data",
];
impl Db {
    fn load() -> Result<Self, Box<dyn std::error::Error>> {
        let mut raw = vec![];
        let mut players = vec![];
        let mut merged = HashMap::new();
        for (i, file) in FILES.iter().enumerate() {
            let mut reader = csv::Reader::from_path(format!(
                "{}/data/kaggle/{file}.csv",
                env!("CARGO_MANIFEST_DIR")
            ))?;
            let headers = reader.headers()?.clone();
            for row in reader.records() {
                let r = row?;
                let fields = record(&headers, &r);
                if i == 5 {
                    players.push(fields);
                    continue;
                }
                let (d, h, a, x, y, yr, st, c) = match i {
                    0 => (1, 4, 5, 6, 7, 2, 3, "Serie A"),
                    1 => (0, 1, 3, 5, 6, 7, 8, "Serie A"),
                    2 => (1, 2, 3, 4, 5, 6, 0, "Copa do Brasil"),
                    3 => (0, 1, 2, 3, 4, 5, 6, "Libertadores"),
                    _ => (12, 1, 4, 2, 3, 12, 0, &r[0]),
                };
                let date = date(&r[d]);
                let mut season = r[yr].get(..4).and_then(|s| s.parse().ok()).unwrap_or(0);
                if i == 4 && season == 2021 && date.as_str() < "2021-03-08" {
                    season = 2020
                }
                let mut stage = if i == 4 {
                    String::new()
                } else {
                    r[st].to_string()
                };
                if i == 2
                    && stage
                        == match season {
                            2012 => "6",
                            2016 => "7",
                            _ => "8",
                        }
                {
                    stage = "final".into()
                }
                let g = Game {
                    home: team(&r[h]),
                    away: team(&r[a]),
                    score: goal(&r[x]).zip(goal(&r[y])),
                    date,
                    season,
                    cup: c.into(),
                    stage,
                    source: file.to_string(),
                    fields,
                };
                let key = (
                    g.cup.clone(),
                    season,
                    g.home.clone(),
                    g.away.clone(),
                    if matches!(c, "Serie A" | "Copa do Brasil") {
                        String::new()
                    } else {
                        g.date.clone()
                    },
                );
                merged
                    .entry(key)
                    .and_modify(|old: &mut Game| {
                        if old.score.is_none() && g.score.is_some() {
                            let stage = old.stage.clone();
                            *old = g.clone();
                            old.stage = stage;
                        }
                        if old.stage.is_empty() {
                            old.stage = g.stage.clone()
                        }
                    })
                    .or_insert_with(|| g.clone());
                raw.push(g);
            }
        }
        // Extended data has no round. Infer the final only for seasons where
        // the last two matches are the two legs of the same tie.
        for year in 2021..=2023 {
            let mut cup: Vec<_> = raw
                .iter_mut()
                .filter(|g| g.season == year && g.cup == "Copa do Brasil" && g.source == FILES[4])
                .collect();
            cup.sort_by_key(|g| Reverse(g.date.clone()));
            if let [first, second, ..] = cup.as_mut_slice() {
                if first.home == second.away && second.home == first.away {
                    for leg in [first, second] {
                        leg.stage = "final".into();
                        if let Some(g) = merged.get_mut(&(
                            leg.cup.clone(),
                            year,
                            leg.home.clone(),
                            leg.away.clone(),
                            String::new(),
                        )) {
                            g.stage = "final".into()
                        }
                    }
                }
            }
        }
        let mut games: Vec<_> = merged.into_values().collect();
        games.sort_by(|a, b| {
            (&b.date, &b.home, &b.away, &b.cup).cmp(&(&a.date, &a.home, &a.away, &a.cup))
        });
        Ok(Self {
            games,
            raw,
            players,
        })
    }
}
#[derive(Default)]
struct Stats {
    wins: i32,
    draws: i32,
    losses: i32,
    gf: i32,
    ga: i32,
}
impl Stats {
    fn add(&mut self, x: i32, y: i32) {
        self.gf += x;
        self.ga += y;
        self.wins += (x > y) as i32;
        self.draws += (x == y) as i32;
        self.losses += (x < y) as i32
    }
    fn result(&self, name: &str) -> V {
        let n = self.wins + self.draws + self.losses;
        json!({"name":name,"played":n,"wins":self.wins,"draws":self.draws,"losses":self.losses,"points":3*self.wins+self.draws,"goals_for":self.gf,"goals_against":self.ga,"difference":self.gf-self.ga,"win_percent":(1000.*self.wins as f64/n as f64).round()/10.})
    }
}
fn derby(a: &str, b: &str) -> bool {
    [
        "flamengo|fluminense|botafogo|vasco",
        "palmeiras|sao paulo|santos|corinthians",
        "gremio|internacional",
        "cruzeiro|atletico mg|america mg",
        "bahia|vitoria",
        "fortaleza|ceara",
        "athletico pr|coritiba",
        "sport|nautico|santa cruz",
        "avai|figueirense",
        "goias|atletico go",
        "ponte preta|guarani",
        "remo|paysandu",
    ]
    .iter()
    .any(|group| group.split('|').any(|x| x == a) && group.split('|').any(|x| x == b))
}
fn string<'a>(q: &'a V, key: &str) -> &'a str {
    q[key].as_str().unwrap_or("")
}
fn page<'a, T>(items: &'a [T], q: &V) -> impl Iterator<Item = &'a T> {
    items
        .iter()
        .skip(q["offset"].as_u64().unwrap_or(0) as usize)
        .take(q["limit"].as_u64().unwrap_or(20).min(200) as usize)
}
impl Db {
    fn query(&self, q: &V) -> V {
        let get = |k| string(q, k);
        let t = team(get("team"));
        let other = team(get("opponent"));
        let mode = get("mode");
        let mut out = json!({});
        if matches!(mode, "players" | "profile") {
            let club = team(if get("club").is_empty() {
                &t
            } else {
                get("club")
            });
            let name = norm(get("name"));
            let nation = norm(get("nationality"));
            let pos = norm(get("position"));
            let mut people: Vec<_> = self
                .players
                .iter()
                .filter(|p| {
                    let v = |k| string(p, k);
                    (name.is_empty() || norm(v("Name")).contains(&name))
                        && (nation.is_empty() || norm(v("Nationality")) == nation)
                        && (club.is_empty() || team(v("Club")).contains(&club))
                        && match pos.as_str() {
                            "" => true,
                            "forward" | "forwards" => matches!(
                                v("Position"),
                                "RF" | "LF" | "RW" | "LW" | "ST" | "LS" | "RS" | "CF"
                            ),
                            _ => norm(v("Position")) == pos,
                        }
                })
                .collect();
            people.sort_by_key(|p| Reverse(goal(string(p, "Overall"))));
            out["player_count"] = json!(people.len());
            out["players"] = V::Array(
                page(&people, q)
                    .map(|p| {
                        if q["details"] == true {
                            return (*p).clone();
                        }
                        let mut row = json!({});
                        for k in [
                            "Name",
                            "Age",
                            "Nationality",
                            "Club",
                            "Overall",
                            "Potential",
                            "Position",
                            "ID",
                        ] {
                            row[k] = p[k].clone()
                        }
                        row
                    })
                    .collect(),
            );
            if mode == "players" {
                return out;
            }
        }
        let cup = competition(get("competition"));
        let from = date(get("from"));
        let to = date(get("to"));
        let source = get("source").trim_end_matches(".csv");
        let stage = norm(get("stage"));
        let venue = get("venue");
        let mut games: Vec<_> = if source.is_empty() {
            &self.games
        } else {
            &self.raw
        }
        .iter()
        .filter(|g| {
            (source.is_empty() || g.source == source)
                && (cup.is_empty() || cup == g.cup)
                && (q["season"].is_null() || q["season"] == g.season)
                && (q["seasons"]
                    .as_array()
                    .is_none_or(|s| s.contains(&json!(g.season))))
                && (from.is_empty() || g.date >= from)
                && (to.is_empty() || (!g.date.is_empty() && g.date <= to))
                && (stage.is_empty()
                    || stage == norm(&g.stage)
                    || (stage == "finals" && g.stage == "final"))
                && (q["derby"] != true || derby(&g.home, &g.away))
                && (q["played_only"] != true && mode != "biggest_wins" || g.score.is_some())
                && ((venue != "away" || t.is_empty())
                    && (t.is_empty() || g.home == t)
                    && (other.is_empty() || g.away == other)
                    || (venue != "home" || t.is_empty())
                        && (t.is_empty() || g.away == t)
                        && (other.is_empty() || g.home == other))
        })
        .collect();
        let by_fixture =
            t.is_empty() && venue.is_empty() && matches!(get("group_by"), "season" | "competition");
        if by_fixture {
            out["record_perspective"] = json!("home team per fixture");
        }
        let mut totals = Stats::default();
        let mut rows = BTreeMap::<String, Stats>::new();
        for g in &games {
            for (home, name) in [(true, &g.home), (false, &g.away)] {
                if (by_fixture && !home)
                    || (!t.is_empty() && name != &t)
                    || (venue == "home" && !home)
                    || (venue == "away" && home)
                {
                    continue;
                }
                let key = match get("group_by") {
                    "season" => g.season.to_string(),
                    "competition" => g.cup.clone(),
                    "venue" => if home { "home" } else { "away" }.into(),
                    _ => name.clone(),
                };
                let row = rows.entry(key).or_default();
                if let Some((x, y)) = g.score {
                    if home {
                        row.add(x, y)
                    } else {
                        row.add(y, x)
                    }
                }
            }
            if let Some((x, y)) = g.score {
                totals.add(x, y)
            }
        }
        let n = totals.wins + totals.draws + totals.losses;
        out["summary"] = json!({"fixtures":games.len(),"played":n,"home_wins":totals.wins,"away_wins":totals.losses,"draws":totals.draws,"average_goals":(totals.gf+totals.ga)as f64/n as f64,"home_win_percent":100.*totals.wins as f64/n as f64});
        let mut table: Vec<_> = rows
            .iter()
            .map(|(k, v)| {
                let mut row = v.result(k);
                row["average_goals"] =
                    json!((v.gf + v.ga) as f64 / (v.wins + v.draws + v.losses) as f64);
                row
            })
            .filter(|r| r["played"].as_i64().unwrap() >= q["min_games"].as_i64().unwrap_or(0))
            .collect();
        let metric = match get("sort") {
            "goals" => "goals_for",
            "rate" => "win_percent",
            _ => "points",
        };
        table.sort_by(|a, b| {
            for k in [metric, "wins", "difference", "goals_for"] {
                let val = |r: &V| r[k].as_f64().unwrap_or(-1.);
                let order = val(b).total_cmp(&val(a));
                if !order.is_eq() {
                    return order;
                }
            }
            std::cmp::Ordering::Equal
        });
        for (i, r) in table.iter_mut().enumerate() {
            r["rank"] = json!(i + 1)
        }
        out["groups"] = json!(table.len());
        out["records"] = V::Array(page(&table, q).cloned().collect());
        if matches!(mode, "matches" | "biggest_wins" | "profile") {
            games.sort_by_key(|g| {
                Reverse((
                    if mode == "biggest_wins" {
                        g.score.map(|(x, y)| (x - y).abs())
                    } else {
                        None
                    },
                    &g.date,
                ))
            });
            out["matches"]=V::Array(page(&games,q).map(|g|{
let mut v=json!({"date":g.date,"season":g.season,"competition":g.cup,"home":g.home,"away":g.away,"home_goal":g.score.map(|s|s.0),"away_goal":g.score.map(|s|s.1),"stage":g.stage});
if q["details"]==true{v["source"]=json!(g.source);v["original"]=g.fields.clone()}v}).collect());
        }
        out
    }
}
fn tool() -> V {
    let mut props = json!({
    "mode":{"type":"string","enum":["matches","stats","standings","biggest_wins","players","profile"]},
    "venue":{"type":"string","enum":["home","away"]},
    "group_by":{"type":"string","enum":["team","competition","season","venue"]},
    "sort":{"type":"string","enum":["points","goals","rate"]},
    "season":{"type":"integer"},"seasons":{"type":"array","items":{"type":"integer"}},
    "source":{"type":"string","enum":&FILES[..5]},
    "limit":{"type":"integer","minimum":1,"maximum":200},"offset":{"type":"integer","minimum":0},"min_games":{"type":"integer","minimum":0}
    });
    for k in [
        "team",
        "opponent",
        "competition",
        "stage",
        "from",
        "to",
        "name",
        "nationality",
        "club",
        "position",
    ] {
        props[k] = json!({"type":"string"})
    }
    for k in ["details", "derby", "played_only"] {
        props[k] = json!({"type":"boolean"})
    }
    json!({"name":"soccer","description":"Search Brazilian soccer. Matches newest first, team + opponent for head-to-head, venue relative to team. ISO from/to inclusive. Stage final or round number. Competitions Serie A/B/C, Copa do Brasil, Libertadores. Stats default by team, set group_by with a team for trends. Standings calculated by points, wins, GD, GF from available scores only. Source selects raw CSV instead of merged results. Players: FIFA name/club substring, nationality Brazil, position code or forward, highest Overall first. Profile combines team matches and FIFA roster. Details includes original columns. Default 20 per list. No individual scorer data.","inputSchema":{"type":"object","properties":props,"required":["mode"],"additionalProperties":false}})
}
fn rpc(db: &Db, r: V) -> Option<V> {
    let id = r.get("id")?;
    let err = |code, msg| json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":msg}});
    let p = &r["params"];
    let result = match string(&r, "method") {
        "initialize" => {
            let version = match string(p, "protocolVersion") {
                v @ ("2024-11-05" | "2025-03-26" | "2025-06-18" | "2025-11-25") => v,
                _ => "2025-06-18",
            };
            json!({"protocolVersion":version,"capabilities":{"tools":{}},"serverInfo":{"name":"soccer","version":"0.1.0"}})
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools":[tool()]}),
        "tools/call" => {
            let args = &p["arguments"];
            let schema = &tool()["inputSchema"]["properties"];
            if p["name"] != "soccer"
                || args["mode"].is_null()
                || args.as_object()?.iter().any(|(k, v)| {
                    let rule = &schema[k];
                    rule["enum"]
                        .as_array()
                        .is_some_and(|values| !values.contains(v))
                        || match string(rule, "type") {
                            "string" => !v.is_string(),
                            "boolean" => !v.is_boolean(),
                            "array" => !v.as_array().is_some_and(|a| a.iter().all(V::is_i64)),
                            "integer" => !v.as_u64().is_some_and(|n| {
                                n >= rule["minimum"].as_u64().unwrap_or(0)
                                    && n <= rule["maximum"].as_u64().unwrap_or(u64::MAX)
                            }),
                            _ => true,
                        }
                })
            {
                return Some(err(-32602, "Invalid tool or arguments"));
            }
            json!({"content":[{"type":"text","text":db.query(args).to_string()}]})
        }
        _ => return Some(err(-32601, "Method not found")),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::load()?;
    let mut stdout = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let reply = match serde_json::from_str(&line?) {
            Ok(r) => rpc(&db, r),
            Err(_) => Some(
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}),
            ),
        };
        if let Some(v) = reply {
            writeln!(stdout, "{v}")?;
            stdout.flush()?
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::LazyLock;
    static DB: LazyLock<Db> = LazyLock::new(|| Db::load().unwrap());
    #[test]
    fn all_sources_are_searchable() {
        for (file, count) in FILES.iter().zip([6886, 4180, 1337, 1255, 10296]) {
            let r = DB.query(&json!({"mode":"matches","source":file,"details":true,"limit":1}));
            assert_eq!(r["summary"]["fixtures"], count);
            assert!(r["matches"][0]["original"].is_object());
        }
        assert_eq!(DB.players.len(), 18207);
    }
    #[test]
    fn given_team_aliases_when_searching_derby_then_both_directions_count() {
        let r=DB.query(&json!({"mode":"matches","team":"Clube de Regatas do Flamengo","opponent":"Fluminense-RJ","derby":true,"from":"01/01/2019","to":"2019-12-31","competition":"Brasileirão"}));
        assert_eq!(r["summary"]["played"], 2);
        for g in r["matches"].as_array().unwrap() {
            assert!(g["home_goal"].is_number() && g["away_goal"].is_number());
            assert_eq!(g["competition"], "Serie A");
            assert!(string(g, "date").starts_with("2019"))
        }
        assert_eq!(team("São Paulo FC"), team("Sao Paulo-SP"));
        assert_ne!(team("Atlético-MG"), team("Atletico-PR"));
    }
    #[test]
    fn given_overlapping_sources_when_ranking_then_count_each_fixture_once() {
        let r = DB.query(&json!({"mode":"standings","season":2019,"competition":"Serie A"}));
        assert_eq!(r["summary"]["played"], 380);
        assert_eq!(r["records"][0]["name"], "flamengo");
        assert_eq!(r["records"][0]["points"], 90);
        assert_eq!(r["records"][1]["name"], "santos");
        let r=DB.query(&json!({"mode":"stats","team":"Sport Club Corinthians Paulista","season":2022,"competition":"Serie A","venue":"home"}));
        assert_eq!(r["records"][0]["played"], 19);
        let r = DB.query(&json!({"mode":"stats","team":"Palmeiras","season":2023}));
        let a = &r["records"][0];
        let n = |k: &str| a[k].as_i64().unwrap();
        assert_eq!(n("played"), n("wins") + n("losses") + n("draws"));
        assert!(n("goals_for") > 0);
    }
    #[test]
    fn roster_and_ratings() {
        let r = DB.query(&json!({"mode":"profile","team":"Cruzeiro","season":2018}));
        assert!(
            r["player_count"].as_u64().unwrap() > 0 && r["summary"]["played"].as_u64().unwrap() > 0
        );
        let r = DB.query(
            &json!({"mode":"players","nationality":"Brazil","name":"neymar","details":true}),
        );
        assert_eq!(r["players"][0]["Overall"], "92");
        assert!(r["players"][0]["Finishing"].is_string());
    }
    #[test]
    fn tournament_and_trends() {
        for (cup, n) in [("Libertadores", 2), ("Copa do Brasil", 2)] {
            let r = DB
                .query(&json!({"mode":"matches","season":2018,"competition":cup,"stage":"final"}));
            assert_eq!(r["summary"]["played"], n);
        }
        let r=DB.query(&json!({"mode":"stats","seasons":[2018,2019],"group_by":"season","competition":"Serie A"}));
        assert_eq!(r["groups"], 2);
        assert_eq!(r["records"][0]["played"], 380);
        assert_eq!(r["summary"]["played"], 760);
    }
    #[test]
    fn protocol() {
        assert!(rpc(&DB, json!({"method":"notifications/initialized"})).is_none());
        let r=rpc(&DB,json!({"id":7,"method":"tools/call","params":{"name":"soccer","arguments":{"mode":"biggest_wins","limit":1}}})).unwrap();
        assert_eq!(r["id"], 7);
        let v: V =
            serde_json::from_str(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(v["matches"].as_array().unwrap().len(), 1);
    }
}
