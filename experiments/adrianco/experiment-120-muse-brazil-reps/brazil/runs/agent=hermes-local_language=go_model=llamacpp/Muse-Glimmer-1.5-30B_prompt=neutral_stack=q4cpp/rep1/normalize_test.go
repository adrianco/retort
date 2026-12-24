package main

import "testing"

func TestNormalizeTeamVariants(t *testing.T) {
	cases := []struct{ in, wantName, wantKey string }{
		{"Palmeiras-SP", "Palmeiras", "palmeiras"},
		{"Palmeiras", "Palmeiras", "palmeiras"},
		{"São Paulo", "Sao Paulo", "sao paulo"},
		{"Sao Paulo-SP", "Sao Paulo", "sao paulo"},
		{"São Paulo FC", "Sao Paulo", "sao paulo"},
		{"Atletico-PR", "Athletico Paranaense", "athletico paranaense"},
		{"Atletico-MG", "Atletico Mineiro", "atletico mineiro"},
		{"Atletico-GO", "Atletico Goianiense", "atletico goianiense"},
		{"Athletico-PR", "Athletico Paranaense", "athletico paranaense"},
		{"Flamengo-RJ", "Flamengo", "flamengo"},
		{"Grêmio - RS", "Gremio", "gremio"},
		{"Grêmio", "Gremio", "gremio"},
		{"Gremio RS", "Gremio", "gremio"},
		{"Botafogo RJ", "Botafogo", "botafogo"},
		{"Botafogo - RJ", "Botafogo", "botafogo"},
		{"Botafogo PB", "Botafogo PB", "botafogo pb"},
		{"Botafogo SP", "Botafogo SP", "botafogo sp"},
		{"Vasco Da Gama RJ", "Vasco", "vasco"},
		{"Sport Club Corinthians Paulista", "Corinthians", "corinthians"},
		{"Fortaleza FC", "Fortaleza", "fortaleza"},
		{"Fortaleza EC", "Fortaleza", "fortaleza"},
		{"Fortaleza-CE", "Fortaleza", "fortaleza"},
		{"Chapecoense-SC", "Chapecoense", "chapecoense"},
		{"Avai SC", "Avai", "avai"},
		{"América - MG", "America MG", "america mg"},
		{"America RN", "America RN", "america rn"},
		{"Boavista Sport Club (antigo Esporte Clube Barreira) - RJ", "Boavista", "boavista"},
		{"Nacional (URU)", "Nacional", "nacional"},
		{"Santos-SP", "Santos", "santos"},
		{"Santos AP", "Santos AP", "santos ap"},
	}
	for _, c := range cases {
		got := NormalizeTeam(c.in)
		if got.Name != c.wantName || got.Key != c.wantKey {
			t.Errorf("NormalizeTeam(%q) = %+v, want Name=%q Key=%q", c.in, got, c.wantName, c.wantKey)
		}
	}
}

func TestFoldAccents(t *testing.T) {
	if FoldAccents("São Paulo, Grêmio, Avaí, Fortaleza") != "Sao Paulo, Gremio, Avai, Fortaleza" {
		t.Fatalf("fold failed: %q", FoldAccents("São Paulo, Grêmio, Avaí"))
	}
}

func TestParseDateAndGoals(t *testing.T) {
	for _, s := range []string{"2023-09-24", "2023-09-24 20:00:00", "29/03/2003"} {
		if _, ok := parseDateStr(s); !ok {
			t.Errorf("parseDateStr(%q) should succeed", s)
		}
	}
	if _, ok := parseDateStr("not a date"); ok {
		t.Error("invalid date should fail")
	}
	if n, ok := parseGoal("1.0"); !ok || n != 1 {
		t.Errorf("parseGoal(1.0) = %d,%v", n, ok)
	}
	for _, s := range []string{"NA", "-", ""} {
		if _, ok := parseGoal(s); ok {
			t.Errorf("parseGoal(%q) should be unscored", s)
		}
	}
}
