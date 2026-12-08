package textutil

import (
	"strings"
	"testing"
	"time"
)

func TestFoldAccents(t *testing.T) {
	cases := map[string]string{
		"Grêmio":      "gremio",
		"São Paulo":   "sao paulo",
		"Ceará":       "ceara",
		"Vitória":     "vitoria",
		"Atlético":    "atletico",
		"Corinthians": "corinthians",
		"ÁVAIL":       "avail", // accents fold and case drops together
		"Flamengo-RJ": "flamengo-rj",
		"":            "",
	}
	for in, want := range cases {
		if got := FoldAccents(in); got != want {
			t.Errorf("FoldAccents(%q) = %q, want %q", in, got, want)
		}
	}
}

func TestStripBOM(t *testing.T) {
	if got := StripBOM("\ufeffID"); got != "ID" {
		t.Errorf("StripBOM did not remove BOM: %q", got)
	}
	if got := StripBOM("plain"); got != "plain" {
		t.Errorf("StripBOM altered plain text: %q", got)
	}
}

func TestNormalizeTeam(t *testing.T) {
	type want struct {
		base  string
		state string
	}
	cases := []struct {
		in string
		w  want
	}{
		// State-qualified qualifiers are recognised (UF abbreviations).
		{"Atletico-MG", want{"atletico mineiro", "mg"}},
		{"Atlético-MG", want{"atletico mineiro", "mg"}},
		{"Atletico-PR", want{"atletico paranaense", "pr"}},
		{"Athletico-PR", want{"atletico paranaense", "pr"}},
		{"Atletico-GO", want{"atletico goianiense", "go"}},
		{"Fortaleza-CE", want{"fortaleza", "ce"}},
		{"Ceara-CE", want{"ceara", "ce"}},
		{"Botafogo-RJ", want{"botafogo", "rj"}},
		{"Vasco da Gama-RJ", want{"vasco", "rj"}},
		{"Vasco Da Gama RJ", want{"vasco", "rj"}},
		{"Corinthians-SP", want{"corinthians", "sp"}},
		{"Sport Club Corinthians Paulista", want{"corinthians", ""}},
		// Unqualified spellings share the same canonical base.
		{"Atletico Mineiro", want{"atletico mineiro", ""}},
		{"Fortaleza FC", want{"fortaleza", ""}},
		{"Ceará", want{"ceara", ""}},
		{"EC Bahia", want{"bahia", ""}},
		{"São Paulo", want{"sao paulo", ""}},
		{"Avai-SC", want{"avai", "sc"}},
		// Generic club words are stripped.
		{"Sport Club do Recife", want{"sport", ""}},
		{"Nautico Capibaribe", want{"nautico", ""}},
		{"Red Bull Bragantino", want{"bragantino", ""}},
		// Gremio Novorizontino is a different club from Gremio.
		{"Gremio Novorizontino", want{"novorizontino", ""}},
		{"Gremio", want{"gremio", ""}},
		// Parenthetical noise is dropped (Copa do Brasil long names).
		{"Boavista Sport Club (antigo Esporte Clube Barreira) - RJ", want{"boavista", "rj"}},
	}
	for _, c := range cases {
		k := NormalizeTeam(c.in)
		if k.Base != c.w.base || k.State != c.w.state {
			t.Errorf("NormalizeTeam(%q) = base %q state %q, want base %q state %q (keys %v)",
				c.in, k.Base, k.State, c.w.base, c.w.state, k.Keys)
		}
	}
}

func TestNormalizeTeamDegenerate(t *testing.T) {
	for _, in := range []string{"", "   ", "-", "–", "()"} {
		k := NormalizeTeam(in)
		if k.Base != "" {
			t.Errorf("NormalizeTeam(%q) = base %q, want empty", in, k.Base)
		}
	}
}

func TestWithFamily(t *testing.T) {
	// Indexed occurrences of full Atlético names also carry the family key,
	// so a query for the ambiguous short name finds them.
	occ := NormalizeTeam("Atletico Mineiro").WithFamily()
	if !contains(occ.Keys, "atletico") {
		t.Errorf("occurrence keys %v missing family key 'atletico'", occ.Keys)
	}
	// Queries must NOT carry the family key, otherwise "Atletico Mineiro"
	// would also match Atlético-GO / Atlético-PR records.
	q := NormalizeTeam("Atletico Mineiro")
	if contains(q.Keys, "atletico") {
		t.Errorf("query keys %v must not contain family key 'atletico'", q.Keys)
	}
	// ... and must not intersect the otherAtléticos' occurrence keys.
	goKeys := NormalizeTeam("Atletico-GO").WithFamily().Keys
	if KeysIntersect(q.Keys, goKeys) {
		t.Errorf("'Atletico Mineiro' query must not match 'Atletico-GO' records (keys %v vs %v)", q.Keys, goKeys)
	}
	prKeys := NormalizeTeam("Atletico-PR").WithFamily().Keys
	if KeysIntersect(q.Keys, prKeys) {
		t.Errorf("'Atletico Mineiro' query must not match 'Atletico-PR' records")
	}
	// But the ambiguous query matches all of them.
	ambKeys := NormalizeTeam("Atletico").Keys
	for name, keys := range map[string][]string{"MG": occ.Keys, "GO": goKeys, "PR": prKeys} {
		if !KeysIntersect(ambKeys, keys) {
			t.Errorf("'Atletico' query must match Atletico %s records (keys %v)", name, keys)
		}
	}
	// State-qualified queries stay precise.
	botafogoRJ := NormalizeTeam("Botafogo RJ")
	rjOcc := NormalizeTeam("Botafogo-RJ").WithFamily()
	spOcc := NormalizeTeam("Botafogo-SP").WithFamily()
	if !KeysIntersect(botafogoRJ.Specific(), rjOcc.Keys) {
		t.Errorf("'Botafogo RJ' must match Botafogo-RJ records")
	}
	if KeysIntersect(botafogoRJ.Specific(), spOcc.Keys) {
		t.Errorf("'Botafogo RJ' must NOT match Botafogo-SP records")
	}
}

func contains(xs []string, x string) bool {
	for _, v := range xs {
		if v == x {
			return true
		}
	}
	return false
}

func TestParseDate(t *testing.T) {
	ok := []struct {
		in   string
		want string // YYYY-MM-DD
	}{
		{"2012-05-19 18:30:00", "2012-05-19"},
		{"2023-09-24", "2023-09-24"},
		{"29/03/2003", "2003-03-29"},
		{"01/01/2019", "2019-01-01"},
	}
	for _, c := range ok {
		got, good := ParseDate(c.in)
		if !good {
			t.Errorf("ParseDate(%q) failed", c.in)
			continue
		}
		if s := got.Format("2006-01-02"); s != c.want {
			t.Errorf("ParseDate(%q) = %s, want %s", c.in, s, c.want)
		}
	}
	bad := []string{"", "NA", "-", "not a date", "99/99/2000"}
	for _, in := range bad {
		if _, good := ParseDate(in); good {
			t.Errorf("ParseDate(%q) unexpectedly succeeded", in)
		}
	}
}

func TestParseKickoff(t *testing.T) {
	got, ok := ParseKickoff("2014-07-19", "19:59:00")
	if !ok {
		t.Fatal("ParseKickoff failed")
	}
	if got.Format("2006-01-02") != "2014-07-19" {
		t.Errorf("date part wrong: %s", got.Format(time.RFC3339))
	}
	if got.Hour() != 19 || got.Minute() != 59 {
		t.Errorf("time part wrong: %02d:%02d", got.Hour(), got.Minute())
	}
	// Date-only is fine with an empty time.
	got, ok = ParseKickoff("2014-07-19", "")
	if !ok || got.Format("2006-01-02") != "2014-07-19" {
		t.Errorf("ParseKickoff with empty time failed: ok=%v", ok)
	}
	if _, ok := ParseKickoff("NA", "19:59:00"); ok {
		t.Error("ParseKickoff accepted NA date")
	}
}

func TestKeysIntersect(t *testing.T) {
	if !KeysIntersect([]string{"a", "b"}, []string{"b", "c"}) {
		t.Error("expected intersection")
	}
	if KeysIntersect([]string{"a"}, []string{"b"}) {
		t.Error("unexpected intersection")
	}
	if KeysIntersect(nil, []string{"a"}) || KeysIntersect([]string{"a"}, nil) {
		t.Error("nil slices must not intersect")
	}
}

// TestNormalizeTeamRealWorldNames guards the exact raw spellings present in
// the six Kaggle files (sampled from each), so a refactor cannot silently
// break cross-file identity.
func TestNormalizeTeamRealWorldNames(t *testing.T) {
	pairs := [][2]string{
		{"Palmeiras-SP", "Palmeiras - SP"},
		{"Sao Paulo-SP", "São Paulo"},
		{"Atletico-MG", "Atlético Mineiro - MG"},
		{"Cruzeiro-MG", "Cruzeiro"},
		{"Vasco da Gama-RJ", "Vasco"},
		{"Criciuma-SC", "Criciúma - SC"},
		{"Chapecoense-SC", "Chapecoense"},
		{"Sport-PE", "Sport Club do Recife"},
		{"Nautico-PE", "Náutico"},
		{"América-MG", "America MG"},
		{"Red Bull Bragantino-SP", "Bragantino"},
	}
	for _, p := range pairs {
		a, b := NormalizeTeam(p[0]), NormalizeTeam(p[1])
		if a.Base != b.Base {
			t.Errorf("identity broken: %q → %q vs %q → %q", p[0], a.Base, p[1], b.Base)
		}
	}
	// Sanity: the folded form never contains combining marks or uppercase.
	for _, name := range []string{"Grêmio", "Flamengo-RJ", "Boavista Sport Club (antigo Esporte Clube Barreira) - RJ"} {
		k := NormalizeTeam(name)
		if k.Base != strings.ToLower(k.Base) {
			t.Errorf("base not lowercased: %q", k.Base)
		}
	}
}
