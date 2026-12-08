# Context: Small in-memory fixture data shared by query, tools and server tests.
defmodule SoccerMcp.Fixtures do
  @moduledoc "Deterministic match and player data for tests."
  alias SoccerMcp.Loader

  @brasileirao """
  "datetime","home_team","home_team_state","away_team","away_team_state","home_goal","away_goal","season","round"
  2023-09-03 16:00:00,"Flamengo-RJ","RJ","Fluminense-RJ","RJ",2,1,2023,22
  2023-05-28 16:00:00,"Fluminense-RJ","RJ","Flamengo-RJ","RJ",1,0,2023,8
  2023-06-01 16:00:00,"Palmeiras-SP","SP","Corinthians-SP","SP",3,0,2023,9
  2023-06-10 16:00:00,"Corinthians-SP","SP","Palmeiras-SP","SP",1,1,2023,12
  2023-07-01 16:00:00,"Palmeiras-SP","SP","Flamengo-RJ","RJ",0,2,2023,14
  2023-07-09 16:00:00,"Flamengo-RJ","RJ","Palmeiras-SP","SP",1,1,2023,15
  2019-10-27 16:00:00,"Flamengo-RJ","RJ","Grêmio-RS","RS",5,0,2019,30
  2019-11-03 16:00:00,"Grêmio-RS","RS","Flamengo-RJ","RJ",1,1,2019,31
  """

  @cup """
  "round","datetime","home_team","away_team","home_goal","away_goal","season"
  "Final","2023-12-06 16:00:00","Flamengo","Corinthians","1","0",2023
  "1","2023-03-07 16:00:00","Palmeiras","Santos","2","2",2023
  """

  @players """
  ,ID,Name,Age,Nationality,Overall,Potential,Club,Position,Jersey Number,Value
  0,1,Gabriel Barbosa,26,Brazil,82,84,CR Flamengo,ST,9,€30M
  1,2,Arrascaeta,29,Uruguay,84,84,CR Flamengo,CAM,10,€20M
  2,3,Alisson,25,Brazil,89,91,Liverpool,GK,1,€80M
  3,4,Casemiro,27,Brazil,88,88,Real Madrid,CDM,5,€70M
  4,5,Gabriel Jesus,22,Brazil,84,88,Manchester City,ST,9,€60M
  5,6,Lionel Messi,31,Argentina,94,94,FC Barcelona,RW,10,€110M
  """

  @doc "Returns %{matches, players} built from the fixture CSVs."
  def data do
    matches =
      Loader.parse_matches(:brasileirao, @brasileirao) ++
        Loader.parse_matches(:cup, @cup)

    %{matches: matches, players: Loader.parse_players(@players)}
  end
end
