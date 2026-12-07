package store

import (
	"fmt"
	"io"
	"sort"
	"strconv"
	"strings"
)

// Player is one row of the FIFA player database.
type Player struct {
	ID            int
	Name          string
	Age           int
	Nationality   string
	Overall       int
	Potential     int
	Club          string // raw FIFA club name
	ClubCanonical string // resolved canonical key ("" when unresolvable)
	Position      string // primary position code from the Position column
	BestPosition  string // highest-rated position code
	PositionGroup string // forward / midfielder / defender / goalkeeper
	JerseyNumber  int
	Height        string
	Weight        string
	PreferredFoot string
	Value         string
	Wage          string
}

// positionRatingCols are the per-position rating columns in fifa_data.csv
// (values look like "88+2"; the leading integer is used).
var positionRatingCols = []string{
	"LS", "ST", "RS", "LW", "LF", "CF", "RF", "RW",
	"LAM", "CAM", "RAM", "LM", "LCM", "CM", "RCM", "RM",
	"LWB", "LDM", "CDM", "RDM", "RWB",
	"LB", "LCB", "CB", "RCB", "RB",
}

var forwardPositions = map[string]bool{
	"ST": true, "LS": true, "RS": true, "LW": true, "LF": true,
	"CF": true, "RF": true, "RW": true,
}
var midfielderPositions = map[string]bool{
	"CAM": true, "CM": true, "CDM": true, "LDM": true, "RDM": true,
	"LM": true, "RM": true, "LWB": true, "RWB": true, "LAM": true, "RAM": true,
}
var defenderPositions = map[string]bool{
	"LB": true, "RB": true, "LCB": true, "CB": true, "RCB": true,
}

// PositionGroupFromCode maps a position code to a role group.
func PositionGroupFromCode(code string) string {
	code = strings.ToUpper(strings.TrimSpace(code))
	switch {
	case code == "GK":
		return "goalkeeper"
	case forwardPositions[code]:
		return "forward"
	case midfielderPositions[code]:
		return "midfielder"
	case defenderPositions[code]:
		return "defender"
	}
	return ""
}

// parseFlexibleRating parses "88+2" / "88" / "90" into 88/88/90; failures
// return 0.
func parseFlexibleRating(s string) int {
	s = strings.TrimSpace(strings.TrimPrefix(s, "\ufeff"))
	if s == "" {
		return 0
	}
	plus := strings.Index(s, "+")
	if plus >= 0 {
		s = s[:plus]
	}
	n, err := strconv.Atoi(strings.TrimSpace(s))
	if err != nil {
		return 0
	}
	return n
}

// parsePlayers reads fifa_data.csv (18k+ players). Club names are resolved
// with the same NameResolver used for match data so that cross-file queries
// ("players at Atlético-MG", "forwards from Santos") work.
func parsePlayers(path string, resolver *NameResolver) ([]Player, error) {
	c, err := openCSVFile(path)
	if err != nil {
		return nil, err
	}
	defer c.Close()

	iID := c.col("ID")
	iName := c.col("Name")
	iAge := c.col("Age")
	iNat := c.col("Nationality")
	iOverall := c.col("Overall")
	iPotential := c.col("Potential")
	iClub := c.col("Club")
	iPos := c.col("Position")
	iJersey := c.col("Jersey Number")
	iHeight := c.col("Height")
	iWeight := c.col("Weight")
	iFoot := c.col("Preferred Foot")
	iValue := c.col("Value")
	iWage := c.col("Wage")
	posCols := make([]int, len(positionRatingCols))
	for i, name := range positionRatingCols {
		posCols[i] = c.col(name)
	}

	var out []Player
	for {
		row, err := c.r.Read()
		if err == io.EOF {
			break
		}
		if err != nil {
			return nil, fmt.Errorf("%s: %w", path, err)
		}
		name := c.get(row, iName)
		if name == "" {
			continue
		}
		id, _ := parseFlexibleInt(c.get(row, iID))
		age, _ := parseFlexibleInt(c.get(row, iAge))
		overall, _ := parseFlexibleInt(c.get(row, iOverall))
		potential, _ := parseFlexibleInt(c.get(row, iPotential))
		jersey, _ := parseFlexibleInt(c.get(row, iJersey))
		club := c.get(row, iClub)
		position := strings.ToUpper(c.get(row, iPos))

		// Best position: highest-rated position column; GK when the primary
		// position is GK (GK ratings live in separate columns).
		best, bestRating := "", -1
		for i, col := range posCols {
			if col < 0 {
				continue
			}
			rating := parseFlexibleRating(c.get(row, col))
			if rating > bestRating {
				best, bestRating = positionRatingCols[i], rating
			}
		}
		if position == "GK" {
			best = "GK"
		}

		p := Player{
			ID:            id,
			Name:          name,
			Age:           age,
			Nationality:   c.get(row, iNat),
			Overall:       overall,
			Potential:     potential,
			Club:          club,
			Position:      position,
			BestPosition:  best,
			PositionGroup: PositionGroupFromCode(position),
			JerseyNumber:  jersey,
			Height:        c.get(row, iHeight),
			Weight:        c.get(row, iWeight),
			PreferredFoot: c.get(row, iFoot),
			Value:         c.get(row, iValue),
			Wage:          c.get(row, iWage),
		}
		if p.PositionGroup == "" && best != "" && best != "GK" {
			p.PositionGroup = PositionGroupFromCode(best)
		}
		if club != "" && resolver != nil {
			p.ClubCanonical = resolver.Canonical(club)
		}
		out = append(out, p)
	}
	return out, nil
}

// PlayerFilter narrows a player search.
type PlayerFilter struct {
	Name        string // substring, case-insensitive
	Nationality string // exact (case-insensitive); "brazilian" maps to "Brazil"
	Club        string // raw or canonical club name
	Position    string // position code or role group (forward, midfielder, ...)
	MinOverall  int
	SortBy      string // overall (default) | potential | name | age | club
	Limit       int
}

// SearchPlayers applies a filter and returns the matching players plus the
// total number of matches (before limit).
func (s *Store) SearchPlayers(f PlayerFilter) ([]Player, int, error) {
	nat := strings.TrimSpace(f.Nationality)
	if strings.EqualFold(nat, "brazilian") {
		nat = "Brazil"
	}
	clubCanon := ""
	if club := strings.TrimSpace(f.Club); club != "" && s.resolver != nil {
		clubCanon = s.resolver.Canonical(club)
	}
	pos := strings.ToUpper(strings.TrimSpace(f.Position))
	posGroup := ""
	if g := PositionGroupFromCode(pos); g != "" {
		posGroup = g
	} else {
		switch strings.ToLower(pos) {
		case "forward", "forwards", "attacker", "attackers", "striker", "strikers", "winger":
			posGroup = "forward"
		case "midfielder", "midfielders", "midfield":
			posGroup = "midfielder"
		case "defender", "defenders", "defence", "defense", "back":
			posGroup = "defender"
		case "goalkeeper", "goalkeepers", "keeper", "gk":
			posGroup = "goalkeeper"
		}
	}
	nameQ := strings.ToLower(strings.TrimSpace(f.Name))

	matches := func(p *Player) bool {
		if nameQ != "" && !strings.Contains(strings.ToLower(p.Name), nameQ) {
			return false
		}
		if nat != "" && !strings.EqualFold(p.Nationality, nat) {
			return false
		}
		if clubCanon != "" && p.ClubCanonical != clubCanon {
			return false
		}
		if pos != "" {
			if posGroup != "" {
				if p.PositionGroup != posGroup {
					return false
				}
			} else if !strings.EqualFold(p.Position, pos) && !strings.EqualFold(p.BestPosition, pos) {
				return false
			}
		}
		if f.MinOverall > 0 && p.Overall < f.MinOverall {
			return false
		}
		return true
	}

	var result []*Player
	for i := range s.players {
		if matches(&s.players[i]) {
			result = append(result, &s.players[i])
		}
	}
	total := len(result)

	sortBy := strings.ToLower(strings.TrimSpace(f.SortBy))
	switch sortBy {
	case "", "overall":
		sort.SliceStable(result, func(i, j int) bool {
			if result[i].Overall != result[j].Overall {
				return result[i].Overall > result[j].Overall
			}
			return result[i].Name < result[j].Name
		})
	case "potential":
		sort.SliceStable(result, func(i, j int) bool {
			if result[i].Potential != result[j].Potential {
				return result[i].Potential > result[j].Potential
			}
			return result[i].Name < result[j].Name
		})
	case "name":
		sort.SliceStable(result, func(i, j int) bool { return result[i].Name < result[j].Name })
	case "age":
		sort.SliceStable(result, func(i, j int) bool {
			if result[i].Age != result[j].Age {
				return result[i].Age < result[j].Age
			}
			return result[i].Name < result[j].Name
		})
	case "club":
		sort.SliceStable(result, func(i, j int) bool {
			if result[i].Club != result[j].Club {
				return result[i].Club < result[j].Club
			}
			return result[i].Name < result[j].Name
		})
	default:
		return nil, 0, fmt.Errorf("unknown sort_by %q (use overall, potential, name, age or club)", f.SortBy)
	}

	// Exact name matches first when searching by name.
	if nameQ != "" && len(result) > 1 {
		sort.SliceStable(result, func(i, j int) bool {
			ei := strings.EqualFold(result[i].Name, strings.TrimSpace(f.Name))
			ej := strings.EqualFold(result[j].Name, strings.TrimSpace(f.Name))
			return ei && !ej
		})
	}

	limit := f.Limit
	if limit <= 0 {
		limit = 15
	}
	if limit > 200 {
		limit = 200
	}
	if len(result) > limit {
		result = result[:limit]
	}
	out := make([]Player, len(result))
	for i, p := range result {
		out[i] = *p
	}
	return out, total, nil
}
