package store

import (
	"strings"
	"sync"
	"testing"
)

// testStore loads the real datasets once for the whole package's tests.
var (
	testOnce   sync.Once
	testStore  *Store
	testLoadEr error
)

func mustStore(t *testing.T) *Store {
	t.Helper()
	testOnce.Do(func() {
		testStore, testLoadEr = Load("../../data/kaggle")
	})
	if testLoadEr != nil {
		t.Fatalf("loading datasets: %v", testLoadEr)
	}
	if testStore == nil {
		t.Fatal("store is nil")
	}
	return testStore
}

func TestStripAccents(t *testing.T) {
	cases := []struct{ in, want string }{
		{"São Paulo", "Sao Paulo"},
		{"Grêmio", "Gremio"},
		{"Ceará", "Ceara"},
		{"Atlético-MG", "Atletico-MG"},
		{"Avaí", "Avai"},
		{"Flamengo", "Flamengo"}, // ASCII passes through untouched
		{"", ""},
		{"Corinthians Paulista", "Corinthians Paulista"},
	}
	for _, c := range cases {
		if got := StripAccents(c.in); got != c.want {
			t.Errorf("StripAccents(%q) = %q, want %q", c.in, got, c.want)
		}
	}
}

func TestNormalizeCompetition(t *testing.T) {
	cases := []struct{ in, want string }{
		{"Brasileirao", CompBrasileirao},
		{"brasileirão", CompBrasileirao},
		{"Serie A", CompBrasileirao},
		{"série a", CompBrasileirao},
		{"Campeonato Brasileiro", CompBrasileirao},
		{"Copa do Brasil", CompCopaDoBrasil},
		{"brazilian cup", CompCopaDoBrasil},
		{"Libertadores", CompLibertadores},
		{"Copa Libertadores", CompLibertadores},
		{"Serie B", CompSerieB},
		{"Serie C", CompSerieC},
		{"", ""},
		{"Premier League", ""},
	}
	for _, c := range cases {
		got, ok := NormalizeCompetition(c.in)
		if c.want == "" {
			if ok {
				t.Errorf("NormalizeCompetition(%q) = %q, want not-ok", c.in, got)
			}
			continue
		}
		if !ok || got != c.want {
			t.Errorf("NormalizeCompetition(%q) = %q (ok=%v), want %q", c.in, got, ok, c.want)
		}
	}
}

// TestTeamNameNormalization covers the spec's "Data Quality Notes": the
// datasets use state suffixes, bare names and full names, and the server must
// normalize them to one canonical key per club.
func TestTeamNameNormalization(t *testing.T) {
	st := mustStore(t)
	cases := []struct{ query, wantCanon string }{
		// State suffix vs bare name.
		{"Flamengo-RJ", "flamengo"},
		{"Flamengo", "flamengo"},
		{"Santos-SP", "santos"},
		{"Santos", "santos"},
		{"Palmeiras-SP", "palmeiras"},
		{"Palmeiras", "palmeiras"},
		// Accents.
		{"Atlético-MG", "atletico-mg"},
		{"Atletico-MG", "atletico-mg"},
		{"Atletico Mineiro", "atletico-mg"},
		{"São Paulo", "sao paulo"},
		{"Sao Paulo-SP", "sao paulo"},
		{"Ceará", "ceara"},
		{"Ceara Sporting Club", "ceara"},
		// Athletico/Atlético Paranaense variants.
		{"Athletico-PR", "atletico-pr"},
		{"Atletico Paranaense", "atletico-pr"},
		{"Athletico Paranaense - PR", "atletico-pr"},
		// América (two different clubs!).
		{"America - MG", "america-mg"},
		{"America-MG", "america-mg"},
		{"America MG", "america-mg"},
		{"América FC (Minas Gerais)", "america-mg"},
		{"América-RN", "america-rn"},
		{"America RN", "america-rn"},
		{"America FC Natal", "america-rn"},
		// Botafogo: three different clubs, must stay separate.
		{"Botafogo-RJ", "botafogo-rj"},
		{"Botafogo", "botafogo-rj"},
		{"Botafogo - PB", "botafogo-pb"},
		{"Botafogo SP", "botafogo-sp"},
		// Full names.
		{"Sport Club Corinthians Paulista", "corinthians"},
		{"Corinthians", "corinthians"},
		{"Sport-PE", "sport"},
		{"Sport Club do Recife", "sport"},
		{"Sport Recife", "sport"},
		{"Vasco", "vasco da gama"},
		{"Vasco da Gama", "vasco da gama"},
		{"Vasco Da Gama RJ", "vasco da gama"},
		{"EC Bahia", "bahia"},
		{"Fortaleza FC", "fortaleza"},
		{"Internacional - SC", "internacional"},
		{"Nautico Capibaribe", "nautico"},
		{"Guarani - CE", "guarani"},
		{"Guarani", "guarani"},
		{"Guarani SP", "guarani"},
		{"Juventude - MA", "juventude"},
		{"Ypiranga - AP", "ypiranga"},
		{"Santa Cruz - RN", "santa cruz-rn"},
		{"Atletico Goianiense", "atletico-go"},
		{"Red Bull Bragantino", "bragantino-sp"},
		{"Bragantino", "bragantino-sp"},
		{"Bragantino - PA", "bragantino-pa"},
		{"Clube Do Remo", "remo"},
		{"Gremio Novorizontino", "novorizontino"},
		{"Portuguesa Desportos", "portuguesa"},
		// Parenthetical state markers are kept for foreign clubs.
		{"Nacional (URU)", "nacional (uru)"},
	}
	for _, c := range cases {
		got, _, err := st.ResolveTeam(c.query)
		if err != nil {
			t.Errorf("ResolveTeam(%q): unexpected error %v", c.query, err)
			continue
		}
		if got != c.wantCanon {
			t.Errorf("ResolveTeam(%q) = %q, want %q", c.query, got, c.wantCanon)
		}
	}
}

func TestResolveTeamUnknown(t *testing.T) {
	st := mustStore(t)
	// A name with no relationship to any team or FIFA club must fail.
	_, _, err := st.ResolveTeam("Nonexistent Team Zzz")
	if err == nil {
		t.Fatal("ResolveTeam of a nonexistent team should fail")
	}
	// FIFA-only clubs (no match data) still resolve — cross-file support.
	canon, _, err := st.ResolveTeam("Real Madrid")
	if err != nil {
		t.Fatalf("Real Madrid is a FIFA-data club and should resolve: %v", err)
	}
	if canon != "real madrid" {
		t.Errorf("Real Madrid resolved to %q", canon)
	}
	if len(st.TeamMatches(canon)) != 0 {
		t.Error("Real Madrid should have no match-data fixtures")
	}
}

func TestDisplayTeam(t *testing.T) {
	st := mustStore(t)
	for _, c := range []struct{ canon, wantSubstr string }{
		{"flamengo", "Flamengo"},
		{"sao paulo", "Paulo"},
		{"atletico-mg", "MG"},
	} {
		d := st.DisplayTeam(c.canon)
		if !strings.Contains(d, c.wantSubstr) {
			t.Errorf("DisplayTeam(%q) = %q, want it to contain %q", c.canon, d, c.wantSubstr)
		}
	}
}
