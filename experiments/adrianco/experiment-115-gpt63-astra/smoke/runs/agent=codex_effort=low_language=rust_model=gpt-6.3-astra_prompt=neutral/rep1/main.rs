use serde_json::{json, Value as V};
use std::{
    collections::{BTreeMap, HashMap},
    io::{self, BufRead},
};
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};
const FILES: [&str; 6] = [
    "novo_campeonato_brasileiro",
    "Brasileirao_Matches",
    "Brazilian_Cup_Matches",
    "Libertadores_Matches",
    "BR-Football-Dataset",
    "fifa_data",
];
fn fold(s: &str) -> String {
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
    let x = fold(s);
    let base=match x.rsplit_once(' '){
Some((b,state)) if "ac al ap am ba ce df es go ma mt ms mg pa pb pr pe pi rj rn rs ro rr sc sp se to".split_whitespace().any(|v|v==state)=>{
if matches!(b,"atletico"|"america") || (b=="botafogo" && state!="rj"){return match x.as_str(){"atletico pr"=>"athletico".into(),_=>x}}
b},_=>&x};
    match base {
        "sport club corinthians paulista" | "sc corinthians" => "corinthians",
        "clube de regatas do flamengo" | "cr flamengo" | "flamengo rj" => "flamengo",
        "sociedade esportiva palmeiras" | "se palmeiras" => "palmeiras",
        "sao paulo futebol clube" => "sao paulo",
        "atletico mineiro" | "atletico" => "atletico mg",
        "atletico goianiense" => "atletico go",
        "atletico paranaense" | "athletico paranaense" => "athletico",
        "america mineiro" => "america mg",
        "vasco da gama" | "cr vasco da gama" => "vasco",
        "red bull bragantino" | "rb bragantino" => "bragantino",
        "sport recife" => "sport",
        "gremio fbpa" => "gremio",
        "sc internacional" => "internacional",
        _ => base
            .trim_start_matches("ec ")
            .trim_end_matches(" fc")
            .trim_end_matches(" ec"),
    }
    .to_string()
}
fn date(s: &str) -> String {
    let d = s.split_whitespace().next().unwrap_or("");
    let p: Vec<_> = d.split('/').collect();
    if p.len() == 3 {
        format!("{}-{}-{}", p[2], p[1], p[0])
    } else if d == "NA" {
        String::new()
    } else {
        d.into()
    }
}
fn competition(s: &str) -> String {
    match fold(s).as_str() {
        "brasileirao" | "brasileirao serie a" | "serie a" => "serie a".into(),
        "libertadores" | "copa libertadores" => "libertadores".into(),
        v => v.into(),
    }
}
#[derive(Clone)]
struct Game {
    h: String,
    a: String,
    c: String,
    y: i32,
    d: String,
    stage: String,
    score: Option<(u32, u32)>,
    raw: V,
}
struct Player {
    name: String,
    club: String,
    nation: String,
    row: csv::StringRecord,
}
struct Graph {
    games: Vec<Game>,
    sources: Vec<Vec<Game>>,
    players: Vec<Player>,
    headers: csv::StringRecord,
}
fn fields(headers: &csv::StringRecord, r: &csv::StringRecord) -> V {
    V::Object(
        headers
            .iter()
            .zip(r.iter())
            .filter(|(k, _)| !k.is_empty())
            .map(|(k, v)| (k.into(), V::from(v)))
            .collect(),
    )
}
impl Graph {
    fn load() -> Result<Self, Box<dyn std::error::Error>> {
        let mut db = Graph {
            games: vec![],
            sources: vec![],
            players: vec![],
            headers: csv::StringRecord::new(),
        };
        let mut index = HashMap::<_, usize>::new();
        for (i, file) in FILES.iter().enumerate() {
            let mut reader = csv::Reader::from_path(format!(
                "{}/data/kaggle/{file}.csv",
                env!("CARGO_MANIFEST_DIR")
            ))?;
            let headers = reader.headers()?.clone();
            if i == 5 {
                db.headers = headers.clone()
            }
            let mut rows = vec![];
            let mut cup_counts = HashMap::<i32, usize>::new();
            for row in reader.records() {
                let r = row?;
                if i == 5 {
                    db.players.push(Player {
                        name: fold(&r[2]),
                        club: team(&r[9]),
                        nation: fold(&r[5]),
                        row: r,
                    });
                    continue;
                }
                let (di, hi, ai, gi, yi, si, comp) = match i {
                    0 => (1, 4, 5, 6, 2, 3, "Serie A"),
                    1 => (0, 1, 3, 5, 7, 8, "Serie A"),
                    2 => (1, 2, 3, 4, 6, 0, "Copa do Brasil"),
                    3 => (0, 1, 2, 3, 5, 6, "Libertadores"),
                    _ => (12, 1, 4, 2, 12, 18, &r[0]),
                };
                let d = date(&r[di]);
                let c = competition(comp);
                let mut y = r[yi].get(..4).and_then(|v| v.parse().ok()).unwrap_or(0);
                if i == 4 && y == 2021 && d.as_str() < "2021-03-08" {
                    y = 2020
                }
                let goal = |n: usize| r[n].trim_end_matches(".0").parse::<u32>().ok();
                let mut stage = fold(r.get(si).unwrap_or(""));
                if i == 2
                    && stage
                        == match y {
                            2012 => "6",
                            2016 => "7",
                            _ => "8",
                        }
                {
                    stage = "final".into()
                }
                // The extended feed lacks round labels. Its last two fixtures
                // in each of these complete cup seasons are the two final legs.
                if i == 4 && c == "copa do brasil" && matches!(y, 2021..=2023) && {
                    let count = cup_counts.entry(y).or_default();
                    *count += 1;
                    *count <= 2
                } {
                    stage = "final".into();
                }
                let g = Game {
                    h: team(&r[hi]),
                    a: team(&r[ai]),
                    c,
                    y,
                    d,
                    stage,
                    score: goal(gi).zip(goal(gi + 1)),
                    raw: json!({*file:fields(&headers,&r)}),
                };
                rows.push(g.clone());
                // League and domestic knockout feeds can differ by one day
                // around midnight. Libertadores pairs can recur in later stages.
                let key = (
                    g.c.clone(),
                    y,
                    g.h.clone(),
                    g.a.clone(),
                    if g.c == "serie a" || g.c == "copa do brasil" {
                        String::new()
                    } else {
                        g.d.clone()
                    },
                );
                if let Some(&n) = index.get(&key) {
                    let old = &mut db.games[n];
                    if old.score.is_none() {
                        old.score = g.score
                    }
                    if old.stage.is_empty() {
                        old.stage = g.stage
                    }
                    old.raw
                        .as_object_mut()
                        .unwrap()
                        .extend(g.raw.as_object().unwrap().clone());
                } else {
                    index.insert(key, db.games.len());
                    db.games.push(g)
                }
            }
            db.sources.push(rows);
        }
        db.players
            .sort_by_key(|p| std::cmp::Reverse(p.row[7].parse::<u32>().unwrap_or(0)));
        Ok(db)
    }
}
fn arg<'a>(q: &'a V, k: &str) -> &'a str {
    q[k].as_str().unwrap_or("")
}
fn page<T>(rows: &[T], q: &V, f: impl Fn(&T) -> V) -> V {
    let start = q["offset"].as_u64().unwrap_or(0) as usize;
    let limit = q["limit"].as_u64().unwrap_or(20).clamp(1, 100) as usize;
    json!({"total":rows.len(),"offset":start,"results":rows.iter().skip(start).take(limit).map(f).collect::<Vec<_>>()})
}
fn derby(g: &Game) -> bool {
    [
        "flamengo|fluminense|vasco|botafogo",
        "palmeiras|corinthians|santos|sao paulo",
        "gremio|internacional",
        "cruzeiro|atletico mg",
        "bahia|vitoria",
        "athletico|coritiba",
        "ceara|fortaleza",
        "sport|nautico|santa cruz",
        "remo|paysandu",
        "goias|vila nova",
    ]
    .iter()
    .any(|s| s.split('|').any(|t| t == g.h) && s.split('|').any(|t| t == g.a))
}
#[derive(Default)]
struct Record {
    w: i32,
    l: i32,
    d: i32,
    gf: i32,
    ga: i32,
}
impl Record {
    fn add(&mut self, a: u32, b: u32) {
        self.w += i32::from(a > b);
        self.l += i32::from(a < b);
        self.d += i32::from(a == b);
        self.gf += a as i32;
        self.ga += b as i32
    }
    fn games(&self) -> i32 {
        self.w + self.l + self.d
    }
    fn points(&self) -> i32 {
        3 * self.w + self.d
    }
    fn rate(&self) -> f64 {
        self.w as f64 / self.games() as f64
    }
    fn output(&self, label: &str) -> V {
        json!({"team_or_group":label,"played":self.games(),"wins":self.w,"losses":self.l,"draws":self.d,"goals_for":self.gf,"goals_against":self.ga,"goal_difference":self.gf-self.ga,"points":self.points(),"win_rate":self.rate()})
    }
}
impl Graph {
    fn query(&self, name: &str, q: &V) -> Result<V, String> {
        let s = |k| arg(q, k);
        let t = team(s("team"));
        if name == "players" {
            let n = fold(s("name"));
            let club = team(s("club"));
            let country = fold(s("nationality"));
            let pos = fold(s("position"));
            let rows: Vec<_> = self
                .players
                .iter()
                .filter(|p| {
                    let position = fold(&p.row[21]);
                    p.name.contains(&n)
                        && (country.is_empty() || country == p.nation)
                        && (club.is_empty() || p.club.contains(&club))
                        && match pos.as_str() {
                            "" => true,
                            "forward" => matches!(
                                position.as_str(),
                                "st" | "cf" | "lw" | "rw" | "lf" | "rf" | "ls" | "rs"
                            ),
                            _ => pos == position,
                        }
                })
                .collect();
            return Ok(page(&rows, q, |p| {
                if q["details"] == true {
                    fields(&self.headers, &p.row)
                } else {
                    json!({"id":p.row.get(1),"name":&p.row[2],"age":&p.row[3],"nationality":&p.row[5],"overall":&p.row[7],"potential":&p.row[8],"club":&p.row[9],"position":&p.row[21]})
                }
            }));
        }
        if !matches!(
            name,
            "matches" | "statistics" | "standings" | "team_profile"
        ) {
            return Err("Unknown tool".into());
        }
        if (name == "team_profile" || !s("opponent").is_empty()) && t.is_empty() {
            return Err("team required".into());
        }
        let source = if s("source").is_empty() {
            &self.games
        } else {
            &self.sources[FILES[..5]
                .iter()
                .position(|v| *v == s("source"))
                .ok_or("Unknown source")?]
        };
        let opponent = team(s("opponent"));
        let comp = competition(s("competition"));
        let from = date(s("from"));
        let to = date(s("to"));
        let stage = fold(s("stage"));
        let year = q["season"].as_i64().or_else(|| s("season").parse().ok());
        if name == "standings" && (year.is_none() || comp.is_empty()) {
            return Err("Specify competition and season".into());
        }
        let mut games: Vec<_> = source
            .iter()
            .filter(|g| {
                let home = t.is_empty() || t == g.h;
                let away = t.is_empty() || t == g.a;
                ((home && s("venue") != "away" && (opponent.is_empty() || opponent == g.a))
                    || (away && s("venue") != "home" && (opponent.is_empty() || opponent == g.h)))
                    && (comp.is_empty() || comp == g.c)
                    && year.is_none_or(|y| y == g.y as i64)
                    && (stage.is_empty() || stage == g.stage)
                    && g.d >= from
                    && (to.is_empty() || (!g.d.is_empty() && g.d <= to))
                    && (q["derbies"] != true || derby(g))
                    && (s("sort") != "margin" || g.score.is_some())
            })
            .collect();
        if name == "matches" {
            games.sort_by(|a, b| b.d.cmp(&a.d));
            if s("sort") == "margin" {
                games.sort_by_key(|g| std::cmp::Reverse(g.score.map(|(a, b)| a.abs_diff(b))))
            }
            return Ok(page(&games, q, |g| {
                let mut v = json!({"home":g.h,"away":g.a,"competition":g.c,"date":g.d,"season":g.y,"stage":g.stage,"home_goal":g.score.map(|x|x.0),"away_goal":g.score.map(|x|x.1),"sources":g.raw.as_object().unwrap().keys().collect::<Vec<_>>()});
                if q["details"] == true {
                    v["details"] = g.raw.clone()
                }
                v
            }));
        }
        let mut records = BTreeMap::<String, Record>::new();
        let mut total = Record::default();
        for g in &games {
            let Some((a, b)) = g.score else { continue };
            total.add(a, b);
            for (club, x, y, venue) in [(&g.h, a, b, "home"), (&g.a, b, a, "away")] {
                if (!t.is_empty() && club != &t) || (!s("venue").is_empty() && s("venue") != venue)
                {
                    continue;
                }
                let key = match s("group_by") {
                    "competition" => g.c.clone(),
                    "season" => g.y.to_string(),
                    "venue" => venue.into(),
                    _ => club.clone(),
                };
                records.entry(key).or_default().add(x, y)
            }
        }
        let mut rows: Vec<_> = records.into_iter().collect();
        rows.sort_by_key(|(_, r)| {
            std::cmp::Reverse((
                match s("rank_by") {
                    "goals" => r.gf,
                    "win_rate" => (r.rate() * 1e8) as i32,
                    _ => r.points(),
                },
                r.w,
                r.gf - r.ga,
                r.gf,
            ))
        });
        let mut result = page(&rows, q, |(k, r)| r.output(k));
        result["fixtures"] = games.len().into();
        result["played"] = total.games().into();
        result["goals_per_match"] = json!((total.gf + total.ga) as f64 / total.games() as f64);
        result["home_win_rate"] = json!(total.rate());
        if name == "team_profile" {
            result["players"] = self.query(
                "players",
                &json!({"club":t,"limit":q["limit"],"offset":q["offset"]}),
            )?
        }
        Ok(result)
    }
}
fn tools() -> V {
    let mut list = vec![];
    for (name,description,keys) in [
("matches","Latest fixtures first. Use opponent with team for head-to-head. Stage final selects labeled finals. Details includes raw source statistics.","team opponent venue season competition stage from to source derbies sort details"),
("statistics","Records and averages from scored fixtures. Use team and opponent for head-to-head. Venue with no team ranks all teams at that venue. Rates are fractions.","team opponent venue season competition stage from to source derbies group_by rank_by"),
("standings","Calculated points table (3/1/0), ordered by points, wins, goal difference and goals scored. May be partial. No deductions or knockout inference.","season competition"),
("players","FIFA snapshot ranked by overall. Name and club substring search. Nationality e.g. Brazil. Position code or forward. Details includes all skills.","name club nationality position details"),
("team_profile","Team match record and FIFA club roster. Season applies only to matches.","team season competition group_by")]{
let mut props=json!({"limit":{"type":"integer","minimum":1,"maximum":100,"default":20},"offset":{"type":"integer","minimum":0}});
for key in keys.split_whitespace(){props[key]=match key{
"season"=>json!({"type":"integer"}),"derbies"|"details"=>json!({"type":"boolean"}),
"competition"=>json!({"type":"string","description":"Serie A (Brasileirão), Serie B, Serie C, Copa do Brasil or Libertadores"}),
"from"|"to"=>json!({"type":"string","description":"Inclusive YYYY-MM-DD or DD/MM/YYYY"}),
"source"=>json!({"type":"string","enum":&FILES[..5],"description":"Omit for merged fixtures"}),
"venue"=>json!({"type":"string","enum":["home","away"]}),
"sort"=>json!({"type":"string","enum":["latest","margin"]}),
"group_by"=>json!({"type":"string","enum":["team","competition","season","venue"]}),
"rank_by"=>json!({"type":"string","enum":["points","goals","win_rate"]}),
_=>json!({"type":"string"})}}
let required=match name{"standings"=>vec!["season","competition"],"team_profile"=>vec!["team"],_=>vec![]};
list.push(json!({"name":name,"description":description,"inputSchema":{"type":"object","properties":props,"required":required,"additionalProperties":false}}))}
    json!({"tools":list})
}
fn rpc(db: &Graph, r: V) -> Option<V> {
    let id = &r["id"];
    let error = |code, msg: &str| {
        Some(json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":msg}}))
    };
    if r["jsonrpc"] != "2.0" || !r["method"].is_string() {
        return error(-32600, "Invalid Request");
    }
    r.get("id")?;
    let p = &r["params"];
    let result = match arg(&r, "method") {
        "initialize" => {
            let version = match arg(p, "protocolVersion") {
                v @ ("2024-11-05" | "2025-03-26" | "2025-06-18" | "2025-11-25") => v,
                _ => "2025-11-25",
            };
            json!({"protocolVersion":version,"capabilities":{"tools":{}},"serverInfo":{"name":"soccer-mcp","version":"0.1.0"}})
        }
        "ping" => json!({}),
        "tools/list" => tools(),
        "tools/call" => {
            let (bad, body) = match db.query(arg(p, "name"), &p["arguments"]) {
                Ok(v) => (false, v.to_string()),
                Err(e) => (true, e),
            };
            json!({"content":[{"type":"text","text":body}],"isError":bad})
        }
        _ => return error(-32601, "Method not found"),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let db = Graph::load()?;
    for line in io::stdin().lock().lines() {
        if let Some(v) = match serde_json::from_str(&line?) {
            Ok(r) => rpc(&db, r),
            Err(_) => Some(
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}),
            ),
        } {
            println!("{v}")
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::OnceLock;
    fn given() -> &'static Graph {
        static DB: OnceLock<Graph> = OnceLock::new();
        DB.get_or_init(|| Graph::load().unwrap())
    }
    fn when(tool: &str, q: V) -> V {
        given().query(tool, &q).unwrap()
    }
    #[test]
    fn every_source_is_queryable() {
        for (i, count) in [6886, 4180, 1337, 1255, 10296].iter().enumerate() {
            let v = when("matches", json!({"source":FILES[i],"details":true}));
            assert_eq!(v["total"], *count);
            assert!(v["results"][0]["details"][FILES[i]].is_object())
        }
        assert_eq!(when("players", json!({}))["total"], 18207);
    }
    #[test]
    fn derby_search_returns_both_directions_and_scores() {
        let v = when(
            "matches",
            json!({"team":"Flamengo-RJ","opponent":"Fluminense","competition":"Brasileirão","derbies":true,"from":"01/01/2019","to":"2019-12-31"}),
        );
        assert_eq!(v["total"], 2);
        for g in v["results"].as_array().unwrap() {
            assert!(g["date"].as_str().unwrap().starts_with("2019"));
            assert!(g["home_goal"].is_number() && g["away_goal"].is_number());
            assert_eq!(g["competition"], "serie a")
        }
        assert_ne!(v["results"][0]["home"], v["results"][1]["home"]);
    }
    #[test]
    fn overlapping_seasons_count_once() {
        let v = when("standings", json!({"competition":"Serie A","season":2019}));
        assert_eq!(v["played"], 380);
        assert_eq!(v["total"], 20);
        let r = &v["results"][0];
        assert_eq!(r["team_or_group"], "flamengo");
        assert_eq!(r["points"], 90);
        assert_eq!(r["wins"], 28);
        let v = when("statistics", json!({"team":"Palmeiras-SP","season":2023}));
        let r = &v["results"][0];
        assert_eq!(
            r["played"],
            r["wins"].as_i64().unwrap()
                + r["draws"].as_i64().unwrap()
                + r["losses"].as_i64().unwrap()
        );
        assert!(r["goals_for"].as_i64().unwrap() > 0);
        assert_eq!(
            when(
                "statistics",
                json!({"team":"Sport Club Corinthians Paulista","venue":"home","season":2022,"competition":"Serie A"})
            )["played"],
            19
        );
    }
    #[test]
    fn club_links_to_players_and_matches() {
        assert_eq!(team("São Paulo FC"), team("Sao Paulo-SP"));
        let v = when("team_profile", json!({"team":"Santos-SP","season":2019}));
        assert!(v["played"].as_i64().unwrap() > 0);
        assert_eq!(v["players"]["results"][0]["club"], "Santos");
        let v = when(
            "players",
            json!({"nationality":"Brazil","details":true,"limit":1}),
        );
        assert_eq!(v["results"][0]["Name"], "Neymar Jr");
        assert!(v["results"][0]["Finishing"].is_string());
    }
    #[test]
    fn protocol_and_cup_finals() {
        assert!(rpc(
            given(),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"})
        )
        .is_none());
        let response=rpc(given(),json!({"jsonrpc":"2.0","method":"tools/call","id":42,"params":{"name":"matches","arguments":{"competition":"Copa do Brasil","stage":"final"}}})).unwrap();
        assert_eq!(response["id"], 42);
        let v: V = serde_json::from_str(response["result"]["content"][0]["text"].as_str().unwrap())
            .unwrap();
        assert_eq!(v["total"], 24);
    }
}
