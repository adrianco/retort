package query

import (
	"fmt"
	"sort"
	"strings"

	"brazilian-soccer-mcp/internal/store"
	"brazilian-soccer-mcp/internal/textutil"
)

// ---------------------------------------------------------------------------
// Player search
// ---------------------------------------------------------------------------

// positionAliases maps free-form position queries to FIFA position codes or
// group names.
var positionAliases = map[string]string{
	"gk": "Goalkeeper", "goalkeeper": "Goalkeeper", "goleiro": "Goalkeeper",
	"def": "Defender", "defender": "Defender", "defense": "Defender", "defesa": "Defender", "back": "Defender",
	"mid": "Midfielder", "midfielder": "Midfielder", "meio": "Midfielder", "meia": "Midfielder",
	"att": "Forward", "forward": "Forward", "fw": "Forward", "attack": "Forward", "atacante": "Forward",
}

// nationalityAliases maps common country-name variants.
var nationalityAliases = map[string]string{
	"brasil": "brazil", "brasileiro": "brazil", "brasileira": "brazil", "brazilian": "brazil",
	"england": "england", "english": "england",
	"germany": "germany", "alemanha": "germany", "deutschland": "germany",
	"spain": "spain", "espanha": "spain",
	"france": "france", "frança": "france", "franca": "france",
	"italy": "italy", "italia": "italy",
	"portugal": "portugal", "portuguese": "portugal",
	"argentina": "argentina", "argentine": "argentina",
	"colombia": "colombia", "colombian": "colombia",
	"uruguay": "uruguay", "uruguayan": "uruguay",
	"netherlands": "netherlands", "holland": "netherlands",
	"belgium": "belgium", "croatia": "croatia", "poland": "poland",
}

// PlayerSearchParams are the inputs of the search_players tool.
type PlayerSearchParams struct {
	Name        string
	Nationality string
	Club        string
	Position    string // code (ST, GK...) or group (Forward, DEF, MID, GK)
	MinOverall  int
	MaxOverall  int
	MinAge      int
	MaxAge      int
	SortBy      string // overall | potential | name | age | club | nationality
	Order       string // asc | desc
	Limit       int
}

// PlayerView is the presentation form of a player.
type PlayerView struct {
	ID            int    `json:"id"`
	Name          string `json:"name"`
	Age           int    `json:"age,omitempty"`
	Nationality   string `json:"nationality,omitempty"`
	Overall       int    `json:"overall"`
	Potential     int    `json:"potential,omitempty"`
	Club          string `json:"club,omitempty"`
	Position      string `json:"position,omitempty"`
	PositionGroup string `json:"position_group,omitempty"`
	JerseyNumber  string `json:"jersey_number,omitempty"`
	Value         string `json:"value,omitempty"`
	Line          string `json:"line"` // one-line summary
}

// PlayerSearchResult is the output of the search_players tool.
type PlayerSearchResult struct {
	Query   string       `json:"query"`
	Total   int          `json:"total"`
	Shown   int          `json:"shown"`
	Limit   int          `json:"limit"`
	Players []PlayerView `json:"players"`
	Note    string       `json:"note,omitempty"`
}

// SearchPlayers filters and ranks the FIFA player database.
func (e *Engine) SearchPlayers(p PlayerSearchParams) PlayerSearchResult {
	res := PlayerSearchResult{Limit: clampLimit(p.Limit, 25, 200)}
	var parts []string
	if p.Name != "" {
		parts = append(parts, "name~"+p.Name)
	}
	if p.Nationality != "" {
		parts = append(parts, "nationality="+p.Nationality)
	}
	if p.Club != "" {
		parts = append(parts, "club~"+p.Club)
	}
	if p.Position != "" {
		parts = append(parts, "position="+p.Position)
	}
	if p.MinOverall > 0 {
		parts = append(parts, fmt.Sprintf("overall>=%d", p.MinOverall))
	}
	if p.MaxOverall > 0 {
		parts = append(parts, fmt.Sprintf("overall<=%d", p.MaxOverall))
	}
	if p.MinAge > 0 {
		parts = append(parts, fmt.Sprintf("age>=%d", p.MinAge))
	}
	if p.MaxAge > 0 {
		parts = append(parts, fmt.Sprintf("age<=%d", p.MaxAge))
	}
	if len(parts) == 0 {
		parts = append(parts, "all players")
	}
	res.Query = strings.Join(parts, ", ")

	nameQ := textutil.FoldAccents(strings.TrimSpace(p.Name))
	natQ := resolveNationality(p.Nationality)
	clubQ := textutil.FoldAccents(strings.TrimSpace(p.Club))
	posQ, posGroup := resolvePosition(p.Position)

	var ids []int
	for i := range e.s.Players {
		pl := &e.s.Players[i]
		if nameQ != "" && !strings.Contains(textutil.FoldAccents(pl.Name), nameQ) {
			continue
		}
		if natQ != "" && pl.NatKey != natQ {
			continue
		}
		if clubQ != "" && !strings.Contains(pl.ClubKey, clubQ) {
			continue
		}
		if posQ != "" || posGroup != "" {
			if posGroup != "" {
				if pl.PosGroup != posGroup {
					continue
				}
			} else if !strings.EqualFold(pl.Position, posQ) {
				continue
			}
		}
		if p.MinOverall > 0 && pl.Overall < p.MinOverall {
			continue
		}
		if p.MaxOverall > 0 && pl.Overall > p.MaxOverall {
			continue
		}
		if p.MinAge > 0 && pl.Age < p.MinAge {
			continue
		}
		if p.MaxAge > 0 && pl.Age > p.MaxAge {
			continue
		}
		ids = append(ids, i)
	}

	// When a club query matches some club names exactly, prefer those.
	if clubQ != "" && len(ids) > 0 {
		var exact []int
		for _, i := range ids {
			if e.s.Players[i].ClubKey == clubQ {
				exact = append(exact, i)
			}
		}
		if len(exact) > 0 {
			ids = exact
		}
	}

	sortBy, order := p.SortBy, p.Order
	if sortBy == "" {
		sortBy = "overall"
	}
	if order == "" {
		order = "desc"
	}
	desc := !strings.EqualFold(order, "asc")
	sort.SliceStable(ids, func(a, b int) bool {
		pa, pb := &e.s.Players[ids[a]], &e.s.Players[ids[b]]
		var c int
		switch strings.ToLower(sortBy) {
		case "name":
			c = strings.Compare(textutil.FoldAccents(pa.Name), textutil.FoldAccents(pb.Name))
		case "age":
			c = pa.Age - pb.Age
		case "club":
			c = strings.Compare(pa.ClubKey, pb.ClubKey)
		case "nationality":
			c = strings.Compare(pa.NatKey, pb.NatKey)
		case "potential":
			c = pa.Potential - pb.Potential
		default: // overall
			c = pa.Overall - pb.Overall
		}
		if c == 0 {
			c = pa.Overall - pb.Overall
		}
		if c == 0 {
			c = -strings.Compare(pa.Name, pb.Name)
		}
		if desc {
			return c > 0
		}
		return c < 0
	})

	res.Total = len(ids)
	if res.Limit > len(ids) {
		res.Limit = len(ids)
	}
	for i, id := range ids {
		if i >= res.Limit {
			break
		}
		res.Players = append(res.Players, playerView(&e.s.Players[id]))
	}
	res.Shown = len(res.Players)
	if res.Total == 0 {
		res.Note = "No players matched the filters."
		if p.Club != "" {
			res.Note += " The FIFA dataset covers a subset of clubs; some Brazilian clubs (e.g. Flamengo, Palmeiras, São Paulo) have no player entries."
		}
	}
	return res
}

func resolveNationality(q string) string {
	q = strings.TrimSpace(q)
	if q == "" {
		return ""
	}
	folded := textutil.FoldAccents(q)
	if alias, ok := nationalityAliases[folded]; ok {
		return alias
	}
	return folded
}

// resolvePosition maps a position query to (code, group). Exactly one of the
// two results is meaningful: when the group is set, players in that group
// match; otherwise the code is compared exactly.
func resolvePosition(q string) (code, group string) {
	q = strings.TrimSpace(q)
	if q == "" {
		return "", ""
	}
	folded := textutil.FoldAccents(q)
	if g, ok := positionAliases[folded]; ok {
		return "", g
	}
	// group names in English
	switch folded {
	case "goalkeepers", "defenders", "midfielders", "forwards":
		return "", strings.TrimSuffix(titleCase(folded), "s")
	}
	return strings.ToUpper(q), ""
}

func titleCase(s string) string {
	if s == "" {
		return s
	}
	return strings.ToUpper(s[:1]) + s[1:]
}

func playerView(pl *store.Player) PlayerView {
	v := PlayerView{
		ID:            pl.ID,
		Name:          pl.Name,
		Age:           pl.Age,
		Nationality:   pl.Nationality,
		Overall:       pl.Overall,
		Potential:     pl.Potential,
		Club:          pl.Club,
		Position:      pl.Position,
		PositionGroup: pl.PosGroup,
		JerseyNumber:  pl.JerseyNum,
		Value:         pl.Value,
	}
	var line strings.Builder
	fmt.Fprintf(&line, "%s — Overall %d", v.Name, v.Overall)
	if v.Potential != v.Overall && v.Potential > 0 {
		fmt.Fprintf(&line, " (pot %d)", v.Potential)
	}
	if v.Position != "" {
		fmt.Fprintf(&line, ", %s", v.Position)
	}
	if v.Age > 0 {
		fmt.Fprintf(&line, ", age %d", v.Age)
	}
	if v.Club != "" {
		fmt.Fprintf(&line, ", %s", v.Club)
	}
	if v.Nationality != "" {
		fmt.Fprintf(&line, ", %s", v.Nationality)
	}
	v.Line = line.String()
	return v
}

// ---------------------------------------------------------------------------
// Player details
// ---------------------------------------------------------------------------

// PlayerDetailsResult is the output of the player_details tool.
type PlayerDetailsResult struct {
	Query      string            `json:"query"`
	Found      bool              `json:"found"`
	Player     *PlayerView       `json:"player,omitempty"`
	Skills     map[string]int    `json:"skills,omitempty"`
	Attributes map[string]string `json:"attributes,omitempty"`
	Similar    []PlayerView      `json:"similar,omitempty"`
	Note       string            `json:"note,omitempty"`
}

// PlayerDetails returns the full attribute record for the best name match
// (or the player with the given ID), plus other players with similar names.
func (e *Engine) PlayerDetails(name string, id int) (PlayerDetailsResult, error) {
	res := PlayerDetailsResult{Query: name}
	if id > 0 {
		if id >= len(e.s.Players) {
			return res, fmt.Errorf("no player with ID %d", id)
		}
		pl := &e.s.Players[id]
		res.Found = true
		v := playerView(pl)
		res.Player = &v
		res.Skills = pl.Skills
		res.Attributes = playerAttributes(pl)
		return res, nil
	}
	name = strings.TrimSpace(name)
	if name == "" {
		return res, fmt.Errorf("player_details requires a name or an id")
	}
	nameQ := textutil.FoldAccents(name)
	var matches []int
	for i := range e.s.Players {
		if strings.Contains(textutil.FoldAccents(e.s.Players[i].Name), nameQ) {
			matches = append(matches, i)
		}
	}
	if len(matches) == 0 {
		res.Note = fmt.Sprintf("No player named %q in the FIFA dataset.", name)
		return res, nil
	}
	sort.SliceStable(matches, func(a, b int) bool {
		pa, pb := &e.s.Players[matches[a]], &e.s.Players[matches[b]]
		if pa.Overall != pb.Overall {
			return pa.Overall > pb.Overall
		}
		return pa.Name < pb.Name
	})
	best := &e.s.Players[matches[0]]
	v := playerView(best)
	res.Found = true
	res.Player = &v
	res.Skills = best.Skills
	res.Attributes = playerAttributes(best)
	for _, i := range matches[1:] {
		if len(res.Similar) == 9 {
			break
		}
		res.Similar = append(res.Similar, playerView(&e.s.Players[i]))
	}
	return res, nil
}

func playerAttributes(pl *store.Player) map[string]string {
	return map[string]string{
		"height":                   pl.Height,
		"weight":                   pl.Weight,
		"preferred_foot":           pl.PrefFoot,
		"work_rate":                pl.WorkRate,
		"skill_moves":              pl.SkillMoves,
		"weak_foot":                fmt.Sprintf("%d", pl.WeakFoot),
		"international_reputation": fmt.Sprintf("%d", pl.IntReputation),
		"value":                    pl.Value,
		"wage":                     pl.Wage,
		"joined":                   pl.Joined,
		"contract_valid_until":     pl.ContractUntil,
		"jersey_number":            pl.JerseyNum,
	}
}

// ---------------------------------------------------------------------------
// Club profile (cross-file: players + matches)
// ---------------------------------------------------------------------------

// ClubProfileResult is the output of the club_profile tool.
type ClubProfileResult struct {
	Query         string           `json:"query"`
	MatchedClubs  []string         `json:"matched_fifa_clubs,omitempty"`
	PlayerCount   int              `json:"player_count"`
	AvgOverall    float64          `json:"avg_overall,omitempty"`
	TopPlayers    []PlayerView     `json:"top_players,omitempty"`
	Record        *TeamStatsResult `json:"match_record,omitempty"`
	RecentMatches []MatchView      `json:"recent_matches,omitempty"`
	Competitions  []string         `json:"competitions_played,omitempty"`
	Note          string           `json:"note,omitempty"`
	Suggestions   []string         `json:"suggestions,omitempty"`
}

// ClubProfile combines the FIFA player database and the match data for one
// club — a cross-file query (e.g. "tell me about Grêmio": its FIFA players
// plus its match record in the Brazilian competitions).
func (e *Engine) ClubProfile(club string) (ClubProfileResult, error) {
	res := ClubProfileResult{Query: club}
	if strings.TrimSpace(club) == "" {
		return res, fmt.Errorf("club_profile requires a club name")
	}

	// --- player side ---
	clubQ := textutil.FoldAccents(strings.TrimSpace(club))
	matched := map[string]bool{}
	var playerIDs []int
	for i := range e.s.Players {
		pl := &e.s.Players[i]
		if pl.ClubKey == clubQ {
			matched[pl.Club] = true
			playerIDs = append(playerIDs, i)
		}
	}
	if len(playerIDs) == 0 {
		// substring fallback
		for i := range e.s.Players {
			pl := &e.s.Players[i]
			if strings.Contains(pl.ClubKey, clubQ) {
				matched[pl.Club] = true
				playerIDs = append(playerIDs, i)
			}
		}
	}
	sort.SliceStable(playerIDs, func(a, b int) bool {
		pa, pb := &e.s.Players[playerIDs[a]], &e.s.Players[playerIDs[b]]
		if pa.Overall != pb.Overall {
			return pa.Overall > pb.Overall
		}
		return pa.Name < pb.Name
	})
	res.PlayerCount = len(playerIDs)
	if len(playerIDs) > 0 {
		sum := 0
		for _, i := range playerIDs {
			sum += e.s.Players[i].Overall
		}
		res.AvgOverall = round1(float64(sum) / float64(len(playerIDs)))
		clubs := make([]string, 0, len(matched))
		for c := range matched {
			clubs = append(clubs, c)
		}
		sort.Strings(clubs)
		res.MatchedClubs = clubs
		for i, id := range playerIDs {
			if i >= 10 {
				break
			}
			res.TopPlayers = append(res.TopPlayers, playerView(&e.s.Players[id]))
		}
	}

	// --- match side ---
	tr := e.ResolveTeam(club)
	if tr.Found {
		stats, err := e.TeamStats(TeamStatsParams{Team: club})
		if err == nil {
			res.Record = &stats
		}
		e.sortMatchesDesc(tr.MatchIDs)
		limit := 10
		if limit > len(tr.MatchIDs) {
			limit = len(tr.MatchIDs)
		}
		for _, id := range tr.MatchIDs[:limit] {
			res.RecentMatches = append(res.RecentMatches, e.MatchViewFor(id))
		}
		comps := map[string]bool{}
		for _, id := range tr.MatchIDs {
			comps[e.s.Matches[id].Competition] = true
		}
		for c := range comps {
			res.Competitions = append(res.Competitions, displayCompetition(c))
		}
		sort.Strings(res.Competitions)
	} else {
		res.Suggestions = tr.Suggestions
	}

	if res.PlayerCount == 0 && !tr.Found {
		res.Note = fmt.Sprintf("Neither the FIFA player database nor the match data knows a club called %q.", club)
	} else if res.PlayerCount == 0 {
		res.Note = "The FIFA player dataset contains no players for this club (its club coverage is a subset); match data is shown instead."
	} else if !tr.Found {
		res.Note = "FIFA players found, but no matches in the match datasets for this club."
	}
	return res, nil
}
