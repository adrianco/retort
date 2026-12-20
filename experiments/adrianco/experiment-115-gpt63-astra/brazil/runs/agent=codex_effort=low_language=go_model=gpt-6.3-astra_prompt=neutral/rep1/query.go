package main

import (
	"fmt"
	"math"
	"sort"
	"strings"
)

type Obj = map[string]any
type Query struct {
	Team, Opponent, Home, Away, Venue, Competition, From, To, Stage, Round, Source, Sort, Group, Name, Nationality, Club, Position string
	Season, Limit, Offset                                                                                                          int
	Derby, Details, Played                                                                                                         bool
}

func competition(s string) string {
	switch fold(s) {
	case "serie a", "brasileirao", "brasileirao serie a", "campeonato brasileiro":
		return league
	case "copa libertadores", "libertadores":
		return "Libertadores"
	case "brazilian cup", "copa do brasil":
		return cup
	}
	return s
}

var rivalries = []string{"flamengo fluminense vasco botafogo", "palmeiras corinthians santos sao_paulo", "internacional gremio", "atletico-mg cruzeiro", "bahia vitoria", "athletico-pr coritiba", "fortaleza ceara", "sport nautico santa_cruz", "avai figueirense", "goias atletico-go", "remo paysandu"}

func derby(h, a string) bool {
	for _, s := range rivalries {
		clubs := " " + strings.ReplaceAll(s, "_", " ") + " "
		if strings.Contains(clubs, " "+h+" ") && strings.Contains(clubs, " "+a+" ") {
			return true
		}
	}
	return false
}
func page[T any](rows []T, q Query) Obj {
	n := len(rows)
	start := min(q.Offset, n)
	end := min(n, start+q.Limit)
	return Obj{"total": n, "offset": start, "items": rows[start:end]}
}
func (q Query) players(g *Graph) Obj {
	rows := []Row{}
	sum := 0
	for _, r := range g.Players {
		if q.Name != "" && !strings.Contains(fold(r["Name"]), fold(q.Name)) || q.Nationality != "" && fold(r["Nationality"]) != fold(q.Nationality) {
			continue
		}
		if q.Club != "" && key(r["Club"]) != key(q.Club) && (q.Team != "" || !strings.Contains(fold(r["Club"]), fold(q.Club))) {
			continue
		}
		p := fold(r["Position"])
		if q.Position != "" && p != fold(q.Position) && !(fold(q.Position) == "forward" && p != "" && strings.Contains(" st cf lf rf lw rw ls rs ", " "+p+" ")) {
			continue
		}
		rows = append(rows, r)
		sum += number(r["Overall"])
	}
	sort.SliceStable(rows, func(i, j int) bool { return number(rows[i]["Overall"]) > number(rows[j]["Overall"]) })
	out := page(rows, q)
	if len(rows) > 0 {
		out["averageOverall"] = ratio(sum, len(rows))
	}
	if !q.Details {
		for i, r := range out["items"].([]Row) {
			small := Row{}
			for _, k := range []string{"ID", "Name", "Age", "Nationality", "Club", "Position", "Overall", "Potential", "Jersey Number", "Height", "Weight"} {
				small[k] = r[k]
			}
			rows[q.Offset+i] = small
		}
	}
	return out
}
func ratio(n, d int) float64 {
	if d == 0 {
		return 0
	}
	return math.Round(float64(n)*100/float64(d)) / 100
}

type Record struct {
	Team, Group                                                                  string
	Matches, Wins, Draws, Losses, GoalsFor, GoalsAgainst, GoalDifference, Points int
	WinPercent, GoalsPerMatch                                                    float64
}

func (r *Record) add(f, a int) {
	r.Matches++
	r.GoalsFor += f
	r.GoalsAgainst += a
	r.GoalDifference += f - a
	switch {
	case f > a:
		r.Wins++
		r.Points += 3
	case f == a:
		r.Draws++
		r.Points++
	default:
		r.Losses++
	}
	r.WinPercent = ratio(100*r.Wins, r.Matches)
	r.GoalsPerMatch = ratio(r.GoalsFor, r.Matches)
}
func (q Query) run(g *Graph, tool string) (Obj, error) {
	q.Competition = competition(q.Competition)
	if q.Season < 0 {
		return nil, fmt.Errorf("invalid season")
	}
	if q.Offset < 0 || q.Limit < 0 || q.Limit > 500 {
		return nil, fmt.Errorf("invalid pagination")
	}
	if q.Limit == 0 {
		q.Limit = 25
	}
	if tool == "players" {
		return q.players(g), nil
	}
	if tool == "team_profile" && q.Team == "" {
		return nil, fmt.Errorf("team required")
	}
	if q.From != "" && date(q.From) == "" || q.To != "" && date(q.To) == "" {
		return nil, fmt.Errorf("invalid date")
	}
	q.From = date(q.From)
	q.To = date(q.To)
	if q.To != "" && q.From > q.To {
		return nil, fmt.Errorf("reversed range")
	}
	all := g.Matches
	if q.Source != "" {
		all = g.Raw[q.Source]
		if all == nil {
			return nil, fmt.Errorf("unknown match source")
		}
	}
	team, opp, home, away := key(q.Team), key(q.Opponent), key(q.Home), key(q.Away)
	if opp != "" && team == "" {
		return nil, fmt.Errorf("opponent requires team")
	}
	matches := []*Match{}
	records := map[[2]string]*Record{}
	groups := map[string]*Record{}
	summary := Record{Team: "Home teams"}
	for _, m := range all {
		if q.Season != 0 && m.Season != q.Season || q.Competition != "" && !strings.EqualFold(q.Competition, m.Competition) || q.From != "" && m.Date < q.From || q.To != "" && (m.Date == "" || m.Date > q.To) || q.Stage != "" && !strings.EqualFold(q.Stage, m.Stage) || q.Round != "" && q.Round != m.Round || q.Played && !m.played() {
			continue
		}
		h, a := m.homeKey, m.awayKey
		if home != "" && home != h || away != "" && away != a || team != "" && team != h && team != a || opp != "" && !(team == h && opp == a || team == a && opp == h) || q.Derby && !derby(h, a) {
			continue
		}
		if team != "" && (q.Venue == "home" && team != h || q.Venue == "away" && team != a) {
			continue
		}
		matches = append(matches, m)
		if !m.played() {
			continue
		}
		f, b := *m.HomeGoal, *m.AwayGoal
		summary.add(f, b)

		group := ""
		switch q.Group {
		case "season":
			group = fmt.Sprint(m.Season)
		case "competition":
			group = m.Competition
		}
		if group != "" {
			if groups[group] == nil {
				groups[group] = &Record{Team: "Home teams", Group: group}
			}
			groups[group].add(f, b)
			groups[group].GoalsPerMatch = ratio(groups[group].GoalsFor+groups[group].GoalsAgainst, groups[group].Matches)
		}
		add := func(k, name, v string, x, y int) {
			if team != "" && k != team && k != opp || q.Venue != "" && v != q.Venue && k != opp {
				return
			}
			label := group
			if q.Group == "venue" {
				label = v
			}
			id := [2]string{k, label}
			if records[id] == nil {
				records[id] = &Record{Team: name, Group: label}
			}
			records[id].add(x, y)
		}
		add(h, m.Home, "home", f, b)
		add(a, m.Away, "away", b, f)
	}
	rows := []*Record{}
	for _, r := range records {
		rows = append(rows, r)
	}
	sort.Slice(rows, func(i, j int) bool {
		a, b := rows[i], rows[j]
		if a.Group != b.Group {
			return a.Group < b.Group
		}
		if q.Sort == "goals" && a.GoalsFor != b.GoalsFor {
			return a.GoalsFor > b.GoalsFor
		}
		if q.Sort == "rate" && a.WinPercent != b.WinPercent {
			return a.WinPercent > b.WinPercent
		}
		if a.Points != b.Points {
			return a.Points > b.Points
		}
		if a.Wins != b.Wins {
			return a.Wins > b.Wins
		}
		if a.GoalDifference != b.GoalDifference {
			return a.GoalDifference > b.GoalDifference
		}
		if a.GoalsFor != b.GoalsFor {
			return a.GoalsFor > b.GoalsFor
		}
		return a.Team < b.Team
	})
	out := Obj{"fixtures": len(matches), "played": summary.Matches, "homeWins": summary.Wins, "draws": summary.Draws, "awayWins": summary.Losses, "homeWinPercent": summary.WinPercent, "goalsPerMatch": ratio(summary.GoalsFor+summary.GoalsAgainst, summary.Matches)}
	if len(groups) > 0 {
		out["groupHomeRecords"] = groups
	}
	if tool != "matches" || team != "" {
		out["records"] = page(rows, q)
	}
	if tool == "matches" || tool == "team_profile" {
		margin := func(m *Match) float64 {
			if !m.played() {
				return -1
			}
			return math.Abs(float64(*m.HomeGoal - *m.AwayGoal))
		}
		sort.SliceStable(matches, func(i, j int) bool {
			a, b := matches[i], matches[j]
			if q.Sort == "margin" && margin(a) != margin(b) {
				return margin(a) > margin(b)
			}
			if q.Sort == "oldest" {
				return a.Date < b.Date
			}
			return a.Date > b.Date
		})
		out["matches"] = page(matches, q)
	}
	if tool == "team_profile" {
		q.Club = q.Team
		out["fifaSnapshot"] = q.players(g)
	}
	return out, nil
}
