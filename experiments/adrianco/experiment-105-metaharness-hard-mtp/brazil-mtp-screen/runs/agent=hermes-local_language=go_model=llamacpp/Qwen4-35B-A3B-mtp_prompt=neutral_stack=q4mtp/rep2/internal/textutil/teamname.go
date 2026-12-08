package textutil

import (
	"regexp"
	"strings"
)

// TeamKeys holds the normalized forms of one raw team name as produced by
// NormalizeTeam.
//
// The datasets spell the same club in several ways ("Palmeiras-SP",
// "Palmeiras", "Sport Club Corinthians Paulista", "Atletico-MG" vs "Atletico
// Mineiro"). NormalizeTeam derives a small set of keys for each occurrence so
// that queries match consistently:
//
//   - Base is the canonical stateless key ("palmeiras", "atletico").
//   - State is the Brazilian state qualifier when the raw name carried one.
//   - Keys lists every key under which the occurrence can be found: Base, the
//     state-qualified form ("flamengo rj"), alias expansions ("atletico mg"
//     also indexes as "atletico mineiro") and family roots (the full form
//     "atletico mineiro" also indexes under "atletico").
//
// Queries are normalized the same way. A query with a state qualifier is
// matched against the state-qualified keys first (so "Botafogo RJ" does not
// pick up Botafogo-SP), otherwise against all keys.
type TeamKeys struct {
	Base  string
	State string
	Keys  []string
}

// Has reports whether the key set contains key.
func (k TeamKeys) Has(key string) bool {
	for _, x := range k.Keys {
		if x == key {
			return true
		}
	}
	return false
}

// Specific returns the keys excluding the bare Base, i.e. the keys that
// carry the state qualifier or an alias expansion of it.
func (k TeamKeys) Specific() []string {
	var out []string
	for _, x := range k.Keys {
		if x != k.Base {
			out = append(out, x)
		}
	}
	return out
}

// brazilianStates are the UF abbreviations used as team-name qualifiers in
// the datasets ("Palmeiras-SP", "América - MG", "Vasco Da Gama RJ").
var brazilianStates = map[string]bool{
	"ac": true, "al": true, "ap": true, "am": true, "ba": true, "ce": true,
	"df": true, "es": true, "go": true, "ma": true, "mg": true, "ms": true,
	"mt": true, "pa": true, "pb": true, "pe": true, "pi": true, "pr": true,
	"rj": true, "rn": true, "rs": true, "ro": true, "rr": true, "sc": true,
	"se": true, "sp": true, "to": true,
}

// genericTokens are club-type words stripped from the edges of a team name
// ("EC Bahia" → "bahia", "Fortaleza FC" → "fortaleza"). They are only
// removed while other tokens remain, so a name consisting solely of generic
// words is kept as-is.
var genericTokens = map[string]bool{
	"fc": true, "ec": true, "sc": true, "ca": true, "ac": true, "cr": true,
	"clube": true, "club": true, "futebol": true, "football": true,
	"esporte": true, "esportivo": true, "sad": true, "ltda": true,
}

// baseAliases maps folded, state-stripped names to their canonical base key.
var baseAliases = map[string]string{
	"vasco da gama":                   "vasco",
	"sport recife":                    "sport",
	"sport club do recife":            "sport",
	"nautico capibaribe":              "nautico",
	"portuguesa desportos":            "portuguesa",
	"corinthians paulista":            "corinthians",
	"sport club corinthians":          "corinthians",
	"sport club corinthians paulista": "corinthians",
	"ceara sporting":                  "ceara",
	"ceara sporting club":             "ceara",
	"red bull bragantino":             "bragantino",
	"athletico":                       "atletico",
	"athletico paranaense":            "atletico paranaense",
	"a b c":                           "abc",
	"a s a":                           "asa",
	"boavista sport":                  "boavista",
	"gremio novorizontino":            "novorizontino",
}

// stateAliases maps the "base state" combination to a canonical key. Entries
// whose target differs from the base PROMOTE the base: "Atletico-MG" becomes
// "atletico mineiro" everywhere, so records from different files that spell
// the club differently still share one canonical identity. Redundant
// qualifiers ("Flamengo-RJ" → "flamengo") are no-ops.
var stateAliases = map[string]string{
	"atletico mg":             "atletico mineiro",
	"atletico go":             "atletico goianiense",
	"atletico pr":             "atletico paranaense",
	"athletico pr":            "atletico paranaense",
	"atletico mineiro mg":     "atletico mineiro",
	"atletico paranaense pr":  "atletico paranaense",
	"athletico paranaense pr": "atletico paranaense",
	"atletico goianiense go":  "atletico goianiense",
	"flamengo rj":             "flamengo",
	"botafogo rj":             "botafogo",
	"santos sp":               "santos",
	"palmeiras sp":            "palmeiras",
	"sao paulo sp":            "sao paulo",
	"vasco rj":                "vasco",
	"gremio rs":               "gremio",
	"internacional rs":        "internacional",
	"cruzeiro mg":             "cruzeiro",
	"fluminense rj":           "fluminense",
	"corinthians sp":          "corinthians",
	"coritiba pr":             "coritiba",
	"chapecoense sc":          "chapecoense",
	"avai sc":                 "avai",
	"bahia ba":                "bahia",
	"ceara ce":                "ceara",
	"goias go":                "goias",
	"vitoria ba":              "vitoria",
	"sport pe":                "sport",
	"nautico pe":              "nautico",
	"fortaleza ce":            "fortaleza",
	"cuiaba mt":               "cuiaba",
	"criciuma sc":             "criciuma",
	"figueirense sc":          "figueirense",
	"parana pr":               "parana",
	"juventude rs":            "juventude",
	"ponte preta sp":          "ponte preta",
	"portuguesa sp":           "portuguesa",
}

// familyRoot links the full official names of clubs that share an ambiguous
// short name back to that short name. It is applied ONLY to indexed team
// occurrences (see TeamKeys.WithFamily), never to queries: a query for
// "Atletico Mineiro" must not also pick up Atlético-GO records that merely
// carry the "atletico" family key.
var familyRoot = map[string]string{
	"atletico mineiro":    "atletico",
	"atletico paranaense": "atletico",
	"atletico goianiense": "atletico",
}

var (
	reParen = regexp.MustCompile(`\([^)]*\)`)
	reSep   = regexp.MustCompile(`[-–—._/]`)
	reSpace = regexp.MustCompile(`\s+`)
)

// NormalizeTeam canonicalizes a raw team name from any of the datasets.
// It is used for both queries and indexed occurrences; indexed occurrences
// additionally call WithFamily to pick up ambiguous-family keys.
func NormalizeTeam(raw string) TeamKeys {
	s := FoldAccents(StripBOM(strings.TrimSpace(raw)))
	s = reParen.ReplaceAllString(s, " ") // "Boavista ... (antigo ...)" → drop
	s = reSep.ReplaceAllString(s, " ")   // "Palmeiras-SP" → "palmeiras sp"
	s = reSpace.ReplaceAllString(s, " ")
	toks := strings.Fields(s)

	state := ""
	if len(toks) >= 2 && brazilianStates[toks[len(toks)-1]] {
		state = toks[len(toks)-1]
		toks = toks[:len(toks)-1]
	}

	base := stripGenericTokens(toks)
	if base == "" {
		base = strings.Join(toks, " ") // never return an empty key
	}
	if alias, ok := baseAliases[base]; ok {
		base = alias
	}

	// State-qualified alias: promotes the base when the qualifier expands the
	// name ("atletico" + "mg" → "atletico mineiro") and is a no-op when the
	// qualifier is redundant ("flamengo" + "rj" → "flamengo").
	origExact := ""
	if state != "" {
		origExact = base + " " + state
		if exp, ok := stateAliases[origExact]; ok && exp != base {
			base = exp
		}
	}

	keys := []string{base}
	if state != "" {
		// keep the raw combined form as an extra key so that exact-form
		// queries ("Atletico-MG") and state-qualified matching keep working
		// even after promotion ("atletico mg" → base "atletico mineiro")
		if origExact != "" && origExact != base+" "+state {
			keys = append(keys, origExact)
		}
		keys = append(keys, base+" "+state)
	}
	return TeamKeys{Base: base, State: state, Keys: dedupKeys(keys)}
}

// WithFamily returns a copy of the key set augmented with the family root
// for clubs whose official name contains an ambiguous short name
// ("atletico mineiro" also indexes under "atletico"). Used only when
// indexing team occurrences, never for queries.
func (k TeamKeys) WithFamily() TeamKeys {
	root, ok := familyRoot[k.Base]
	if !ok {
		return k
	}
	keys := append(append([]string{}, k.Keys...), root)
	return TeamKeys{Base: k.Base, State: k.State, Keys: dedupKeys(keys)}
}

// stripGenericTokens removes generic club-type words from the edges of the
// token list until stable, keeping at least one token.
func stripGenericTokens(toks []string) string {
	changed := true
	for changed && len(toks) > 1 {
		changed = false
		if genericTokens[toks[0]] {
			toks = toks[1:]
			changed = true
		}
		if len(toks) > 1 && genericTokens[toks[len(toks)-1]] {
			toks = toks[:len(toks)-1]
			changed = true
		}
	}
	return strings.Join(toks, " ")
}

func dedupKeys(keys []string) []string {
	seen := make(map[string]bool, len(keys))
	out := keys[:0:0]
	for _, k := range keys {
		if k != "" && !seen[k] {
			seen[k] = true
			out = append(out, k)
		}
	}
	return out
}

// KeysIntersect reports whether two key sets share any key.
func KeysIntersect(a, b []string) bool {
	if len(a) == 0 || len(b) == 0 {
		return false
	}
	m := make(map[string]bool, len(b))
	for _, x := range b {
		m[x] = true
	}
	for _, x := range a {
		if m[x] {
			return true
		}
	}
	return false
}
