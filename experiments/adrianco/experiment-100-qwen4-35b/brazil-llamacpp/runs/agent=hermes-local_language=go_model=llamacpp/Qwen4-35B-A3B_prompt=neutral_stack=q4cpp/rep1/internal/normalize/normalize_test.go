package normalize

import "testing"

func TestStripAccents(t *testing.T) {
	cases := map[string]string{
		"São Paulo":   "Sao Paulo",
		"Grêmio":      "Gremio",
		"Atlético":    "Atletico",
		"Flamengo":    "Flamengo",
		"Avaí FC":     "Avai FC",
		"Fortaleza":   "Fortaleza",
		"Corinthians": "Corinthians",
	}
	for in, want := range cases {
		if got := StripAccents(in); got != want {
			t.Errorf("StripAccents(%q) = %q, want %q", in, got, want)
		}
	}
}

func TestNormalizeTeamKey(t *testing.T) {
	cases := []struct{ in, want string }{
		{"Palmeiras-SP", "palmeiras sp"},
		{"Palmeiras", "palmeiras"},
		{"palmeiras sp", "palmeiras sp"},
		{"América - MG", "america mg"},
		{"São Paulo FC", "sao paulo fc"},
		{"Nacional (URU)", "nacional uru"},
		{"América FC (Minas Gerais)", "america fc minas gerais"},
		{"Boavista Sport Club (antigo Esporte Clube Barreira) - RJ", "boavista sport club antigo esporte clube barreira rj"},
		{"Sport Club Corinthians Paulista", "sport club corinthians paulista"},
		{"  Flamengo-RJ  ", "flamengo rj"},
		// Same club, different spellings -> same key.
		{"Atlético-MG", "atletico mg"},
		{"Atletico-MG", "atletico mg"},
	}
	for _, c := range cases {
		if got := NormalizeTeamKey(c.in); got != c.want {
			t.Errorf("NormalizeTeamKey(%q) = %q, want %q", c.in, got, c.want)
		}
	}
	// Namesakes in different states must NOT collide.
	if NormalizeTeamKey("Atletico-MG") == NormalizeTeamKey("Atletico-PR") {
		t.Errorf("Atletico-MG and Atletico-PR must have different keys")
	}
}

func TestTeamMatches(t *testing.T) {
	type pair struct {
		query, team string
		want        bool
	}
	cases := []pair{
		{"Palmeiras", "Palmeiras-SP", true},
		{"palmeiras", "Palmeiras", true},
		{"Palmeiras-SP", "Palmeiras", true},
		{"Flamengo-RJ", "Flamengo", true},
		{"Corinthians", "Sport Club Corinthians Paulista", true},
		{"sao paulo", "São Paulo FC", true},
		{"São Paulo", "Sao Paulo", true},
		{"Santos", "Santos-SP", true},
		{"America", "América FC (Minas Gerais)", true},
		{"Nacional", "Nacional (URU)", true},
		{"Atletico-MG", "Atletico-MG", true},
		{"Atletico", "Atletico-MG", true},
		// Namesakes in different states must not match.
		{"Atletico-MG", "Atletico-PR", false},
		{"Atletico-PR", "Atletico-MG", false},
		{"Botafogo-RJ", "Botafogo-SP", false},
		// negative cases
		{"Flamengo", "Fluminense", false},
		{"Palmeiras", "Sao Paulo", false},
		{"", "Flamengo", false},
		{"Santos", "Internacional", false},
	}
	for _, c := range cases {
		if got := TeamMatches(c.query, c.team); got != c.want {
			t.Errorf("TeamMatches(%q, %q) = %v, want %v", c.query, c.team, got, c.want)
		}
	}
}

func TestCompetitionMatches(t *testing.T) {
	cases := []struct {
		have, want string
		ok         bool
	}{
		{"Brasileirão", "brasileirao", true},
		{"Brasileirão (2003-2019)", "Brasileirao", true},
		{"Copa Libertadores", "libertadores", true},
		{"Copa do Brasil", "copa do brasil", true},
		{"Serie A", "serie a", true},
		{"Brasileirão", "serie b", false},
		{"Copa do Brasil", "libertadores", false},
	}
	for _, c := range cases {
		if got := CompetitionMatches(c.have, c.want); got != c.ok {
			t.Errorf("CompetitionMatches(%q, %q) = %v, want %v", c.have, c.want, got, c.ok)
		}
	}
}
