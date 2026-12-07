// Package store loads the Brazilian soccer CSV datasets and provides the
// query engine (matches, teams, players, standings, statistics, knowledge
// graph) that backs the MCP server tools.
//
// Team-name normalization is the core data-quality concern: the datasets use
// inconsistent naming ("Palmeiras-SP" vs "Palmeiras", "Sao Paulo" vs
// "São Paulo", "Atletico Mineiro" vs "Atletico-MG", "America MG" vs
// "America - MG", ...). NameResolver canonicalizes every variant to a single
// key per club while keeping genuinely distinct clubs apart (Atlético-MG vs
// Atlético-PR, América-MG vs América-RN, Botafogo-RJ vs Botafogo-PB vs
// Botafogo-SP). The resolution is data-driven: ambiguity is detected from the
// set of state suffixes observed across the whole corpus.
package store

import (
	"sort"
	"strings"
)

// brazilianStates is the set of the 27 Brazilian federative unit codes.
// A trailing two-letter token is only treated as a state suffix when it is
// one of these AND is separated from the base name by a space or a dash
// (so club names like "Tupi" whose last two letters happen to be "PI" are
// left untouched).
var brazilianStates = map[string]bool{
	"AC": true, "AL": true, "AP": true, "AM": true, "BA": true, "CE": true,
	"DF": true, "ES": true, "GO": true, "MA": true, "MG": true, "MT": true,
	"MS": true, "PA": true, "PB": true, "PE": true, "PI": true, "PR": true,
	"RJ": true, "RN": true, "RO": true, "RR": true, "RS": true, "SC": true,
	"SE": true, "SP": true, "TO": true,
}

// teamAliases maps normalized full-name variants to canonical keys. These are
// the cases that generic state-suffix stripping cannot resolve (full names
// without a state suffix, or spellings that differ between datasets).
var teamAliases = map[string]string{
	// Atlético / Athletico family (note: "athletico" is folded to "atletico"
	// during normalization, so only one spelling needs an entry here).
	"atletico paranaense": "atletico-pr",
	"atletico mineiro":    "atletico-mg",
	"atletico goianiense": "atletico-go",
	"atletico goias":      "atletico-go",
	"atletico acreano":    "atletico-ac",
	// Corinthians / São Paulo.
	"sport club corinthians paulista": "corinthians",
	"corinthians paulista":            "corinthians",
	"sao paulo fc":                    "sao paulo",
	// Recife clubs.
	"sport club do recife": "sport",
	"sport recife":         "sport",
	// Ceará.
	"ceara sporting club": "ceara",
	// América family.
	"america fc (minas gerais)": "america-mg",
	"america fc natal":          "america-rn",
	"america de natal":          "america-rn",
	// Bragantino.
	"red bull bragantino": "bragantino-sp",
	// Vasco.
	"vasco": "vasco da gama",
	// Bahia.
	"ec bahia": "bahia",
	// Fortaleza.
	"fortaleza fc": "fortaleza",
	"fortaleza ec": "fortaleza",
	// Juventude / Vitória.
	"ec Juventude": "juventude", // folded to lowercase at init below
	"ec vitoria":   "vitoria",
	"vitoria ec":   "vitoria",
	// Náutico.
	"nautico capibaribe": "nautico",
	// Portuguesa.
	"portuguesa desportos": "portuguesa",
	// Remo.
	"clube do remo": "remo",
	// Novorizontino.
	"gremio novorizontino": "novorizontino",
	// Misc full-name variants.
	"campinense clube":                 "campinense",
	"floresta ec":                      "floresta",
	"ad confianca":                     "confianca",
	"macae esporte fc":                 "macae esporte",
	"madureira ec":                     "madureira",
	"gremio porto alegrense":           "gremio",
	"gremio foot ball porto alegrense": "gremio",
	"clube regatas do gremio":          "gremio",
	"internaional de porto alegre":     "internacional", // (typo guard, harmless)
	"sc internacional":                 "internacional",
	"internacional porto alegre":       "internacional",
	"santos fc":                        "santos",
	"flamengo football club":           "flamengo",
	"clube de regatas botafogo":        "botafogo-rj",
	"botafogo de futebol e regatas":    "botafogo-rj",
	"vasco da gama":                    "vasco da gama",
	"cruzeiro esporte clube":           "cruzeiro",
	"esporte clube bahia":              "bahia",
	"ec bahia da Salvador":             "bahia",
}

// displayOverrides gives curated display names for canonical keys whose
// automatic fallback (most frequent raw variant or title-casing) would lose
// accents or produce awkward casing.
var displayOverrides = map[string]string{
	"sao paulo":       "São Paulo",
	"gremio":          "Grêmio",
	"ceara":           "Ceará",
	"goias":           "Goiás",
	"vitoria":         "Vitória",
	"nautico":         "Náutico",
	"avai":            "Avaí",
	"criciuma":        "Criciúma",
	"cuiaba":          "Cuiabá",
	"parana":          "Paraná",
	"sampaio correa":  "Sampaio Corrêa",
	"santo andre":     "Santo André",
	"sao bernardo":    "São Bernardo",
	"sao caetano":     "São Caetano",
	"sao bento":       "São Bento",
	"sao luiz":        "São Luiz",
	"sao jose":        "São José",
	"sao raimundo":    "São Raimundo",
	"sao francisco":   "São Francisco",
	"atletico-mg":     "Atlético-MG",
	"atletico-pr":     "Athletico-PR",
	"atletico-go":     "Atlético-GO",
	"atletico-ac":     "Atlético-AC",
	"atletico-es":     "Atlético-ES",
	"atletico-ba":     "Atlético-BA",
	"america-mg":      "América-MG",
	"america-rn":      "América-RN",
	"botafogo-rj":     "Botafogo-RJ",
	"botafogo-pb":     "Botafogo-PB",
	"botafogo-sp":     "Botafogo-SP",
	"vasco da gama":   "Vasco da Gama",
	"rio branco-ac":   "Rio Branco-AC",
	"rio branco-es":   "Rio Branco-ES",
	"ypiranga-rs":     "Ypiranga-RS",
	"ypiranga-ap":     "Ypiranga-AP",
	"bragantino-sp":   "Bragantino-SP",
	"bragantino-pa":   "Bragantino-PA",
	"operario-pr":     "Operário-PR",
	"operario-mt":     "Operário-MT",
	"operario-ms":     "Operário-MS",
	"sao raimundo-pa": "São Raimundo-PA",
	"sao raimundo-rr": "São Raimundo-RR",
	"comercial-pi":    "Comercial-PI",
	"comercial-ms":    "Comercial-MS",
	"guarani-sp":      "Guarani-SP",
	"guarani-ce":      "Guarani-CE",
	"flamengo":        "Flamengo",
	"palmeiras":       "Palmeiras",
	"corinthians":     "Corinthians",
	"santos":          "Santos",
	"fluminense":      "Fluminense",
	"internacional":   "Internacional",
	"bahia":           "Bahia",
	"cruzeiro":        "Cruzeiro",
	"fortaleza":       "Fortaleza",
	"coritiba":        "Coritiba",
	"figueirense":     "Figueirense",
	"joinville":       "Joinville",
	"londrina":        "Londrina",
	"paysandu":        "Paysandu",
	"ponte preta":     "Ponte Preta",
	"portuguesa":      "Portuguesa",
	"chapecoense":     "Chapecoense",
	"remo":            "Remo",
	"sport":           "Sport",
	"novorizontino":   "Novorizontino",
	"santa cruz":      "Santa Cruz",
	"sao jose-pa":     "São José-PA",
	"sao jose-rs":     "São José-RS",
	"atletico":        "Athletico",
}

// smallWords stay lowercase in title-cased display names (Portuguese
// connectives), unless they are the first word.
var smallWords = map[string]bool{
	"da": true, "de": true, "do": true, "das": true, "dos": true, "e": true,
}

// accentWords restores common accents lost during canonicalization, for the
// title-case fallback.
var accentWords = map[string]string{
	"sao": "São", "jose": "José", "andre": "André", "luis": "Luís",
}

func init() {
	// The alias table intentionally contains one mixed-case entry for
	// readability; normalize its keys so lookups are case-insensitive.
	normalized := make(map[string]string, len(teamAliases))
	for k, v := range teamAliases {
		normalized[strings.ToLower(k)] = v
	}
	teamAliases = normalized
}

// StripAccents removes diacritic marks from Latin-script characters
// ("São Paulo" -> "Sao Paulo") using the accentFold table (dependency-free
// replacement for unicode/norm). Characters outside the table are kept.
func StripAccents(s string) string {
	ascii := true
	for i := 0; i < len(s); i++ {
		if s[i] >= 0x80 {
			ascii = false
			break
		}
	}
	if ascii {
		return s
	}
	var b strings.Builder
	b.Grow(len(s))
	for _, r := range s {
		if base, ok := accentFold[r]; ok {
			b.WriteRune(base)
			continue
		}
		b.WriteRune(r)
	}
	return b.String()
}

func collapseSpaces(s string) string {
	return strings.Join(strings.Fields(s), " ")
}

// cleanRaw trims whitespace/BOM and removes "(antigo ...)" annotations that
// appear in the Copa do Brasil data (e.g. "Boavista Sport Club (antigo
// Esporte Clube Barreira) - RJ").
func cleanRaw(raw string) string {
	s := strings.TrimSpace(raw)
	s = strings.TrimPrefix(s, "\ufeff")
	for {
		i := strings.Index(strings.ToLower(s), "(antigo")
		if i < 0 {
			break
		}
		j := strings.Index(s[i:], ")")
		if j < 0 {
			s = strings.TrimSpace(s[:i])
			break
		}
		s = strings.TrimSpace(s[:i] + " " + s[i+j+1:])
	}
	return s
}

func isStateSeparator(b byte) bool {
	return b == ' ' || b == '\t' || b == '-'
}

// splitTeamName splits a raw team name into (normalized base, state).
//
// The base is lowercase, accent-stripped, with internal whitespace collapsed
// and dots replaced by spaces. The state is the trailing Brazilian federative
// unit code when the name ends with "-XX", " - XX" or " XX" (XX from
// brazilianStates) and the two letters are preceded by a separator, so names
// like "Tupi" (ending in the letters of "PI") are not mangled.
func splitTeamName(raw string) (base, state string) {
	s := cleanRaw(raw)
	n := len(s)
	if n >= 3 {
		c1, c2 := s[n-2], s[n-1]
		if isASCIILetter(c1) && isASCIILetter(c2) {
			st := strings.ToUpper(s[n-2:])
			if brazilianStates[st] && isStateSeparator(s[n-3]) {
				state = st
				s = strings.TrimRight(s[:n-2], " \t-")
			}
		}
	}
	b := strings.ToLower(StripAccents(s))
	b = strings.ReplaceAll(b, "athletico", "atletico")
	b = strings.ReplaceAll(b, ".", " ")
	b = collapseSpaces(b)
	return b, state
}

func isASCIILetter(b byte) bool {
	return (b >= 'a' && b <= 'z') || (b >= 'A' && b <= 'Z')
}

// NameResolver canonicalizes team-name variants to stable keys. It must be
// built from the full corpus of raw team names first (ambiguity detection is
// data-driven), then used for both data loading and query resolution.
//
// Resolution rules, in order:
//  1. A known alias (full name, FIFA-style name) maps directly to its key.
//  2. A name with no state suffix, or whose base has at most one state in the
//     corpus, resolves to the base ("Palmeiras-SP" and "Palmeiras" -> "palmeiras").
//  3. A base seen with multiple states keeps its state when the state
//     identifies a genuinely distinct club (second state >= 15 occurrences,
//     or no bare usage with a clear minority state): "America-MG" vs
//     "America-RN", "Atletico-MG" vs "Atletico-PR", "Botafogo-RJ/-PB/-SP".
//  4. When one state dominates (>= 90% of suffixed uses, minority < 15) the
//     state is dropped entirely: "Flamengo-RJ"/"Flamengo" -> "flamengo".
//  5. A bare name whose base is state-required binds to the dominant state
//     when clear (>= 60%): bare "Botafogo" -> "botafogo-rj".
type NameResolver struct {
	statesByName map[string]map[string]int // base -> state -> occurrences
	bareByName   map[string]int            // base -> bare occurrences
	displayCount map[string]map[string]int // canonical -> cleaned raw variant -> count
	displayBest  map[string]string         // canonical -> best display variant
}

// NewNameResolver builds the resolver from every raw team name in the corpus.
func NewNameResolver(raws []string) *NameResolver {
	r := &NameResolver{
		statesByName: make(map[string]map[string]int),
		bareByName:   make(map[string]int),
		displayCount: make(map[string]map[string]int),
		displayBest:  make(map[string]string),
	}
	for _, raw := range raws {
		base, st := splitTeamName(raw)
		if base == "" {
			continue
		}
		if _, aliased := teamAliases[base]; aliased {
			continue // aliased names do not contribute to ambiguity stats
		}
		if st != "" {
			if r.statesByName[base] == nil {
				r.statesByName[base] = make(map[string]int)
			}
			r.statesByName[base][st]++
		} else {
			r.bareByName[base]++
		}
	}
	// Second pass: track the most frequent cleaned raw variant per canonical
	// key for display purposes (accents preserved).
	for _, raw := range raws {
		canon := r.Canonical(raw)
		if canon == "" {
			continue
		}
		cleaned := cleanRaw(raw)
		if _, st := splitTeamName(raw); st != "" {
			cleaned = strings.TrimRight(cleaned, " \t-")
		}
		if r.displayCount[canon] == nil {
			r.displayCount[canon] = make(map[string]int)
		}
		r.displayCount[canon][cleaned]++
	}
	for canon, variants := range r.displayCount {
		best, bestCount := "", -1
		keys := make([]string, 0, len(variants))
		for k := range variants {
			keys = append(keys, k)
		}
		sort.Strings(keys)
		for _, k := range keys {
			// Prefer more frequent; tie-break toward the longer (more
			// complete) variant, then alphabetically for determinism.
			if variants[k] > bestCount || (variants[k] == bestCount && len(k) > len(best)) {
				best, bestCount = k, variants[k]
			}
		}
		r.displayBest[canon] = best
	}
	return r
}

func (r *NameResolver) topState(base string) (state string, count, total int) {
	sc := r.statesByName[base]
	if len(sc) == 0 {
		return "", 0, 0
	}
	for st, n := range sc {
		total += n
		if n > count || (n == count && st < state) {
			state, count = st, n
		}
	}
	return state, count, total
}

func (r *NameResolver) secondStateCount(base string) int {
	sc := r.statesByName[base]
	if len(sc) < 2 {
		return 0
	}
	second := 0
	for st, n := range sc {
		if n > second && st != r.dominantState(base) {
			second = n
		}
	}
	return second
}

func (r *NameResolver) dominantState(base string) string {
	st, _, _ := r.topState(base)
	return st
}

// Canonical returns the canonical key for a raw team name (see NameResolver
// docs for the rules). The result is always lowercase.
func (r *NameResolver) Canonical(raw string) string {
	base, st := splitTeamName(raw)
	if base == "" {
		return ""
	}
	if aliased, ok := teamAliases[base]; ok {
		return aliased
	}
	if st == "" {
		if len(r.statesByName[base]) > 1 {
			top, n, total := r.topState(base)
			second := r.secondStateCount(base)
			if float64(n)/float64(total) >= 0.90 && second < 15 {
				return base // dominant-state merge (e.g. flamengo)
			}
			if float64(n)/float64(total) >= 0.60 {
				return base + "-" + strings.ToLower(top) // bare binds to dominant state
			}
		}
		return base
	}
	// Suffixed variant.
	sc := r.statesByName[base]
	if len(sc) <= 1 {
		return base // single state (or none): suffix is redundant
	}
	_, n, total := r.topState(base)
	second := r.secondStateCount(base)
	if r.bareByName[base] > 0 && float64(n)/float64(total) >= 0.90 && second < 15 {
		return base // dominant-state merge
	}
	return base + "-" + strings.ToLower(st)
}

// Display returns a human-readable name for a canonical key: a curated
// override, else the most frequent raw variant seen in the data, else a
// title-cased form of the key.
func (r *NameResolver) Display(canonical string) string {
	if d, ok := displayOverrides[canonical]; ok {
		return d
	}
	if d, ok := r.displayBest[canonical]; ok && d != "" {
		return d
	}
	return TitleCaseTeam(canonical)
}

// TitleCaseTeam produces a readable name from a canonical key: words are
// title-cased (Portuguese connectives stay lowercase), common accents are
// restored, and a trailing two-letter state part is uppercased.
func TitleCaseTeam(canonical string) string {
	parts := strings.Split(canonical, "-")
	name, state := canonical, ""
	if len(parts) > 1 && len(parts[len(parts)-1]) == 2 {
		name = strings.Join(parts[:len(parts)-1], " ")
		state = strings.ToUpper(parts[len(parts)-1])
	}
	words := strings.Fields(name)
	for i, w := range words {
		lw := strings.ToLower(w)
		if acc, ok := accentWords[lw]; ok {
			words[i] = acc
			continue
		}
		if i > 0 && smallWords[lw] {
			words[i] = lw
			continue
		}
		words[i] = strings.ToUpper(w[:1]) + w[1:]
	}
	out := strings.Join(words, " ")
	if state != "" {
		out += "-" + state
	}
	return out
}
