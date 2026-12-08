%% Context: MCP tool layer. Declares the tool schemas, validates JSON arguments at
%% the boundary, calls brazil_soccer_query and renders plain-text answers suitable
%% for an LLM to relay to the user.
-module(brazil_soccer_tools).
-include("brazil_soccer.hrl").
-export([definitions/0, call/2]).

definitions() ->
    [tool(<<"find_matches">>,
          <<"Find Brazilian soccer matches by team, opponent, competition, season or date range. "
            "Competitions: brasileirao, copa_do_brasil, libertadores (plus other names found in the data).">>,
          #{team => str(<<"Team name (accents, state suffixes and partial names are accepted).">>),
            opponent => str(<<"Second team; with team, returns head-to-head matches.">>),
            competition => str(<<"Brasileirão, Copa do Brasil, Libertadores, etc."/utf8>>),
            season => int(<<"Calendar year, e.g. 2023.">>),
            date_from => str(<<"Earliest date, yyyy-mm-dd or dd/mm/yyyy.">>),
            date_to => str(<<"Latest date, yyyy-mm-dd or dd/mm/yyyy.">>),
            venue => str(<<"For team: home, away or any (default any).">>),
            limit => int(<<"Max matches listed (default 20).">>)},
          []),
     tool(<<"team_record">>,
          <<"Win/draw/loss record, goals for/against and win rate for one team, optionally by season, competition and venue.">>,
          #{team => str(<<"Team name.">>),
            season => int(<<"Calendar year.">>),
            competition => str(<<"Competition filter.">>),
            venue => str(<<"home, away or any.">>)},
          [team]),
     tool(<<"head_to_head">>,
          <<"Head-to-head record between two teams in the dataset, with recent meetings.">>,
          #{team => str(<<"First team.">>),
            opponent => str(<<"Second team.">>),
            season => int(<<"Optional season filter.">>),
            limit => int(<<"Recent meetings to list (default 10).">>)},
          [team, opponent]),
     tool(<<"standings">>,
          <<"Points table for a competition and season, calculated from match results.">>,
          #{season => int(<<"Calendar year.">>),
            competition => str(<<"Default: brasileirao.">>)},
          [season]),
     tool(<<"stats_summary">>,
          <<"Aggregate statistics: matches, average goals per match, home/draw/away percentages and biggest wins.">>,
          #{season => int(<<"Optional season.">>),
            competition => str(<<"Optional competition.">>)},
          []),
     tool(<<"search_players">>,
          <<"Search the FIFA player dataset by name, nationality, club, position or minimum overall rating. Sorted by overall.">>,
          #{name => str(<<"Name contains (case and accent insensitive).">>),
            nationality => str(<<"Nationality contains, e.g. Brazil.">>),
            club => str(<<"Club contains, e.g. Flamengo.">>),
            position => str(<<"Exact position code, e.g. ST, GK, CDM.">>),
            min_overall => int(<<"Minimum overall rating.">>),
            limit => int(<<"Max players listed (default 20).">>)},
          []),
     tool(<<"team_profile">>,
          <<"Cross-file profile for one team: match record across all match files plus squad size, average FIFA overall and top players.">>,
          #{team => str(<<"Team name.">>)},
          [team])].

call(Name, Args) when is_binary(Name), is_map(Args) ->
    case lists:keyfind(Name, 1, handlers()) of
        {Name, Fun} -> Fun(Args);
        false -> {error, unknown_tool}
    end;
call(_, _) ->
    {error, unknown_tool}.

handlers() ->
    [{<<"find_matches">>, fun find_matches/1},
     {<<"team_record">>, fun team_record/1},
     {<<"head_to_head">>, fun head_to_head/1},
     {<<"standings">>, fun standings/1},
     {<<"stats_summary">>, fun stats_summary/1},
     {<<"search_players">>, fun search_players/1},
     {<<"team_profile">>, fun team_profile/1}].

%% --- tool handlers -----------------------------------------------------------

find_matches(A) ->
    with_opts(A, [team, opponent, competition, season, date_from, date_to, venue, limit],
        fun(O) ->
            case brazil_soccer_query:find_matches(O) of
                {ok, #{total := 0}} -> {ok, <<"No matches found for those criteria.">>};
                {ok, #{total := Total, matches := Ms}} ->
                    {ok, lines([fmt("Found ~B matches (showing ~B):", [Total, length(Ms)])
                                | [match_line(M) || M <- Ms]])};
                {error, _} = E -> E
            end
        end).

team_record(A) ->
    with_opts(A, [team, season, competition, venue], fun(O) ->
        case brazil_soccer_query:team_record(O) of
            {ok, R} ->
                Header = fmt("~ts (~ts)", [maps:get(team, R), scope(R)]),
                {ok, lines([Header,
                            fmt("Matches: ~B", [maps:get(played, R)]),
                            fmt("Wins: ~B, Draws: ~B, Losses: ~B",
                                [maps:get(wins, R), maps:get(draws, R), maps:get(losses, R)]),
                            fmt("Goals For: ~B, Goals Against: ~B",
                                [maps:get(gf, R), maps:get(ga, R)]),
                            fmt("Win rate: ~.1f%", [maps:get(win_rate, R)])])};
            {error, _} = E -> E
        end
    end).

head_to_head(A) ->
    with_opts(A, [team, opponent, season, limit], fun(O) ->
        case brazil_soccer_query:head_to_head(O) of
            {ok, #{team := T, opponent := Op, stats := S, matches := Ms}} ->
                Summary = fmt("~ts vs ~ts: ~B matches in dataset",
                              [T, Op, maps:get(played, S)]),
                Record = fmt("~ts wins: ~B, Draws: ~B, ~ts wins: ~B",
                             [T, maps:get(wins, S), maps:get(draws, S),
                              Op, maps:get(losses, S)]),
                Recent = [match_line(M) || M <- Ms],
                {ok, lines([Summary, Record, <<"Recent meetings:">> | Recent])};
            {error, _} = E -> E
        end
    end).

standings(A) ->
    with_opts(A, [season, competition], fun(O) ->
        case brazil_soccer_query:standings(O) of
            {ok, #{table := []}} -> {ok, <<"No matches found for that competition and season.">>};
            {ok, #{season := Season, competition := C, table := Table}} ->
                Header = fmt("~ts ~B standings (calculated from matches):",
                             [brazil_soccer_names:competition_label(C), Season]),
                Rows = [fmt("~B. ~ts - ~B pts (~BW, ~BD, ~BL) GF ~B GA ~B GD ~ts",
                            [Pos, maps:get(team, R), maps:get(points, R), maps:get(wins, R),
                             maps:get(draws, R), maps:get(losses, R), maps:get(gf, R),
                             maps:get(ga, R), signed(maps:get(gd, R))])
                        || {Pos, R} <- Table],
                {ok, lines([Header | Rows])};
            {error, _} = E -> E
        end
    end).

stats_summary(A) ->
    with_opts(A, [season, competition], fun(O) ->
        case brazil_soccer_query:stats_summary(O) of
            {ok, #{matches := 0}} -> {ok, <<"No matches found for those criteria.">>};
            {ok, R} ->
                Wins = [fmt("~B. ~ts ~B-~B ~ts (~ts)",
                            [I, M#match.home, M#match.home_goals,
                             M#match.away_goals, M#match.away, M#match.date])
                        || {I, M} <- lists:zip(lists:seq(1, length(maps:get(biggest_wins, R))),
                                               maps:get(biggest_wins, R))],
                {ok, lines([fmt("Matches: ~B", [maps:get(matches, R)]),
                            fmt("Average goals per match: ~.2f", [maps:get(avg_goals_per_match, R)]),
                            fmt("Home win rate: ~.1f%, Draw rate: ~.1f%, Away win rate: ~.1f%",
                                [maps:get(home_win_pct, R), maps:get(draw_pct, R),
                                 maps:get(away_win_pct, R)]),
                            <<"Biggest wins:">> | Wins])};
            {error, _} = E -> E
        end
    end).

search_players(A) ->
    with_opts(A, [name, nationality, club, position, min_overall, limit], fun(O) ->
        case brazil_soccer_query:search_players(O) of
            {ok, #{total := 0}} -> {ok, <<"No players found.">>};
            {ok, #{total := Total, players := Ps}} ->
                {ok, lines([fmt("Found ~B players (showing ~B):", [Total, length(Ps)])
                            | [player_line(P) || P <- Ps]])};
            {error, _} = E -> E
        end
    end).

team_profile(A) ->
    with_opts(A, [team], fun(O) ->
        case brazil_soccer_query:team_profile(O) of
            {ok, R} ->
                Rec = maps:get(record, R),
                Top = [player_line(P) || P <- maps:get(top_players, R)],
                {ok, lines([fmt("~ts profile", [maps:get(team, R)]),
                            fmt("Match record (all files): ~B played, ~B W, ~B D, ~B L, win rate ~.1f%",
                                [maps:get(played, Rec), maps:get(wins, Rec), maps:get(draws, Rec),
                                 maps:get(losses, Rec), maps:get(win_rate, Rec)]),
                            fmt("FIFA squad: ~B players, average overall ~.1f",
                                [maps:get(squad_size, R), maps:get(avg_overall, R)]),
                            <<"Top players:">> | Top])};
            {error, _} = E -> E
        end
    end).

%% --- argument handling -------------------------------------------------------

%% Validates the JSON arguments for the given keys and hands the typed map to Fun.
with_opts(Args, Keys, Fun) ->
    case collect(Args, Keys, #{}) of
        {ok, Opts} -> Fun(Opts);
        {error, _} = E -> E
    end.

collect(_Args, [], Acc) -> {ok, Acc};
collect(Args, [K | Ks], Acc) ->
    Raw = maps:get(atom_to_binary(K), Args, undefined),
    case normalise(K, Raw) of
        {ok, undefined} -> collect(Args, Ks, Acc);
        {ok, V} -> collect(Args, Ks, Acc#{K => V});
        error -> {error, iolist_to_binary(["Invalid value for ", atom_to_binary(K)])}
    end.

normalise(_K, undefined) -> {ok, undefined};
normalise(_K, null) -> {ok, undefined};
normalise(K, V) when K =:= season; K =:= limit; K =:= min_overall ->
    case V of
        I when is_integer(I) -> {ok, I};
        B when is_binary(B) ->
            case brazil_soccer_names:to_int(B) of
                {ok, I} -> {ok, I};
                error -> error
            end;
        _ -> error
    end;
normalise(_K, V) when is_binary(V) ->
    case brazil_soccer_names:trim(V) of
        <<>> -> {ok, undefined};
        T -> {ok, T}
    end;
normalise(_, _) -> error.

%% --- rendering ---------------------------------------------------------------

match_line(M) ->
    fmt("~ts: ~ts ~B-~B ~ts (~ts~ts)",
        [M#match.date, M#match.home, M#match.home_goals, M#match.away_goals, M#match.away,
         brazil_soccer_names:competition_label(M#match.competition),
         round_part(M#match.competition, M#match.round)]).

round_part(_, <<>>) -> <<>>;
round_part(<<"brasileirao">>, R) -> fmt(" Round ~ts", [R]);
round_part(<<"copa_do_brasil">>, R) -> fmt(" Round ~ts", [R]);
round_part(_, R) -> fmt(" ~ts", [R]).

signed(N) when N > 0 -> fmt("+~B", [N]);
signed(N) -> fmt("~B", [N]).

scope(R) ->
    Parts = [case maps:get(season, R) of undefined -> <<"all seasons">>; S -> integer_to_binary(S) end,
             case maps:get(competition, R) of
                 undefined -> <<"all competitions">>;
                 C -> brazil_soccer_names:competition_label(C)
             end,
             case maps:get(venue, R) of
                 any -> <<"all venues">>;
                 V -> atom_to_binary(V)
             end],
    lists:join(", ", Parts).

player_line(P) ->
    fmt("~ts - Overall: ~B, Position: ~ts, Club: ~ts, Nationality: ~ts, Age: ~B",
        [P#player.name, P#player.overall, P#player.position, P#player.club,
         P#player.nationality, P#player.age]).

lines(Items) -> iolist_to_binary(lists:join("\n", Items)).

fmt(Format, Args) ->
    unicode:characters_to_binary(io_lib:format(Format, Args)).

tool(Name, Desc, Props, Required) ->
    #{<<"name">> => Name,
      <<"description">> => Desc,
      <<"inputSchema">> => #{<<"type">> => <<"object">>,
                             <<"properties">> => maps:from_list(
                                 [{atom_to_binary(K), prop(T)} || {K, T} <- maps:to_list(Props)]),
                             <<"required">> => [atom_to_binary(R) || R <- Required]}}.

prop({desc_str, D}) -> #{<<"type">> => <<"string">>, <<"description">> => D};
prop({desc_int, D}) -> #{<<"type">> => <<"integer">>, <<"description">> => D}.

str(D) -> {desc_str, D}.
int(D) -> {desc_int, D}.
