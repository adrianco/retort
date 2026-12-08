%% Context: query layer over the in-memory dataset. Every public function takes a
%% map of options (atom keys, binary/integer values) and returns {ok, Result} or
%% {error, Message}. Team names are resolved to normalised keys; ambiguous names
%% are reported rather than guessed.
-module(brazil_soccer_query).
-include("brazil_soccer.hrl").
-export([find_matches/1, team_record/1, head_to_head/1, standings/1,
         stats_summary/1, search_players/1, team_profile/1]).

-define(FAIL(Msg), throw({query_error, Msg})).

run(Fun) ->
    try Fun()
    catch throw:{query_error, Msg} -> {error, Msg}
    end.

%% --- matches ----------------------------------------------------------------

find_matches(Opts) ->
    run(fun() ->
        Spec = spec(Opts),
        Matches = filter(Spec),
        {ok, #{total => length(Matches),
               matches => lists:sublist(sort_recent(Matches), limit(Opts, 20))}}
    end).

head_to_head(Opts) ->
    run(fun() ->
        Spec = spec(Opts),
        T = required(team, Spec),
        O = required(opponent, Spec),
        Matches = filter(Spec),
        {ok, #{team => display(T), opponent => display(O),
               stats => stats(T, Matches),
               matches => lists:sublist(sort_recent(Matches), limit(Opts, 10))}}
    end).

team_record(Opts) ->
    run(fun() ->
        Spec = spec(Opts),
        T = required(team, Spec),
        Matches = filter(Spec#{opponent => undefined}),
        {ok, maps:merge(stats(T, Matches),
                        #{team => display(T), season => maps:get(season, Spec),
                          competition => maps:get(competition, Spec),
                          venue => maps:get(venue, Spec)})}
    end).

%% Points table for one competition-season, calculated from match results.
standings(Opts) ->
    run(fun() ->
        Season = required(season, spec(Opts)),
        Comp = case maps:get(competition, Opts, undefined) of
                   undefined -> <<"brasileirao">>;
                   C -> brazil_soccer_names:competition(C)
               end,
        Matches = [M || M <- matches(), M#match.season =:= Season,
                        M#match.competition =:= Comp],
        Keys = lists:usort([K || M <- Matches, K <- [M#match.home_key, M#match.away_key]]),
        Rows = [table_row(K, Matches) || K <- Keys],
        Sorted = lists:sort(fun standing_order/2, Rows),
        {ok, #{season => Season, competition => Comp,
               table => lists:zip(lists:seq(1, length(Sorted)), Sorted)}}
    end).

stats_summary(Opts) ->
    run(fun() ->
        Spec = spec(Opts),
        Matches = filter(Spec#{team => undefined, opponent => undefined}),
        N = length(Matches),
        Goals = lists:sum([M#match.home_goals + M#match.away_goals || M <- Matches]),
        Home = length([M || M <- Matches, M#match.home_goals > M#match.away_goals]),
        Draws = length([M || M <- Matches, M#match.home_goals =:= M#match.away_goals]),
        Away = N - Home - Draws,
        BiggestWins = lists:sublist(lists:sort(fun biggest/2,
                        [M || M <- Matches, M#match.home_goals =/= M#match.away_goals]), 5),
        {ok, #{matches => N,
               goals => Goals,
               avg_goals_per_match => pct_round(Goals, N, 2),
               home_win_pct => pct(Home, N),
               draw_pct => pct(Draws, N),
               away_win_pct => pct(Away, N),
               biggest_wins => BiggestWins,
               season => maps:get(season, Spec),
               competition => maps:get(competition, Spec)}}
    end).

%% --- players ----------------------------------------------------------------

search_players(Opts) ->
    run(fun() ->
        Name = text(name, Opts),
        Nat = text(nationality, Opts),
        Club = text(club, Opts),
        Pos = text(position, Opts),
        Min = maps:get(min_overall, Opts, 0),
        Found = [P || P <- players(),
                      contains(Name, P#player.name),
                      contains(Nat, P#player.nationality),
                      contains(Club, P#player.club),
                      pos_ok(Pos, P#player.position),
                      P#player.overall >= Min],
        Sorted = lists:sort(fun player_order/2, Found),
        {ok, #{total => length(Sorted),
               players => lists:sublist(Sorted, limit(Opts, 20))}}
    end).

team_profile(Opts) ->
    run(fun() ->
        {T, Display, Base, State} = resolve(required_text(team, Opts)),
        Squad = [P || P <- players(), in_squad(P#player.club, Base, State)],
        Overalls = [P#player.overall || P <- Squad],
        Avg = case Overalls of
                  [] -> 0.0;
                  _ -> round(lists:sum(Overalls) * 10 / length(Overalls)) / 10
              end,
        Top = lists:sublist(lists:sort(fun player_order/2, Squad), 5),
        {ok, #{team => Display,
               squad_size => length(Squad),
               avg_overall => Avg,
               top_players => Top,
               record => stats(T, matches())}}
    end).

%% --- shared helpers ----------------------------------------------------------

%% Resolves string options into the normalised form used by the filters.
spec(Opts) ->
    #{team => team_opt(team, Opts),
      opponent => team_opt(opponent, Opts),
      competition => competition_opt(Opts),
      season => int_opt(season, Opts),
      from => date_opt(date_from, Opts),
      to => date_opt(date_to, Opts),
      venue => venue_opt(Opts)}.

team_opt(K, Opts) ->
    case text(K, Opts) of
        undefined -> undefined;
        Q -> {Id, _, _, _} = resolve(Q), Id
    end.

competition_opt(Opts) ->
    case text(competition, Opts) of
        undefined -> undefined;
        C -> brazil_soccer_names:competition(C)
    end.

int_opt(K, Opts) ->
    case maps:get(K, Opts, undefined) of
        undefined -> undefined;
        I when is_integer(I) -> I;
        Other -> ?FAIL(iolist_to_binary(["Expected an integer for ", atom_to_binary(K),
                                         ", got ", io_lib:format("~p", [Other])]))
    end.

date_opt(K, Opts) ->
    case text(K, Opts) of
        undefined -> undefined;
        Raw ->
            case brazil_soccer_names:parse_date(Raw) of
                {ok, Iso} -> Iso;
                error -> ?FAIL(<<"Invalid date (use yyyy-mm-dd or dd/mm/yyyy): ", Raw/binary>>)
            end
    end.

venue_opt(Opts) ->
    case text(venue, Opts) of
        undefined -> any;
        <<"any">> -> any;
        <<"home">> -> home;
        <<"away">> -> away;
        _ -> ?FAIL(<<"venue must be home, away or any">>)
    end.

text(K, Opts) ->
    case maps:get(K, Opts, undefined) of
        undefined -> undefined;
        V when is_binary(V) ->
            case brazil_soccer_names:trim(V) of
                <<>> -> undefined;
                T -> T
            end;
        _ -> undefined
    end.

limit(Opts, Default) ->
    case maps:get(limit, Opts, Default) of
        L when is_integer(L), L > 0 -> min(L, 200);
        _ -> Default
    end.

required(K, Spec) ->
    case maps:get(K, Spec) of
        undefined -> ?FAIL(iolist_to_binary([atom_to_binary(K), " is required"]));
        V -> V
    end.

%% Resolve a free-text team name to {Id, Display, State}. An explicit state ("Atletico-MG")
%% must match exactly. Otherwise the base name must identify one club; several clubs
%% sharing that base are reported as ambiguous rather than guessed.
resolve(Query) ->
    {_Display, QBase, QState} = brazil_soccer_names:parse_team(Query),
    Teams = teams(),
    case QState of
        undefined ->
            case candidates(Teams, fun(B) -> B =:= QBase end) of
                [] ->
                    case candidates(Teams, fun(B) -> brazil_soccer_names:word_match(B, QBase) end) of
                        [] -> ?FAIL(<<"No team matches \"", Query/binary, "\"">>);
                        Ids -> choose(Query, Ids, Teams)
                    end;
                Ids -> choose(Query, Ids, Teams)
            end;
        _ ->
            Id = brazil_soccer_names:team_id(QBase, QState),
            case maps:is_key(Id, Teams) of
                true -> entry(Id, Teams);
                false -> ?FAIL(<<"No team matches \"", Query/binary, "\"">>)
            end
    end.

%% One candidate is used directly. Several candidates resolve to the dominant club
%% when it has at least three times as many matches as the next one; otherwise the
%% name is ambiguous and the candidates are listed.
choose(_Query, [Id], Teams) ->
    entry(Id, Teams);
choose(Query, Ids, Teams) ->
    Counts = lists:sort(fun({A, _}, {B, _}) -> A >= B end,
                        [{appearances(Id), Id} || Id <- Ids]),
    case Counts of
        [{Top, Id}, {Second, _} | _] when Top >= 3 * Second, Top > 0 -> entry(Id, Teams);
        _ -> ambiguous(Query, Ids, Teams)
    end.

appearances(Id) ->
    length([M || M <- matches(),
                 M#match.home_key =:= Id orelse M#match.away_key =:= Id]).

candidates(Teams, Pred) ->
    lists:sort([Id || {Id, {B, _, _}} <- maps:to_list(Teams), Pred(B)]).

ambiguous(Query, Ids, Teams) ->
    Names = [display(Id) || Id <- lists:sublist(Ids, 10), maps:is_key(Id, Teams)],
    ?FAIL(iolist_to_binary(["Ambiguous team \"", Query, "\". Did you mean: ",
                            lists:join(", ", Names), "?"])).

entry(Id, Teams) ->
    {Base, Display, State} = maps:get(Id, Teams),
    {Id, Display, Base, State}.

display(Id) ->
    case maps:find(Id, teams()) of
        {ok, {_, D, _}} -> D;
        error -> Id
    end.

teams() -> maps:get(teams, brazil_soccer_data:dataset()).

%% A FIFA club belongs to the team when its base name matches and, if the team is
%% state-qualified, the club's state (when it has one) agrees.
in_squad(Club, Base, State) ->
    {_, CBase, CState} = brazil_soccer_names:parse_team(Club),
    brazil_soccer_names:word_match(CBase, Base) andalso
        (CState =:= undefined orelse State =:= undefined orelse CState =:= State).

required_text(K, Opts) ->
    case text(K, Opts) of
        undefined -> ?FAIL(iolist_to_binary([atom_to_binary(K), " is required"]));
        V -> V
    end.

matches() -> maps:get(matches, brazil_soccer_data:dataset()).
players() -> maps:get(players, brazil_soccer_data:dataset()).

filter(Spec) ->
    [M || M <- matches(), matches_spec(M, Spec)].

matches_spec(M, #{team := T, opponent := O, competition := C, season := Se,
                  from := F, to := To, venue := V}) ->
    plays(M, T, V) andalso plays(M, O, any) andalso
        eq(C, M#match.competition) andalso eq(Se, M#match.season) andalso
        not_before(F, M#match.date) andalso not_after(To, M#match.date).

plays(_, undefined, _) -> true;
plays(#match{home_key = K}, Key, home) -> K =:= Key;
plays(#match{away_key = K}, Key, away) -> K =:= Key;
plays(#match{home_key = H, away_key = A}, Key, any) -> H =:= Key orelse A =:= Key.

eq(undefined, _) -> true;
eq(X, X) -> true;
eq(_, _) -> false.

not_before(undefined, _) -> true;
not_before(From, Date) -> Date >= From.

not_after(undefined, _) -> true;
not_after(To, Date) -> Date =< To.

sort_recent(Matches) ->
    lists:sort(fun(A, B) -> A#match.date >= B#match.date end, Matches).

biggest(A, B) ->
    MA = abs(A#match.home_goals - A#match.away_goals),
    MB = abs(B#match.home_goals - B#match.away_goals),
    case MA =:= MB of
        true -> (A#match.home_goals + A#match.away_goals) >= (B#match.home_goals + B#match.away_goals);
        false -> MA > MB
    end.

%% Record for one team across a list of matches.
stats(Key, Matches) ->
    Involved = [M || M <- Matches, M#match.home_key =:= Key orelse M#match.away_key =:= Key],
    Acc = lists:foldl(fun(M, A) -> add_result(Key, M, A) end,
                      #{played => 0, wins => 0, draws => 0, losses => 0, gf => 0, ga => 0},
                      Involved),
    #{played := P, wins := W} = Acc,
    Acc#{win_rate => pct(W, P)}.

add_result(Key, M, Acc0) ->
    {For, Against} = case M#match.home_key =:= Key of
                         true -> {M#match.home_goals, M#match.away_goals};
                         false -> {M#match.away_goals, M#match.home_goals}
                     end,
    Outcome = if For > Against -> wins;
                 For =:= Against -> draws;
                 true -> losses
              end,
    Acc1 = maps:update_with(played, fun(V) -> V + 1 end, Acc0),
    Acc2 = maps:update_with(gf, fun(V) -> V + For end, Acc1),
    Acc3 = maps:update_with(ga, fun(V) -> V + Against end, Acc2),
    maps:update_with(Outcome, fun(V) -> V + 1 end, Acc3).

table_row(Key, Matches) ->
    S = stats(Key, Matches),
    #{team => display(Key),
      played => maps:get(played, S),
      wins => maps:get(wins, S),
      draws => maps:get(draws, S),
      losses => maps:get(losses, S),
      gf => maps:get(gf, S),
      ga => maps:get(ga, S),
      gd => maps:get(gf, S) - maps:get(ga, S),
      points => 3 * maps:get(wins, S) + maps:get(draws, S)}.

standing_order(A, B) ->
    {-maps:get(points, A), -maps:get(gd, A), -maps:get(gf, A), maps:get(team, A)}
        =< {-maps:get(points, B), -maps:get(gd, B), -maps:get(gf, B), maps:get(team, B)}.

player_order(A, B) ->
    {-A#player.overall, A#player.name} =< {-B#player.overall, B#player.name}.

contains(undefined, _) -> true;
contains(Needle, Hay) ->
    binary:match(brazil_soccer_names:fold(Hay), brazil_soccer_names:fold(Needle)) =/= nomatch.

pos_ok(undefined, _) -> true;
pos_ok(Want, Pos) -> upper(Want) =:= upper(Pos).

upper(Bin) -> unicode:characters_to_binary(string:uppercase(Bin)).

pct(_, 0) -> 0.0;
pct(Part, Whole) -> round(Part * 1000 / Whole) / 10.

pct_round(_, 0, _) -> 0.0;
pct_round(Part, Whole, Digits) ->
    Factor = math:pow(10, Digits),
    round(Part * Factor / Whole) / Factor.
