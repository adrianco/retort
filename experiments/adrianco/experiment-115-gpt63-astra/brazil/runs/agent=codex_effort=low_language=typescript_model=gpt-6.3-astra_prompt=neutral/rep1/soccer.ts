import { readFileSync } from "node:fs";
import { parse } from "csv-parse/sync";
type Row = Record<string, string>;
function read(file: string): Row[] {
  return parse(
    readFileSync(new URL("../data/kaggle/" + file + ".csv", import.meta.url)),
    { columns: true, bom: true, skip_empty_lines: true },
  );
}
const fold = (s: string) =>
  s
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase()
    .trim()
    .replace(/\s+/g, " ");
const aliases: Row = {
  athletico: "atletico pr",
  "sport club corinthians paulista": "corinthians",
  "sc corinthians": "corinthians",
  "cr flamengo": "flamengo",
  "clube de regatas do flamengo": "flamengo",
  "se palmeiras": "palmeiras",
  "sociedade esportiva palmeiras": "palmeiras",
  "vasco da gama": "vasco",
  "red bull bragantino": "bragantino",
  "rb bragantino": "bragantino",
  "atletico mineiro": "atletico mg",
  "atletico goianiense": "atletico go",
  "athletico pr": "atletico pr",
  "athletico paranaense": "atletico pr",
  "atletico paranaense": "atletico pr",
  "sport recife": "sport",
  "ec bahia": "bahia",
  "ec juventude": "juventude",
  "nautico capibaribe": "nautico",
  "america mineiro": "america mg",
  america: "america mg",
  "fortaleza esporte clube": "fortaleza",
  "sao paulo futebol clube": "sao paulo",
  "gremio fbpa": "gremio",
  "sc internacional": "internacional",
};
export function team(s: string) {
  let t = fold(s)
    .replace(/\s*-\s*/g, " ")
    .replace(/\s*\(bra\)$| bra$| fc$/, "");
  if (!/^(ath?letico|america) |^(botafogo|flamengo) (?!rj$)/.test(t))
    t = t.replace(
      / (ac|al|ap|am|ba|ce|df|es|go|ma|mt|ms|mg|pa|pb|pr|pe|pi|rj|rn|rs|ro|rr|sc|sp|se|to)$/,
      "",
    );
  return Object.hasOwn(aliases, t) ? aliases[t] : t;
}
function date(s: string) {
  const iso = s
    .split(/[ T]/)[0]
    .replace(/^(\d\d)\/(\d\d)\/(\d{4})$/, "$3-$2-$1");
  if (
    !/^\d{4}-\d\d-\d\d$/.test(iso) ||
    new Date(iso).toISOString().slice(0, 10) !== iso
  )
    throw Error("Invalid date " + s);
  return iso;
}
const competitions: Row = {
  brasileirao: "Serie A",
  "brasileirao serie a": "Serie A",
  "campeonato brasileiro": "Serie A",
  "copa libertadores": "Libertadores",
};
const files: Row = {
  league: "Brasileirao_Matches",
  cup: "Brazilian_Cup_Matches",
  libertadores: "Libertadores_Matches",
  history: "novo_campeonato_brasileiro",
  extended: "BR-Football-Dataset",
};
const goals = (s: string) => (s && Number.isFinite(+s) ? +s : null);
function fixture(r: Row, source: string) {
  const day = r.datetime === "NA" ? "" : date(r.datetime || r.Data || r.date);
  const season = Number(
    r.season === "NA"
      ? 2022
      : r.season ||
          r.Ano ||
          (day.startsWith("2021") && day < "2021-03-08"
            ? 2020
            : day.slice(0, 4)),
  );
  const competition =
    r.tournament ||
    ({ cup: "Copa do Brasil", libertadores: "Libertadores" } as Row)[source] ||
    "Serie A";
  const home = r.home_team || r.Equipe_mandante || r.home,
    away = r.away_team || r.Equipe_visitante || r.away;
  const round = r.round || r.Rodada;
  return {
    date: day,
    season,
    competition,
    home,
    away,
    h: team(home),
    a: team(away),
    homeGoals: goals(r.home_goal || r.Gols_mandante),
    awayGoals: goals(r.away_goal || r.Gols_visitante),
    round,
    stage:
      r.stage ||
      (source === "cup" &&
      +round === (season === 2012 ? 6 : season === 2016 ? 7 : 8)
        ? "final"
        : undefined),
    arena: r.Arena,
    details: source === "extended" ? r : undefined,
    sources: [source],
  };
}
type Match = ReturnType<typeof fixture>;
const raw: Match[] = [],
  merged = new Map<string, Match>();
for (const [source, file] of Object.entries(files))
  for (const row of read(file)) {
    const m = fixture(row, source);
    raw.push(m);
    // Overlapping league feeds sometimes disagree on match dates. Earlier seasons have only one feed.
    const key = [
      m.competition,
      m.competition === "Serie A" && m.season >= 2012 ? m.season : m.date,
      m.h,
      m.a,
    ].join("|");
    // The extended feed labels a regional fixture as national Serie A. Keep it in raw searches only.
    if (
      m.date === "2016-01-30" &&
      m.h === "brasilia" &&
      m.a === "ca taguatinga"
    )
      continue;
    const prior = merged.get(key);
    if (!prior) {
      merged.set(key, { ...m, sources: [source] });
      continue;
    }
    prior.sources.push(source);
    prior.arena ??= m.arena;
    prior.details ??= m.details;
    if (prior.homeGoals === null || prior.awayGoals === null) {
      prior.homeGoals = m.homeGoals;
      prior.awayGoals = m.awayGoals;
    }
  }
const matches = [...merged.values()];
const players = read("fifa_data").sort((a, b) => +b.Overall - +a.Overall);
const clubs = new Set(players.map((p) => team(p.Club)));
const rivals = [
  "flamengo fluminense",
  "flamengo vasco",
  "fluminense vasco",
  "botafogo flamengo",
  "botafogo vasco",
  "botafogo fluminense",
  "corinthians palmeiras",
  "corinthians santos",
  "palmeiras santos",
  "gremio internacional",
  "bahia vitoria",
  "cruzeiro atletico_mg",
  "sao_paulo palmeiras",
  "sao_paulo corinthians",
  "sao_paulo santos",
  "coritiba atletico_pr",
  "sport nautico",
  "fortaleza ceara",
].map((s) => s.split(" ").map((x) => x.replaceAll("_", " ")));
export interface Query {
  team?: string;
  opponent?: string;
  venue?: string;
  competition?: string;
  season?: number;
  from?: string;
  to?: string;
  stage?: string;
  source?: string;
  derby?: boolean;
  limit?: number;
  offset?: number;
  sort?: string;
  group?: string;
  name?: string;
  club?: string;
  nationality?: string;
  position?: string;
  attributes?: boolean;
}
function page<T>(rows: T[], q: Query) {
  const start = q.offset ?? 0;
  return {
    total: rows.length,
    results: rows.slice(start, start + (q.limit ?? 20)),
  };
}
export function searchPlayers(q: Query) {
  const club = team(q.club || ""),
    name = fold(q.name || ""),
    country = fold(q.nationality || ""),
    pos = fold(q.position || "");
  const found = page(
    players.filter(
      (p) =>
        (!name || fold(p.Name).includes(name)) &&
        (!club ||
          (clubs.has(club)
            ? team(p.Club) === club
            : team(p.Club).includes(club))) &&
        (!country ||
          fold(p.Nationality) ===
            (country === "brazilian" ? "brazil" : country)) &&
        (!pos ||
          (pos === "forward"
            ? /^(ST|LS|RS|CF|RF|LF|LW|RW)$/.test(p.Position)
            : fold(p.Position) === pos)),
    ),
    q,
  );
  return q.attributes
    ? found
    : {
        ...found,
        results: found.results.map(
          ({
            ID,
            Name,
            Age,
            Nationality,
            Club,
            Overall,
            Potential,
            Position,
          }) => ({
            ID,
            Name,
            Age,
            Nationality,
            Club,
            Overall: +Overall,
            Potential: +Potential,
            Position,
          }),
        ),
      };
}
function select(q: Query) {
  const t = team(q.team || ""),
    o = team(q.opponent || ""),
    c = fold(q.competition || ""),
    start = q.from && date(q.from),
    end = q.to && date(q.to);
  if (o && !t) throw Error("opponent requires team");
  return (q.source ? raw : matches).filter(
    (m) =>
      (!q.source || m.sources.includes(q.source)) &&
      (!q.season || q.season === m.season) &&
      (!start || m.date >= start) &&
      (!end || (!!m.date && m.date <= end)) &&
      (!c ||
        fold(m.competition) ===
          fold(Object.hasOwn(competitions, c) ? competitions[c] : c)) &&
      (!q.stage ||
        fold(q.stage) === fold(m.stage || "") ||
        q.stage === m.round) &&
      (!t ||
        (q.venue !== "away" && t === m.h && (!o || o === m.a)) ||
        (q.venue !== "home" && t === m.a && (!o || o === m.h))) &&
      (!q.derby ||
        rivals.some((pair) => pair.includes(m.h) && pair.includes(m.a))),
  );
}
const margin = (m: Match) =>
  Math.abs(Number(m.homeGoals) - Number(m.awayGoals));
export function searchMatches(q: Query) {
  const rows = select(q).filter(
    (m) =>
      q.sort !== "margin" ||
      (m.homeGoals !== null && m.awayGoals !== null && margin(m) > 0),
  );
  rows.sort(
    (a, b) =>
      (q.sort === "margin" ? margin(b) - margin(a) : 0) ||
      (q.sort === "oldest" ? 1 : -1) * a.date.localeCompare(b.date),
  );
  return page(rows, q);
}
function record(key: string) {
  return {
    key,
    played: 0,
    wins: 0,
    draws: 0,
    losses: 0,
    goalsFor: 0,
    goalsAgainst: 0,
    goalDifference: 0,
    points: 0,
    winRate: 0,
  };
}
export function statistics(q: Query) {
  const rows = select(q),
    records = new Map<string, ReturnType<typeof record>>(),
    t = team(q.team || "");
  let played = 0,
    totalGoals = 0,
    homeWins = 0,
    draws = 0;
  for (const m of rows) {
    const x = m.homeGoals,
      y = m.awayGoals;
    if (x === null || y === null) continue;
    played++;
    totalGoals += x + y;
    homeWins += Number(x > y);
    draws += Number(x === y);
    for (const home of [true, false]) {
      const side = home ? "home" : "away",
        club = home ? m.h : m.a;
      if ((t && club !== t) || (q.venue && q.venue !== side)) continue;
      const key =
        q.group === "season"
          ? String(m.season)
          : q.group === "competition"
            ? m.competition
            : q.group === "venue"
              ? side
              : club;
      const r = records.get(key) ?? record(key),
        gf = home ? x : y,
        ga = home ? y : x;
      r.played++;
      r.goalsFor += gf;
      r.goalsAgainst += ga;
      r.goalDifference += gf - ga;
      if (gf > ga) r.wins++;
      else if (gf === ga) r.draws++;
      else r.losses++;
      r.points = 3 * r.wins + r.draws;
      r.winRate = (100 * r.wins) / r.played;
      records.set(key, r);
    }
  }
  const table = [...records.values()].sort(
    (a, b) =>
      (q.sort === "goals"
        ? b.goalsFor - a.goalsFor
        : q.sort === "winRate"
          ? b.winRate - a.winRate
          : 0) ||
      b.points - a.points ||
      b.wins - a.wins ||
      b.goalDifference - a.goalDifference ||
      b.goalsFor - a.goalsFor ||
      a.key.localeCompare(b.key),
  );
  return {
    fixtures: rows.length,
    played,
    totalGoals,
    goalsPerMatch: played ? totalGoals / played : null,
    homeWins,
    draws,
    awayWins: played - homeWins - draws,
    homeWinRate: played ? (100 * homeWins) / played : null,
    ...page(
      table.map((r, i) => ({ ...r, rank: i + 1 })),
      q,
    ),
  };
}
