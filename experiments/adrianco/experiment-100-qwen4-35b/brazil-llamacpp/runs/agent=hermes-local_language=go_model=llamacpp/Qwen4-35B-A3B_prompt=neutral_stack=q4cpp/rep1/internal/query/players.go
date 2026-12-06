package query

import (
	"sort"
	"strings"

	"brazilian-soccer-mcp/internal/model"
	"brazilian-soccer-mcp/internal/normalize"
)

// PlayerFilter selects players. Zero/empty fields are ignored. Position
// accepts FIFA position codes ("ST", "GK") or English/Portuguese group
// names ("forward", "goalkeeper", "defender", "midfielder", "atacante").
type PlayerFilter struct {
	Name         string
	Nationality  string
	Club         string
	Position     string
	MinOverall   int
	MinPotential int
	SortBy       string // "overall" (default), "potential", "name", "age"
	Limit        int
}

// positionGroups maps friendly position names to FIFA position codes.
var positionGroups = map[string][]string{
	"goalkeeper": {"GK"},
	"gk":         {"GK"},
	"goleiro":    {"GK"},
	"defender":   {"LB", "RB", "CB", "LCB", "RCB", "LWB", "RWB"},
	"defesa":     {"LB", "RB", "CB", "LCB", "RCB", "LWB", "RWB"},
	"back":       {"LB", "RB", "CB", "LCB", "RCB", "LWB", "RWB"},
	"midfielder": {"CM", "CDM", "CAM", "LCM", "RCM", "LM", "RM", "LAM", "RAM", "LDM", "RDM"},
	"midfield":   {"CM", "CDM", "CAM", "LCM", "RCM", "LM", "RM", "LAM", "RAM", "LDM", "RDM"},
	"meio-campo": {"CM", "CDM", "CAM", "LCM", "RCM", "LM", "RM", "LAM", "RAM", "LDM", "RDM"},
	"forward":    {"ST", "LS", "RS", "LW", "RW", "CF", "LF", "RF"},
	"atacante":   {"ST", "LS", "RS", "LW", "RW", "CF", "LF", "RF"},
	"striker":    {"ST", "CF", "LS", "RS"},
	"winger":     {"LW", "RW"},
	"ponta":      {"LW", "RW"},
}

func positionMatches(filter, playerPosition string) bool {
	f := strings.TrimSpace(normalize.Lower(filter))
	if f == "" {
		return true
	}
	if codes, ok := positionGroups[f]; ok {
		for _, code := range codes {
			if strings.EqualFold(playerPosition, code) {
				return true
			}
		}
		return false
	}
	return strings.Contains(normalize.Lower(playerPosition), f)
}

// SearchPlayers returns players matching the filter. Default sort is
// overall rating descending; default limit is 20 when Limit <= 0.
func (q *Querier) SearchPlayers(f PlayerFilter) []model.Player {
	nameQ := normalize.Lower(f.Name)
	natQ := normalize.Lower(f.Nationality)

	out := make([]model.Player, 0, 64)
	for _, p := range q.Players {
		if nameQ != "" && !strings.Contains(normalize.Lower(p.Name), nameQ) {
			continue
		}
		if natQ != "" {
			n := normalize.Lower(p.Nationality)
			if n != natQ && !strings.Contains(n, natQ) {
				continue
			}
		}
		if f.Club != "" && !normalize.TeamMatches(f.Club, p.Club) {
			continue
		}
		if !positionMatches(f.Position, p.Position) {
			continue
		}
		if f.MinOverall > 0 && p.Overall < f.MinOverall {
			continue
		}
		if f.MinPotential > 0 && p.Potential < f.MinPotential {
			continue
		}
		out = append(out, p)
	}

	switch strings.ToLower(f.SortBy) {
	case "name":
		sort.SliceStable(out, func(i, j int) bool {
			return strings.ToLower(out[i].Name) < strings.ToLower(out[j].Name)
		})
	case "age":
		sort.SliceStable(out, func(i, j int) bool {
			if out[i].Age != out[j].Age {
				return out[i].Age < out[j].Age
			}
			return strings.ToLower(out[i].Name) < strings.ToLower(out[j].Name)
		})
	case "potential":
		sort.SliceStable(out, func(i, j int) bool {
			if out[i].Potential != out[j].Potential {
				return out[i].Potential > out[j].Potential
			}
			return strings.ToLower(out[i].Name) < strings.ToLower(out[j].Name)
		})
	default: // overall
		sort.SliceStable(out, func(i, j int) bool {
			if out[i].Overall != out[j].Overall {
				return out[i].Overall > out[j].Overall
			}
			return strings.ToLower(out[i].Name) < strings.ToLower(out[j].Name)
		})
	}

	limit := f.Limit
	if limit <= 0 {
		limit = 20
	}
	if len(out) > limit {
		out = out[:limit]
	}
	return out
}

// GetPlayer returns the best matches (up to 5, by overall rating) for a
// player name query.
func (q *Querier) GetPlayer(name string) []model.Player {
	return q.SearchPlayers(PlayerFilter{Name: name, Limit: 5})
}
