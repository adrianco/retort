package main

import (
	"regexp"
	"strings"
	"unicode"
)

// NormalizeTeam returns a canonical key for a team name, collapsing state
// suffixes ("Palmeiras-SP", "Palmeiras - SP"), parenthetical country codes
// ("Nacional (URU)"), accents, punctuation and well-known aliases
// ("Sport Club Corinthians Paulista" -> "corinthians").
func NormalizeTeam(name string) string {
	s := strings.TrimSpace(name)
	// Drop parentheticals, e.g. "(URU)", "(antigo ...)" remnants.
	if i := strings.Index(s, "("); i >= 0 {
		if j := strings.Index(s[i:], ")"); j >= 0 {
			s = s[:i] + s[i+j+1:]
		}
	}
	// Ambiguous names need their state suffix: Atletico-MG vs -PR vs -GO,
	// America-MG vs -RN, etc. Resolve those before stripping the suffix.
	if m := regexp.MustCompile(`^(.+?)\s*-\s*([A-Za-z]{2})\s*$`).FindStringSubmatch(s); m != nil {
		switch NormalizeText(m[1]) {
		case "atletico", "athletico":
			switch strings.ToUpper(m[2]) {
			case "MG":
				return "atletico mineiro"
			case "PR":
				return "atletico paranaense"
			case "GO":
				return "atletico goianiense"
			}
		case "america":
			return "america " + strings.ToLower(m[2])
		}
	}
	// Drop state suffix: "-SP", " - SP", "-PR" (2-letter code at end).
	re := regexp.MustCompile(`\s*-\s*[A-Za-z]{2}\s*$`)
	s = re.ReplaceAllString(s, "")
	s = strings.ToLower(stripAccents(s))
	s = strings.Map(func(r rune) rune {
		if unicode.IsLetter(r) || unicode.IsDigit(r) || r == ' ' || r == '-' {
			return r
		}
		return ' '
	}, s)
	s = strings.Join(strings.Fields(s), " ")
	s = strings.ReplaceAll(s, " - ", "-")
	if alias, ok := teamAliases[s]; ok {
		return alias
	}
	// Strip common legal-form prefixes.
	for _, p := range []string{"sport club ", "esporte clube ", "clube de regatas ", "associacao chapecoense de futebol", "associação chapecoense de futebol"} {
		if strings.HasPrefix(s, p) {
			s = strings.TrimSpace(s[len(p):])
			break
		}
	}
	if alias, ok := teamAliases[s]; ok {
		return alias
	}
	return s
}

var teamAliases = map[string]string{
	"sport club corinthians paulista": "corinthians",
	"corinthians paulista":            "corinthians",
	"sc corinthians":                  "corinthians",
	"palmeiras":                       "palmeiras",
	"flamengo":                        "flamengo",
	"fluminense":                      "fluminense",
	"fluminense football club":        "fluminense",
	"sao paulo":                       "sao paulo",
	"sao paulo fc":                    "sao paulo",
	"saopaulo":                        "sao paulo",
	"coritiba":                        "coritiba",
	"coritiba fc":                     "coritiba",
	"santos":                          "santos",
	"santos fc":                       "santos",
	"botafogo":                        "botafogo",
	"botafogo fr":                     "botafogo",
	"botafogo de futebol e regatas":   "botafogo",
	"vasco":                           "vasco da gama",
	"vasco da gama":                   "vasco da gama",
	"cr vasco":                        "vasco da gama",
	"cr vasco da gama":                "vasco da gama",
	"gremio":                          "gremio",
	"gremio fbpa":                     "gremio",
	"internacional":                   "internacional",
	"sc internacional":                "internacional",
	"atletico mineiro":                "atletico mineiro",
	"atletico":                        "atletico mineiro", // bare form in Brasileirão/Cup files; -PR/-GO handled by suffix rule
	"atletico-mg":                     "atletico mineiro",
	"athletico":                       "atletico paranaense",
	"athletico paranaense":            "atletico paranaense",
	"atletico paranaense":             "atletico paranaense",
	"atletico-pr":                     "atletico paranaense",
	"atletico goianiense":             "atletico goianiense",
	"sport":                           "sport recife",
	"sport recife":                    "sport recife",
	"sport club do recife":            "sport recife",
	"bahia":                           "bahia",
	"ec bahia":                        "bahia",
	"fortaleza":                       "fortaleza",
	"fortaleza esporte clube":         "fortaleza",
	"ceara":                           "ceara",
	"ceara sc":                        "ceara",
	"cruzeiro":                        "cruzeiro",
	"cruzeiro ec":                     "cruzeiro",
	"goias":                           "goias",
	"america":                         "america",
	"avai":                            "avai",
	"chapecoense":                     "chapecoense",
	"chapecoense de futebol":          "chapecoense",
	"ponte preta":                     "ponte preta",
	"atletico go":                     "atletico goianiense",
	"treze":                           "treze",
	"juventude":                       "juventude",
	"vitoria":                         "vitoria",
	"ec vitoria":                      "vitoria",
	"fluminense fc":                   "fluminense",
	"america mg":                      "america",
	"flamengo rj":                     "flamengo",
}

// NormalizeText lowercases and strips accents for free-text matching.
func NormalizeText(s string) string {
	return strings.Join(strings.Fields(strings.ToLower(stripAccents(s))), " ")
}

var accentMap = map[rune]rune{
	'à': 'a', 'á': 'a', 'â': 'a', 'ã': 'a', 'ä': 'a', 'å': 'a',
	'è': 'e', 'é': 'e', 'ê': 'e', 'ë': 'e',
	'ì': 'i', 'í': 'i', 'î': 'i', 'ï': 'i',
	'ò': 'o', 'ó': 'o', 'ô': 'o', 'õ': 'o', 'ö': 'o',
	'ù': 'u', 'ú': 'u', 'û': 'u', 'ü': 'u',
	'ç': 'c', 'ñ': 'n', 'ÿ': 'y', 'ß': 's',
	'À': 'A', 'Á': 'A', 'Â': 'A', 'Ã': 'A', 'Ä': 'A', 'Å': 'A',
	'È': 'E', 'É': 'E', 'Ê': 'E', 'Ë': 'E',
	'Ì': 'I', 'Í': 'I', 'Î': 'I', 'Ï': 'I',
	'Ò': 'O', 'Ó': 'O', 'Ô': 'O', 'Õ': 'O', 'Ö': 'O',
	'Ù': 'U', 'Ú': 'U', 'Û': 'U', 'Ü': 'U',
	'Ç': 'C', 'Ñ': 'N', 'Ý': 'Y',
}

func stripAccents(s string) string {
	return strings.Map(func(r rune) rune {
		if v, ok := accentMap[r]; ok {
			return v
		}
		return r
	}, s)
}

// CanonicalCompetition maps user-supplied competition names to the
// competition labels used in the loaded data. Returns "" if unknown.
func CanonicalCompetition(q string) string {
	switch NormalizeText(q) {
	case "brasileirao", "brasileirao serie a", "serie a brasileirao", "brasileirao matches":
		return "Brasileirão"
	case "campeonato brasileiro", "novo campeonato brasileiro", "historical brasileirao", "brasileirao 2003-2019":
		return "Campeonato Brasileiro"
	case "serie a", "br series a":
		return "Serie A"
	case "serie b":
		return "Serie B"
	case "serie c":
		return "Serie C"
	case "copa do brasil", "brazilian cup", "copa do brasil matches":
		return "Copa do Brasil"
	case "copa libertadores", "libertadores", "copa libertadores matches", "libertadores matches":
		return "Copa Libertadores"
	}
	return ""
}

func CompetitionMatches(stored, query string) bool {
	if query == "" {
		return true
	}
	if c := CanonicalCompetition(query); c != "" {
		return stored == c
	}
	return NormalizeText(stored) == NormalizeText(query)
}
