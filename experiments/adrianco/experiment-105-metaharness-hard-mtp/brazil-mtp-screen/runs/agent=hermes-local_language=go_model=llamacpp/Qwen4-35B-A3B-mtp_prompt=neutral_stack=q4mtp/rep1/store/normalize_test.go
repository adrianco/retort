package store

import "testing"

// Feature: Team name normalization
// The datasets use inconsistent conventions ("Palmeiras-SP", "Palmeiras -
// SP", "Palmeiras", "São Paulo" vs "Sao Paulo", full names like "Sport Club
// Corinthians Paulista"); normalization must fold them onto canonical keys.

func TestNormalizeTeam_NameVariations(t *testing.T) {
	cases := []struct {
		name  string
		raw   string
		state string // per-row state column fallback
		base  string
		qual  string
	}{
		{"state suffix dash", "Palmeiras-SP", "", "palmeiras", "SP"},
		{"state suffix spaced", "Palmeiras - SP", "", "palmeiras", "SP"},
		{"no suffix", "Palmeiras", "", "palmeiras", ""},
		{"accent + suffix", "Grêmio-RS", "", "gremio", "RS"},
		{"accents folded", "São Paulo", "", "sao paulo", ""},
		{"no accents source", "Sao Paulo-SP", "", "sao paulo", "SP"},
		{"accent with space dash", "América - MG", "", "america", "MG"},
		{"no accent source", "America-MG", "", "america", "MG"},
		{"space separated state", "America MG", "", "america", "MG"},
		{"state column fallback", "Avaí", "SC", "avai", "SC"},
		{"invalid state column ignored", "Cruzeiro", "BH", "cruzeiro", ""},
		{"vasco da gama dash", "Vasco da Gama - RJ", "", "vasco", "RJ"},
		{"vasco da gama spaced", "Vasco Da Gama RJ", "", "vasco", "RJ"},
		{"vasco bare", "Vasco", "", "vasco", ""},
		{"full club name", "Sport Club Corinthians Paulista", "", "corinthians", ""},
		{"corinthians suffix", "Corinthians-SP", "", "corinthians", "SP"},
		{"atletico mineiro full", "Atlético Mineiro - MG", "", "atletico mineiro", "MG"},
		{"atletico mineiro no suffix", "Atletico Mineiro", "", "atletico mineiro", ""},
		{"athletico paranaense full", "Atlético Paranaense - PR", "", "atletico paranaense", "PR"},
		{"athletico spelling folded", "Athletico Paranaense", "", "atletico paranaense", ""},
		{"atletico goianiense distinct", "Atletico Goianiense", "", "atletico goianiense", ""},
		{"atletico mg suffix distinct", "Atletico-MG", "", "atletico", "MG"},
		{"atletico pr suffix distinct", "Atletico-PR", "", "atletico", "PR"},
		{"atletico pr suffix", "Athletico-PR", "", "atletico", "PR"},
		{"atletico go", "Atletico-GO", "", "atletico", "GO"},
		{"atletico nacional stays distinct", "Atlético Nacional", "", "atletico nacional", ""},
		{"initialism dotted", "C. R. B. - AL", "", "crb", "AL"},
		{"initialism spaced", "Crb - AL", "", "crb", "AL"},
		{"initialism plain", "CRB", "", "crb", ""},
		{"country paren", "Nacional (URU)", "", "nacional", "URU"},
		{"country dash", "Nacional-URU", "", "nacional", "URU"},
		{"state paren", "River (PI)", "", "river", "PI"},
		{"generic only name", "Sport-PE", "", "sport", "PE"},
		{"sport recife alias", "Sport Recife", "", "sport", ""},
		{"parenthetical dropped", "Boavista Sport Club (antigo Esporte Clube Barreira) - RJ", "", "boavista", "RJ"},
		{"apostrophe removed", "O'Higgins", "", "ohiggins", ""},
		{"trailing space", "Rentistas ", "", "rentistas", ""},
		{"piaui flamengo distinct", "Flamengo do Piauí - PI", "", "flamengo piaui", "PI"},
		{"flamengo rj", "Flamengo-RJ", "", "flamengo", "RJ"},
		{"red bull bragantino", "Red Bull Bragantino-SP", "", "red bull bragantino", "SP"},
		{"gremio sapucaiense", "Gremio Esportivo Sapucaiense - RS", "", "gremio sapucaiense", "RS"},
		{"poa qualifier", "Sao Jose - POA", "", "sao jose", "POA"},
		{"sao jose rs", "Sao Jose RS", "", "sao jose", "RS"},
		{"botafogo pb distinct from rj", "Botafogo - PB", "", "botafogo", "PB"},
		{"santos ap distinct from sp", "Santos - AP", "", "santos", "AP"},
		{"guarani juazeiro distinct", "Guarani de Juazeiro - CE", "", "guarani juazeiro", "CE"},
		{"fluminense de feira distinct", "Fluminense de Feira - BA", "", "fluminense feira", "BA"},
		{"independiente del valle", "Independiente Del Valle", "", "independiente valle", ""},
		{"digit kept in name", "4 de Julho - PI", "", "4 julho", "PI"},
		{"single letter dropped", "J. Malucelli - PR", "", "malucelli", "PR"},
		{"sete de setembro", "7 de Setembro - MS", "", "7 setembro", "MS"},
		{"empty input", "", "", "", ""},
	}

	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			got := NormalizeTeamWithState(tc.raw, tc.state)
			if got.Base != tc.base || got.Qual != tc.qual {
				t.Errorf("NormalizeTeamWithState(%q, %q) = {%q, %q}, want {%q, %q}",
					tc.raw, tc.state, got.Base, got.Qual, tc.base, tc.qual)
			}
		})
	}
}

// Scenario: A qualified query matches unqualified records and vice versa,
// but two different qualifiers never match (Flamengo-RJ is not Flamengo-PI).
func TestTeamRef_MatchingRules(t *testing.T) {
	cases := []struct {
		name  string
		query TeamRef
		rec   TeamRef
		want  bool
	}{
		{"qualified query, unqualified record", TeamRef{"palmeiras", "SP"}, TeamRef{"palmeiras", ""}, true},
		{"unqualified query, qualified record", TeamRef{"palmeiras", ""}, TeamRef{"palmeiras", "SP"}, true},
		{"exact", TeamRef{"palmeiras", "SP"}, TeamRef{"palmeiras", "SP"}, true},
		{"different qualifiers", TeamRef{"flamengo", "RJ"}, TeamRef{"flamengo", "PI"}, false},
		{"different bases", TeamRef{"palmeiras", ""}, TeamRef{"flamengo", ""}, false},
		{"qualifier vs different qualifier", TeamRef{"botafogo", "PB"}, TeamRef{"botafogo", "RJ"}, false},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			if got := tc.query.Matches(tc.rec); got != tc.want {
				t.Errorf("TeamRef%v.Matches(TeamRef%v) = %v, want %v", tc.query, tc.rec, got, tc.want)
			}
		})
	}
}

// Feature: Date parsing — ISO, ISO with time, Brazilian DD/MM/YYYY and
// placeholders must all be handled.
func TestParseDate_Formats(t *testing.T) {
	cases := []struct {
		input string
		want  string
		ok    bool
	}{
		{"2012-05-19 18:30:00", "2012-05-19", true},
		{"2023-09-24", "2023-09-24", true},
		{"29/03/2003", "2003-03-29", true},
		{"2013-02-12 20:15:00", "2013-02-12", true},
		{"NA", "", false},
		{"", "", false},
		{"not a date", "", false},
	}
	for _, tc := range cases {
		got, ok := ParseDate(tc.input)
		if got != tc.want || ok != tc.ok {
			t.Errorf("ParseDate(%q) = (%q, %v), want (%q, %v)", tc.input, got, ok, tc.want, tc.ok)
		}
	}
}

// Feature: Score parsing — integers, floats ("1.0") and placeholders
// ("NA", "-") used for unplayed matches.
func TestParseScore(t *testing.T) {
	cases := []struct {
		input string
		want  *int
	}{
		{"3", intPtr(3)},
		{"0", intPtr(0)},
		{"1.0", intPtr(1)},
		{"2.0", intPtr(2)},
		{"NA", nil},
		{"-", nil},
		{"", nil},
		{" 4 ", intPtr(4)},
	}
	for _, tc := range cases {
		got := ParseScore(tc.input)
		if (got == nil) != (tc.want == nil) {
			t.Errorf("ParseScore(%q) = %v, want %v", tc.input, got, tc.want)
			continue
		}
		if got != nil && *got != *tc.want {
			t.Errorf("ParseScore(%q) = %d, want %d", tc.input, *got, *tc.want)
		}
	}
}

func intPtr(n int) *int { return &n }

// Feature: Competition alias matching.
func TestCompetitionMatches_Aliases(t *testing.T) {
	cases := []struct {
		comp string
		q    string
		want bool
	}{
		{"Brasileirão Serie A", "Brasileirão", true},
		{"Brasileirão Serie A", "Serie A", true},
		{"Brasileirão Serie A", "Campeonato Brasileiro", true},
		{"Brasileirão", "Brasileirão", true},
		{"Brasileirão", "Serie A", true},
		{"Série B", "Brasileirão", false},
		{"Série B", "Série B", true},
		{"Série C", "Serie C", true},
		{"Copa Libertadores", "Libertadores", true},
		{"Copa Libertadores", "Copa do Brasil", false},
		{"Copa do Brasil", "copa do brasil", true},
		{"Copa do Brasil", "Brasileirão", false},
		{"", "anything", true}, // empty query matches all
	}
	for _, tc := range cases {
		if got := CompetitionMatches(tc.comp, tc.q); got != tc.want {
			t.Errorf("CompetitionMatches(%q, %q) = %v, want %v", tc.comp, tc.q, got, tc.want)
		}
	}
}

// Feature: Position groups for player filtering.
func TestPositionsForGroup(t *testing.T) {
	pos, ok := PositionsForGroup("forwards")
	if !ok || len(pos) != 6 {
		t.Errorf("PositionsForGroup(forwards) = %v, %v", pos, ok)
	}
	pos, ok = PositionsForGroup("goalkeeper")
	if !ok || len(pos) != 1 || pos[0] != "GK" {
		t.Errorf("PositionsForGroup(goalkeeper) = %v, %v", pos, ok)
	}
	if _, ok := PositionsForGroup("coach"); ok {
		t.Errorf("PositionsForGroup(coach) should not be known")
	}
}
