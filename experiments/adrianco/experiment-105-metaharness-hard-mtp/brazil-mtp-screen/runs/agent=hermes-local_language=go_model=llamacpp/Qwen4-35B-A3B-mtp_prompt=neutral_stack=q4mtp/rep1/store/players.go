package store

import (
	"errors"
	"fmt"
	"sort"
	"strings"
)

// positionGroups maps a group name onto FIFA position codes.
var positionGroups = map[string][]string{
	"forward":    {"ST", "LW", "RW", "CF", "LF", "RF"},
	"midfielder": {"CM", "CDM", "CAM", "LM", "RM", "LCM", "RCM", "LAM", "RAM"},
	"defender":   {"CB", "LB", "RB", "LCB", "RCB", "LWB", "RWB"},
	"goalkeeper": {"GK"},
}

// PositionsForGroup resolves a group name ("forwards", "goalkeeper", ...)
// to its position codes. It returns false for unknown groups.
func PositionsForGroup(group string) ([]string, bool) {
	g := strings.ToLower(strings.TrimSpace(group))
	g = strings.TrimSuffix(g, "s")
	if g == "goalie" {
		g = "goalkeeper"
	}
	if g == "attacker" || g == "attackers" {
		g = "forward"
	}
	pos, ok := positionGroups[g]
	return pos, ok
}

func positionInGroup(position, group string) bool {
	pos, ok := PositionsForGroup(group)
	if !ok {
		return true // unknown group: no filtering
	}
	p := strings.ToUpper(strings.TrimSpace(position))
	for _, candidate := range pos {
		if p == candidate {
			return true
		}
	}
	return false
}

// playerMatchesFold reports whether a player satisfies a folded
// substring/equality filter value.
func playerMatchesFold(value, query string) bool {
	if query == "" {
		return true
	}
	v := foldLower(value)
	q := foldLower(query)
	return strings.Contains(v, q)
}

// SearchPlayers returns players satisfying the filter, sorted (default:
// overall rating descending) and limited, plus the total match count.
func (s *Store) SearchPlayers(f PlayerFilter) ([]Player, int) {
	out := make([]Player, 0, 64)
	for _, p := range s.Players {
		if !playerMatchesFold(p.Name, f.Name) {
			continue
		}
		if f.Nationality != "" {
			nat := foldLower(p.Nationality)
			q := foldLower(f.Nationality)
			// "Brazilian" should match nationality "Brazil" and vice versa.
			if nat != q && !strings.Contains(nat, q) && !strings.Contains(q, nat) {
				continue
			}
		}
		if !playerMatchesFold(p.Club, f.Club) {
			continue
		}
		if f.Position != "" && strings.ToUpper(foldLower(p.Position)) != strings.ToUpper(foldLower(f.Position)) {
			continue
		}
		if f.PositionGroup != "" && !positionInGroup(p.Position, f.PositionGroup) {
			continue
		}
		if f.MinOverall > 0 && p.Overall < f.MinOverall {
			continue
		}
		out = append(out, p)
	}

	total := len(out)
	sortKey := strings.ToLower(strings.TrimSpace(f.Sort))
	switch sortKey {
	case "", "overall":
		sort.SliceStable(out, func(i, j int) bool { return out[i].Overall > out[j].Overall })
	case "potential":
		sort.SliceStable(out, func(i, j int) bool { return out[i].Potential > out[j].Potential })
	case "age":
		sort.SliceStable(out, func(i, j int) bool {
			if out[i].Age != out[j].Age {
				return out[i].Age < out[j].Age
			}
			return out[i].Overall > out[j].Overall
		})
	case "name":
		sort.SliceStable(out, func(i, j int) bool {
			return foldLower(out[i].Name) < foldLower(out[j].Name)
		})
	default:
		sort.SliceStable(out, func(i, j int) bool { return out[i].Overall > out[j].Overall })
	}

	limit := limitOrDefault(f.Limit, 20, 500)
	if len(out) > limit {
		out = out[:limit]
	}
	return out, total
}

// ClubPlayersSummary aggregates the FIFA players whose club name contains
// the query (case- and accent-insensitive substring, per the spec's
// "Club containing ..." behaviour). Because the FIFA dataset is mostly
// European, similarly named foreign clubs can match (e.g. "Santos" also
// matches "Santos Laguna"); the matched club names are reported so the
// caller can judge.
func (s *Store) ClubPlayersSummary(club string) (map[string]any, error) {
	if strings.TrimSpace(club) == "" {
		return nil, errors.New("club is required")
	}
	q := foldLower(club)
	type clubAcc struct {
		count   int
		players []Player
	}
	byClub := map[string]*clubAcc{}
	var order []string

	var (
		total, brazilian int
		ovrSum, potSum   int
		groups           = map[string]int{"forward": 0, "midfielder": 0, "defender": 0, "goalkeeper": 0}
	)

	for _, p := range s.Players {
		c := foldLower(p.Club)
		if !strings.Contains(c, q) {
			continue
		}
		a, ok := byClub[p.Club]
		if !ok {
			a = &clubAcc{}
			byClub[p.Club] = a
			order = append(order, p.Club)
		}
		a.count++
		a.players = append(a.players, p)

		total++
		ovrSum += p.Overall
		potSum += p.Potential
		if foldLower(p.Nationality) == "brazil" {
			brazilian++
		}
		for g := range groups {
			if positionInGroup(p.Position, g) {
				groups[g]++
				break
			}
		}
	}

	clubNames := make([]map[string]any, 0, len(order))
	var top []Player
	for _, name := range order {
		a := byClub[name]
		clubNames = append(clubNames, map[string]any{"club": name, "players": a.count})
		for _, p := range a.players {
			top = append(top, p)
		}
	}
	sort.SliceStable(top, func(i, j int) bool { return top[i].Overall > top[j].Overall })
	if len(top) > 10 {
		top = top[:10]
	}
	sort.SliceStable(clubNames, func(i, j int) bool {
		return clubNames[i]["players"].(int) > clubNames[j]["players"].(int)
	})

	result := map[string]any{
		"query_club":        club,
		"club_names":        clubNames,
		"total_players":     total,
		"brazilian_players": brazilian,
		"position_groups":   groups,
		"top_players":       top,
	}
	if total == 0 {
		result["note"] = fmt.Sprintf(
			"No players found whose club contains %q. The FIFA dataset (FIFA 19) covers mostly "+
				"European clubs plus a few Brazilian ones (e.g. Fluminense, Santos, Grêmio, Cruzeiro, "+
				"Internacional, Botafogo, Bahia, Atlético Paranaense, Ceará, Sport Club do Recife); "+
				"clubs such as Flamengo and Palmeiras are not included.", club)
	} else if total > 0 {
		result["average_overall"] = round1(float64(ovrSum) / float64(total))
		result["average_potential"] = round1(float64(potSum) / float64(total))
	}
	return result, nil
}

// TeamOverview builds a cross-file view of one club: its match record
// (all competitions, per-competition and recent fixtures) combined with
// any FIFA players whose club matches the name.
func (s *Store) TeamOverview(team string, season int) (map[string]any, error) {
	ref := NormalizeTeam(team)
	if ref.Base == "" {
		return nil, errors.New("team is required")
	}
	display := s.DisplayName(ref)

	stats, err := s.TeamStats(TeamStatsQuery{Team: team})
	if err != nil {
		return nil, err
	}
	competitions := make([]map[string]any, 0, len(stats.ByCompetition))
	for comp, rec := range stats.ByCompetition {
		competitions = append(competitions, map[string]any{
			"competition": comp,
			"record":      rec,
		})
	}
	sort.SliceStable(competitions, func(i, j int) bool {
		return competitions[i]["competition"].(string) < competitions[j]["competition"].(string)
	})

	var seasonInfo any
	if season > 0 {
		sr, err := s.TeamStats(TeamStatsQuery{Team: team, Season: season})
		if err != nil {
			return nil, err
		}
		seasonInfo = sr.Record
	}

	recentMatches, _ := s.SearchMatches(MatchFilter{Team: team, Limit: 5})

	// FIFA club lookup uses the normalized base key (without any state
	// suffix) so "Flamengo-RJ" still finds a club named "Flamengo".
	fifa, err := s.ClubPlayersSummary(ref.Base)
	if err != nil {
		return nil, err
	}

	return map[string]any{
		"team": map[string]any{
			"query":     team,
			"display":   display,
			"key":       ref.Base,
			"qualifier": ref.Qual,
		},
		"record_all_competitions": stats.Record,
		"record_by_competition":   stats.ByCompetition,
		"record_by_season":        stats.BySeason,
		"skipped_no_score":        stats.SkippedNoScore,
		"record_season":           seasonInfo,
		"competitions":            competitions,
		"recent_matches":          recentMatches,
		"fifa_players":            fifa,
		"note": "Match data spans five overlapping datasets; FIFA player data is a separate " +
			"snapshot (FIFA 19) and may not contain the club at all.",
	}, nil
}
