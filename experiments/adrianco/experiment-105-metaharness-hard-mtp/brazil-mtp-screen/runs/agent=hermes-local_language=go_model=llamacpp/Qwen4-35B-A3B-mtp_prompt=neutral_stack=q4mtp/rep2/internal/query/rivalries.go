package query

import (
	"strings"

	"brazilian-soccer-mcp/internal/textutil"
)

// Rivalry is a traditional Brazilian club rivalry (derby).
type Rivalry struct {
	ID           string `json:"id"`
	Name         string `json:"name"`
	Description  string `json:"description"`
	TeamA        string `json:"team_a"` // canonical base key
	TeamB        string `json:"team_b"` // canonical base key
	TeamADisplay string `json:"team_a_display,omitempty"`
	TeamBDisplay string `json:"team_b_display,omitempty"`
	Matches      int    `json:"matches,omitempty"` // populated by ListRivalries
}

// Rivalries lists the well-documented traditional derbies between clubs
// present in the datasets.
var Rivalries = []Rivalry{
	{ID: "fla-flu", Name: "Fla-Flu", Description: "Clássico Fla-Flu, Rio de Janeiro (Flamengo x Fluminense)", TeamA: "flamengo", TeamB: "fluminense"},
	{ID: "milhoes", Name: "Clássico dos Milhões", Description: "Rio de Janeiro derby (Flamengo x Vasco)", TeamA: "flamengo", TeamB: "vasco"},
	{ID: "vovo", Name: "Clássico Vovô", Description: "Rio de Janeiro derby (Botafogo x Flamengo)", TeamA: "botafogo", TeamB: "flamengo"},
	{ID: "multidoes", Name: "Clássico das Multidões", Description: "Rio de Janeiro derby (Botafogo x Fluminense)", TeamA: "botafogo", TeamB: "fluminense"},
	{ID: "choque-rei", Name: "Choque-Rei", Description: "São Paulo derby (São Paulo x Corinthians)", TeamA: "sao paulo", TeamB: "corinthians"},
	{ID: "majestoso", Name: "Majestoso", Description: "São Paulo derby (Palmeiras x São Paulo)", TeamA: "palmeiras", TeamB: "sao paulo"},
	{ID: "grenal", Name: "Grenal", Description: "Rio Grande do Sul derby (Grêmio x Internacional)", TeamA: "gremio", TeamB: "internacional"},
	{ID: "classico-mineiro", Name: "Clássico Mineiro", Description: "Minas Gerais derby (Cruzeiro x Atlético Mineiro)", TeamA: "cruzeiro", TeamB: "atletico mineiro"},
	{ID: "ba-vi", Name: "Ba-Va", Description: "Bahia x Vitória", TeamA: "bahia", TeamB: "vitoria"},
}

// rivalryFor returns the derby name when a match pairs two rivals.
func (e *Engine) rivalryFor(homeBase, awayBase string) string {
	for _, r := range Rivalries {
		if (homeBase == r.TeamA && awayBase == r.TeamB) || (homeBase == r.TeamB && awayBase == r.TeamA) {
			return r.Name
		}
	}
	return ""
}

// ResolveRivalry finds a rivalry by ID or name ("fla-flu", "Fla-Flu",
// "clássico dos milhões", "grenal"...).
func (e *Engine) ResolveRivalry(q string) (Rivalry, bool) {
	q = strings.TrimSpace(q)
	if q == "" {
		return Rivalry{}, false
	}
	norm := normalizeRivalryQuery(q)
	for _, r := range Rivalries {
		if normalizeRivalryQuery(r.ID) == norm || normalizeRivalryQuery(r.Name) == norm {
			return r, true
		}
		// allow substring hits like "flu" only when unambiguous
	}
	// second pass: substring on name/id
	var hits []Rivalry
	for _, r := range Rivalries {
		if strings.Contains(normalizeRivalryQuery(r.Name), norm) || strings.Contains(normalizeRivalryQuery(r.ID), norm) {
			hits = append(hits, r)
		}
	}
	if len(hits) == 1 {
		return hits[0], true
	}
	return Rivalry{}, false
}

func normalizeRivalryQuery(s string) string {
	s = textutil.FoldAccents(strings.TrimSpace(s))
	var b strings.Builder
	for _, r := range s {
		switch {
		case r >= 'a' && r <= 'z', r >= '0' && r <= '9':
			b.WriteRune(r)
		default:
			b.WriteRune('-')
		}
	}
	return strings.Trim(b.String(), "-")
}
