%% Context: shared record definitions for normalised match and player rows.
%% Matches are normalised across the six CSV sources; keys are fold()-ed team names.

-record(match, {
    date        :: binary(),      %% ISO 8601 date, yyyy-mm-dd
    season      :: integer(),     %% calendar year of the match
    competition :: binary(),      %% brasileirao | copa_do_brasil | libertadores | other
    round       = <<>> :: binary(),
    home        :: binary(),      %% display name, state suffix removed
    away        :: binary(),
    home_key    :: binary(),      %% normalised team key used for matching
    away_key    :: binary(),
    home_goals  :: non_neg_integer(),
    away_goals  :: non_neg_integer(),
    source      :: binary()       %% CSV file the row came from
}).

-record(player, {
    id, name, age, nationality, overall, potential, club,
    position, jersey, height, weight, value, wage, foot
}).
