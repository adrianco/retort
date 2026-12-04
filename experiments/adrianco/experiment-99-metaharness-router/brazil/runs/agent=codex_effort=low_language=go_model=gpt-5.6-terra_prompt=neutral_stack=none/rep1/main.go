// Brazilian Soccer MCP is a dependency-free stdio MCP server over the CSV files
// supplied with this repository.
package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
	"time"
	"unicode"
)

type Match struct {
	Date        time.Time `json:"date"`
	Home        string    `json:"home"`
	Away        string    `json:"away"`
	HomeGoals   int       `json:"home_goals"`
	AwayGoals   int       `json:"away_goals"`
	Competition string    `json:"competition"`
	Season      int       `json:"season"`
	Round       string    `json:"round,omitempty"`
	Source      string    `json:"source"`
}
type Player struct {
	Name        string `json:"name"`
	Nationality string `json:"nationality"`
	Overall     int    `json:"overall"`
	Potential   int    `json:"potential"`
	Club        string `json:"club"`
	Position    string `json:"position"`
	Age         int    `json:"age"`
}
type Database struct {
	Matches []Match
	Players []Player
}

func norm(s string) string {
	s = strings.TrimSpace(strings.ToLower(s))
	var b strings.Builder
	for _, r := range s {
		switch r {
		case 'á', 'à', 'ã', 'â', 'ä':
			r = 'a'
		case 'é', 'ê', 'ë':
			r = 'e'
		case 'í', 'ï':
			r = 'i'
		case 'ó', 'ô', 'õ', 'ö':
			r = 'o'
		case 'ú', 'ü':
			r = 'u'
		case 'ç':
			r = 'c'
		}
		if unicode.IsLetter(r) || unicode.IsDigit(r) || unicode.IsSpace(r) {
			b.WriteRune(r)
		} else {
			b.WriteRune(' ')
		}
	}
	return strings.Join(strings.Fields(b.String()), " ")
}
func teamMatch(value, query string) bool {
	v, q := norm(value), norm(query)
	return q == "" || v == q || strings.Contains(v, q) || strings.Contains(q, v)
}
func parseDate(s string) time.Time {
	for _, f := range []string{"2006-01-02 15:04:05", "2006-01-02", "02/01/2006", time.RFC3339} {
		if d, e := time.Parse(f, strings.TrimSpace(s)); e == nil {
			return d
		}
	}
	return time.Time{}
}
func integer(s string) int { f, _ := strconv.ParseFloat(strings.TrimSpace(s), 64); return int(f) }
func recordMap(head, row []string) map[string]string {
	m := map[string]string{}
	for i, h := range head {
		if i < len(row) {
			m[strings.TrimPrefix(strings.TrimSpace(h), "\ufeff")] = strings.TrimSpace(row[i])
		}
	}
	return m
}
func field(m map[string]string, names ...string) string {
	for _, n := range names {
		if v := m[n]; v != "" {
			return v
		}
	}
	return ""
}

// parseCSVLine implements RFC4180 quoting for the supplied CSV data.  It is
// deliberately small so the server remains dependency-free.
func parseCSVLine(line string) ([]string, error) {
	var out []string
	var b strings.Builder
	inQuotes := false
	for i := 0; i < len(line); i++ {
		c := line[i]
		if c == '"' {
			if inQuotes && i+1 < len(line) && line[i+1] == '"' {
				b.WriteByte('"')
				i++
				continue
			}
			inQuotes = !inQuotes
		} else if c == ',' && !inQuotes {
			out = append(out, b.String())
			b.Reset()
		} else {
			b.WriteByte(c)
		}
	}
	if inQuotes {
		return nil, fmt.Errorf("unterminated CSV quote")
	}
	out = append(out, b.String())
	return out, nil
}
func readCSV(path string, fn func(map[string]string)) error {
	f, e := os.Open(path)
	if e != nil {
		return e
	}
	defer f.Close()
	s := bufio.NewScanner(f)
	s.Buffer(make([]byte, 64<<10), 16<<20)
	if !s.Scan() {
		if s.Err() != nil {
			return s.Err()
		}
		return io.EOF
	}
	h, e := parseCSVLine(s.Text())
	if e != nil {
		return fmt.Errorf("%s: %w", path, e)
	}
	for s.Scan() {
		row, e := parseCSVLine(s.Text())
		if e != nil {
			return fmt.Errorf("%s: %w", path, e)
		}
		fn(recordMap(h, row))
	}
	if e := s.Err(); e != nil {
		return e
	}
	return nil
}
func (db *Database) loadMatches(path, competition, source string, mapping map[string]string) error {
	return readCSV(path, func(r map[string]string) {
		d := parseDate(field(r, mapping["date"]))
		season := integer(field(r, mapping["season"]))
		if season == 0 && !d.IsZero() {
			season = d.Year()
		}
		home, away := field(r, mapping["home"]), field(r, mapping["away"])
		if home == "" || away == "" {
			return
		}
		comp := competition
		if c := field(r, mapping["competition"]); c != "" {
			comp = c
		}
		db.Matches = append(db.Matches, Match{d, home, away, integer(field(r, mapping["hg"])), integer(field(r, mapping["ag"])), comp, season, field(r, mapping["round"]), source})
	})
}
func LoadDatabase(dir string) (*Database, error) {
	db := &Database{}
	k := filepath.Join(dir, "data", "kaggle")
	mappings := map[string]string{"date": "datetime", "home": "home_team", "away": "away_team", "hg": "home_goal", "ag": "away_goal", "season": "season", "round": "round"}
	if e := db.loadMatches(filepath.Join(k, "Brasileirao_Matches.csv"), "Brasileirao", "Brasileirao_Matches.csv", mappings); e != nil {
		return nil, e
	}
	if e := db.loadMatches(filepath.Join(k, "Brazilian_Cup_Matches.csv"), "Copa do Brasil", "Brazilian_Cup_Matches.csv", mappings); e != nil {
		return nil, e
	}
	m := map[string]string{"date": "datetime", "home": "home_team", "away": "away_team", "hg": "home_goal", "ag": "away_goal", "season": "season", "round": "stage"}
	if e := db.loadMatches(filepath.Join(k, "Libertadores_Matches.csv"), "Libertadores", "Libertadores_Matches.csv", m); e != nil {
		return nil, e
	}
	m = map[string]string{"date": "date", "home": "home", "away": "away", "hg": "home_goal", "ag": "away_goal", "season": "", "round": "", "competition": "tournament"}
	if e := db.loadMatches(filepath.Join(k, "BR-Football-Dataset.csv"), "Extended statistics", "BR-Football-Dataset.csv", m); e != nil {
		return nil, e
	}
	m = map[string]string{"date": "Data", "home": "Equipe_mandante", "away": "Equipe_visitante", "hg": "Gols_mandante", "ag": "Gols_visitante", "season": "Ano", "round": "Rodada"}
	if e := db.loadMatches(filepath.Join(k, "novo_campeonato_brasileiro.csv"), "Brasileirao historical", "novo_campeonato_brasileiro.csv", m); e != nil {
		return nil, e
	}
	e := readCSV(filepath.Join(k, "fifa_data.csv"), func(r map[string]string) {
		db.Players = append(db.Players, Player{field(r, "Name"), field(r, "Nationality"), integer(field(r, "Overall")), integer(field(r, "Potential")), field(r, "Club"), field(r, "Position"), integer(field(r, "Age"))})
	})
	if e != nil {
		return nil, e
	}
	return db, nil
}

type MatchFilter struct {
	Team, Opponent, Competition, Round string
	Season                             int
	From, To                           time.Time
	Limit                              int
}

func (db *Database) SearchMatches(f MatchFilter) []Match {
	out := []Match{}
	for _, m := range db.Matches {
		if f.Team != "" && !teamMatch(m.Home, f.Team) && !teamMatch(m.Away, f.Team) {
			continue
		}
		if f.Opponent != "" && !((teamMatch(m.Home, f.Team) && teamMatch(m.Away, f.Opponent)) || (teamMatch(m.Home, f.Opponent) && teamMatch(m.Away, f.Team))) {
			continue
		}
		if f.Competition != "" && !strings.Contains(norm(m.Competition), norm(f.Competition)) {
			continue
		}
		if f.Round != "" && !strings.Contains(norm(m.Round), norm(f.Round)) {
			// The Copa do Brasil file labels its final with its numeric round (8).
			if !(norm(f.Round) == "final" && strings.Contains(norm(m.Competition), "copa do brasil") && m.Round == "8") {
				continue
			}
		}
		if f.Season != 0 && m.Season != f.Season {
			continue
		}
		if !f.From.IsZero() && m.Date.Before(f.From) {
			continue
		}
		if !f.To.IsZero() && m.Date.After(f.To.Add(24*time.Hour)) {
			continue
		}
		out = append(out, m)
	}
	sort.Slice(out, func(i, j int) bool { return out[i].Date.After(out[j].Date) })
	if f.Limit > 0 && len(out) > f.Limit {
		return out[:f.Limit]
	}
	return out
}

type Record struct {
	Matches      int     `json:"matches"`
	Wins         int     `json:"wins"`
	Draws        int     `json:"draws"`
	Losses       int     `json:"losses"`
	GoalsFor     int     `json:"goals_for"`
	GoalsAgainst int     `json:"goals_against"`
	Points       int     `json:"points"`
	WinRate      float64 `json:"win_rate"`
}

func (db *Database) TeamStats(team string, f MatchFilter, homeOnly bool) Record {
	r := Record{}
	f.Team = team
	for _, m := range db.SearchMatches(f) {
		if homeOnly && !teamMatch(m.Home, team) {
			continue
		}
		gf, ga := m.AwayGoals, m.HomeGoals
		if teamMatch(m.Home, team) {
			gf, ga = m.HomeGoals, m.AwayGoals
		}
		r.Matches++
		r.GoalsFor += gf
		r.GoalsAgainst += ga
		if gf > ga {
			r.Wins++
			r.Points += 3
		} else if gf == ga {
			r.Draws++
			r.Points++
		} else {
			r.Losses++
		}
	}
	if r.Matches > 0 {
		r.WinRate = float64(r.Wins) * 100 / float64(r.Matches)
	}
	return r
}
func (db *Database) HeadToHead(a, b string, f MatchFilter) map[string]any {
	f.Team = a
	f.Opponent = b
	ms := db.SearchMatches(f)
	ar, br, d := 0, 0, 0
	for _, m := range ms {
		if m.HomeGoals == m.AwayGoals {
			d++
		} else if (teamMatch(m.Home, a) && m.HomeGoals > m.AwayGoals) || (teamMatch(m.Away, a) && m.AwayGoals > m.HomeGoals) {
			ar++
		} else {
			br++
		}
	}
	return map[string]any{"team_a": a, "team_b": b, "matches": ms, "team_a_wins": ar, "team_b_wins": br, "draws": d}
}
func (db *Database) SearchPlayers(name, nationality, club, position string, limit int) []Player {
	out := []Player{}
	for _, p := range db.Players {
		if name != "" && !teamMatch(p.Name, name) || nationality != "" && !teamMatch(p.Nationality, nationality) || club != "" && !teamMatch(p.Club, club) || position != "" && !teamMatch(p.Position, position) {
			continue
		}
		out = append(out, p)
	}
	sort.Slice(out, func(i, j int) bool { return out[i].Overall > out[j].Overall })
	if limit > 0 && len(out) > limit {
		return out[:limit]
	}
	return out
}
func (db *Database) Standings(competition string, season int) []map[string]any {
	f := MatchFilter{Competition: competition, Season: season}
	table := map[string]*Record{}
	for _, m := range db.SearchMatches(f) {
		for _, x := range []struct {
			n      string
			gf, ga int
		}{{m.Home, m.HomeGoals, m.AwayGoals}, {m.Away, m.AwayGoals, m.HomeGoals}} {
			r := table[x.n]
			if r == nil {
				r = &Record{}
				table[x.n] = r
			}
			r.Matches++
			r.GoalsFor += x.gf
			r.GoalsAgainst += x.ga
			if x.gf > x.ga {
				r.Wins++
				r.Points += 3
			} else if x.gf == x.ga {
				r.Draws++
				r.Points++
			} else {
				r.Losses++
			}
		}
	}
	rows := []map[string]any{}
	for t, r := range table {
		rows = append(rows, map[string]any{"team": t, "record": r})
	}
	sort.Slice(rows, func(i, j int) bool {
		a, b := rows[i]["record"].(*Record), rows[j]["record"].(*Record)
		if a.Points != b.Points {
			return a.Points > b.Points
		}
		return a.GoalsFor-a.GoalsAgainst > b.GoalsFor-b.GoalsAgainst
	})
	return rows
}

type request struct {
	JSONRPC string          `json:"jsonrpc"`
	ID      json.RawMessage `json:"id"`
	Method  string          `json:"method"`
	Params  json.RawMessage `json:"params"`
}

func response(id json.RawMessage, result any) []byte {
	b, _ := json.Marshal(map[string]any{"jsonrpc": "2.0", "id": json.RawMessage(id), "result": result})
	return b
}
func toolDefs() []map[string]any {
	defs := []struct{ n, d string }{{"search_matches", "Search matches by team, opponent, competition, season, round/stage, or date range."}, {"team_stats", "Calculate a team's W/D/L and goal record."}, {"head_to_head", "Compare two teams' results."}, {"search_players", "Search FIFA players by name, nationality, club or position."}, {"standings", "Calculate a competition season table."}, {"competition_stats", "Calculate goals and home/draw/away results."}}
	o := []map[string]any{}
	for _, d := range defs {
		o = append(o, map[string]any{"name": d.n, "description": d.d, "inputSchema": map[string]any{"type": "object"}})
	}
	return o
}
func args(raw json.RawMessage) map[string]any {
	var x map[string]any
	json.Unmarshal(raw, &x)
	return x
}
func str(a map[string]any, k string) string { v, _ := a[k].(string); return v }
func num(a map[string]any, k string) int {
	switch v := a[k].(type) {
	case float64:
		return int(v)
	case string:
		return integer(v)
	}
	return 0
}
func filter(a map[string]any) MatchFilter {
	return MatchFilter{str(a, "team"), str(a, "opponent"), str(a, "competition"), str(a, "round"), num(a, "season"), parseDate(str(a, "from")), parseDate(str(a, "to")), num(a, "limit")}
}
func call(db *Database, raw json.RawMessage) any {
	var p struct {
		Name      string          `json:"name"`
		Arguments json.RawMessage `json:"arguments"`
	}
	json.Unmarshal(raw, &p)
	a := args(p.Arguments)
	var v any
	switch p.Name {
	case "search_matches":
		v = db.SearchMatches(filter(a))
	case "team_stats":
		v = db.TeamStats(str(a, "team"), filter(a), a["home_only"] == true)
	case "head_to_head":
		v = db.HeadToHead(str(a, "team_a"), str(a, "team_b"), filter(a))
	case "search_players":
		v = db.SearchPlayers(str(a, "name"), str(a, "nationality"), str(a, "club"), str(a, "position"), num(a, "limit"))
	case "standings":
		v = db.Standings(str(a, "competition"), num(a, "season"))
	case "competition_stats":
		ms := db.SearchMatches(filter(a))
		goals, home, draw, away := 0, 0, 0, 0
		for _, m := range ms {
			goals += m.HomeGoals + m.AwayGoals
			if m.HomeGoals > m.AwayGoals {
				home++
			} else if m.HomeGoals < m.AwayGoals {
				away++
			} else {
				draw++
			}
		}
		avg := 0.0
		if len(ms) > 0 {
			avg = float64(goals) / float64(len(ms))
		}
		v = map[string]any{"matches": len(ms), "goals": goals, "goals_per_match": avg, "home_wins": home, "draws": draw, "away_wins": away}
	default:
		return map[string]any{"content": []any{map[string]any{"type": "text", "text": "Unknown tool: " + p.Name}}, "isError": true}
	}
	b, _ := json.MarshalIndent(v, "", "  ")
	return map[string]any{"content": []any{map[string]any{"type": "text", "text": string(b)}}}
}
func main() {
	dir, _ := os.Getwd()
	if v := os.Getenv("SOCCER_DATA_DIR"); v != "" {
		dir = v
	}
	db, e := LoadDatabase(dir)
	if e != nil {
		fmt.Fprintln(os.Stderr, "load data:", e)
		os.Exit(1)
	}
	s := bufio.NewScanner(os.Stdin)
	s.Buffer(make([]byte, 1024), 8<<20)
	w := bufio.NewWriter(os.Stdout)
	defer w.Flush()
	for s.Scan() {
		var r request
		if json.Unmarshal(s.Bytes(), &r) != nil {
			continue
		}
		var x any
		switch r.Method {
		case "initialize":
			x = map[string]any{"protocolVersion": "2024-11-05", "capabilities": map[string]any{"tools": map[string]any{}}, "serverInfo": map[string]string{"name": "brazilian-soccer", "version": "1.0.0"}}
		case "tools/list":
			x = map[string]any{"tools": toolDefs()}
		case "tools/call":
			x = call(db, r.Params)
		default:
			continue
		}
		fmt.Fprintln(w, string(response(r.ID, x)))
		w.Flush()
	}
}
