-module(soccer_query).
-export([tools/0, run/3]).

tools() ->
    [#{name => Name, description => Description,
       inputSchema => #{type => object, properties => maps:from_list(Fields),
                        required => Required, additionalProperties => false}}
     || {Name, Description, Fields, Required} <- definitions()].

definitions() ->
    Match = [
        field(team, <<"Team name, full name or alias">>),
        field(opponent, <<"Second team. Use with team for head-to-head fixtures">>),
        choice(venue, [<<"either">>, <<"home">>, <<"away">>]),
        field(competition, <<"Brasileirão (Serie A), Serie B, Serie C, Copa do Brasil or Libertadores"/utf8>>),
        integer(season, 1, 9999),
        field(from_date, <<"Inclusive start date, YYYY-MM-DD or DD/MM/YYYY">>),
        field(to_date, <<"Inclusive end date, YYYY-MM-DD or DD/MM/YYYY">>),
        integer(round, 1, 9999),
        field(stage, <<"Stage, e.g. final, semifinals, quarterfinals, round of 16, group stage">>),
        {<<"derbies">>, #{type => boolean, description => <<"Only traditional rivalries">>}},
        field(source, <<"Exact CSV filename for the source view. Omit for merged fixtures">>)],
    Page = [integer(limit, 1, 200), integer(offset, 0, 1000000)],
    Player = [field(name, <<"Substring of player name. Gabriel Barbosa also matches his FIFA entry">>),
              field(nationality, <<"Nationality, e.g. Brazil or Brazilian">>),
              field(club, <<"Club name or substring">>),
              field(position, <<"FIFA position code or forward, midfielder, defender or goalkeeper">>),
              integer(min_overall, 0, 100),
              {<<"brazilian_clubs">>, #{type => boolean,
                  description => <<"Only clubs identified in the domestic match datasets">>}}],
    [
        {<<"find_matches">>, <<"Find fixtures, scores, schedules and brackets. Latest first by default. "
            "Use margin for biggest victories, derbies for rivals, or stage=final for finals.">>,
         Match ++ Page ++ [choice(sort, [<<"latest">>, <<"earliest">>, <<"margin">>])], []},
        {<<"team_stats">>, <<"Get record, points, goals and win rate for a team, optionally against "
            "an opponent. Includes splits by season, competition and venue.">>,
         Match, [<<"team">>]},
        {<<"find_players">>, <<"Search the FIFA snapshot, ranked by overall rating. Includes "
            "player attributes and club counts and average ratings for the filtered set.">>,
         Player ++ Page, []},
        {<<"standings">>, <<"Calculate the Serie A or Serie B table from available results. "
            "Includes leaders and bottom four as relegation candidates when coverage is complete "
            "and the competition uses a 20-team format.">>,
         [field(competition, <<"Serie A (default) or Serie B">>), integer(season, 1, 9999)], [<<"season">>]},
        {<<"match_stats">>, <<"Calculate goals per match, home/away outcomes and season trends. "
            "Compare teams by goals, wins, points or win rate. Use venue for home/away rankings. "
            "Individual goal scorers are absent from the match data.">>,
         Match ++ Page ++ [choice(rank_by, [<<"goals_for">>, <<"wins">>, <<"points">>, <<"win_rate">>]),
                          integer(min_matches, 1, 10000)], []},
        {<<"club_profile">>, <<"Join match record and competitions to a club's FIFA snapshot roster.">>,
         Match ++ Page, [<<"team">>]},
        {<<"dataset_info">>, <<"List loaded CSV row counts and explain data coverage and limitations.">>,
         [], []}
    ].

field(Name, Description) ->
    {atom_to_binary(Name), #{type => string, description => Description, minLength => 1}}.

choice(Name, Values) -> {atom_to_binary(Name), #{type => string, enum => Values}}.

integer(Name, Min, Max) ->
    {atom_to_binary(Name), #{type => integer, minimum => Min, maximum => Max}}.

run(Name, Args, Data) when is_map(Args) ->
    case lists:keyfind(Name, 1, definitions()) of
        false -> {error, <<"Unknown tool">>};
        {_, _, Fields, Required} ->
            case validate(Args, maps:from_list(Fields), Required) of
                ok -> {ok, execute(Name, Args, Data)};
                Error -> Error
            end
    end;
run(_, _, _) -> {error, <<"Tool arguments must be an object">>}.

validate(Args, Fields, Required) ->
    Missing = [K || K <- Required, not maps:is_key(K, Args)],
    Invalid = [K || {K, V} <- maps:to_list(Args), not valid(K, V, maps:get(K, Fields, #{}))],
    case {Missing, Invalid} of
        {[K | _], _} -> {error, <<"Missing argument: ", K/binary>>};
        {[], [K | _]} -> {error, <<"Invalid argument: ", K/binary>>};
        {[], []} -> validate_filters(Args)
    end.

valid(_, V, #{enum := Values}) -> lists:member(V, Values);
valid(_, V, #{type := integer, minimum := Min, maximum := Max}) ->
    is_integer(V) andalso V >= Min andalso V =< Max;
valid(_, V, #{type := boolean}) -> is_boolean(V);
valid(K, V, #{type := string}) when is_binary(V) ->
    string:trim(V) =/= <<>> andalso
        ((K =/= <<"from_date">> andalso K =/= <<"to_date">>) orelse soccer_data:date(V) =/= null);
valid(_, _, _) -> false.

validate_filters(#{<<"from_date">> := From, <<"to_date">> := To} = Args) ->
    case soccer_data:date(From) =< soccer_data:date(To) of
        true -> validate_filters(maps:remove(<<"from_date">>, Args));
        false -> {error, <<"from_date must precede or equal to_date">>}
    end;
validate_filters(#{<<"opponent">> := _} = Args) when not is_map_key(<<"team">>, Args) ->
    {error, <<"opponent requires team">>};
validate_filters(_) -> ok.

execute(<<"find_matches">>, Args, Data) ->
    Matches = matches(Args, Data),
    Sort = maps:get(<<"sort">>, Args, <<"latest">>),
    Sorted = case Sort of
        <<"earliest">> -> sort_matches(fun date_key/1, Matches);
        <<"margin">> -> sort_matches(fun margin_key/1,
                                     [M || M = #{home_goals := H, away_goals := A} <- Matches,
                                           scored(M), H =/= A]);
        _ -> sort_matches(fun latest_key/1, Matches)
    end,
    Page = page(matches, Sorted, Args),
    case maps:is_key(<<"opponent">>, Args) of
        true -> Page#{head_to_head => (team_record(Matches, team_arg(Args)))#{team => team_arg(Args)}};
        false -> Page
    end;
execute(<<"team_stats">>, Args, Data) ->
    team_stats(matches(Args, Data), team_arg(Args));
execute(<<"find_players">>, Args, Data) ->
    players(Args, Data);
execute(<<"standings">>, #{<<"season">> := Season} = Args, Data) ->
    standings(Season, soccer_data:competition(maps:get(<<"competition">>, Args, <<"serie a">>)), Data);
execute(<<"match_stats">>, Args, Data) ->
    Matches = matches(Args, Data),
    Venue = venue(Args),
    Ranking = team_records(Matches, case team_arg(Args) of any -> Venue; _ -> <<"either">> end),
    Metric = rank_metric(maps:get(<<"rank_by">>, Args, <<"points">>)),
    Minimum = maps:get(<<"min_matches">>, Args, 1),
    Sorted = lists:sort(fun(A, B) -> ranking_key(A, Metric) =< ranking_key(B, Metric) end,
                        [R || R = #{matches := N} <- Ranking, N >= Minimum]),
    (summary(Matches))#{by_season => grouped(Matches, season, fun summary/1),
                       ranking => page(teams, Sorted, Args)};
execute(<<"club_profile">>, Args, Data) ->
    Team = team_arg(Args),
    #{team => Team, match_record => team_stats(matches(Args, Data), Team),
      roster => players((maps:with([<<"limit">>, <<"offset">>], Args))#{<<"club">> => Team}, Data, exact)};
execute(<<"dataset_info">>, _, #{counts := Counts, matches := Matches}) ->
    #{source_rows => Counts, merged_fixtures => length(Matches),
      notes => [<<"Match coverage varies by competition and season. Missing scores are excluded from statistics.">>,
                <<"The FIFA snapshot describes players and clubs at collection time.">>,
                <<"No match-level scorer, penalty shootout or future live schedule feed is supplied.">>]}.

team_arg(Args) -> normalized(<<"team">>, Args, fun soccer_data:team/1).
venue(Args) -> maps:get(<<"venue">>, Args, <<"either">>).
normalized(Key, Args, Fun) ->
    case maps:find(Key, Args) of {ok, V} -> Fun(V); error -> any end.

matches(Args, #{matches := All, sources := Sources}) ->
    Base = case maps:find(<<"source">>, Args) of
        {ok, Source} -> [M#{sources => [Source]} || M <- maps:get(Source, Sources, [])];
        error -> All
    end,
    Team = team_arg(Args),
    Opponent = normalized(<<"opponent">>, Args, fun soccer_data:team/1),
    Venue = venue(Args),
    Competition = normalized(<<"competition">>, Args, fun soccer_data:competition/1),
    Stage = normalized(<<"stage">>, Args, fun stage/1),
    Season = maps:get(<<"season">>, Args, any),
    Round = maps:get(<<"round">>, Args, any),
    From = normalized(<<"from_date">>, Args, fun soccer_data:date/1),
    To = normalized(<<"to_date">>, Args, fun soccer_data:date/1),
    Derbies = maps:get(<<"derbies">>, Args, false),
    [M || M = #{home := H, away := A, date := D, season := Y, competition := C} <- Base,
          pairing(Team, Opponent, Venue, H, A),
          equal(Competition, C), equal(Season, Y),
          equal(Stage, maps:get(stage, M, null)), equal(Round, maps:get(round, M, null)),
          in_range(D, From, To), (not Derbies orelse derby(H, A))].

stage(Text) ->
    case soccer_data:fold(Text) of
        <<"finals">> -> <<"final">>;
        <<"semifinal">> -> <<"semifinals">>;
        <<"quarterfinal">> -> <<"quarterfinals">>;
        Value -> Value
    end.

pairing(any, any, _, _, _) -> true;
pairing(T, O, V, H, A) ->
    (V =/= <<"away">> andalso T =:= H andalso equal(O, A)) orelse
    (V =/= <<"home">> andalso T =:= A andalso equal(O, H)).

equal(any, _) -> true;
equal(Value, Actual) -> Value =:= Actual.

in_range(_, any, any) -> true;
in_range(null, _, _) -> false;
in_range(D, From, To) -> (From =:= any orelse D >= From) andalso (To =:= any orelse D =< To).

derby(Home, Away) ->
    Groups = [
        [<<"flamengo">>, <<"fluminense">>, <<"vasco da gama">>, <<"botafogo">>],
        [<<"corinthians">>, <<"palmeiras">>, <<"sao paulo">>, <<"santos">>],
        [<<"gremio">>, <<"internacional">>],
        [<<"atletico mineiro">>, <<"cruzeiro">>, <<"america mg">>],
        [<<"athletico paranaense">>, <<"coritiba">>, <<"parana">>],
        [<<"bahia">>, <<"vitoria">>], [<<"ceara">>, <<"fortaleza">>],
        [<<"sport">>, <<"nautico">>, <<"santa cruz">>], [<<"remo">>, <<"paysandu">>],
        [<<"goias">>, <<"vila nova">>, <<"atletico goianiense">>],
        [<<"avai">>, <<"figueirense">>], [<<"crb">>, <<"csa">>], [<<"abc">>, <<"america rn">>]],
    Home =/= Away andalso lists:any(fun(G) -> lists:member(Home, G) andalso lists:member(Away, G) end, Groups).

sort_matches(Key, Matches) ->
    [M || {_, M} <- lists:keysort(1, [{Key(M), M} || M <- Matches])].

date_key(#{date := D, home := H, away := A, competition := C}) -> {D =:= null, D, H, A, C}.
latest_key(M) ->
    {Missing, _, H, A, C} = date_key(M),
    {Missing, descending_date(maps:get(date, M)), H, A, C}.
descending_date(null) -> 0;
descending_date(<<Y:4/binary, "-", M:2/binary, "-", D:2/binary>>) ->
    -binary_to_integer(<<Y/binary, M/binary, D/binary>>).

margin_key(M = #{home_goals := H, away_goals := A}) -> {-abs(H - A), latest_key(M)}.
scored(#{home_goals := H, away_goals := A}) -> is_integer(H) andalso is_integer(A).

page(Key, Rows, Args) ->
    Total = length(Rows),
    Offset = maps:get(<<"offset">>, Args, 0),
    Limit = maps:get(<<"limit">>, Args, 20),
    Slice = lists:sublist(Rows, Offset + 1, Limit),
    Next = case Offset + length(Slice) < Total of true -> Offset + length(Slice); false -> null end,
    #{Key => Slice, total => Total, offset => Offset, next_offset => Next}.

record(Results) ->
    {W, D, L, GF, GA} = lists:foldl(fun({F, A}, {Wins, Draws, Losses, For, Against}) ->
        {Wins + count(F > A), Draws + count(F =:= A), Losses + count(F < A), For + F, Against + A}
    end, {0, 0, 0, 0, 0}, Results),
    N = W + D + L,
    #{matches => N, wins => W, draws => D, losses => L, goals_for => GF, goals_against => GA,
      goal_difference => GF - GA, points => 3 * W + D, win_rate => ratio(W, N)}.

count(true) -> 1;
count(false) -> 0.
ratio(_, 0) -> null;
ratio(N, D) -> N / D.

summary(Matches) ->
    Home = record([{H, A} || M = #{home_goals := H, away_goals := A} <- Matches, scored(M)]),
    #{fixtures => length(Matches), completed => maps:get(matches, Home),
      goals => maps:get(goals_for, Home) + maps:get(goals_against, Home),
      goals_per_match => ratio(maps:get(goals_for, Home) + maps:get(goals_against, Home),
                               maps:get(matches, Home)),
      home_wins => maps:get(wins, Home), away_wins => maps:get(losses, Home),
      draws => maps:get(draws, Home), home_win_rate => maps:get(win_rate, Home),
      away_win_rate => ratio(maps:get(losses, Home), maps:get(matches, Home))}.

grouped(Matches, Key, Compute) ->
    [#{Key => Value, stats => Compute(Group)}
     || {Value, Group} <- lists:sort(maps:to_list(group(Matches, fun(M) -> maps:get(Key, M) end)))].

group(Rows, Key) ->
    lists:foldl(fun(Row, Acc) ->
        maps:update_with(Key(Row), fun(Old) -> [Row | Old] end, [Row], Acc)
    end, #{}, Rows).

team_stats(Matches, Team) ->
    Home = [M || M = #{home := H} <- Matches, H =:= Team],
    Away = [M || M = #{away := A} <- Matches, A =:= Team],
    Compute = fun(Ms) -> team_record(Ms, Team) end,
    (Compute(Matches))#{team => Team, fixtures => length(Matches),
                        home => team_record(Home, Team), away => team_record(Away, Team),
                        by_competition => grouped(Matches, competition, Compute),
                        by_season => grouped(Matches, season, Compute)}.

team_record(Matches, Team) ->
    record([perspective(M, Team) || M <- Matches, scored(M)]).

perspective(#{home := Team, home_goals := H, away_goals := A}, Team) -> {H, A};
perspective(#{home_goals := H, away_goals := A}, _) -> {A, H}.

team_records(Matches, Venue) ->
    Rows = lists:append([entries(M, Venue) || M <- Matches, scored(M)]),
    [(record([Score || {_, Score} <- Results]))#{team => Team}
     || {Team, Results} <- maps:to_list(group(Rows, fun({T, _}) -> T end))].

entries(#{home := H, away := A, home_goals := HG, away_goals := AG}, Venue) ->
    [{T, Score} || {Side, T, Score} <- [{<<"home">>, H, {HG, AG}}, {<<"away">>, A, {AG, HG}}],
                   Venue =:= <<"either">> orelse Venue =:= Side].

rank_metric(<<"wins">>) -> wins;
rank_metric(<<"goals_for">>) -> goals_for;
rank_metric(<<"win_rate">>) -> win_rate;
rank_metric(<<"points">>) -> points.

ranking_key(R, Metric) ->
    {-maps:get(Metric, R), -maps:get(wins, R), -maps:get(goal_difference, R),
     -maps:get(goals_for, R), maps:get(team, R)}.

standings(Season, C, Data) when C =:= <<"serie a">>; C =:= <<"serie b">> ->
    Matches = matches(#{<<"season">> => Season, <<"competition">> => C}, Data),
    Teams = lists:sort(fun(A, B) -> ranking_key(A, points) =< ranking_key(B, points) end,
                       team_records(Matches, <<"either">>)),
    Table = [R#{position => I} || {R, I} <- lists:zip(Teams, lists:seq(1, length(Teams)))],
    N = length(Table),
    Pairs = lists:usort([{H, A} || M = #{home := H, away := A} <- Matches, H =/= A, scored(M)]),
    Played = length([M || M <- Matches, scored(M)]),
    Complete = N > 1 andalso length(Pairs) =:= N * (N - 1) andalso Played =:= length(Pairs),
    #{season => Season, competition => C, table => Table, complete_round_robin => Complete,
      fixtures => length(Matches), completed => Played,
      leader => case Table of [#{team := T} | _] -> T; [] -> null end,
      relegation_candidates => case Complete andalso N =:= 20 of
          true -> [maps:get(team, R) || R <- lists:nthtail(N - 4, Table)];
          false -> []
      end,
      note => <<"Calculated from match scores using points, wins, goal difference and goals scored. "
                "Official adjustments and later tie-breakers are not included.">>};
standings(Season, C, _) ->
    #{season => Season, competition => C, table => [],
      note => <<"Use find_matches for cup brackets and results. Standings support Serie A and Serie B.">>}.

players(Args, Data) -> players(Args, Data, partial).

players(Args, #{players := All, brazilian_clubs := Clubs}, ClubMode) ->
    Name = normalized(<<"name">>, Args, fun soccer_data:fold/1),
    Nationality = normalized(<<"nationality">>, Args, fun nationality/1),
    Club = normalized(<<"club">>, Args, fun soccer_data:team/1),
    Position = normalized(<<"position">>, Args, fun soccer_data:fold/1),
    Minimum = maps:get(<<"min_overall">>, Args, 0),
    Domestic = maps:get(<<"brazilian_clubs">>, Args, false),
    Filtered = [P || P = #{club_key := CK, nationality_key := NK, position := Pos,
                           overall := Overall} <- All,
                     is_integer(Overall), Overall >= Minimum, name_matches(Name, P),
                     equal(Nationality, NK), club_matches(Club, CK, ClubMode),
                     position_matches(Position, Pos), (not Domestic orelse maps:is_key(CK, Clubs))],
    Ranked = lists:sort(fun(A, B) -> player_key(A) =< player_key(B) end, Filtered),
    Page = page(players, Ranked, Args),
    Visible = [maps:without([name_key, nationality_key, club_key], P) || P <- maps:get(players, Page)],
    ClubGroups = [{ClubName, Group} || {ClubName, Group} <- maps:to_list(group(Filtered,
                                              fun(#{club := C}) -> C end)), ClubName =/= <<>>],
    Breakdown = [#{club => C, players => length(Group),
                   average_overall => ratio(lists:sum([O || #{overall := O} <- Group]), length(Group))}
                 || {C, Group} <- ClubGroups],
    SortedClubs = lists:sort(fun(#{players := A, club := C1}, #{players := B, club := C2}) ->
        {-A, C1} =< {-B, C2}
    end, Breakdown),
    Page#{players => Visible, club_breakdown => lists:sublist(SortedClubs, 20),
          clubs => length(SortedClubs)}.

nationality(Text) ->
    case soccer_data:fold(Text) of
        <<"brazilian">> -> <<"brazil">>;
        <<"brasil">> -> <<"brazil">>;
        Value -> Value
    end.

name_matches(Name, #{id := 208141}) when Name =:= <<"gabriel barbosa">>; Name =:= <<"gabigol">> -> true;
name_matches(Name, #{name_key := Key}) -> contains(Name, Key).
club_matches(Club, Key, exact) -> equal(Club, Key);
club_matches(Club, Key, partial) -> contains(Club, Key).
contains(any, _) -> true;
contains(Needle, Text) -> binary:match(Text, Needle) =/= nomatch.

position_matches(any, _) -> true;
position_matches(<<"forwards">>, Pos) -> position_matches(<<"forward">>, Pos);
position_matches(<<"forward">>, Pos) ->
    lists:member(Pos, [<<"ST">>, <<"CF">>, <<"LF">>, <<"RF">>, <<"LW">>, <<"RW">>, <<"LS">>, <<"RS">>]);
position_matches(<<"midfielder">>, Pos) ->
    lists:member(Pos, [<<"CM">>, <<"CAM">>, <<"CDM">>, <<"LM">>, <<"RM">>, <<"LCM">>, <<"RCM">>,
                       <<"LAM">>, <<"RAM">>, <<"LDM">>, <<"RDM">>]);
position_matches(<<"defender">>, Pos) ->
    lists:member(Pos, [<<"CB">>, <<"LCB">>, <<"RCB">>, <<"LB">>, <<"RB">>, <<"LWB">>, <<"RWB">>]);
position_matches(<<"goalkeeper">>, Pos) -> Pos =:= <<"GK">>;
position_matches(Position, Pos) -> Position =:= string:lowercase(Pos).

player_key(#{overall := O, name_key := N, id := ID}) -> {-O, N, ID}.
