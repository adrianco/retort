package main

import (
	"regexp"
	"strconv"
	"strings"
	"time"
	"unicode"
)

// NormalizeString lowercases, strips accents and collapses whitespace/punctuation.
// "São Paulo" and "Sao Paulo" normalize identically.
func NormalizeString(s string) string {
	var b strings.Builder
	for _, r := range s {
		switch r {
		case 'á', 'à', 'â', 'ã', 'ä', 'å':
			r = 'a'
		case 'é', 'è', 'ê', 'ë':
			r = 'e'
		case 'í', 'ì', 'î', 'ï':
			r = 'i'
		case 'ó', 'ò', 'ô', 'õ', 'ö':
			r = 'o'
		case 'ú', 'ù', 'û', 'ü':
			r = 'u'
		case 'ç':
			r = 'c'
		case 'ñ':
			r = 'n'
		case 'Á', 'À', 'Â', 'Ã', 'Ä', 'Å':
			r = 'a'
		case 'É', 'È', 'Ê', 'Ë':
			r = 'e'
		case 'Í', 'Ì', 'Î', 'Ï':
			r = 'i'
		case 'Ó', 'Ò', 'Ô', 'Õ', 'Ö':
			r = 'o'
		case 'Ú', 'Ù', 'Û', 'Ü':
			r = 'u'
		case 'Ç':
			r = 'c'
		case 'Ñ':
			r = 'n'
		}
		if unicode.IsLetter(r) || unicode.IsDigit(r) {
			b.WriteRune(unicode.ToLower(r))
		} else if b.Len() > 0 && b.String()[b.Len()-1] != ' ' {
			b.WriteByte(' ')
		}
	}
	return strings.TrimSpace(b.String())
}

var stateSuffix = map[string]bool{
	"ac": true, "al": true, "ap": true, "am": true, "ba": true, "ce": true,
	"df": true, "es": true, "go": true, "ma": true, "mt": true, "ms": true,
	"mg": true, "pa": true, "pb": true, "pr": true, "pe": true, "pi": true,
	"rj": true, "rn": true, "rs": true, "ro": true, "rr": true, "sc": true,
	"sp": true, "se": true, "to": true,
}

var teamAliases = map[string]string{
	"sport club corinthians paulista": "Corinthians",
	"corinthians":                     "Corinthians",
	"sao paulo":                       "São Paulo",
	"sao paulo fc":                    "São Paulo",
	"palmeiras":                       "Palmeiras",
	"flamengo":                        "Flamengo",
	"fluminense":                      "Fluminense",
	"gremio":                          "Grêmio",
	"gremio fbpa":                     "Grêmio",
	"atletico mineiro":                "Atlético Mineiro",
	"atletico mineiro mg":             "Atlético Mineiro",
	"cruzeiro":                        "Cruzeiro",
	"atletico paranaense":             "Athletico Paranaense",
	"athletico paranaense":            "Athletico Paranaense",
	"athletico":                       "Athletico Paranaense",
	"atletico goianiense":             "Atlético Goianiense",
	"atletico go":                     "Atlético Goianiense",
	"sport club internacional":        "Internacional",
	"internacional":                   "Internacional",
	"vasco da gama":                   "Vasco",
	"vasco":                           "Vasco",
	"santos":                          "Santos",
	"botafogo":                        "Botafogo",
	"fortaleza":                       "Fortaleza",
	"ceara":                           "Ceará",
	"goias":                           "Goiás",
	"bahia":                           "Bahia",
	"fluminense fc":                   "Fluminense",
}

// NormalizeTeam strips state suffixes ("Palmeiras-SP", "Flamengo - RJ"),
// parenthetical country codes ("Nacional (URU)") and long legal names, and
// returns (canonical key, display name). Keys compare equal across files.
func NormalizeTeam(raw string) (key, display string) {
	s := strings.TrimSpace(strings.TrimPrefix(raw, "\ufeff"))
	state := ""
	// Drop " - XX" / " - XXX" state suffix (Brazilian Cup style).
	if i := strings.LastIndex(s, " - "); i > 0 {
		suffix := strings.TrimSpace(s[i+3:])
		if len(suffix) >= 2 && len(suffix) <= 3 && isUpperLetters(suffix) {
			state, s = strings.ToLower(suffix), strings.TrimSpace(s[:i])
		}
	}
	// Drop "-SP" style suffix, remembering the state for disambiguation.
	if i := strings.LastIndex(s, "-"); i > 0 {
		suffix := s[i+1:]
		if stateSuffix[strings.ToLower(suffix)] {
			state, s = strings.ToLower(suffix), strings.TrimSpace(s[:i])
		}
	}
	// Drop trailing "(URU)" / "(EQU)" parenthetical.
	if strings.HasSuffix(s, ")") {
		if i := strings.LastIndex(s, "("); i > 0 {
			inner := strings.TrimSpace(s[i+1 : len(s)-1])
			if len(inner) >= 2 && len(inner) <= 4 && isUpperLetters(inner) {
				s = strings.TrimSpace(s[:i])
			}
		}
	}
	// Drop leading "EC" / trailing "FC" and trailing bare state tokens
	// ("EC Bahia", "Fortaleza FC", "Vasco Da Gama RJ").
	for {
		fields := strings.Fields(s)
		if len(fields) == 0 {
			break
		}
		if len(fields) > 1 && strings.EqualFold(fields[0], "EC") {
			s = strings.Join(fields[1:], " ")
			continue
		}
		if len(fields) > 1 && strings.EqualFold(fields[len(fields)-1], "FC") {
			s = strings.Join(fields[:len(fields)-1], " ")
			continue
		}
		if len(fields) > 1 && len(fields[len(fields)-1]) == 2 && isUpperLetters(fields[len(fields)-1]) && stateSuffix[strings.ToLower(fields[len(fields)-1])] {
			state = strings.ToLower(fields[len(fields)-1])
			s = strings.Join(fields[:len(fields)-1], " ")
			continue
		}
		break
	}
	s = strings.TrimSpace(s)
	norm := NormalizeString(s)
	// Bare "Atletico"/"Athletico" is ambiguous; the state suffix decides.
	if norm == "atletico" || norm == "athletico" {
		switch state {
		case "mg":
			return NormalizeString("Atlético Mineiro"), "Atlético Mineiro"
		case "pr":
			return NormalizeString("Athletico Paranaense"), "Athletico Paranaense"
		case "go":
			return NormalizeString("Atlético Goianiense"), "Atlético Goianiense"
		}
	}
	if canon, ok := teamAliases[norm]; ok {
		return NormalizeString(canon), canon
	}
	// Generic fallback: key is normalized form; display keeps cleaned original.
	return norm, s
}

func isUpperLetters(s string) bool {
	if s == "" {
		return false
	}
	for _, r := range s {
		if r < 'A' || r > 'Z' {
			return false
		}
	}
	return true
}

// TeamMatches reports whether query and a team name refer to the same team,
// tolerant of suffixes, accents and legal names.
func TeamMatches(query, team string) bool {
	if strings.TrimSpace(query) == "" {
		return false
	}
	qk, _ := NormalizeTeam(query)
	tk, _ := NormalizeTeam(team)
	return qk == tk || strings.Contains(tk, qk) || strings.Contains(qk, tk)
}

var dateLayouts = []string{
	"2006-01-02 15:04:05",
	"2006-01-02 15:04",
	"2006-01-02",
	"2006-01-02T15:04:05Z07:00",
	"2006-01-02T15:04:05",
	"02/01/2006 15:04:05",
	"02/01/2006 15:04",
	"02/01/2006",
}

// ParseDate handles ISO, Brazilian DD/MM/YYYY and datetime variants.
func ParseDate(s string) (time.Time, error) {
	s = strings.TrimSpace(s)
	for _, l := range dateLayouts {
		if t, err := time.Parse(l, s); err == nil {
			return t, nil
		}
	}
	return time.Time{}, &parseError{what: "date", value: s}
}

type parseError struct{ what, value string }

func (e *parseError) Error() string { return "cannot parse " + e.what + ": " + e.value }

// ParseInt tolerates "1.0", " 12 " and empty strings (returns 0).
func ParseInt(s string) (int, bool) {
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

// CompetitionGroup collapses file-specific labels into comparable groups:
// Brasileirão and Serie A describe the same league (present in two files).
func CompetitionGroup(c string) string {
	n := NormalizeString(c)
	switch {
	case strings.Contains(n, "serie a"), strings.Contains(n, "brasileirao"), strings.Contains(n, "campeonato brasileiro"), strings.Contains(n, "brasileiro"):
		return "serie_a"
	case strings.Contains(n, "serie b"):
		return "serie_b"
	case strings.Contains(n, "serie c"):
		return "serie_c"
	case strings.Contains(n, "copa do brasil"), strings.Contains(n, "brazilian cup"):
		return "copa_brasil"
	case strings.Contains(n, "libertadores"):
		return "libertadores"
	default:
		return n
	}
}

func CompetitionMatches(requested, actual string) bool {
	if strings.TrimSpace(requested) == "" {
		return true
	}
	return CompetitionGroup(requested) == CompetitionGroup(actual)
}

// CanonicalCompetition returns a stable display label for a group.
func CanonicalCompetition(c string) string {
	switch CompetitionGroup(c) {
	case "serie_a":
		return "Brasileirão / Serie A"
	case "serie_b":
		return "Serie B"
	case "serie_c":
		return "Serie C"
	case "copa_brasil":
		return "Copa do Brasil"
	case "libertadores":
		return "Copa Libertadores"
	default:
		return strings.TrimSpace(c)
	}
}

var intRe = regexp.MustCompile(`\b(19|20)\d\d\b`)

func FindYear(s string) (int, bool) {
	m := intRe.FindString(s)
	if m == "" {
		return 0, false
	}
	n, _ := strconv.Atoi(m)
	return n, true
}
