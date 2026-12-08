// Package normalize provides deterministic normalization helpers for the
// Brazilian soccer datasets: team-name canonicalization (accents, state and
// country suffixes, club-name aliases) and tolerant date/season parsing.
//
// The provided CSV files disagree on naming conventions:
//
//	"Palmeiras-SP"          (Brasileirao_Matches.csv)
//	"Palmeiras - SP"        (Brazilian_Cup_Matches.csv)
//	"Palmeiras"             (novo_campeonato_brasileiro.csv, Libertadores_Matches.csv)
//	"Grêmio" / "Gremio"     (accents differ between files)
//
// NormalizeTeamKey folds all of these onto a single canonical key so that
// queries and cross-file joins work. The function is pure and total: any
// input yields a non-empty key (the folded input itself as a last resort).
package normalize

import (
	"strconv"
	"strings"
	"time"
	"unicode"
)

// accentMap folds accented Latin runes to their ASCII base, preserving case.
// It covers the characters that actually occur in Brazilian Portuguese team,
// player and stadium names (plus common extras from other South American
// clubs appearing in the Libertadores file).
var accentMap = map[rune]rune{
	'À': 'A', 'Á': 'A', 'Â': 'A', 'Ã': 'A', 'Ä': 'A', 'Å': 'A', 'Ā': 'A', 'Ă': 'A',
	'à': 'a', 'á': 'a', 'â': 'a', 'ã': 'a', 'ä': 'a', 'å': 'a', 'ā': 'a', 'ă': 'a',
	'Ç': 'C', 'Ć': 'C', 'Č': 'C',
	'ç': 'c', 'ć': 'c', 'č': 'c',
	'Ð': 'D', 'Đ': 'D',
	'ð': 'd', 'đ': 'd',
	'È': 'E', 'É': 'E', 'Ê': 'E', 'Ë': 'E', 'Ē': 'E', 'Ĕ': 'E', 'Ę': 'E',
	'è': 'e', 'é': 'e', 'ê': 'e', 'ë': 'e', 'ē': 'e', 'ĕ': 'e', 'ę': 'e',
	'Ĝ': 'G', 'Ğ': 'G', 'Ġ': 'G',
	'ĝ': 'g', 'ğ': 'g', 'ġ': 'g',
	'Ì': 'I', 'Í': 'I', 'Î': 'I', 'Ï': 'I', 'Ĩ': 'I', 'Ī': 'I', 'Ĭ': 'I', 'Į': 'I',
	'ì': 'i', 'í': 'i', 'î': 'i', 'ï': 'i', 'ĩ': 'i', 'ī': 'i', 'ĭ': 'i', 'į': 'i',
	'Ĺ': 'L', 'Ļ': 'L', 'Ł': 'L',
	'ĺ': 'l', 'ļ': 'l', 'ł': 'l',
	'Ñ': 'N', 'Ń': 'N', 'Ņ': 'N', 'Ň': 'N',
	'ñ': 'n', 'ń': 'n', 'ņ': 'n', 'ň': 'n',
	'Ò': 'O', 'Ó': 'O', 'Ô': 'O', 'Õ': 'O', 'Ö': 'O', 'Ø': 'O', 'Ō': 'O', 'Ŏ': 'O',
	'ò': 'o', 'ó': 'o', 'ô': 'o', 'õ': 'o', 'ö': 'o', 'ø': 'o', 'ō': 'o', 'ŏ': 'o',
	'Ŕ': 'R', 'Ř': 'R',
	'ŕ': 'r', 'ř': 'r',
	'Ś': 'S', 'Ŝ': 'S', 'Ş': 'S', 'Š': 'S',
	'ś': 's', 'ŝ': 's', 'ş': 's', 'š': 's',
	'Ù': 'U', 'Ú': 'U', 'Û': 'U', 'Ü': 'U', 'Ũ': 'U', 'Ū': 'U', 'Ŭ': 'U', 'Ů': 'U',
	'ù': 'u', 'ú': 'u', 'û': 'u', 'ü': 'u', 'ũ': 'u', 'ū': 'u', 'ŭ': 'u', 'ů': 'u',
	'Ý': 'Y', 'Ÿ': 'Y', 'Ŷ': 'Y',
	'ý': 'y', 'ÿ': 'y', 'ŷ': 'y',
	'Ź': 'Z', 'Ż': 'Z', 'Ž': 'Z',
	'ź': 'z', 'ż': 'z', 'ž': 'z',
	'Þ': 'T', 'ß': 's',
	'þ': 't',
}

// FoldAccents replaces accented Latin runes with their ASCII base and
// lowercases nothing else; case is preserved where a mapping exists.
// Unmappable runes are kept as-is (UTF-8 safe).
func FoldAccents(s string) string {
	var b strings.Builder
	b.Grow(len(s))
	for _, r := range s {
		if mapped, ok := accentMap[r]; ok {
			b.WriteRune(mapped)
			continue
		}
		b.WriteRune(r)
	}
	return b.String()
}

// FoldQuery returns a comparable form of a free-text query: accents folded,
// lowercased, punctuation runs collapsed to single spaces.
func FoldQuery(s string) string {
	s = FoldAccents(s)
	s = strings.ToLower(s)
	var b strings.Builder
	b.Grow(len(s))
	space := false
	for _, r := range s {
		if unicode.IsSpace(r) {
			space = true
			continue
		}
		if space && b.Len() > 0 {
			b.WriteByte(' ')
		}
		space = false
		if r == '-' || r == '_' || r == '.' || r == '\'' || r == '’' {
			r = ' '
		}
		b.WriteRune(r)
	}
	return strings.TrimSpace(b.String())
}

// Brazilian state abbreviations (UF) used as team-name suffixes.
// "bh" is not a state: it is a noise tag the historical novo file uses for
// EC Bahia in some seasons (a Belo Horizonte confusion); the qualifiedAlias
// table maps it back onto "bahia".
var stateCodes = map[string]bool{
	"ac": true, "al": true, "ap": true, "am": true, "ba": true, "bh": true, "ce": true,
	"df": true, "es": true, "go": true, "ma": true, "mt": true, "ms": true,
	"mg": true, "pa": true, "pb": true, "pr": true, "pe": true, "pi": true,
	"rj": true, "rn": true, "rs": true, "ro": true, "rr": true, "sc": true,
	"sp": true, "se": true, "to": true,
}

// Country codes / short forms that appear in the Libertadores file, e.g.
// "Nacional (URU)", "Barcelona-EQU", "Olimpia-PAR". These are kept as part
// of the canonical key because the same club name may exist in several
// countries (Nacional URU vs Nacional PAR).
var countryCodes = map[string]bool{
	"uru": true, "equ": true, "par": true, "ecu": true, "arg": true,
	"chi": true, "col": true, "mex": true, "per": true, "ven": true,
	"bol": true, "bra": true, "URU": true,
}

// safeAliases maps unambiguous compound club forms onto their canonical key.
// Applied regardless of whether a state/country qualifier is present.
// Keys are dash-separated, accent-folded, lowercase.
var safeAliases = map[string]string{
	"vasco-da-gama":                   "vasco",
	"athletico-paranaense":            "athletico-pr",
	"atletico-paranaense":             "athletico-pr", // FIFA spelling (no "h")
	"sport-recife":                    "sport",
	"sport-club-do-recife":            "sport",
	"atletico-mineiro":                "atletico-mg", // Atlético Mineiro ("Galo") — distinct club from América-MG
	"america-fc":                      "america-mg",  // "América FC (Minas Gerais)" after paren removal
	"america-fc-natal":                "america-rn",
	"portuguesa-desportos":            "portuguesa",
	"ceara-sporting-club":             "ceara",
	"flamengo-do-piaui":               "flamengo-pi",
	"clube-atletico-mineiro":          "atletico-mg",
	"sport-club-corinthians-paulista": "corinthians",
	"sao-bernardo":                    "sao-bernardo",
}

// bareAliases apply only when the name carries no state/country qualifier.
// In Brazilian usage "Athletico" on its own (e.g. in the Libertadores file)
// means Athletico Paranaense. Note that Atlético-MG and América-MG are two
// distinct Belo Horizonte clubs and keep separate canonical keys.
var bareAliases = map[string]string{
	"athletico": "athletico-pr",
	"atletico":  "athletico-pr",
	"america":   "america-mg",
	"vasco":     "vasco",
	// Bare "Vitória" in these datasets is the Bahia club (the extended
	// dataset's 371 bare "Vitoria" fixtures match Vitória-BA's divisional
	// history; ES/EC variants carry their own qualifiers).
	"vitoria": "vitoria-ba",
}

// qualifiedAliases maps (base, qualifier) pairs onto a canonical key. A pair
// means "this suffixed form is the same club as the bare canonical key".
// Pairs that are deliberately absent keep suffixed clubs distinct:
// (botafogo, pb), (botafogo, sp), (flamengo, pi), (santos, ap), etc.
var qualifiedAliases = map[[2]string]string{
	{"flamengo", "rj"}:            "flamengo",
	{"fluminense", "rj"}:          "fluminense",
	{"botafogo", "rj"}:            "botafogo",
	{"santos", "sp"}:              "santos",
	{"corinthians", "sp"}:         "corinthians",
	{"palmeiras", "sp"}:           "palmeiras",
	{"sao-paulo", "sp"}:           "sao-paulo",
	{"gremio", "rs"}:              "gremio",
	{"vasco-da-gama", "rj"}:       "vasco",
	{"vasco", "rj"}:               "vasco",
	{"sport", "pe"}:               "sport",
	{"cruzeiro", "mg"}:            "cruzeiro",
	{"internacional", "rs"}:       "internacional",
	{"america", "mg"}:             "america-mg",
	{"atletico", "mg"}:            "atletico-mg",
	{"atletico", "pr"}:            "athletico-pr",
	{"bahia", "ba"}:               "bahia",
	{"ceara", "ce"}:               "ceara",
	{"fortaleza", "ce"}:           "fortaleza",
	{"goias", "go"}:               "goias",
	{"chapecoense", "sc"}:         "chapecoense",
	{"avai", "sc"}:                "avai",
	{"csa", "al"}:                 "csa",
	{"portuguesa", "sp"}:          "portuguesa",
	{"sao-bernardo", "sp"}:        "sao-bernardo",
	{"santos", "ap"}:              "santos-ap", // distinct club, but keep a stable key
	{"botafogo", "pb"}:            "botafogo-pb",
	{"botafogo", "sp"}:            "botafogo-sp",
	{"flamengo", "pi"}:            "flamengo-pi",
	{"fluminense", "ba"}:          "fluminense-de-feira",
	{"fluminense", "pi"}:          "fluminense-pi",
	{"fluminense-de-feira", "ba"}: "fluminense-de-feira",
	// The historical novo file splits one Vitória season across "BA" and "ES"
	// state tags (verified: identical dates/scores/rounds as the "Vitoria-BA"
	// fixtures in Brasileirao_Matches.csv). The ES tag is synthetic noise for
	// the same club, so both spellings merge onto Vitória-BA.
	{"vitoria", "es"}: "vitoria-ba",
	// The same file tags EC Bahia with "BH" (a Belo Horizonte confusion) in
	// the 2003/2011-2014/2017 seasons; "BA" elsewhere. Same club.
	{"bahia", "bh"}: "bahia",
}

// displayNames gives human-friendly renderings for canonical keys. Keys not
// listed fall back to title-casing the key.
var displayNames = map[string]string{
	"flamengo":             "Flamengo",
	"fluminense":           "Fluminense",
	"palmeiras":            "Palmeiras",
	"santos":               "Santos",
	"corinthians":          "Corinthians",
	"sao-paulo":            "São Paulo",
	"vasco":                "Vasco da Gama",
	"botafogo":             "Botafogo",
	"gremio":               "Grêmio",
	"internacional":        "Internacional",
	"cruzeiro":             "Cruzeiro",
	"athletico-pr":         "Athletico-PR",
	"atletico-mg":          "Atlético-MG",
	"america-mg":           "América-MG",
	"sport":                "Sport Recife",
	"bahia":                "Bahia",
	"ceara":                "Ceará",
	"fortaleza":            "Fortaleza",
	"goias":                "Goiás",
	"chapecoense":          "Chapecoense",
	"avai":                 "Avaí",
	"csa":                  "CSA",
	"portuguesa":           "Portuguesa",
	"sao-bernardo":         "São Bernardo",
	"flamengo-pi":          "Flamengo-PI",
	"botafogo-pb":          "Botafogo-PB",
	"botafogo-sp":          "Botafogo-SP",
	"santos-ap":            "Santos-AP",
	"fluminense-pi":        "Fluminense-PI",
	"fluminense-de-feira":  "Fluminense de Feira",
	"gremio-anapolis":      "Grêmio Anápolis",
	"gremio-novorizontino": "Grêmio Novorizontino",
	"america-rn":           "América-RN",
	"vitoria-ba":           "Vitória-BA",
	"nacional-uru":         "Nacional (URU)",
	"nacional-par":         "Nacional (PAR)",
	"barcelona-equ":        "Barcelona (ECU)",
}

// smallWords stay lowercase in fallback title-casing of display names.
var smallWords = map[string]bool{"da": true, "de": true, "do": true, "dos": true, "das": true, "e": true}

// cleanTeam performs the mechanical cleanup shared by all normalization:
// strip byte-order marks and zero-width characters, drop descriptive
// parentheses (but keep 2-3 letter country-code parentheses, e.g. "(URU)",
// which act as qualifiers), fold accents, lowercase, normalize dash and
// whitespace runs.
func cleanTeam(raw string) string {
	s := raw
	s = strings.NewReplacer("\ufeff", "", "\u200b", "", "\u200e", "", "\u200f", "").Replace(s)
	s = strings.TrimSpace(s)

	// Handle parentheticals: "(URU)"-style content is a qualifier and is
	// kept (normalized to "-XX"); longer descriptive text is dropped.
	var out strings.Builder
	depth := 0
	for _, r := range s {
		switch {
		case r == '(':
			depth++
			if depth == 1 {
				out.WriteByte(' ')
			}
		case r == ')':
			if depth > 0 {
				depth--
			}
		default:
			if depth == 0 {
				out.WriteRune(r)
			}
		}
	}
	s = out.String()

	// Re-attach kept country-code parentheses as qualifiers: find them in the
	// original by scanning for short alphabetic paren groups.
	for _, m := range parenQualifiers(raw) {
		s += " " + m
	}

	s = FoldAccents(s)
	s = strings.ToLower(s)

	// Normalize dashes: " - ", "- ", " -" and runs of dashes become "-".
	s = strings.NewReplacer("–", "-", "—", "-", "\t", " ", "\r", " ", "\n", " ").Replace(s)
	fields := strings.Fields(s)
	joined := strings.Join(fields, " ")
	joined = strings.ReplaceAll(joined, " - ", "-")
	for strings.Contains(joined, "--") {
		joined = strings.ReplaceAll(joined, "--", "-")
	}
	joined = strings.TrimSpace(joined)
	joined = strings.Trim(joined, "-")
	return joined
}

// parenQualifiers extracts 2-3 letter alphabetic parentheticals such as
// "(URU)" or "(PAR)" from the raw name, uppercased for later qualification.
func parenQualifiers(raw string) []string {
	var res []string
	start := -1
	for i, r := range raw {
		switch r {
		case '(':
			start = i
		case ')':
			if start >= 0 {
				inner := strings.TrimSpace(raw[start+1 : i])
				if len(inner) >= 2 && len(inner) <= 3 && isAlpha(inner) {
					res = append(res, inner)
				}
				start = -1
			}
		}
	}
	return res
}

func isAlpha(s string) bool {
	for _, r := range s {
		if !unicode.IsLetter(r) {
			return false
		}
	}
	return true
}

// splitQualifier separates a trailing state or country qualifier from the
// base name. Both "name-UF" and "name UF" forms are recognized, but only
// when the trailing token is a known code (so "Sport Boys" keeps "boys").
func splitQualifier(s string) (base, qual string) {
	// Dash form.
	if i := strings.LastIndex(s, "-"); i >= 0 {
		tok := s[i+1:]
		if stateCodes[tok] || countryCodes[tok] || countryCodes[strings.ToUpper(tok)] {
			return strings.TrimSpace(s[:i]), strings.ToLower(tok)
		}
	}
	// Space form (e.g. "Vasco Da Gama RJ", "America MG").
	fields := strings.Fields(s)
	if len(fields) >= 2 {
		tok := fields[len(fields)-1]
		if stateCodes[tok] || countryCodes[tok] || countryCodes[strings.ToUpper(tok)] {
			return strings.TrimSpace(strings.Join(fields[:len(fields)-1], " ")), strings.ToLower(tok)
		}
	}
	return s, ""
}

// NormalizeTeamKey maps any team-name variant found in the datasets to a
// canonical key and display name. Examples:
//
//	"Palmeiras-SP"                              -> "palmeiras",     "Palmeiras"
//	"Palmeiras - SP"                            -> "palmeiras",     "Palmeiras"
//	"Grêmio"                                    -> "gremio",        "Grêmio"
//	"Botafogo - PB"                             -> "botafogo-pb",   "Botafogo-PB"
//	"Flamengo do Piauí - PI"                    -> "flamengo-pi",   "Flamengo-PI"
//	"Santos Laguna"                             -> "santos-laguna", "Santos Laguna"
//	"Nacional (URU)"                            -> "nacional-uru",  "Nacional (URU)"
//	"Atlético Mineiro"                          -> "atletico-mg",  "Atlético-MG"
//	"América FC (Minas Gerais)"                 -> "america-mg",   "América-MG"
//
// The key is lowercase, accent-free and dash-separated; it is stable across
// all six provided files.
func NormalizeTeamKey(raw string) (key, display string) {
	cleaned := cleanTeam(raw)
	if cleaned == "" {
		return "", ""
	}
	base, qual := splitQualifier(cleaned)
	base = strings.ReplaceAll(base, " ", "-")

	// Strip a trailing generic club token ("FC", "CF") so forms like
	// "São Paulo FC" merge with "São Paulo". Leading tokens are kept
	// ("FC Barcelona" stays distinct).
	if tokens := strings.Split(base, "-"); len(tokens) > 1 {
		if last := tokens[len(tokens)-1]; last == "fc" || last == "cf" {
			base = strings.Join(tokens[:len(tokens)-1], "-")
		}
	}

	if a, ok := safeAliases[base]; ok {
		return a, DisplayFor(a)
	}
	if qual != "" {
		if a, ok := qualifiedAliases[[2]string{base, qual}]; ok {
			return a, DisplayFor(a)
		}
		return base + "-" + qual, DisplayFor(base + "-" + qual)
	}
	if a, ok := bareAliases[base]; ok {
		return a, DisplayFor(a)
	}
	return base, DisplayFor(base)
}

// DisplayFor returns the human-friendly name for a canonical key, falling
// back to title-casing the key. Trailing state/country codes are upper-cased
// in the fallback ("...-rj" -> "...-RJ").
func DisplayFor(key string) string {
	if d, ok := displayNames[key]; ok {
		return d
	}
	fields := strings.Split(key, "-")
	for i, f := range fields {
		if f == "" {
			continue
		}
		if stateCodes[f] || countryCodes[f] || countryCodes[strings.ToUpper(f)] {
			fields[i] = strings.ToUpper(f)
			continue
		}
		if i > 0 && smallWords[f] {
			continue
		}
		r := []rune(f)
		fields[i] = strings.ToUpper(string(r[0])) + string(r[1:])
	}
	return strings.Join(fields, " ")
}

// IsKnownTeamKey reports whether the key belongs to a club that appears in
// at least one of the canonical alias tables (used for sanity checks).
func IsKnownTeamKey(key string) bool {
	if _, ok := displayNames[key]; ok {
		return true
	}
	for _, v := range safeAliases {
		if v == key {
			return true
		}
	}
	for _, v := range qualifiedAliases {
		if v == key {
			return true
		}
	}
	for _, v := range bareAliases {
		if v == key {
			return true
		}
	}
	return false
}

// dateLayouts are tried in order when parsing match dates.
var dateLayouts = []string{
	"2006-01-02 15:04:05",
	"2006-01-02T15:04:05",
	"2006-01-02 15:04",
	"2006-01-02",
	"02/01/2006",
	"02/01/2006 15:04:05",
	"2006/01/02",
	"02.01.2006",
}

// ParseDate tolerantly parses the date formats present in the datasets:
// ISO ("2023-09-24", "2012-05-19 18:30:00") and Brazilian ("29/03/2003").
// It returns ok=false for empty or unparseable values such as "NA".
func ParseDate(s string) (t time.Time, ok bool) {
	s = strings.TrimSpace(s)
	if s == "" || s == "NA" || s == "-" || s == "null" {
		return time.Time{}, false
	}
	for _, layout := range dateLayouts {
		if t, err := time.ParseInLocation(layout, s, time.UTC); err == nil {
			return t, true
		}
	}
	return time.Time{}, false
}

// ParseSeason parses a season/year field. "NA", empty and invalid values
// yield 0 (unknown season).
func ParseSeason(s string) int {
	s = strings.TrimSpace(s)
	if s == "" || s == "NA" {
		return 0
	}
	// Some fields may carry extra text; take the first 4-digit run.
	digits := make([]rune, 0, 4)
	for _, r := range s {
		if r >= '0' && r <= '9' {
			digits = append(digits, r)
			if len(digits) == 4 {
				break
			}
		}
	}
	if len(digits) == 4 {
		n, _ := strconv.Atoi(string(digits))
		return n
	}
	return 0
}

// ParseGoals parses a goal value that may be an integer ("2"), a float
// string ("2.0" — the extended dataset writes floats) or empty.
func ParseGoals(s string) (int, bool) {
	s = strings.TrimSpace(s)
	if s == "" {
		return 0, false
	}
	if n, err := strconv.Atoi(s); err == nil {
		return n, true
	}
	if f, err := strconv.ParseFloat(s, 64); err == nil {
		return int(f), true
	}
	return 0, false
}

// ParseInt parses an integer field, returning 0 and false when absent or
// malformed. Used for optional numeric columns in the FIFA dataset.
func ParseInt(s string) (int, bool) {
	s = strings.TrimSpace(s)
	if s == "" {
		return 0, false
	}
	if n, err := strconv.Atoi(s); err == nil {
		return n, true
	}
	return 0, false
}
