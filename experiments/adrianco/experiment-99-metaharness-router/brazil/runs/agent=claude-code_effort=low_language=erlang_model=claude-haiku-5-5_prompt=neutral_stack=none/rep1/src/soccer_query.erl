%%% @doc Query layer over the loaded database (see soccer_data).
%%%
%%% Every function takes the Db map and a plain options map. Options hold raw
%%% user input (binaries, integers) or `undefined' when absent; they are
%%% normalised here, so callers never need to pre-process team or competition names.
-module(soccer_query).

-export([search_matches/2, team_record/3, head_to_head/4, standings/2,
         league_stats/2, search_players/2]).

%% @doc Matches filtered by team/opponent/competition/season/date/venue, newest first.
search_matches(#{matches := Ms}, Opts) ->
    P = prepare(Opts),
    Hits = lists:sort(fun newer_first/2, [M || M <- Ms, keep(M, P)]),
    Shown = lists:sublist(Hits, maps:get(limit, P)),
    #{total => length(Hits),
      returned => length(Shown),
      matches => [match_view(M) || M <- Shown]}.

%% @doc Win/draw/loss and goal totals for one team.
team_record(#{matches := Ms}, Team, Opts) ->
    P = prepare(maps:put(team, Team, Opts)),
    Key = maps:get(team_key, P),
    Hits = [{side(M, Key), M} || M <- Ms, keep(M, P)],
    Totals = lists:foldl(
               fun({S, M}, Acc) ->
                       {GF, GA} = perspective(S, M),
                       tally(Acc, GF, GA)
               end, empty_tally(), Hits),
    Name = case Hits of
               [{S, M} | _] -> display(S, M);
               [] -> soccer_text:clean_name(Team)
           end,
    maps:merge(#{team => Name}, summary(Totals)).

%% @doc Results between two teams, from team A's point of view.
head_to_head(#{matches := Ms}, TeamA, TeamB, Opts) ->
    P = (prepare(Opts))#{team_key => undefined, opp_key => undefined},
    KA = soccer_text:norm(TeamA),
    KB = soccer_text:norm(TeamB),
    Hits = [{SA, M} || M <- Ms, keep(M, P), SA <- [orient(M, KA, KB)], SA =/= none],
    Totals = lists:foldl(
               fun({SA, M}, Acc) ->
                       {GF, GA} = perspective(SA, M),
                       tally(Acc, GF, GA)
               end, empty_tally(), Hits),
    Recent = lists:sublist(lists:sort(fun newer_first/2, [M || {_, M} <- Hits]),
                           maps:get(limit, P)),
    {NameA, NameB} = case Hits of
                         [{SA, M} | _] -> {display(SA, M), display(other(SA), M)};
                         [] -> {soccer_text:clean_name(TeamA), soccer_text:clean_name(TeamB)}
                     end,
    #{team_a => NameA,
      team_b => NameB,
      played => maps:get(played, Totals),
      a_wins => maps:get(wins, Totals),
      draws => maps:get(draws, Totals),
      b_wins => maps:get(losses, Totals),
      a_goals => maps:get(goals_for, Totals),
      b_goals => maps:get(goals_against, Totals),
      recent_matches => [match_view(M) || M <- Recent]}.

%% @doc League table (3 points for a win, 1 for a draw) for one competition and season.
standings(#{matches := Ms}, Opts) ->
    P = (prepare(Opts))#{team_key => undefined, opp_key => undefined},
    Table = lists:foldl(fun add_match/2, #{}, [M || M <- Ms, keep(M, P)]),
    Sorted = lists:sort(fun(A, B) -> sort_key(A) =< sort_key(B) end, maps:values(Table)),
    Rows = [finalize(R, Pos) || {R, Pos} <- lists:zip(Sorted, lists:seq(1, length(Sorted)))],
    #{competition => maps:get(competition, Opts, null),
      season => maps:get(season, Opts, null),
      teams => length(Rows),
      table => Rows}.

%% @doc Scope-wide aggregate statistics: goals, home/draw/away percentages, biggest wins.
league_stats(#{matches := Ms}, Opts) ->
    P = (prepare(Opts))#{team_key => undefined, opp_key => undefined},
    Hits = [M || M <- Ms, keep(M, P)],
    N = length(Hits),
    Goals = lists:sum([goals(M) || M <- Hits]),
    HomeWins = count(fun(M) -> maps:get(home_goals, M) > maps:get(away_goals, M) end, Hits),
    Draws = count(fun(M) -> maps:get(home_goals, M) =:= maps:get(away_goals, M) end, Hits),
    AwayWins = count(fun(M) -> maps:get(home_goals, M) < maps:get(away_goals, M) end, Hits),
    Biggest = lists:sublist(lists:sort(fun by_margin/2, Hits), 5),
    #{matches => N,
      total_goals => Goals,
      avg_goals_per_match => avg(Goals, N),
      home_win_pct => pct(HomeWins, N),
      draw_pct => pct(Draws, N),
      away_win_pct => pct(AwayWins, N),
      biggest_wins => [match_view(M) || M <- Biggest]}.

%% @doc FIFA player search. `position' may be a code ("ST") or a group
%% ("forward", "midfielder", "defender", "goalkeeper").
search_players(#{players := Ps}, Opts) ->
    NameK = key(maps:get(name, Opts, undefined)),
    NatK = key(maps:get(nationality, Opts, undefined)),
    ClubK = key(maps:get(club, Opts, undefined)),
    Positions = positions(maps:get(position, Opts, undefined)),
    Min = maps:get(min_overall, Opts, undefined),
    Limit = maps:get(limit, Opts, 20),
    Hits = lists:sort(fun by_rating/2,
                       [Pl || Pl <- Ps, player_ok(Pl, NameK, NatK, ClubK, Positions, Min)]),
    #{total => length(Hits),
      returned => min(length(Hits), Limit),
      players => [player_view(Pl) || Pl <- lists:sublist(Hits, Limit)]}.

%% --- filtering --------------------------------------------------------------

prepare(Opts) ->
    #{team_key => key(maps:get(team, Opts, undefined)),
      opp_key => key(maps:get(opponent, Opts, undefined)),
      comp_key => comp_key(maps:get(competition, Opts, undefined)),
      season => maps:get(season, Opts, undefined),
      from => maps:get(date_from, Opts, undefined),
      to => maps:get(date_to, Opts, undefined),
      venue => maps:get(venue, Opts, undefined),
      limit => maps:get(limit, Opts, 20)}.

keep(M, P) ->
    side_ok(M, maps:get(team_key, P), maps:get(venue, P))
        andalso side_ok(M, maps:get(opp_key, P), undefined)
        andalso optional_eq(maps:get(comp_key, P), maps:get(comp_key, M))
        andalso optional_eq(maps:get(season, P), maps:get(season, M))
        andalso (maps:get(from, P) =:= undefined orelse maps:get(date, M) >= maps:get(from, P))
        andalso (maps:get(to, P) =:= undefined orelse maps:get(date, M) =< maps:get(to, P)).

side_ok(_, undefined, _) ->
    true;
side_ok(M, Key, Venue) ->
    case side(M, Key) of
        none -> false;
        Side -> Venue =:= undefined orelse Venue =:= <<"any">> orelse Venue =:= atom_to_binary(Side)
    end.

optional_eq(undefined, _) -> true;
optional_eq(Wanted, Actual) -> Wanted =:= Actual.

%% Which side of the match `Key' plays on.
side(M, Key) ->
    case soccer_text:team_matches(Key, maps:get(home_key, M)) of
        true ->
            home;
        false ->
            case soccer_text:team_matches(Key, maps:get(away_key, M)) of
                true -> away;
                false -> none
            end
    end.

orient(M, KA, KB) ->
    case {side(M, KA), side(M, KB)} of
        {home, away} -> home;
        {away, home} -> away;
        _ -> none
    end.

other(home) -> away;
other(away) -> home.

key(undefined) -> undefined;
key(Raw) ->
    case soccer_text:norm(Raw) of
        <<>> -> undefined;
        K -> K
    end.

comp_key(undefined) -> undefined;
comp_key(Raw) -> soccer_text:norm(soccer_data:competition_label(Raw)).

player_ok(P, NameK, NatK, ClubK, Positions, Min) ->
    (NameK =:= undefined orelse binary:match(maps:get(name_key, P), NameK) =/= nomatch)
        andalso (NatK =:= undefined orelse maps:get(nationality_key, P) =:= NatK)
        andalso (ClubK =:= undefined orelse soccer_text:team_matches(ClubK, maps:get(club_key, P)))
        andalso (Positions =:= undefined orelse lists:member(maps:get(position, P), Positions))
        andalso (Min =:= undefined orelse rating(P) >= Min).

positions(undefined) -> undefined;
positions(Raw) ->
    case soccer_text:norm(Raw) of
        <<"forward">> -> [<<"ST">>, <<"CF">>, <<"LW">>, <<"RW">>, <<"LF">>, <<"RF">>, <<"LS">>, <<"RS">>];
        <<"midfielder">> -> [<<"CM">>, <<"CAM">>, <<"CDM">>, <<"LM">>, <<"RM">>, <<"LAM">>, <<"RAM">>,
                             <<"LCM">>, <<"RCM">>, <<"LDM">>, <<"RDM">>];
        <<"defender">> -> [<<"CB">>, <<"LB">>, <<"RB">>, <<"LWB">>, <<"RWB">>, <<"LCB">>, <<"RCB">>];
        <<"goalkeeper">> -> [<<"GK">>];
        _ -> [soccer_text:trim(unicode:characters_to_binary(string:uppercase(Raw)))]
    end.

%% --- aggregation helpers ----------------------------------------------------

perspective(home, M) -> {maps:get(home_goals, M), maps:get(away_goals, M)};
perspective(away, M) -> {maps:get(away_goals, M), maps:get(home_goals, M)}.

display(home, M) -> maps:get(home, M);
display(away, M) -> maps:get(away, M).

empty_tally() ->
    #{played => 0, wins => 0, draws => 0, losses => 0, goals_for => 0, goals_against => 0}.

tally(#{played := P, wins := W, draws := D, losses := L, goals_for := F, goals_against := A} = T,
      GF, GA) ->
    T#{played => P + 1,
       wins => W + bool(GF > GA),
       draws => D + bool(GF =:= GA),
       losses => L + bool(GF < GA),
       goals_for => F + GF,
       goals_against => A + GA}.

bool(true) -> 1;
bool(false) -> 0.

summary(#{played := P, wins := W} = T) ->
    T#{win_rate_pct => pct(W, P)}.

%% Teams are identified by normalised name plus state, so Atlético-MG and
%% Atlético-PR stay separate clubs in the table.
add_match(M, Table0) ->
    HG = maps:get(home_goals, M),
    AG = maps:get(away_goals, M),
    Table1 = add_side(Table0, {maps:get(home_key, M), maps:get(home_state, M)},
                      maps:get(home, M), HG, AG),
    add_side(Table1, {maps:get(away_key, M), maps:get(away_state, M)},
             maps:get(away, M), AG, HG).

add_side(Table, Id, Name, GF, GA) ->
    Row = maps:get(Id, Table, (empty_tally())#{team => Name, state => element(2, Id)}),
    Table#{Id => tally(Row, GF, GA)}.

sort_key(R) ->
    {-points(R), -(goal_diff(R)), -maps:get(wins, R), -maps:get(goals_for, R),
     maps:get(team, R), maps:get(state, R)}.

points(R) -> 3 * maps:get(wins, R) + maps:get(draws, R).

goal_diff(R) ->
    maps:get(goals_for, R) - maps:get(goals_against, R).

finalize(R, Pos) ->
    (maps:with([team, played, wins, draws, losses, goals_for, goals_against], R))#{
      position => Pos,
      state => blank_to_null(maps:get(state, R)),
      goal_difference => goal_diff(R),
      points => points(R)}.

goals(M) -> maps:get(home_goals, M) + maps:get(away_goals, M).

margin(M) -> abs(maps:get(home_goals, M) - maps:get(away_goals, M)).

by_margin(A, B) -> margin(A) >= margin(B).

newer_first(A, B) -> maps:get(date, A) >= maps:get(date, B).

pct(_, 0) -> 0.0;
pct(Part, Total) -> round(Part * 1000 / Total) / 10.

avg(_, 0) -> 0.0;
avg(Total, N) -> round(Total * 100 / N) / 100.

count(Pred, L) -> length(lists:filter(Pred, L)).

%% --- views ------------------------------------------------------------------

match_view(M) ->
    #{date => maps:get(date, M),
      home => maps:get(home, M),
      away => maps:get(away, M),
      score => iolist_to_binary([integer_to_binary(maps:get(home_goals, M)), $-,
                                 integer_to_binary(maps:get(away_goals, M))]),
      competition => maps:get(competition, M),
      season => maps:get(season, M),
      round => blank_to_null(maps:get(round, M))}.

player_view(P) ->
    #{name => maps:get(name, P),
      age => nullable(maps:get(age, P)),
      nationality => maps:get(nationality, P),
      overall => nullable(maps:get(overall, P)),
      potential => nullable(maps:get(potential, P)),
      club => maps:get(club, P),
      position => maps:get(position, P),
      jersey_number => nullable(maps:get(jersey_number, P)),
      value => blank_to_null(maps:get(value, P))}.

by_rating(A, B) ->
    {-rating(A), maps:get(name, A)} =< {-rating(B), maps:get(name, B)}.

rating(P) ->
    case maps:get(overall, P) of
        undefined -> 0;
        R -> R
    end.

nullable(undefined) -> null;
nullable(V) -> V.

blank_to_null(<<>>) -> null;
blank_to_null(V) -> V.
