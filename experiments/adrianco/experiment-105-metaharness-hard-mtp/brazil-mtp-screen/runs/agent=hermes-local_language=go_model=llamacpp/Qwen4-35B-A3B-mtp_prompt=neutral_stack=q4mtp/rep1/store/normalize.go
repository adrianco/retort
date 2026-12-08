// Package store loads the Brazilian soccer Kaggle datasets and exposes
// query operations (match search, team statistics, head-to-head records,
// standings, player search) on top of the normalized in-memory model.
//
// Team names across the five match datasets use inconsistent conventions
// ("Palmeiras-SP", "Palmeiras - SP", "Palmeiras", "Sport Club Corinthians
// Paulista", "São Paulo" vs "Sao Paulo"). NormalizeTeam folds all of these
// onto a canonical (Base, Qualifier) reference so queries match consistently.
package store

import (
	"regexp"
	"strconv"
	"strings"
	"time"
	"unicode"
)

// TeamRef is a normalized reference to a club.
//
// Base is the accent-folded, lowercased club key without state/country
// qualifiers or generic club-type words ("palmeiras", "corinthians",
// "atletico"). Qualifier is the Brazilian state or country code when the
// source name carried one ("SP", "RJ", "URU"); it is empty when the name
// had no qualifier. The qualifier disambiguates clubs that share a base
// name (Flamengo-RJ vs Flamengo-PI, Botafogo-RJ vs Botafogo-PB) while
// still allowing unqualified queries to match qualified records.
type TeamRef struct {
	Base string `json:"base"`
	Qual string `json:"qual,omitempty"`
}

// String renders the reference in a human readable form.
func (r TeamRef) String() string {
	if r.Qual == "" {
		return r.Base
	}
	return r.Base + "-" + r.Qual
}

// Matches reports whether a stored record ref r satisfies a query ref q.
//
// Rules (documented behaviour of every team filter in the store):
//   - bases must be equal;
//   - an unqualified query matches any qualifier (and vice versa), because
//     most sources drop the state suffix;
//   - two different non-empty qualifiers never match (Flamengo-RJ !=
//     Flamengo-PI).
func (q TeamRef) Matches(r TeamRef) bool {
	if q.Base != r.Base {
		return false
	}
	if q.Qual == "" || r.Qual == "" {
		return true
	}
	return q.Qual == r.Qual
}

// accentFolds maps accented runes to their plain lowercase equivalents.
// A hand-rolled table keeps the package free of external dependencies
// (golang.org/x/text/unicode/norm is not in the standard library).
var accentFolds = map[rune]rune{
	'à': 'a', 'á': 'a', 'â': 'a', 'ã': 'a', 'ä': 'a', 'å': 'a', 'ā': 'a', 'ă': 'a', 'ǎ': 'a',
	'ç': 'c', 'ć': 'c', 'č': 'c',
	'è': 'e', 'é': 'e', 'ê': 'e', 'ë': 'e', 'ĕ': 'e', 'ě': 'e', 'ē': 'e',
	'ì': 'i', 'í': 'i', 'î': 'i', 'ï': 'i', 'ĭ': 'i', 'ǐ': 'i',
	'ñ': 'n', 'ň': 'n',
	'ò': 'o', 'ó': 'o', 'ô': 'o', 'õ': 'o', 'ö': 'o', 'ø': 'o', 'ō': 'o', 'ŏ': 'o', 'ǒ': 'o',
	'ù': 'u', 'ú': 'u', 'û': 'u', 'ü': 'u', 'ū': 'u', 'ŭ': 'u', 'ǔ': 'u',
	'ý': 'y', 'ÿ': 'y',
	'À': 'a', 'Á': 'a', 'Â': 'a', 'Ã': 'a', 'Ä': 'a', 'Å': 'a', 'Ā': 'a', 'Ă': 'a', 'Ǎ': 'a',
	'Ç': 'c', 'Ć': 'c', 'Č': 'c',
	'È': 'e', 'É': 'e', 'Ê': 'e', 'Ë': 'e', 'Ĕ': 'e', 'Ě': 'e', 'Ē': 'e',
	'Ì': 'i', 'Í': 'i', 'Î': 'i', 'Ï': 'i', 'Ĭ': 'i', 'Ǐ': 'i',
	'Ñ': 'n', 'Ň': 'n',
	'Ò': 'o', 'Ó': 'o', 'Ô': 'o', 'Õ': 'o', 'Ö': 'o', 'Ø': 'o', 'Ō': 'o', 'Ŏ': 'o', 'Ǒ': 'o',
	'Ù': 'u', 'Ú': 'u', 'Û': 'u', 'Ü': 'u', 'Ū': 'u', 'Ŭ': 'u', 'Ǔ': 'u',
	'Ý': 'y',
}

// FoldAccents lowercases s and folds diacritics to plain ASCII letters.
// It is used for team keys, player name/club/nationality search and
// competition matching, so "São Paulo", "Sao Paulo" and "SÃO PAULO"
// compare equal.
func FoldAccents(s string) string {
	s = strings.ReplaceAll(s, "ß", "ss")
	var b strings.Builder
	b.Grow(len(s))
	for _, r := range s {
		if f, ok := accentFolds[r]; ok {
			b.WriteRune(f)
			continue
		}
		b.WriteRune(unicode.ToLower(r))
	}
	return b.String()
}

// foldLower is FoldAccents trimmed of surrounding whitespace; convenient
// for comparison of user-supplied filter values.
func foldLower(s string) string {
	return strings.TrimSpace(FoldAccents(s))
}

// Brazilian state abbreviations plus POA (Porto Alegre, used by one source
// as a location suffix). Values are normalized to upper case.
var stateQualifiers = map[string]bool{
	"AC": true, "AL": true, "AP": true, "AM": true, "BA": true, "CE": true,
	"DF": true, "ES": true, "GO": true, "MA": true, "MG": true, "MT": true,
	"MS": true, "PA": true, "PB": true, "PE": true, "PI": true, "PR": true,
	"RJ": true, "RN": true, "RS": true, "RO": true, "RR": true, "SC": true,
	"SE": true, "SP": true, "TO": true, "POA": true,
}

// Country abbreviations used by the Libertadores dataset for non-Brazilian
// clubs (Nacional (URU), Guaraní-PAR, Universitario (PER), ...).
var countryQualifiers = map[string]bool{
	"URU": true, "PER": true, "VEN": true, "EQU": true, "PAR": true,
	"BOL": true, "CHI": true,
}

// genericTokens are club-type words stripped from team names ("Sport Club",
// "Futebol Clube", "EC", "FC", ...). Stripping happens only when the
// remaining name is not empty, so "Sport-PE" still normalizes to "sport".
var genericTokens = map[string]bool{
	"sport": true, "sports": true, "club": true, "clube": true,
	"esportivo": true, "esportiva": true, "esportes": true, "esporte": true,
	"desportivo": true, "desportos": true,
	"futebol": true, "football": true, "regatas": true,
	"fc": true, "sc": true, "se": true, "ac": true, "ec": true,
	"ca": true, "ad": true, "ae": true, "fr": true, "ltda": true,
}

// smallWords are grammatical particles removed during normalization
// ("Vasco da Gama" -> "vasco gama" -> alias "vasco").
var smallWords = map[string]bool{
	"de": true, "da": true, "do": true, "das": true, "dos": true,
	"del": true, "la": true,
}

// teamAliases maps normalized base names onto a canonical base for clubs
// that appear under clearly different names across datasets.
var teamAliases = map[string]string{
	"vasco gama":           "vasco",
	"corinthians paulista": "corinthians",
	// Spelling normalisation only — do NOT alias "atletico mineiro",
	// "athletico paranaense" or "atletico goianiense" onto "atletico":
	// Atlético-MG, Atlético-PR and Atlético-GO are three distinct clubs
	// and merging them corrupts league tables (e.g. BR 2023 had all
	// shapes of these names in one dataset).
	"athletico paranaense":   "atletico paranaense",
	"athletico":              "atletico",
	"recife":                 "sport",
	"sfrancisco":             "sao francisco",
	"nautico capibaribe":     "nautico",
	"real noroeste capixaba": "real noroeste",
	"operario ferroviario":   "operario",
	"retro brasil":           "retro",
	"gremio novorizontino":   "novorizontino",
	"ce aimore":              "aimore",
	"ce dom bosco":           "dom bosco",
	"rio branco vn":          "rio branco",
}

var (
	reTrailingParen = regexp.MustCompile(`\(([^()]*)\)\s*$`)
	// Matches a trailing state/country token together with the separator
	// run in front of it (" - RJ", "-MG", " RJ"), so the remainder stays clean.
	reTrailingToken = regexp.MustCompile(`[\s\-–—/]+\s*([A-Za-z]{2,3})\s*$`)
	reBadChars      = regexp.MustCompile(`[^a-z0-9 ]`)
	reSpace         = regexp.MustCompile(`\s+`)
)

// cleanTeamInput trims, removes byte-order marks / zero-width characters
// and collapses internal whitespace.
func cleanTeamInput(s string) string {
	s = strings.TrimSpace(s)
	s = strings.NewReplacer(
		"\ufeff", "", "\u200b", "", "\u200c", "", "\u200d", "",
	).Replace(s)
	return strings.TrimSpace(reSpace.ReplaceAllString(s, " "))
}

// NormalizeTeam normalizes a raw club name from any dataset onto a
// TeamRef. See the package doc for the naming conventions it handles.
func NormalizeTeam(raw string) TeamRef {
	return NormalizeTeamWithState(raw, "")
}

// NormalizeTeamWithState behaves like NormalizeTeam but, when the name
// itself carries no state/country suffix, falls back to the per-row state
// column (Brasileirao_Matches.csv and novo_campeonato_brasileiro.csv both
// provide one). Invalid codes (e.g. the "BH" city code used in the
// historical dataset) are ignored.
func NormalizeTeamWithState(raw, state string) TeamRef {
	s := cleanTeamInput(raw)
	qual := ""

	// 1. Trailing " XX"/"-XX" state or country token.
	if m := reTrailingToken.FindStringSubmatch(s); m != nil {
		tok := strings.ToUpper(m[1])
		if stateQualifiers[tok] || countryQualifiers[tok] {
			qual = tok
			s = strings.TrimSpace(s[:len(s)-len(m[0])])
		}
	}

	// 2. Trailing parenthetical: a country/state code becomes the
	//    qualifier ("Nacional (URU)"), anything else is dropped
	//    ("Boavista ... (antigo Esporte Clube Barreira)").
	for {
		m := reTrailingParen.FindStringSubmatch(s)
		if m == nil {
			break
		}
		inner := strings.ToUpper(strings.TrimSpace(m[1]))
		s = strings.TrimSpace(s[:len(s)-len(m[0])])
		if inner != "" && (stateQualifiers[inner] || countryQualifiers[inner]) {
			qual = inner
			break
		}
	}

	// 3. Fold accents, lowercase, strip punctuation. Hyphens and slashes
	//    become spaces; dots are removed so initialisms merge ("A.b.c."
	//    -> "abc", "C.r.a.c." -> "crac").
	s = FoldAccents(s)
	s = strings.NewReplacer("-", " ", "/", " ", ".", "").Replace(s)
	s = reBadChars.ReplaceAllString(s, "")
	s = reSpace.ReplaceAllString(s, " ")
	s = strings.TrimSpace(s)

	// 4. Tokenize and build the base key.
	tokens := strings.Fields(s)
	base := ""
	if len(tokens) > 0 {
		allInitials := true
		for _, t := range tokens {
			if len([]rune(t)) > 1 {
				allInitials = false
				break
			}
		}
		if allInitials {
			// Pure initialism ("a b c" -> "abc").
			base = strings.Join(tokens, "")
		} else {
			kept := make([]string, 0, len(tokens))
			for _, t := range tokens {
				if genericTokens[t] || smallWords[t] {
					continue
				}
				// Drop single-letter tokens ("J. Malucelli" -> "malucelli")
				// but keep digits, which can be part of a club name
				// ("4 de Julho" -> "4 julho").
				if len([]rune(t)) == 1 && !isDigitRune(rune(t[0])) {
					continue
				}
				kept = append(kept, t)
			}
			if len(kept) == 0 {
				// Entire name was generic ("Sport"): keep the folded word.
				base = strings.ReplaceAll(s, " ", "")
			} else {
				base = strings.Join(kept, " ")
			}
		}
	}
	if alias, ok := teamAliases[base]; ok {
		base = alias
	}

	// 5. Fallback qualifier from the row's state column.
	if qual == "" && state != "" {
		tok := strings.ToUpper(strings.TrimSpace(state))
		if stateQualifiers[tok] {
			qual = tok
		}
	}

	return TeamRef{Base: base, Qual: qual}
}

// parseScore parses a goal value. The datasets contain integers, floats
// ("1.0" in BR-Football-Dataset.csv) and placeholders for matches that
// were never played or recorded ("NA", "-"). Placeholders yield nil so
// statistics can exclude them while search still returns the fixture.
func parseScore(s string) *int {
	t := strings.TrimSpace(s)
	if t == "" {
		return nil
	}
	switch strings.ToUpper(t) {
	case "NA", "N/A", "-", "?", "NULL":
		return nil
	}
	if n, err := strconv.Atoi(t); err == nil {
		return &n
	}
	if f, err := strconv.ParseFloat(t, 64); err == nil {
		n := int(f + 0.5) // round; sources only use .0 values
		return &n
	}
	return nil
}

// ParseScore is the exported form of parseScore (used by tests and tools).
func ParseScore(s string) *int { return parseScore(s) }

// parseSeason parses a season/year field; unparseable values ("NA")
// become 0, meaning "unknown season".
func parseSeason(s string) int {
	n, err := strconv.Atoi(strings.TrimSpace(s))
	if err != nil || n < 1900 || n > 2100 {
		return 0
	}
	return n
}

// dateLayouts are the formats present in the datasets:
// "2012-05-19 18:30:00", "2023-09-24", "29/03/2003" (DD/MM/YYYY).
var dateLayouts = []string{
	"2006-01-02 15:04:05",
	"2006-01-02T15:04:05",
	"2006-01-02",
	"02/01/2006",
	"2006/01/02",
}

// ParseDate normalizes a date string from any dataset to ISO "YYYY-MM-DD".
// It returns ok=false for placeholders ("NA") and unparseable values.
func ParseDate(s string) (iso string, ok bool) {
	t := strings.TrimSpace(s)
	if t == "" {
		return "", false
	}
	for _, layout := range dateLayouts {
		if tm, err := time.Parse(layout, t); err == nil {
			y := tm.Year()
			if y < 1900 || y > 2100 {
				return "", false
			}
			return tm.Format("2006-01-02"), true
		}
	}
	return "", false
}

// CompetitionMatches reports whether a match's competition label satisfies
// a user-supplied competition query. Aliases are folded: "Brasileirão",
// "Serie A" and "Campeonato Brasileiro" all match the Brasileirão labels;
// "Libertadores" matches "Copa Libertadores"; "Copa do Brasil" matches
// both the cup dataset and the BR-Football tournament of the same name.
func CompetitionMatches(matchCompetition, query string) bool {
	q := foldLower(query)
	if q == "" {
		return true
	}
	mc := foldLower(matchCompetition)
	switch {
	case strings.Contains(q, "libertadores"):
		return mc == "copa libertadores"
	case strings.Contains(q, "copa do brasil"):
		return mc == "copa do brasil"
	case strings.Contains(q, "serie b"):
		return mc == "serie b"
	case strings.Contains(q, "serie c"):
		return mc == "serie c"
	case strings.Contains(q, "serie a"),
		strings.Contains(q, "brasileirao"),
		strings.Contains(q, "brasileiro"):
		return mc == "brasileirao serie a" || mc == "brasileirao"
	default:
		return strings.Contains(mc, q) || strings.Contains(q, mc)
	}
}
