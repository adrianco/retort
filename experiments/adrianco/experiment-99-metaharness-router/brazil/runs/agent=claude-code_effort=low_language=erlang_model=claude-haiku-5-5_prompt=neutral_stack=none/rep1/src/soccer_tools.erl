%%% @doc MCP tool catalogue: JSON schemas for tools/list, and argument
%%% validation + dispatch to soccer_query for tools/call.
-module(soccer_tools).

-export([list/0, call/3]).

-spec list() -> [map()].
list() ->
    [
     tool(<<"search_matches">>,
          <<"Find Brazilian soccer matches (Brasileirão, Copa do Brasil, Copa Libertadores) by team, opponent, competition, season or date range. Newest first."/utf8>>,
          #{team => str(<<"Team name, e.g. Flamengo. Accents, state suffixes and full names are matched loosely.">>),
            opponent => str(<<"Second team; with team, returns matches between the two.">>),
            competition => str(<<"Brasileirão, Copa do Brasil or Libertadores."/utf8>>),
            season => int(<<"Season year, e.g. 2023.">>),
            date_from => str(<<"Earliest date, YYYY-MM-DD.">>),
            date_to => str(<<"Latest date, YYYY-MM-DD.">>),
            venue => enum(<<"Restrict team to home or away matches.">>, [<<"home">>, <<"away">>, <<"any">>]),
            limit => int(<<"Maximum matches returned (default 20, max 100).">>)},
          []),
     tool(<<"team_record">>,
          <<"Wins, draws, losses, goals and win rate for one team, optionally by season, "
            "competition or venue.">>,
          #{team => str(<<"Team name, e.g. Corinthians.">>),
            season => int(<<"Season year.">>),
            competition => str(<<"Brasileirão, Copa do Brasil or Libertadores."/utf8>>),
            venue => enum(<<"home, away or any (default any).">>, [<<"home">>, <<"away">>, <<"any">>])},
          [<<"team">>]),
     tool(<<"head_to_head">>,
          <<"Head-to-head record between two teams across all loaded competitions, "
            "with the most recent meetings.">>,
          #{team => str(<<"First team, e.g. Flamengo.">>),
            opponent => str(<<"Second team, e.g. Fluminense.">>),
            competition => str(<<"Optional competition filter.">>),
            limit => int(<<"Recent meetings to list (default 20).">>)},
          [<<"team">>, <<"opponent">>]),
     tool(<<"competition_standings">>,
          <<"League table for a competition and season, calculated from match results "
            "(3 points per win, 1 per draw).">>,
          #{competition => str(<<"Brasileirão, Copa do Brasil or Libertadores."/utf8>>),
            season => int(<<"Season year, e.g. 2019.">>)},
          [<<"competition">>, <<"season">>]),
     tool(<<"league_stats">>,
          <<"Aggregate statistics for matches in scope: average goals, home/draw/away "
            "percentages and the biggest wins. Use season to compare seasons.">>,
          #{competition => str(<<"Optional competition filter.">>),
            season => int(<<"Optional season year.">>)},
          []),
     tool(<<"search_players">>,
          <<"Search FIFA player data by name, nationality, club, position group or code, "
            "and minimum overall rating. Highest rated first.">>,
          #{name => str(<<"Full or partial player name, e.g. Neymar.">>),
            nationality => str(<<"Nationality, e.g. Brazil.">>),
            club => str(<<"Club name, e.g. Flamengo.">>),
            position => str(<<"Position group (forward, midfielder, defender, goalkeeper) or code (ST, CAM, GK...).">>),
            min_overall => int(<<"Minimum overall rating.">>),
            limit => int(<<"Maximum players returned (default 20, max 100).">>)},
          [])
    ].

%% @doc Returns {ok, Result} | {error, Message} | {error, unknown_tool}.
-spec call(map(), binary(), map()) -> {ok, map()} | {error, binary() | unknown_tool}.
call(Db, <<"search_matches">>, A) ->
    with_opts(A, fun(Opts) -> {ok, soccer_query:search_matches(Db, Opts)} end);
call(Db, <<"team_record">>, A) ->
    with_args([<<"team">>], A, fun([Team]) ->
        with_opts(A, fun(Opts) -> {ok, soccer_query:team_record(Db, Team, Opts)} end)
    end);
call(Db, <<"head_to_head">>, A) ->
    with_args([<<"team">>, <<"opponent">>], A, fun([TA, TB]) ->
        with_opts(A, fun(Opts) -> {ok, soccer_query:head_to_head(Db, TA, TB, Opts)} end)
    end);
call(Db, <<"competition_standings">>, A) ->
    with_args([<<"competition">>], A, fun([Comp]) ->
        case int_arg(<<"season">>, A) of
            undefined -> {error, <<"'season' is required and must be a year, e.g. 2019">>};
            Season -> {ok, soccer_query:standings(Db, #{competition => Comp, season => Season})}
        end
    end);
call(Db, <<"league_stats">>, A) ->
    {ok, soccer_query:league_stats(Db, #{competition => arg(<<"competition">>, A),
                                         season => int_arg(<<"season">>, A)})};
call(Db, <<"search_players">>, A) ->
    {ok, soccer_query:search_players(Db, #{name => arg(<<"name">>, A),
                                           nationality => arg(<<"nationality">>, A),
                                           club => arg(<<"club">>, A),
                                           position => arg(<<"position">>, A),
                                           min_overall => int_arg(<<"min_overall">>, A),
                                           limit => limit_arg(A)})};
call(_Db, _Name, _A) ->
    {error, unknown_tool}.

%% --- argument handling ------------------------------------------------------

with_args(Keys, A, Fun) ->
    case [K || K <- Keys, arg(K, A) =:= undefined] of
        [] -> Fun([arg(K, A) || K <- Keys]);
        [Missing | _] -> {error, <<"'", Missing/binary, "' is required">>}
    end.

with_opts(A, Fun) ->
    case match_opts(A) of
        {ok, Opts} -> Fun(Opts);
        {error, _} = Error -> Error
    end.

match_opts(A) ->
    case {date_arg(<<"date_from">>, A), date_arg(<<"date_to">>, A)} of
        {{ok, From}, {ok, To}} ->
            {ok, #{team => arg(<<"team">>, A),
                   opponent => arg(<<"opponent">>, A),
                   competition => arg(<<"competition">>, A),
                   season => int_arg(<<"season">>, A),
                   date_from => From,
                   date_to => To,
                   venue => venue_arg(A),
                   limit => limit_arg(A)}};
        {{error, _} = Error, _} -> Error;
        {_, {error, _} = Error} -> Error
    end.

date_arg(Key, A) ->
    case arg(Key, A) of
        undefined ->
            {ok, undefined};
        Raw ->
            case soccer_text:parse_date(Raw) of
                error -> {error, <<"'", Key/binary, "' must be YYYY-MM-DD or DD/MM/YYYY">>};
                Date -> {ok, Date}
            end
    end.

venue_arg(A) ->
    case arg(<<"venue">>, A) of
        V when V =:= <<"home">>; V =:= <<"away">> -> V;
        _ -> <<"any">>
    end.

limit_arg(A) ->
    case int_arg(<<"limit">>, A) of
        undefined -> 20;
        N -> min(max(N, 1), 100)
    end.

%% Non-empty trimmed string argument, or `undefined'.
arg(Key, A) ->
    case maps:get(Key, A, undefined) of
        V when is_binary(V) ->
            case soccer_text:trim(V) of
                <<>> -> undefined;
                Trimmed -> Trimmed
            end;
        _ ->
            undefined
    end.

%% Integer argument; accepts JSON numbers or numeric strings.
int_arg(Key, A) ->
    case maps:get(Key, A, undefined) of
        N when is_integer(N) -> N;
        V when is_binary(V) -> soccer_text:to_int(V);
        _ -> undefined
    end.

%% --- schema helpers --------------------------------------------------------

tool(Name, Description, Properties, Required) ->
    #{name => Name,
      description => Description,
      inputSchema => #{type => <<"object">>,
                       properties => Properties,
                       required => Required}}.

str(Description) ->
    #{type => <<"string">>, description => Description}.

int(Description) ->
    #{type => <<"integer">>, description => Description}.

enum(Description, Values) ->
    #{type => <<"string">>, description => Description, enum => Values}.
