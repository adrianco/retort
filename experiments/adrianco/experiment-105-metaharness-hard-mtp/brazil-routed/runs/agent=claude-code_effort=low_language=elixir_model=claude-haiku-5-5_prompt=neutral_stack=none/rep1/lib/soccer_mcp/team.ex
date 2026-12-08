# Context: SoccerMcp.Team — team-name normalization. The datasets write the same
# club in several ways: "Palmeiras-SP", "Palmeiras", "Sociedade Esportiva
# Palmeiras", "Boavista Sport Club (antigo ...) - RJ", "Nacional (URU)",
# "São Paulo" vs "Sao Paulo". key/1 maps all of these to one canonical key;
# display/1 renders a key for output.
# Known limitation: a bare "Atletico" with no state code maps to the plain key
# "atletico"; with a state code (MG/GO/PR) it is keyed separately.
# Used by: Loader (match and player data), Tools (user-supplied names).
# Tests: test/soccer_mcp/team_test.exs.

defmodule SoccerMcp.Team do
  @moduledoc "Canonical team keys for matching names across datasets."

  @aliases %{
    "sport club corinthians paulista" => "corinthians",
    "sociedade esportiva palmeiras" => "palmeiras",
    "clube de regatas do flamengo" => "flamengo",
    "sao paulo futebol clube" => "sao paulo",
    "sport club internacional" => "internacional",
    "sport club do recife" => "sport",
    "gremio foot-ball porto alegrense" => "gremio",
    "club athletico paranaense" => "athletico",
    "athletico paranaense" => "athletico",
    "vasco da gama" => "vasco",
    "fortaleza fc" => "fortaleza",
    "ec bahia" => "bahia",
    "esporte clube bahia" => "bahia",
    "atletico paranaense" => "athletico"
  }

  # Brazilian state codes, sometimes written as a trailing word ("Flamengo RJ").
  @uf_codes "ac|al|ap|am|ba|ce|df|es|go|ma|mt|ms|mg|pa|pb|pr|pe|pi|rj|rn|rs|ro|rr|sc|sp|se|to"

  # Clubs that share a base name across states, disambiguated by state code.
  @state_variants %{
    {"atletico", "MG"} => "atletico mineiro",
    {"atletico", "GO"} => "atletico goianiense",
    {"atletico", "PR"} => "athletico"
  }

  @doc "Returns the canonical matching key for a team name (nil/blank -> \"\")."
  @spec key(binary() | nil) :: binary()
  def key(nil), do: ""

  def key(name) when is_binary(name) do
    state =
      case Regex.run(~r/-([A-Z]{2,3})\s*$/u, name, capture: :all_but_first) do
        [code] -> code
        _ -> nil
      end

    base =
      name
      |> String.replace(~r/\([^)]*\)/u, " ")
      |> String.replace(~r/\s+-\s+[A-Z]{2}\s*$/u, "")
      |> String.replace(~r/-[A-Z]{2,3}\s*$/u, "")
      |> fold()
      |> String.replace(~r/\s+(#{@uf_codes})$/u, "")

    base = Map.get(@state_variants, {base, state}, base)
    Map.get(@aliases, base, base)
  end

  @doc "Case- and accent-insensitive, whitespace-collapsed form of text."
  @spec fold(binary() | nil) :: binary()
  def fold(nil), do: ""

  def fold(text) when is_binary(text) do
    text
    |> :unicode.characters_to_nfd_binary()
    |> to_string()
    |> String.replace(~r/\p{Mn}/u, "")
    |> String.downcase()
    |> String.replace(~r/\s+/u, " ")
    |> String.trim()
  end

  @doc "Human-readable name for a canonical key, e.g. \"sao paulo\" -> \"Sao Paulo\"."
  @spec display(binary()) :: binary()
  def display(""), do: ""

  def display(key) do
    key
    |> String.split(" ")
    |> Enum.map_join(" ", &String.capitalize/1)
  end
end
