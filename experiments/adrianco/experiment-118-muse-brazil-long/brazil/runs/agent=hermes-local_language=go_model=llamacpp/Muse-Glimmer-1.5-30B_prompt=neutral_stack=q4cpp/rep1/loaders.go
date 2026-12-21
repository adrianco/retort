package main

import "strings"

func loadBrasileirao(st *Store, rows []map[string]string, src string) error {
	for _, r := range rows {
		d, ok := parseDate(r["datetime"])
		if !ok {
			continue
		}
		addMatch(st, Match{Date: d, HomeTeam: r["home_team"], AwayTeam: r["away_team"],
			HomeGoals: parseGoal(r["home_goal"]), AwayGoals: parseGoal(r["away_goal"]),
			Season: parseInt(r["season"]), Round: r["round"], Competition: "Brasileirão",
			Source: src, HomeState: r["home_team_state"], AwayState: r["away_team_state"]})
	}
	return nil
}

func loadBrazilianCup(st *Store, rows []map[string]string, src string) error {
	for _, r := range rows {
		d, ok := parseDate(r["datetime"])
		if !ok {
			continue
		}
		addMatch(st, Match{Date: d, HomeTeam: r["home_team"], AwayTeam: r["away_team"],
			HomeGoals: parseGoal(r["home_goal"]), AwayGoals: parseGoal(r["away_goal"]),
			Season: parseInt(r["season"]), Round: r["round"], Competition: "Copa do Brasil", Source: src})
	}
	return nil
}

func loadLibertadores(st *Store, rows []map[string]string, src string) error {
	for _, r := range rows {
		d, ok := parseDate(r["datetime"])
		if !ok {
			continue
		}
		addMatch(st, Match{Date: d, HomeTeam: r["home_team"], AwayTeam: r["away_team"],
			HomeGoals: parseGoal(r["home_goal"]), AwayGoals: parseGoal(r["away_goal"]),
			Season: parseInt(r["season"]), Round: "", Competition: "Copa Libertadores",
			Stage: r["stage"], Source: src})
	}
	return nil
}

func loadBRFootball(st *Store, rows []map[string]string, src string) error {
	for _, r := range rows {
		d, ok := parseDate(r["date"])
		if !ok {
			continue
		}
		addMatch(st, Match{Date: d, HomeTeam: r["home"], AwayTeam: r["away"],
			HomeGoals: parseGoal(r["home_goal"]), AwayGoals: parseGoal(r["away_goal"]),
			Competition: r["tournament"], Source: src,
			HomeCorners: intPtrFromFloat(r["home_corner"]), AwayCorners: intPtrFromFloat(r["away_corner"]),
			HomeShots: intPtrFromFloat(r["home_shots"]), AwayShots: intPtrFromFloat(r["away_shots"])})
	}
	return nil
}

func loadNovoBrasileiro(st *Store, rows []map[string]string, src string) error {
	for _, r := range rows {
		d, ok := parseDate(r["Data"])
		if !ok {
			continue
		}
		addMatch(st, Match{Date: d, HomeTeam: r["Equipe_mandante"], AwayTeam: r["Equipe_visitante"],
			HomeGoals: parseGoal(r["Gols_mandante"]), AwayGoals: parseGoal(r["Gols_visitante"]),
			Season: parseInt(r["Ano"]), Round: r["Rodada"], Competition: "Campeonato Brasileiro",
			Source: src, Venue: r["Arena"], HomeState: r["Mandante_UF"], AwayState: r["Visitante_UF"]})
	}
	return nil
}

func loadFIFA(st *Store, rows []map[string]string, src string) error {
	for _, r := range rows {
		if r["Name"] == "" {
			continue
		}
		st.Players = append(st.Players, Player{
			ID: parseInt(r["ID"]), Name: strings.TrimSpace(r["Name"]), Age: parseInt(r["Age"]),
			Nationality: r["Nationality"], Overall: parseInt(r["Overall"]), Potential: parseInt(r["Potential"]),
			Club: r["Club"], Position: r["Position"], Jersey: parseInt(r["Jersey Number"]),
			Height: r["Height"], Weight: r["Weight"],
		})
	}
	return nil
}
