package main

import (
	"encoding/csv"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"
	"time"
)

type Row map[string]string
type Match struct {
	homeKey, awayKey                                         string
	Date, Time, Competition, Home, Away, Round, Stage, Arena string
	Season                                                   int
	HomeGoal, AwayGoal                                       *int
	Sources                                                  []string
	Extended                                                 Row `json:",omitempty"`
}
type Graph struct {
	Matches []*Match
	Raw     map[string][]*Match
	Players []Row
}

var files = []string{"Brasileirao_Matches.csv", "novo_campeonato_brasileiro.csv", "Brazilian_Cup_Matches.csv", "Libertadores_Matches.csv", "BR-Football-Dataset.csv", "fifa_data.csv"}

const league = "Brasileirão"
const cup = "Copa do Brasil"

var suffix = regexp.MustCompile(`\s*-\s*(ac|al|ap|am|ba|ce|df|es|go|ma|mt|ms|mg|pa|pb|pr|pe|pi|rj|rn|rs|ro|rr|sc|sp|se|to)$`)

func fold(s string) string {
	return strings.Map(func(r rune) rune {
		switch r {
		case 'á', 'à', 'ã', 'â', 'ä':
			return 'a'
		case 'é', 'ê', 'è', 'ë':
			return 'e'
		case 'í', 'ì', 'ï':
			return 'i'
		case 'ó', 'ô', 'õ', 'ò', 'ö':
			return 'o'
		case 'ú', 'ù', 'ü':
			return 'u'
		case 'ç':
			return 'c'
		case 'ñ':
			return 'n'
		}
		return r
	}, strings.ToLower(strings.Join(strings.Fields(s), " ")))
}

var aliases = map[string]string{
	"sport club corinthians paulista": "corinthians",
	"clube de regatas do flamengo":    "flamengo",
	"sociedade esportiva palmeiras":   "palmeiras",
	"sao paulo fc":                    "sao paulo",
	"sao paulo futebol clube":         "sao paulo",
	"santos fc":                       "santos",
	"fluminense fc":                   "fluminense",
	"gremio fbpa":                     "gremio",
	"sport club internacional":        "internacional",
	"vasco da gama":                   "vasco",
	"vasco da gama rj":                "vasco",
	"red bull bragantino":             "bragantino",
	"rb bragantino":                   "bragantino",
	"ec bahia":                        "bahia",
	"ec juventude":                    "juventude",
	"sport recife":                    "sport",
	"fortaleza fc":                    "fortaleza",
	"fortaleza esporte clube":         "fortaleza",
	"santa cruz fc":                   "santa cruz",
	"nautico capibaribe":              "nautico",
	"botafogo rj":                     "botafogo",
	"botafogo-rj":                     "botafogo",
	"atletico mineiro":                "atletico-mg",
	"clube atletico mineiro":          "atletico-mg",
	"atletico goianiense":             "atletico-go",
	"atletico paranaense":             "athletico-pr",
	"athletico paranaense":            "athletico-pr",
	"atletico-pr":                     "athletico-pr",
	"athletico":                       "athletico-pr",
	"america mg":                      "america-mg",
}

func key(s string) string {
	s = fold(s)
	if p := suffix.FindStringSubmatch(s); p != nil {
		base := suffix.ReplaceAllString(s, "")
		switch base {
		case "atletico", "athletico", "america", "botafogo", "flamengo", "fluminense", "santos", "portuguesa", "guarani", "santa cruz":
			if map[string]string{"flamengo": "rj", "fluminense": "rj", "santos": "sp", "portuguesa": "sp", "guarani": "sp", "santa cruz": "pe"}[base] != p[1] {
				base += "-" + p[1]
			}
		}
		s = base
	}
	if a := aliases[s]; a != "" {
		return a
	}
	return s
}
func date(s string) string {
	for _, layout := range []string{"2006-01-02", "2/1/2006"} {
		if t, e := time.Parse(layout, s); e == nil {
			return t.Format("2006-01-02")
		}
	}
	return ""
}
func number(s string) int { v, _ := strconv.Atoi(s); return v }
func goal(s string) *int {
	v, e := strconv.Atoi(strings.TrimSuffix(s, ".0"))
	if e != nil || v < 0 {
		return nil
	}
	return &v
}
func (m *Match) played() bool { return m.HomeGoal != nil && m.AwayGoal != nil }
func parse(i int, r Row) *Match {
	d, t, _ := strings.Cut(r["datetime"], " ")
	m := &Match{Date: date(d), Time: t, Home: r["home_team"], Away: r["away_team"], Season: number(r["season"]), HomeGoal: goal(r["home_goal"]), AwayGoal: goal(r["away_goal"]), Round: r["round"], Stage: r["stage"], Competition: league, Sources: []string{files[i]}}
	switch i {
	case 1:
		m.Date = date(r["Data"])
		m.Home = r["Equipe_mandante"]
		m.Away = r["Equipe_visitante"]
		m.Season = number(r["Ano"])
		m.Round = r["Rodada"]
		m.Arena = r["Arena"]
		m.HomeGoal = goal(r["Gols_mandante"])
		m.AwayGoal = goal(r["Gols_visitante"])
	case 2:
		m.Competition = cup
		if m.Round == "8" || m.Season == 2012 && m.Round == "6" || m.Season == 2016 && m.Round == "7" {
			m.Stage = "final"
		}
	case 3:
		m.Competition = "Libertadores"
	case 4:
		m.Extended = r
		m.Home = r["home"]
		m.Away = r["away"]
		m.Date = date(r["date"])
		m.Time = r["time"]
		m.Competition = r["tournament"]
		if m.Competition == "Serie A" {
			m.Competition = league
		}
		if m.Date != "" {
			m.Season = number(m.Date[:4])
			if m.Season == 2021 && (m.Date < "2021-03-01" || m.Competition == cup && m.Date <= "2021-03-08") {
				m.Season = 2020
			}
		}
	}
	// The extended file lacks round labels. These are the last two
	// reciprocal cup legs in each of its three most recent seasons.
	if m.Competition == cup && m.Season >= 2021 && m.Season <= 2023 {
		first := map[int]string{2021: "2021-12-12", 2022: "2022-10-13", 2023: "2023-09-17"}
		if m.Date >= first[m.Season] {
			m.Stage = "final"
		}
	}
	m.homeKey, m.awayKey = key(m.Home), key(m.Away)
	return m
}
func load(dir string) (*Graph, error) {
	g := &Graph{Raw: map[string][]*Match{}}
	index := map[string][]*Match{}
	for i, name := range files {
		f, e := os.Open(filepath.Join(dir, name))
		if e != nil {
			return nil, e
		}
		defer f.Close()
		c := csv.NewReader(f)
		header, e := c.Read()
		if e != nil {
			return nil, e
		}
		for {
			values, e := c.Read()
			if e == io.EOF {
				break
			}
			if e != nil {
				return nil, fmt.Errorf("%s: %w", name, e)
			}
			r := Row{}
			for j, v := range values {
				r[header[j]] = strings.TrimSpace(v)
			}
			if i == 5 {
				delete(r, header[0])
				g.Players = append(g.Players, r)
				continue
			}
			m := parse(i, r)
			g.Raw[name] = append(g.Raw[name], m)
			k := fmt.Sprint(m.Season, m.Competition, "/", m.homeKey, "/", m.awayKey)
			var found *Match
			for _, old := range index[k] {
				// A league has one fixture per ordered pair. Cup kickoffs may cross midnight in UTC.
				if old.Sources[0] == name {
					continue
				}
				a, _ := time.Parse("2006-01-02", old.Date)
				b, _ := time.Parse("2006-01-02", m.Date)
				if m.Competition == league || a.Sub(b).Abs() <= 24*time.Hour {
					found = old
					break
				}
			}
			if found != nil {
				found.Sources = append(found.Sources, name)
				if !found.played() && m.played() {
					found.HomeGoal = m.HomeGoal
					found.AwayGoal = m.AwayGoal
					found.Date = m.Date
					found.Time = m.Time
				}
				if m.Arena != "" {
					found.Arena = m.Arena
				}
				if m.Extended != nil {
					found.Extended = m.Extended
				}
				continue
			}
			copyMatch := *m
			index[k] = append(index[k], &copyMatch)
			g.Matches = append(g.Matches, &copyMatch)
		}
	}
	return g, nil
}
