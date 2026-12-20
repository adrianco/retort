import csv
import re
import unicodedata
from collections import defaultdict
from datetime import date
from pathlib import Path

ROOT = Path(__file__).parent / "data/kaggle"
FILES = ["Brasileirao_Matches", "Brazilian_Cup_Matches", "Libertadores_Matches",
         "novo_campeonato_brasileiro", "BR-Football-Dataset"]
A, CUP, LIB = "Brasileirão", "Copa do Brasil", "Libertadores"


def fold(s):
    return " ".join(re.findall("[a-z0-9]+", unicodedata.normalize("NFD", s.casefold()).encode("ascii","ignore").decode()))


aliases = {}
for group in [
    "São Paulo|sao paulo fc", "Grêmio|gremio fbpa", "Avaí", "Ceará", "Goiás",
    "Corinthians|sport club corinthians paulista|sc corinthians",
    "Flamengo|cr flamengo|clube de regatas do flamengo",
    "Fluminense|fluminense fc", "Santos|santos fc", "Palmeiras|sociedade esportiva palmeiras|se palmeiras",
    "Vasco da Gama|vasco", "Sport|sport recife", "Fortaleza|fortaleza fc|fortaleza esporte clube",
    "Bahia|ec bahia", "Juventude|ec juventude", "Santa Cruz|santa cruz fc",
    "Bragantino|red bull bragantino|rb bragantino", "Atlético-MG|atletico mineiro|atletico",
    "Athletico-PR|atletico pr|athletico paranaense|atletico paranaense|athletico",
    "Atlético-GO|atletico goianiense", "América-MG|america mineiro|america",
    "Botafogo|botafogo rj", "Internacional|sc internacional", "Vitória", "Paraná"
]:
    for name in group.split("|"):
        aliases[fold(name)] = group.split("|")[0]

names = {}


def club(s):
    k = fold(s)
    if k in aliases:
        return aliases[k]
    base = re.sub(r" (ac|al|am|ap|ba|ce|df|es|go|ma|mg|ms|mt|pa|pb|pe|pi|pr|rj|rn|ro|rr|rs|sc|se|sp|to|bra)$", "", k)
    if base in ("america", "atletico", "botafogo") and base != k:
        return names.setdefault(k, s.strip())
    return aliases.get(base) or names.setdefault(base, re.sub(r"[ -]+[A-Za-z]{2,3}$", "", s).strip() if base != k else s.strip())


def iso(s):
    if "/" in s:
        s = "-".join(reversed(s.split("/")))
    if s == "NA": return ""
    return date.fromisoformat(s[:10]).isoformat()


def competition_name(s):
    return {"serie a": A, "brasileirao serie a": A, "campeonato brasileiro": A,
            "copa libertadores": LIB, "brazilian cup": CUP}.get(fold(s), s)


def rows(file):
    with (ROOT / (file + ".csv")).open(encoding="utf-8-sig", newline="") as f:
        yield from csv.DictReader(f)


def goal(s):
    return int(float(s)) if s and s[0].isdigit() else None


def fixture(i, r):
    day = iso(r.get("datetime") or r.get("Data") or r.get("date"))
    year = None if not day else int(r.get("season") or r.get("Ano") or day[:4])
    comp = [A, CUP, LIB, A, competition_name(r.get("tournament", ""))][i]
    if i == 4 and comp in (A, CUP, "Serie B") and day.startswith(("2021-01", "2021-02", "2021-03-07")):
        year = 2020
    stage = r.get("stage") or r.get("round") or r.get("Rodada")
    if comp == CUP and (stage == str({2012:6, 2016:7}.get(year, 8)) or
                        day in ("2021-12-12","2021-12-16","2022-10-13","2022-10-20","2023-09-17","2023-09-24")):
        stage = "final"
    m = dict(date=day, season=year, competition=comp, stage=stage, source=FILES[i])
    for side, pt in zip(("home","away"), ("mandante","visitante")):
        m[side] = club(r.get(side+"_team") or r.get(side) or r["Equipe_"+pt])
        m[side+"_goal"] = goal(r.get(side+"_goal", r.get("Gols_"+pt)))
    if i == 3:
        m["arena"] = r["Arena"]
    if i == 4:
        m["statistics"] = r
    return m


sources = {}
merged = {}
for i, file in enumerate(FILES):
    sources[file] = [fixture(i, r) for r in rows(file)]
    for m in sources[file]:
        c, y = m["competition"], m["season"]
        key = (c, y if c in (A, CUP) else m["date"], m["home"], m["away"])
        if key in merged:
            old = merged[key]
            if old["home_goal"] is None and m["home_goal"] is not None:
                old.update(home_goal=m["home_goal"], away_goal=m["away_goal"])
            for k in ("arena", "statistics"):
                if k in m:
                    old[k] = m[k]
        elif not (c == A and 2012 <= y <= 2022 and i >= 3):
            merged[key] = m.copy()
games = sorted(merged.values(), key=lambda m:m["date"], reverse=True)
players = sorted(rows("fifa_data"), key=lambda p:-int(p["Overall"]))
player_clubs = {fold(club(p["Club"])) for p in players}
rivals = [set(map(club, group.split(","))) for group in (
    "Flamengo,Fluminense,Vasco,Botafogo", "Santos,Palmeiras,Corinthians,Sao Paulo",
    "Gremio,Internacional", "Cruzeiro,Atletico MG", "Bahia,Vitoria", "Ceara,Fortaleza",
    "Athletico PR,Coritiba", "Sport,Nautico,Santa Cruz")]


def select(team="", opponent="", venue="either", season=0, competition="", start="", end="",
           stage="", derby=False, source=""):
    if venue not in ("home","away","either") or (opponent and not team):
        raise ValueError("Use home, away or either and supply team with opponent")
    t, o = club(team), club(opponent)
    comp = fold(competition_name(competition))
    lo, hi = iso(start) if start else "", iso(end) if end else "9999"
    for m in sources[source.removesuffix(".csv")] if source else games:
        if season and season != m["season"] or not lo <= m["date"] <= hi:
            continue
        if comp and fold(m["competition"]) != comp:
            continue
        h, a = m["home"], m["away"]
        if t and t not in (h,a) or o and o != (a if h == t else h):
            continue
        if t and venue != "either" and t != m[venue]:
            continue
        if derby and not any({h,a} <= group for group in rivals):
            continue
        if stage and fold(stage).rstrip("s") != fold(m["stage"] or "").rstrip("s"):
            continue
        yield m


def page(items, limit, offset):
    if not 1 <= limit <= 200 or offset < 0:
        raise ValueError("limit 1–200, offset >= 0")
    return dict(total=len(items), results=items[offset:offset+limit])


def matches(team="", opponent="", venue="either", season=0, competition="", start="", end="",
            stage="", derby=False, source="", biggest=False, limit=20, offset=0):
    """Newest first or biggest wins. Use venue home/away/either, ISO or DD/MM/YYYY dates,
    stage final or round number, derby for selected rivalries. Source filename selects raw coverage."""
    items = list(select(team, opponent, venue, season, competition, start, end, stage, derby, source))
    items.sort(key=lambda m:m["date"], reverse=True)
    if biggest:
        items = [m for m in items if played(m) and m["home_goal"] != m["away_goal"]]
        items.sort(key=lambda m:-abs(m["home_goal"]-m["away_goal"]))
    return page(items, limit, offset)


def played(m):
    return None not in (m["home_goal"], m["away_goal"])


def records(items, team="", venue="either"):
    table = defaultdict(lambda:dict(matches=0,wins=0,draws=0,losses=0,goals_for=0,goals_against=0))
    for m in items:
        if not played(m):
            continue
        for side, other in (("home","away"),("away","home")):
            if team and m[side]!=team or venue not in ("either",side):
                continue
            r = table[m[side]]
            f, a = m[side+"_goal"], m[other+"_goal"]
            r["matches"] += 1
            r["wins" if f>a else "losses" if f<a else "draws"] += 1
            r["goals_for"] += f
            r["goals_against"] += a
    for name,r in table.items():
        r.update(team=name, points=3*r["wins"]+r["draws"], difference=r["goals_for"]-r["goals_against"],
                 win_rate=round(100*r["wins"]/r["matches"], 3))
    return sorted(table.values(), key=lambda r:tuple(-r[k] for k in ("points","wins","difference","goals_for")))


def statistics(team="", opponent="", season=0, competition="", venue="either", group_by="",
               rank_by="points", minimum=1, limit=30):
    """Team or head-to-head record, league standings, or leaders. Group_by season, competition or venue.
    Rank_by points, wins, goals_for or win_rate (percent). Use minimum games for rankings.
    League positions are calculated from available scores only. Individual scorers unavailable."""
    if group_by not in ("","season","competition","venue") or rank_by not in ("points","wins","goals_for","win_rate"):
        raise ValueError("Unsupported grouping or ranking")
    groups = defaultdict(list)
    for m in select(team, opponent, venue, season, competition):
        groups[m[group_by] if group_by and group_by!="venue" else "all"].append(m)
    result = {}
    for label,items in groups.items():
        for side in (["home","away"] if group_by=="venue" else [venue]):
            subset = [m for m in items if played(m) and (not team or side=="either" or m[side]==club(team))]
            n = len(subset)
            table = [r for r in records(subset,club(team),side) if r["matches"]>=minimum]
            table.sort(key=lambda r:-r[rank_by])
            result[side if group_by=="venue" else str(label)] = dict(
                matches=n, goals_per_match=sum(m["home_goal"]+m["away_goal"] for m in subset)/n if n else None,
                home_win_rate=100*sum(m["home_goal"]>m["away_goal"] for m in subset)/n if n else None,
                teams=table[:limit])
    return result


def search_players(name="", nationality="", team="", position="", details=False, limit=20, offset=0):
    """FIFA snapshot, highest Overall first. Use team for club, position code or forward.
    Details includes all attributes. A club search also links to its latest match."""
    key = fold(club(team))
    pos = position.upper()
    found = []
    for p in players:
        if name and fold(name) not in fold(p["Name"]):
            continue
        if nationality and fold(nationality) != fold(p["Nationality"]):
            continue
        if key:
            candidate = fold(club(p["Club"]))
            if candidate != key and (key in player_clubs or key not in candidate):
                continue
        if pos and p["Position"] not in ("ST LS RS CF LF RF LW RW".split() if pos.rstrip("S")=="FORWARD" else [pos]):
            continue
        found.append(p if details else {k:p[k] for k in "ID Name Nationality Age Overall Potential Position Club".split()})
    answer = page(found,limit,offset)
    if team:
        answer["latest_match"] = next(select(team),None)
    return answer


def standings(season=2019):
    """Calculated Brasileirão Serie A table. Infer champion and bottom four only for complete modern seasons."""
    fixtures = list(select(season=season, competition=A))
    table = records(fixtures)
    complete = season >= 2006 and len(table) == 20 and all(r["matches"] == 38 for r in table)
    return dict(season=season, teams=table, complete_modern_season=complete,
                champion=table[0]["team"] if complete else None,
                relegated=[r["team"] for r in table[-4:]] if complete else None)
