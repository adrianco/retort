package query

import (
	"brazilian-soccer-mcp/internal/dataset"
	"brazilian-soccer-mcp/internal/normalize"
	"fmt"
	"sort"
	"strings"
)

// PlayerFilter describes the criteria for SearchPlayers.
type PlayerFilter struct {
	Name          string // substring on folded name
	Nationality   string // substring on folded nationality
	Club          string // canonical club key or substring
	Position      string // exact FIFA position code (e.g. "ST")
	PositionGroup string // gk | def | mid | att
	MinOverall    int
	MaxOverall    int
	SortBy        string // overall (default) | name | potential | age | club
	Limit         int    // default 25, max 200
}

// PlayerView is a display-ready projection of a Player.
type PlayerView struct {
	ID          string
	Name        string
	Age         int
	Nationality string
	Overall     int
	Potential   int
	Club        string // raw club name
	ClubKey     string
	Position    string
	Jersey      string
}

func newPlayerView(p dataset.Player) PlayerView {
	return PlayerView{
		ID: p.ID, Name: p.Name, Age: p.Age, Nationality: p.Nationality,
		Overall: p.Overall, Potential: p.Potential, Club: p.Club,
		ClubKey: p.ClubKey, Position: p.Position, Jersey: p.JerseyNumber,
	}
}

// PlayerSearchResult is the outcome of a player search.
type PlayerSearchResult struct {
	Total       int
	Shown       int
	Players     []PlayerView
	Description string
	Note        string // e.g. honest "club not in dataset" guidance
}

// Text renders the player search answer in the specification's style.
func (r PlayerSearchResult) Text() string {
	var b strings.Builder
	b.WriteString(r.Description)
	b.WriteString("\n")
	if r.Note != "" {
		b.WriteString(r.Note)
		b.WriteString("\n")
	}
	if len(r.Players) == 0 {
		b.WriteString("(no players matched)")
		return b.String()
	}
	for i, p := range r.Players {
		club := p.Club
		if club == "" {
			club = "free agent / no club"
		}
		pos := p.Position
		if pos == "" {
			pos = "?"
		}
		jersey := p.Jersey
		if jersey == "" {
			jersey = "-"
		}
		fmt.Fprintf(&b, "%2d. %s — Overall: %d, Potential: %d, Position: %s, Club: %s (#%s, %s, %d y.o.)\n",
			i+1, p.Name, p.Overall, p.Potential, pos, club, jersey, p.Nationality, p.Age)
	}
	if r.Total > r.Shown {
		fmt.Fprintf(&b, "\n... (%d more players match; raise limit to see them)", r.Total-r.Shown)
	}
	return b.String()
}

// SearchPlayers filters the FIFA player database by name, nationality,
// club, position (code or group) and rating range.
func (e *Engine) SearchPlayers(f PlayerFilter) (PlayerSearchResult, error) {
	var res PlayerSearchResult

	// Club resolution: prefer the canonical key when it has players;
	// otherwise fall back to substring matching and report candidates.
	clubKey := ""
	clubSubstring := ""
	clubQuery := strings.TrimSpace(f.Club)
	if clubQuery != "" {
		key, _ := normalize.NormalizeTeamKey(clubQuery)
		if len(e.DS.PlayersByClubKey[key]) > 0 {
			clubKey = key
		} else {
			clubSubstring = normalize.FoldQuery(clubQuery)
			// Also try substring against canonical club keys.
		}
	}

	nameFolded := normalize.FoldQuery(f.Name)
	natFolded := normalize.FoldQuery(f.Nationality)
	posExact := strings.ToUpper(strings.TrimSpace(f.Position))
	posGroup := strings.ToLower(strings.TrimSpace(f.PositionGroup))
	if posGroup != "" && posGroup != "gk" && posGroup != "def" && posGroup != "mid" && posGroup != "att" {
		return res, fmt.Errorf("invalid position_group %q (use gk, def, mid or att)", f.PositionGroup)
	}

	var matched []dataset.Player
	for i := range e.DS.Players {
		p := e.DS.Players[i]
		if nameFolded != "" && !strings.Contains(p.NameKey, nameFolded) {
			continue
		}
		if natFolded != "" && !strings.Contains(normalize.FoldQuery(p.Nationality), natFolded) {
			continue
		}
		if clubKey != "" {
			if p.ClubKey != clubKey {
				continue
			}
		} else if clubSubstring != "" {
			if !strings.Contains(normalize.FoldQuery(p.Club), clubSubstring) &&
				!strings.Contains(normalize.FoldQuery(p.ClubKey), clubSubstring) {
				continue
			}
		}
		if posExact != "" && strings.ToUpper(p.Position) != posExact {
			continue
		}
		if posGroup != "" && dataset.PositionGroup(p.Position) != posGroup {
			continue
		}
		if f.MinOverall > 0 && p.Overall < f.MinOverall {
			continue
		}
		if f.MaxOverall > 0 && p.Overall > f.MaxOverall {
			continue
		}
		matched = append(matched, p)
	}

	res.Total = len(matched)

	// Honest guidance when a club query finds nothing.
	if clubQuery != "" && clubKey == "" && len(matched) == 0 {
		res.Note = buildClubMissingNote(e, clubQuery)
	}
	// Honest guidance + suggestions when a name query finds nothing.
	if nameFolded != "" && len(matched) == 0 && clubQuery == "" {
		if suggestions := e.suggestPlayers(f.Name, 5); len(suggestions) > 0 {
			res.Note = "No players matched that name. Did you mean: " + strings.Join(suggestions, ", ") + "?"
		}
	}

	// Sort.
	sortBy := strings.ToLower(strings.TrimSpace(f.SortBy))
	if sortBy == "" {
		sortBy = "overall"
	}
	switch sortBy {
	case "overall", "":
		sort.SliceStable(matched, func(i, j int) bool {
			if matched[i].Overall != matched[j].Overall {
				return matched[i].Overall > matched[j].Overall
			}
			return matched[i].Name < matched[j].Name
		})
	case "potential":
		sort.SliceStable(matched, func(i, j int) bool {
			if matched[i].Potential != matched[j].Potential {
				return matched[i].Potential > matched[j].Potential
			}
			return matched[i].Name < matched[j].Name
		})
	case "name":
		sort.SliceStable(matched, func(i, j int) bool { return matched[i].Name < matched[j].Name })
	case "age":
		sort.SliceStable(matched, func(i, j int) bool {
			if matched[i].Age != matched[j].Age {
				return matched[i].Age < matched[j].Age
			}
			return matched[i].Name < matched[j].Name
		})
	case "club":
		sort.SliceStable(matched, func(i, j int) bool {
			ci, cj := matched[i].Club, matched[j].Club
			if ci != cj {
				return ci < cj
			}
			return matched[i].Name < matched[j].Name
		})
	default:
		return res, fmt.Errorf("invalid sort_by %q (use overall, potential, name, age or club)", f.SortBy)
	}

	limit := f.Limit
	if limit <= 0 {
		limit = 25
	}
	if limit > 200 {
		limit = 200
	}
	if len(matched) > limit {
		matched = matched[:limit]
	}
	for _, p := range matched {
		res.Players = append(res.Players, newPlayerView(p))
	}
	res.Shown = len(res.Players)

	var desc []string
	if nameFolded != "" {
		desc = append(desc, fmt.Sprintf("name contains %q", f.Name))
	}
	if natFolded != "" {
		desc = append(desc, fmt.Sprintf("nationality contains %q", f.Nationality))
	}
	if clubQuery != "" {
		if clubKey != "" {
			desc = append(desc, "club "+normalize.DisplayFor(clubKey))
		} else {
			desc = append(desc, fmt.Sprintf("club contains %q", f.Club))
		}
	}
	if posExact != "" {
		desc = append(desc, "position "+posExact)
	}
	if posGroup != "" {
		desc = append(desc, "position group "+posGroup)
	}
	if f.MinOverall > 0 {
		desc = append(desc, fmt.Sprintf("overall >= %d", f.MinOverall))
	}
	if f.MaxOverall > 0 {
		desc = append(desc, fmt.Sprintf("overall <= %d", f.MaxOverall))
	}
	if len(desc) == 0 {
		desc = append(desc, "no filters")
	}
	noun := "players"
	if res.Total == 1 {
		noun = "player"
	}
	res.Description = fmt.Sprintf("Found %d %s — %s (sorted by %s)", res.Total, noun, strings.Join(desc, "; "), sortBy)
	return res, nil
}

// buildClubMissingNote explains that a club is absent from the player data
// and lists the Brazilian clubs that ARE present with both player and match
// data (the FIFA snapshot only covers a subset of Brazilian clubs).
func buildClubMissingNote(e *Engine, clubQuery string) string {
	brazilianComps := map[string]bool{
		dataset.CompBrasileirao: true,
		dataset.CompCopaBrasil:  true,
		dataset.CompSerieA:      true,
		dataset.CompSerieB:      true,
		dataset.CompSerieC:      true,
	}
	type entry struct {
		key string
		n   int
	}
	var entries []entry
	for key, idxs := range e.DS.PlayersByClubKey {
		if len(idxs) == 0 {
			continue
		}
		t, ok := e.DS.Teams[key]
		if !ok {
			continue // club has no match data at all
		}
		hasBrazilian := false
		for comp := range t.Competitions {
			if brazilianComps[comp] {
				hasBrazilian = true
				break
			}
		}
		if !hasBrazilian {
			continue // e.g. South American clubs that only played Libertadores
		}
		entries = append(entries, entry{key, len(idxs)})
	}
	sort.Slice(entries, func(i, j int) bool {
		if entries[i].n != entries[j].n {
			return entries[i].n > entries[j].n
		}
		return entries[i].key < entries[j].key
	})
	var b strings.Builder
	fmt.Fprintf(&b, "Note: the FIFA player dataset contains no players for club %q. ", clubQuery)
	b.WriteString("Brazilian clubs with both player and match data (by player count): ")
	var names []string
	for i, en := range entries {
		if i >= 15 {
			break
		}
		names = append(names, fmt.Sprintf("%s (%d)", normalize.DisplayFor(en.key), en.n))
	}
	b.WriteString(strings.Join(names, ", "))
	b.WriteString(".")
	return b.String()
}

// suggestPlayers returns player names sharing a token (4+ chars) with the
// query, used for "did you mean" guidance.
func (e *Engine) suggestPlayers(query string, max int) []string {
	qTokens := strings.Fields(normalize.FoldQuery(query))
	var suggestions []string
	seen := map[string]bool{}
	for _, p := range e.DS.Players {
		for _, qt := range qTokens {
			if len(qt) < 4 {
				continue
			}
			if strings.Contains(p.NameKey, qt) && !seen[p.Name] {
				seen[p.Name] = true
				suggestions = append(suggestions, p.Name)
				break
			}
		}
		if len(suggestions) >= max {
			break
		}
	}
	sort.Strings(suggestions)
	if len(suggestions) > max {
		suggestions = suggestions[:max]
	}
	return suggestions
}

// PlayerDetailResult is the full record for GetPlayer.
type PlayerDetailResult struct {
	Player        dataset.Player
	ClubInMatches bool // club key also appears in match data
	ClubMatches   int  // matches involving the club key
	ClubPlayers   int  // players at the same canonical club
	Note          string
}

// Text renders the player detail answer.
func (r PlayerDetailResult) Text() string {
	p := r.Player
	var b strings.Builder
	fmt.Fprintf(&b, "%s\n", p.Name)
	fmt.Fprintf(&b, "- ID: %s, Age: %d, Nationality: %s\n", p.ID, p.Age, p.Nationality)
	fmt.Fprintf(&b, "- Club: %s", orDash(p.Club))
	if p.ClubKey != "" {
		fmt.Fprintf(&b, " (canonical key: %s", p.ClubKey)
		if r.ClubInMatches {
			fmt.Fprintf(&b, "; appears in match data: %d matches, %d players at this club", r.ClubMatches, r.ClubPlayers)
		}
		b.WriteString(")")
	}
	b.WriteString("\n")
	fmt.Fprintf(&b, "- Position: %s (%s), Jersey: %s\n", orDash(p.Position), orDash(dataset.PositionGroup(p.Position)), orDash(p.JerseyNumber))
	fmt.Fprintf(&b, "- Overall: %d, Potential: %d\n", p.Overall, p.Potential)
	fmt.Fprintf(&b, "- Height/Weight: %s / %s, Preferred foot: %s\n", orDash(p.Height), orDash(p.Weight), orDash(p.PreferredFoot))
	fmt.Fprintf(&b, "- Work rate: %s, Value: %s, Wage: %s\n", orDash(p.WorkRate), orDash(p.Value), orDash(p.Wage))
	if p.ContractUntil != "" {
		fmt.Fprintf(&b, "- Contract valid until: %s\n", p.ContractUntil)
	}
	if len(p.Skills) > 0 {
		b.WriteString("- Key skills:")
		type kv struct {
			k string
			v int
		}
		var skills []kv
		for k, v := range p.Skills {
			skills = append(skills, kv{k, v})
		}
		sort.Slice(skills, func(i, j int) bool {
			if skills[i].v != skills[j].v {
				return skills[i].v > skills[j].v
			}
			return skills[i].k < skills[j].k
		})
		shown := skills
		if len(shown) > 8 {
			shown = shown[:8]
		}
		for _, s := range shown {
			fmt.Fprintf(&b, " %s %d;", s.k, s.v)
		}
		b.WriteString("\n")
	}
	if r.Note != "" {
		fmt.Fprintf(&b, "Note: %s\n", r.Note)
	}
	return b.String()
}

func orDash(s string) string {
	if strings.TrimSpace(s) == "" {
		return "-"
	}
	return s
}

// GetPlayer looks up one player by exact FIFA ID (all digits) or by name
// (exact folded match, then unique substring, then suggestions).
func (e *Engine) GetPlayer(nameOrID string) (PlayerDetailResult, error) {
	var res PlayerDetailResult
	q := strings.TrimSpace(nameOrID)
	if q == "" {
		return res, fmt.Errorf("player name or ID is required")
	}

	// By ID.
	if isAllDigits(q) {
		for i := range e.DS.Players {
			if e.DS.Players[i].ID == q {
				res.Player = e.DS.Players[i]
				e.attachClubInfo(&res)
				return res, nil
			}
		}
		return res, &ResolutionError{Kind: "player", Query: q, Suggestion: "no player has this FIFA ID"}
	}

	// Exact folded name.
	folded := normalize.FoldQuery(q)
	if idxs, ok := e.DS.PlayersByNameKey[folded]; ok && len(idxs) == 1 {
		res.Player = e.DS.Players[idxs[0]]
		e.attachClubInfo(&res)
		return res, nil
	}
	// Substring candidates.
	var candidates []int
	for i := range e.DS.Players {
		if strings.Contains(e.DS.Players[i].NameKey, folded) {
			candidates = append(candidates, i)
		}
	}
	switch len(candidates) {
	case 1:
		res.Player = e.DS.Players[candidates[0]]
		e.attachClubInfo(&res)
		return res, nil
	case 0:
		var sugg []string
		if s := e.suggestPlayers(q, 5); len(s) > 0 {
			sugg = s
		}
		return res, &ResolutionError{Kind: "player", Query: q, Candidates: sugg, Suggestion: "check the spelling or use search_players"}
	default:
		var names []string
		for _, i := range candidates {
			if len(names) >= 10 {
				names = append(names, fmt.Sprintf("...and %d more", len(candidates)-len(names)))
				break
			}
			names = append(names, e.DS.Players[i].Name)
		}
		return res, &ResolutionError{Kind: "player", Query: q, Candidates: names, Suggestion: "multiple players match; be more specific (e.g. include the club)"}
	}
}

// attachClubInfo links a player to the match-data side of the graph
// (cross-file queries: player + matches).
func (e *Engine) attachClubInfo(res *PlayerDetailResult) {
	if res.Player.ClubKey == "" {
		return
	}
	if _, ok := e.DS.Teams[res.Player.ClubKey]; ok {
		res.ClubInMatches = true
		res.ClubMatches = len(e.G.MatchesOf(res.Player.ClubKey))
	}
	res.ClubPlayers = len(e.G.PlayersOfClub(res.Player.ClubKey))
}

func isAllDigits(s string) bool {
	if s == "" {
		return false
	}
	for _, r := range s {
		if r < '0' || r > '9' {
			return false
		}
	}
	return true
}
