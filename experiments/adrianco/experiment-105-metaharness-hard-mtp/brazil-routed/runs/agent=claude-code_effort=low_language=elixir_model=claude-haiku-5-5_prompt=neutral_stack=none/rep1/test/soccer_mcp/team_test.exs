# Context: BDD-style tests for SoccerMcp.Team name normalization.
defmodule SoccerMcp.TeamTest do
  use ExUnit.Case, async: true
  alias SoccerMcp.Team

  describe "key/1" do
    test "Given state-suffixed names, Then the suffix is ignored" do
      assert Team.key("Palmeiras-SP") == Team.key("Palmeiras")
      assert Team.key("Flamengo-RJ") == "flamengo"
    end

    test "Given a country code in parentheses, Then it is ignored" do
      assert Team.key("Nacional (URU)") == "nacional"
    end

    test "Given a long legal name, Then it maps to the short club key" do
      assert Team.key("Sport Club Corinthians Paulista") == "corinthians"
      assert Team.key("Sociedade Esportiva Palmeiras") == "palmeiras"
    end

    test "Given accented and unaccented spellings, Then they match" do
      assert Team.key("São Paulo") == Team.key("Sao Paulo")
      assert Team.key("Grêmio") == "gremio"
    end

    test "Given a long name with a trailing ' - UF', Then both are normalized" do
      assert Team.key("Boavista Sport Club (antigo Esporte Clube Barreira) - RJ") ==
               "boavista sport club"
    end

    test "Given a state code written as a trailing word, Then it is ignored" do
      assert Team.key("Vasco Da Gama RJ") == Team.key("Vasco")
      assert Team.key("Botafogo Rj") == Team.key("Botafogo-RJ")
    end

    test "Given known alternate names, Then they share a key" do
      assert Team.key("Ec Bahia") == Team.key("Bahia")
      assert Team.key("Fortaleza Fc") == Team.key("Fortaleza")
      assert Team.key("Atletico Paranaense") == Team.key("Athletico-PR")
    end

    test "Given Atlético with state codes, Then MG and GO are kept apart from PR" do
      assert Team.key("Atlético-MG") == "atletico mineiro"
      assert Team.key("Atlético-GO") == "atletico goianiense"
      refute Team.key("Atlético-MG") == Team.key("Atlético-PR")
    end

    test "Given nil, Then the key is empty" do
      assert Team.key(nil) == ""
    end
  end

  test "display/1 title-cases a key" do
    assert Team.display("sao paulo") == "Sao Paulo"
  end
end
