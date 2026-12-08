package normalize

import (
	"strings"
	"testing"
)

func TestNormalizeTeamKeyVariants(t *testing.T) {
	cases := []struct {
		raw string
		key string
	}{
		// State suffix forms across the files.
		{"Palmeiras-SP", "palmeiras"},
		{"Palmeiras - SP", "palmeiras"},
		{"Palmeiras", "palmeiras"},
		{"Flamengo-RJ", "flamengo"},
		{"Flamengo - RJ", "flamengo"},
		{"Flamengo", "flamengo"},
		{"Corinthians-SP", "corinthians"},
		{"Corinthians - SP", "corinthians"},
		{"Corinthians", "corinthians"},
		{"Santos-SP", "santos"},
		{"Santos - SP", "santos"},
		{"Santos", "santos"},
		{"Sao Paulo-SP", "sao-paulo"},
		{"Sao Paulo", "sao-paulo"},
		{"Gremio-RS", "gremio"},
		{"Gremio RS", "gremio"},
		{"Grêmio", "gremio"},
		{"Vasco da Gama-RJ", "vasco"},
		{"Vasco da Gama - RJ", "vasco"},
		{"Vasco Da Gama RJ", "vasco"},
		{"Vasco", "vasco"},
		{"Sport-PE", "sport"},
		{"Sport - PE", "sport"},
		{"Sport", "sport"},
		{"Sport Recife", "sport"},
		{"Sport Club do Recife", "sport"},
		{"Cruzeiro-MG", "cruzeiro"},
		{"Cruzeiro", "cruzeiro"},
		{"Internacional-RS", "internacional"},
		{"Fluminense-RJ", "fluminense"},
		{"Fluminense", "fluminense"},
		{"Bahia-BA", "bahia"},
		{"Ceara-CE", "ceara"},
		{"Ceará", "ceara"},
		{"Fortaleza-CE", "fortaleza"},
		{"Goias-GO", "goias"},
		{"Chapecoense-SC", "chapecoense"},
		{"Avai-SC", "avai"},
		{"Avaí", "avai"},
		{"Csa-AL", "csa"},

		// Distinct clubs that must NOT merge with the big clubs.
		{"Botafogo-RJ", "botafogo"},
		{"Botafogo - PB", "botafogo-pb"},
		{"Botafogo PB", "botafogo-pb"},
		{"Botafogo SP", "botafogo-sp"},
		{"Flamengo - PI", "flamengo-pi"},
		{"Flamengo do Piauí - PI", "flamengo-pi"},
		{"Santos - AP", "santos-ap"},
		{"Santos AP", "santos-ap"},
		{"Santos Laguna", "santos-laguna"},
		{"Fluminense de Feira - BA", "fluminense-de-feira"},
		{"Fluminense PI", "fluminense-pi"},
		{"Gremio Novorizontino", "gremio-novorizontino"},
		{"Gremio Anapolis", "gremio-anapolis"},
		{"America FC Natal", "america-rn"},
		{"America RN", "america-rn"},

		// Vitória family: bare name and the spurious ES tag both mean Vitória-BA;
		// Vitória da Conquista is a different club and stays distinct.
		{"Vitória", "vitoria-ba"},
		{"Vitoria", "vitoria-ba"},
		{"Vitoria-BA", "vitoria-ba"},
		{"Vitória ES", "vitoria-ba"},
		{"Vitoria da Conquista", "vitoria-da-conquista"},
		// The historical file tags EC Bahia with "BH" in some seasons.
		{"Bahia BH", "bahia"},
		{"Bahia-BA", "bahia"},

		// América-MG variants (one club, many spellings).
		{"America-MG", "america-mg"},
		{"America - MG", "america-mg"},
		{"America MG", "america-mg"},
		{"América-MG", "america-mg"},
		{"América FC (Minas Gerais)", "america-mg"},

		// Atlético-MG ("Galo") is a DIFFERENT Belo Horizonte club from América-MG.
		{"Atlético-MG", "atletico-mg"},
		{"Atlético Mineiro", "atletico-mg"},
		{"Clube Atlético Mineiro", "atletico-mg"},

		// Athletico-PR variants.
		{"Athletico-PR", "athletico-pr"},
		{"Athletico Paranaense - PR", "athletico-pr"},
		{"Athletico Paranaense", "athletico-pr"},
		{"Atlético Paranaense", "athletico-pr"},
		{"Athletico", "athletico-pr"}, // bare form in the Libertadores file

		// Libertadores international clubs keep country qualifiers.
		{"Nacional (URU)", "nacional-uru"},
		{"Nacional (PAR)", "nacional-par"},
		{"Barcelona-EQU", "barcelona-equ"},
		{"Olimpia-PAR", "olimpia-par"},
		{"Boca Juniors", "boca-juniors"},
		{"Sport Boys", "sport-boys"},
		{"Sporting Cristal", "sporting-cristal"},

		// Long tail keeps a stable descriptive key.
		{"Boavista Sport Club (antigo Esporte Clube Barreira) - RJ", "boavista-sport-club-rj"},
		{"Desportiva - ES", "desportiva-es"},
		{"Desportiva Ferroviaria - ES", "desportiva-ferroviaria-es"},
		{"Operario Ferroviario Esporte C - PR", "operario-ferroviario-esporte-c-pr"},
		{"Sao Jose - POA", "sao-jose-poa"},
		{"Portuguesa-SP", "portuguesa"},
		{"Portuguesa Desportos", "portuguesa"},
		{"Americano - RJ", "americano-rj"},
		{"Americano RJ", "americano-rj"},
		{"Athletic Club MG", "athletic-club-mg"},

		// Empty / junk input degrades gracefully.
		{"", ""},
		{"   ", ""},
	}

	for _, c := range cases {
		key, _ := NormalizeTeamKey(c.raw)
		if key != c.key {
			t.Errorf("NormalizeTeamKey(%q) = %q, want %q", c.raw, key, c.key)
		}
	}
}

func TestNormalizeTeamKeyDisplay(t *testing.T) {
	cases := []struct{ raw, display string }{
		{"São Paulo FC", "São Paulo"},
		{"Grêmio", "Grêmio"},
		{"América-MG", "América-MG"},
		{"Atlético-MG", "Atlético-MG"},
		{"Atlético Mineiro", "Atlético-MG"},
		{"Athletico-PR", "Athletico-PR"},
		{"Vasco da Gama", "Vasco da Gama"},
		{"Sport Recife", "Sport Recife"},
		{"Botafogo-PB", "Botafogo-PB"},
		{"Nacional (URU)", "Nacional (URU)"},
	}
	for _, c := range cases {
		_, display := NormalizeTeamKey(c.raw)
		if display != c.display {
			t.Errorf("NormalizeTeamKey(%q) display = %q, want %q", c.raw, display, c.display)
		}
	}
}

func TestFoldAccents(t *testing.T) {
	cases := []struct{ in, want string }{
		{"São Paulo", "Sao Paulo"},
		{"Grêmio", "Gremio"},
		{"Avaí", "Avai"},
		{"Fluminense", "Fluminense"},
		{"Corinthians", "Corinthians"},
		{"Fortaleza Esporte Clube", "Fortaleza Esporte Clube"},
		{"Maracanã", "Maracana"},
		{"Botafogo-PB", "Botafogo-PB"},
	}
	for _, c := range cases {
		if got := FoldAccents(c.in); got != c.want {
			t.Errorf("FoldAccents(%q) = %q, want %q", c.in, got, c.want)
		}
	}
}

func TestParseDate(t *testing.T) {
	okCases := []struct {
		in   string
		want string // YYYY-MM-DD
	}{
		{"2023-09-24", "2023-09-24"},
		{"2012-05-19 18:30:00", "2012-05-19"},
		{"29/03/2003", "2003-03-29"},
		{"01/01/2019", "2019-01-01"},
		{"2019-08-25T16:00:00", "2019-08-25"},
	}
	for _, c := range okCases {
		got, ok := ParseDate(c.in)
		if !ok {
			t.Errorf("ParseDate(%q) failed", c.in)
			continue
		}
		if got.Format("2006-01-02") != c.want {
			t.Errorf("ParseDate(%q) = %s, want %s", c.in, got.Format("2006-01-02"), c.want)
		}
	}
	badCases := []string{"", "NA", "-", "not a date", "31/31/2003"}
	for _, in := range badCases {
		if _, ok := ParseDate(in); ok {
			t.Errorf("ParseDate(%q) should fail", in)
		}
	}
}

func TestParseSeason(t *testing.T) {
	cases := []struct {
		in   string
		want int
	}{
		{"2019", 2019},
		{" 2003 ", 2003},
		{"NA", 0},
		{"", 0},
		{"junk", 0},
	}
	for _, c := range cases {
		if got := ParseSeason(c.in); got != c.want {
			t.Errorf("ParseSeason(%q) = %d, want %d", c.in, got, c.want)
		}
	}
}

func TestParseGoals(t *testing.T) {
	cases := []struct {
		in   string
		want int
		ok   bool
	}{
		{"2", 2, true},
		{"2.0", 2, true},
		{"0", 0, true},
		{"", 0, false},
		{"NA", 0, false},
	}
	for _, c := range cases {
		got, ok := ParseGoals(c.in)
		if got != c.want || ok != c.ok {
			t.Errorf("ParseGoals(%q) = (%d, %v), want (%d, %v)", c.in, got, ok, c.want, c.ok)
		}
	}
}

func TestSplitQualifierKeepsNonCodes(t *testing.T) {
	// "Sport Boys" must keep "boys" (not a state/country code).
	key, _ := NormalizeTeamKey("Sport Boys")
	if !strings.Contains(key, "boys") {
		t.Errorf(`NormalizeTeamKey("Sport Boys") = %q, expected "boys" retained`, key)
	}
}
