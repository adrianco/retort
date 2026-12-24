package main

import (
	"regexp"
	"strings"
	"unicode"
)

// FoldAccents removes diacritics so "São Paulo", "Sao Paulo" and
// "SÃO PAULO" all compare equal. Stdlib-only accent map.
var accentMap = map[rune]rune{
	'à': 'a', 'á': 'a', 'â': 'a', 'ã': 'a', 'ä': 'a', 'å': 'a', 'ā': 'a',
	'è': 'e', 'é': 'e', 'ê': 'e', 'ë': 'e', 'ē': 'e',
	'ì': 'i', 'í': 'i', 'î': 'i', 'ï': 'i', 'ī': 'i',
	'ò': 'o', 'ó': 'o', 'ô': 'o', 'õ': 'o', 'ö': 'o', 'ø': 'o', 'ō': 'o',
	'ù': 'u', 'ú': 'u', 'û': 'u', 'ü': 'u', 'ū': 'u',
	'ý': 'y', 'ÿ': 'y',
	'ñ': 'n', 'ç': 'c', 'ß': 's',
}

func FoldAccents(s string) string {
	var b strings.Builder
	b.Grow(len(s))
	for _, r := range s {
		if v, ok := accentMap[r]; ok {
			b.WriteRune(v)
		} else if v, ok := accentMap[unicode.ToLower(r)]; ok {
			// Preserve case of the folded letter.
			if unicode.IsUpper(r) {
				b.WriteRune(unicode.ToUpper(v))
			} else {
				b.WriteRune(v)
			}
		} else {
			b.WriteRune(r)
		}
	}
	return b.String()
}

func foldLower(s string) string { return strings.ToLower(FoldAccents(s)) }

// teamAliases maps folded, suffix-stripped names to a canonical display name.
var teamAliases = map[string]string{
	"palmeiras": "Palmeiras", "flamengo": "Flamengo", "corinthians": "Corinthians",
	"santos": "Santos", "sao paulo": "Sao Paulo", "fluminense": "Fluminense",
	"gremio": "Gremio", "internacional": "Internacional", "cruzeiro": "Cruzeiro",
	"vasco": "Vasco", "atletico mineiro": "Atletico Mineiro", "atletico mg": "Atletico Mineiro",
	"atletico paranaense": "Athletico Paranaense", "athletico paranaense": "Athletico Paranaense",
	"athletico pr": "Athletico Paranaense", "atletico pr": "Athletico Paranaense",
	"atletico go": "Atletico Goianiense", "atletico goianiense": "Atletico Goianiense",
	"atletico tucuruvi": "Atletico Tucuruvi",
	"botafogo":          "Botafogo", "bahia": "Bahia", "sport": "Sport",
	"sport recife": "Sport", "america mg": "America MG", "america": "America",
	"fortaleza": "Fortaleza", "coritiba": "Coritiba", "goias": "Goias",
	"avai": "Avai", "chapecoense": "Chapecoense", "ponte preta": "Ponte Preta",
	"criciuma": "Criciuma", "juventude": "Juventude", "ceara": "Ceara",
	"atletico paranense":              "Athletico Paranaense",
	"sport club corinthians paulista": "Corinthians",
	"corinthians paulista":            "Corinthians",
	"sport club internacional":        "Internacional",
	"club de regatas vasco da gama":   "Vasco",
	"club de regatas do flamengo":     "Flamengo",
	"ec bahia":                        "Bahia", "esporte clube bahia": "Bahia",
	"saquarema": "Saquarema", "athletico": "Athletico Paranaense",
	"fortaleza fc":  "Fortaleza",
	"vasco da gama": "Vasco",
	"uniao brasil":  "Uniao Brasil", "uniao brasileira": "Uniao Brasileira",
}

var stateSuffixRe = regexp.MustCompile(`(?i)\s*[-–]\s*([A-Z]{2})\s*$`)
var parenRe = regexp.MustCompile(`\s*\(.*?\)`)
var spacesRe = regexp.MustCompile(`\s+`)

var ufRe = regexp.MustCompile(`(?i)(?:\s*[-–]\s*|\s+)(RJ|SP|MG|RS|PR|CE|BA|GO|PE|SC|AL|MT|DF|PA|RN|ES|MS|AM|RO|AP|TO|AC|RR|PI|MA|SE)\s*$`)

// stripTeamSuffix removes parentheticals and a trailing state suffix
// ("- SP", " - RJ", " RJ"), returning the base name and state code.
// The UF is kept separate because it disambiguates same-named clubs:
// "Botafogo RJ" and "Botafogo PB" are different teams.
func stripTeamSuffix(raw string) (string, string) {
	s := strings.TrimSpace(strings.TrimPrefix(raw, "\ufeff"))
	if i := strings.Index(s, "("); i >= 0 {
		s = strings.TrimSpace(s[:i])
	}
	state := ""
	if m := ufRe.FindStringSubmatch(s); m != nil {
		state = strings.ToUpper(m[1])
		s = strings.TrimSpace(s[:len(s)-len(m[0])])
	}
	s = parenRe.ReplaceAllString(s, "")
	s = spacesRe.ReplaceAllString(s, " ")
	s = strings.TrimSpace(s)
	for _, filler := range []string{"Sport Club ", "Esporte Clube ", "Clube de Futebol ", "FC ", "EC "} {
		if strings.HasPrefix(s, filler) {
			s = strings.TrimSpace(strings.TrimPrefix(s, filler))
		}
	}
	for _, suffix := range []string{" Sport Club", " Esporte Clube"} {
		if strings.HasSuffix(s, suffix) {
			s = strings.TrimSpace(strings.TrimSuffix(s, suffix))
		}
	}
	return s, state
}

// TeamName is a normalized team identity: Key for matching, Name for display.
type TeamName struct {
	Name string
	Key  string
}

func NormalizeTeam(raw string) TeamName {
	base, state := stripTeamSuffix(raw)
	if base == "" {
		return TeamName{Name: raw, Key: foldLower(raw)}
	}
	key := foldLower(base)
	words := strings.Fields(key)
	// Same-named clubs in different states: resolve the famous ones, keep
	// the UF as a disambiguator for the rest (Botafogo PB != Botafogo RJ).
	if state != "" {
		switch {
		case len(words) == 1 && words[0] == "atletico":
			switch state {
			case "PR":
				return TeamName{Name: "Athletico Paranaense", Key: "athletico paranaense"}
			case "MG":
				return TeamName{Name: "Atletico Mineiro", Key: "atletico mineiro"}
			case "GO":
				return TeamName{Name: "Atletico Goianiense", Key: "atletico goianiense"}
			}
		case key == "botafogo" && state == "RJ":
			return TeamName{Name: "Botafogo", Key: "botafogo"}
		case key == "fluminense" && state == "RJ":
			return TeamName{Name: "Fluminense", Key: "fluminense"}
		case key == "america" && state == "MG":
			return TeamName{Name: "America MG", Key: "america mg"}
		case key == "coritiba" && state == "PR":
			return TeamName{Name: "Coritiba", Key: "coritiba"}
		case key == "cuiaba" && state == "MT":
			return TeamName{Name: "Cuiaba", Key: "cuiaba"}
		case key == "gremio" && state == "RS":
			return TeamName{Name: "Gremio", Key: "gremio"}
		case key == "internacional" && state == "RS":
			return TeamName{Name: "Internacional", Key: "internacional"}
		case key == "athletico" && state == "PR":
			return TeamName{Name: "Athletico Paranaense", Key: "athletico paranaense"}
		case key == "sao paulo" && state == "SP":
			return TeamName{Name: "Sao Paulo", Key: "sao paulo"}
		case key == "santos" && state == "SP":
			return TeamName{Name: "Santos", Key: "santos"}
		}
		// Keep the UF only when the base name is shared by clubs in
		// several states (Botafogo PB/SP/RJ, Santos AP/SP, ...). For a
		// single-state club the UF is redundant: "Chapecoense-SC",
		// "Avai SC" and bare "Chapecoense" are the same team.
		ambiguous := map[string]bool{"botafogo": true, "america": true, "fluminense": true,
			"atletico": true, "guarani": true, "sao": true, "operario": true,
			"vitoria": true, "santos": true, "rio": true, "real": true, "brasil": true}
		if ambiguous[words[0]] {
			return TeamName{Name: base + " " + state, Key: key + " " + strings.ToLower(state)}
		}
	}
	if canon, ok := teamAliases[key]; ok {
		return TeamName{Name: canon, Key: foldLower(canon)}
	}
	if len(words) >= 2 {
		if canon, ok := teamAliases[strings.Join(words[:2], " ")]; ok {
			return TeamName{Name: canon, Key: foldLower(canon)}
		}
	}
	// Trailing legal suffix on a known club: "Fortaleza FC", "Fortaleza EC".
	for _, suffix := range []string{" fc", " ec", " cf"} {
		if strings.HasSuffix(key, suffix) {
			if canon, ok := teamAliases[strings.TrimSuffix(key, suffix)]; ok {
				return TeamName{Name: canon, Key: foldLower(canon)}
			}
		}
	}
	return TeamName{Name: base, Key: key}
}

// teamMatches reports whether a query team matches a canonical team key.
// Equality first, then substring either way (query length >= 4) so "Sao
// Paulo" matches but a single word does not match unrelated long names.
func teamMatches(queryKey, teamKey string) bool {
	if queryKey == "" || teamKey == "" {
		return false
	}
	if queryKey == teamKey {
		return true
	}
	if len(queryKey) >= 4 && (strings.Contains(teamKey, queryKey) || strings.Contains(queryKey, teamKey)) {
		return true
	}
	return false
}

func NormalizeCompetition(s string) string {
	switch foldLower(strings.TrimSpace(s)) {
	case "brasileirao", "serie a", "brasileirao serie a", "campeonato brasileiro":
		return "Brasileirao"
	case "copa do brasil", "brazilian cup":
		return "Copa do Brasil"
	case "libertadores", "copa libertadores", "copa libertadores da america":
		return "Copa Libertadores"
	case "serie b":
		return "Serie B"
	case "serie c":
		return "Serie C"
	default:
		return strings.TrimSpace(s)
	}
}

// dateLayouts are tried in order; all are handled in data.go.
var dateLayouts = []string{
	"2006-01-02 15:04:05", "2006-01-02 15:04", "2006-01-02",
	"02/01/2006", "2006/01/02",
}
