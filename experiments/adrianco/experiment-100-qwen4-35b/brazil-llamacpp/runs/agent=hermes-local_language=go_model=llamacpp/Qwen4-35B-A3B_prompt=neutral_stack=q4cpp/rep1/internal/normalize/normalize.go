// Package normalize provides text-normalization helpers used to make team,
// club and competition names from the heterogeneous Kaggle datasets
// comparable. It handles:
//
//   - accented Brazilian Portuguese text ("São Paulo" -> "sao paulo")
//   - case differences
//   - state suffixes ("Palmeiras-SP", "América - MG")
//   - parenthetical markers ("Nacional (URU)", "América FC (Minas Gerais)")
//
// TeamMatches implements lenient "does this query refer to this team"
// matching with state-aware semantics: a query without a state suffix
// ("Palmeiras") matches any variant, a query with one ("Atletico-MG")
// matches only that club and never its namesake in another state
// ("Atletico-PR").
package normalize

import (
	"strings"
	"unicode"
)

var accentMap = map[rune]rune{
	'á': 'a', 'à': 'a', 'ã': 'a', 'â': 'a', 'ä': 'a',
	'é': 'e', 'è': 'e', 'ê': 'e', 'ë': 'e',
	'í': 'i', 'ì': 'i', 'î': 'i', 'ï': 'i',
	'ó': 'o', 'ò': 'o', 'õ': 'o', 'ô': 'o', 'ö': 'o',
	'ú': 'u', 'ù': 'u', 'û': 'u', 'ü': 'u',
	'ç': 'c', 'ñ': 'n',
}

// StripAccents replaces accented Latin-1 characters with their base forms.
func StripAccents(s string) string {
	var b strings.Builder
	b.Grow(len(s))
	for _, r := range s {
		if rep, ok := accentMap[r]; ok {
			b.WriteRune(rep)
			continue
		}
		b.WriteRune(r)
	}
	return b.String()
}

// Lower lower-cases and de-accents a string. It is the canonical form used
// for all comparisons in this project.
func Lower(s string) string {
	return strings.ToLower(StripAccents(s))
}

// stateCodes contains Brazilian state abbreviations plus the country
// markers seen as suffixes in the datasets (Libertadores includes clubs
// from across South America).
var stateCodes = map[string]bool{
	"ac": true, "al": true, "ap": true, "am": true, "ba": true, "ce": true,
	"df": true, "es": true, "go": true, "ma": true, "mt": true, "ms": true,
	"mg": true, "pa": true, "pb": true, "pr": true, "pe": true, "pi": true,
	"rj": true, "rn": true, "rs": true, "ro": true, "rr": true, "sc": true,
	"sp": true, "se": true, "to": true,
	// non-Brazilian markers
	"equ": true, "uru": true, "arg": true, "chi": true, "col": true,
	"per": true, "ven": true, "ecu": true, "bol": true, "par": true,
	"uy": true, "mex": true,
}

// tokens splits a name into canonical word tokens: lower-case,
// de-accented, parenthetical markers turned into spaces (their content is
// kept), and everything that is not a letter treated as a separator.
//
//	"Palmeiras-SP"                    -> ["palmeiras", "sp"]
//	"São Paulo FC"                    -> ["sao", "paulo", "fc"]
//	"Nacional (URU)"                  -> ["nacional", "uru"]
//	"América FC (Minas Gerais)"       -> ["america", "fc", "minas", "gerais"]
func tokens(s string) []string {
	s = strings.ToLower(StripAccents(s))
	s = strings.Map(func(r rune) rune {
		if r == '(' || r == ')' {
			return ' '
		}
		return r
	}, s)
	return strings.FieldsFunc(s, func(r rune) bool { return !unicode.IsLetter(r) })
}

// NormalizeTeamKey converts a raw team name into its canonical grouping
// key: all word tokens joined by single spaces. State suffixes are kept so
// that distinct clubs sharing a base name ("Atletico-MG" vs "Atletico-PR")
// never collide; accent and spelling variants of the same club converge.
func NormalizeTeamKey(s string) string {
	return strings.Join(tokens(s), " ")
}

// splitState separates a trailing state/country code from the base name
// tokens, e.g. ["atletico", "mg"] -> (["atletico"], "mg").
func splitState(toks []string) (base []string, state string) {
	if len(toks) > 1 {
		last := toks[len(toks)-1]
		if len(last) <= 3 && stateCodes[last] {
			return toks[:len(toks)-1], last
		}
	}
	return toks, ""
}

func subset(sub, super []string) bool {
	set := make(map[string]bool, len(super))
	for _, w := range super {
		set[w] = true
	}
	for _, w := range sub {
		if !set[w] {
			return false
		}
	}
	return true
}

// TeamMatches reports whether query plausibly refers to teamName. Rules:
//
//   - if both sides carry a state/country code, they must be equal
//     ("Atletico-MG" does not match "Atletico-PR");
//   - otherwise the base words of either side may be a subset of the other,
//     so "Palmeiras" matches "Palmeiras-SP", "Corinthians" matches
//     "Sport Club Corinthians Paulista" and "sao paulo" matches "São Paulo".
func TeamMatches(query, teamName string) bool {
	qt := tokens(query)
	tt := tokens(teamName)
	if len(qt) == 0 || len(tt) == 0 {
		return len(qt) == len(tt)
	}
	qBase, qState := splitState(qt)
	tBase, tState := splitState(tt)
	if qState != "" && tState != "" && qState != tState {
		return false
	}
	return subset(qBase, tBase) || subset(tBase, qBase)
}

// CompetitionMatches reports whether a competition name matches a query
// loosely: "brasileirao" matches both "Brasileirão" and
// "Brasileirão (2003-2019)", "libertadores" matches "Copa Libertadores".
func CompetitionMatches(have, want string) bool {
	h := Lower(have)
	w := Lower(want)
	if h == "" || w == "" {
		return w == ""
	}
	return strings.Contains(h, w) || strings.Contains(w, h)
}
