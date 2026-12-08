%% Context: loads the six Kaggle CSV files into memory once and publishes the
%% normalised dataset via persistent_term so queries read it without copying.
%% Duplicate matches across overlapping sources are kept once (first source wins):
%% league games by season and ordered pairing, other games by date and pairing.
-module(brazil_soccer_data).
-include("brazil_soccer.hrl").
-export([load/1, default_dir/0, dataset/0]).

-define(KEY, {?MODULE, dataset}).

-spec default_dir() -> file:filename().
default_dir() ->
    case os:getenv("BRSOCCER_DATA_DIR") of
        false -> "data/kaggle";
        Dir -> Dir
    end.

%% Returns {ok, Summary} or {error, Reason}.
-spec load(file:filename()) -> {ok, map()} | {error, term()}.
load(Dir) ->
    try
        Raw = lists:append([read_source(Dir, Src) || Src <- sources()]),
        {Matches, Teams} = finalize(Raw),
        Players = read_players(filename:join(Dir, "fifa_data.csv")),
        Data = #{matches => Matches, players => Players, teams => Teams, dir => Dir},
        persistent_term:put(?KEY, Data),
        {ok, #{matches => length(Matches), players => length(Players), teams => map_size(Teams)}}
    catch
        throw:{load_error, Reason} -> {error, Reason}
    end.

%% Teams map: team id -> {Base, Display, State}.
-spec dataset() -> #{atom() => term()}.
dataset() ->
    persistent_term:get(?KEY).

%% --- sources ----------------------------------------------------------------

sources() ->
    [{"Brasileirao_Matches.csv", fun brasileirao_row/1},
     {"novo_campeonato_brasileiro.csv", fun novo_row/1},
     {"Brazilian_Cup_Matches.csv", fun cup_row/1},
     {"Libertadores_Matches.csv", fun libertadores_row/1},
     {"BR-Football-Dataset.csv", fun br_football_row/1}].

read_source(Dir, {File, Mapper}) ->
    Path = filename:join(Dir, File),
    case brazil_soccer_csv:read_maps(Path) of
        {ok, Rows} ->
            [M || Row <- Rows, M <- [to_match(File, Mapper(Row))], M =/= skip];
        {error, Reason} ->
            throw({load_error, {missing_or_unreadable, Path, Reason}})
    end.

g(Key, Row) -> maps:get(Key, Row, <<>>).

brasileirao_row(R) ->
    {g(<<"datetime">>, R), <<"brasileirao">>, g(<<"round">>, R),
     g(<<"home_team">>, R), g(<<"away_team">>, R), g(<<"home_goal">>, R), g(<<"away_goal">>, R)}.

novo_row(R) ->
    {g(<<"Data">>, R), <<"brasileirao">>, g(<<"Rodada">>, R),
     g(<<"Equipe_mandante">>, R), g(<<"Equipe_visitante">>, R),
     g(<<"Gols_mandante">>, R), g(<<"Gols_visitante">>, R)}.

cup_row(R) ->
    {g(<<"datetime">>, R), <<"copa_do_brasil">>, g(<<"round">>, R),
     g(<<"home_team">>, R), g(<<"away_team">>, R), g(<<"home_goal">>, R), g(<<"away_goal">>, R)}.

libertadores_row(R) ->
    {g(<<"datetime">>, R), <<"libertadores">>, g(<<"stage">>, R),
     g(<<"home_team">>, R), g(<<"away_team">>, R), g(<<"home_goal">>, R), g(<<"away_goal">>, R)}.

br_football_row(R) ->
    {g(<<"date">>, R), g(<<"tournament">>, R), <<>>,
     g(<<"home">>, R), g(<<"away">>, R), g(<<"home_goal">>, R), g(<<"away_goal">>, R)}.

%% Raw tuple -> #match{} with home_key/away_key still as {Base, State} pairs,
%% or skip when the row lacks a date, teams or goals.
to_match(File, {DateRaw, CompRaw, Round, HomeRaw, AwayRaw, HGRaw, AGRaw}) ->
    case {brazil_soccer_names:parse_date(DateRaw),
          brazil_soccer_names:to_int(HGRaw),
          brazil_soccer_names:to_int(AGRaw)} of
        {{ok, Iso}, {ok, HG}, {ok, AG}} when HomeRaw =/= <<>>, AwayRaw =/= <<>> ->
            <<YearBin:4/binary, _/binary>> = Iso,
            {HD, HB, HS} = brazil_soccer_names:parse_team(HomeRaw),
            {AD, AB, AS} = brazil_soccer_names:parse_team(AwayRaw),
            #match{date = Iso,
                   season = binary_to_integer(YearBin),
                   competition = brazil_soccer_names:competition(CompRaw),
                   round = brazil_soccer_names:trim(Round),
                   home = HD,
                   away = AD,
                   home_key = {HB, HS},
                   away_key = {AB, AS},
                   home_goals = HG,
                   away_goals = AG,
                   source = list_to_binary(File)};
        _ ->
            skip
    end.

%% Second pass over all rows:
%%  1. Infer the state of state-less names when their base has exactly one state
%%     in the data ("Sao Paulo" -> "Sao Paulo-SP").
%%  2. Assign team ids, build the team table with display names (adding the state
%%     when one base name maps to several clubs), and drop duplicate matches.
finalize(Raw) ->
    States = states_by_base(Raw),
    Teams = teams_of(Raw, States),
    Keyed = [#match{date = M#match.date, season = M#match.season,
                    competition = M#match.competition, round = M#match.round,
                    home = M#match.home,
                    away = M#match.away,
                    home_key = id_of(M#match.home_key, States),
                    away_key = id_of(M#match.away_key, States),
                    home_goals = M#match.home_goals, away_goals = M#match.away_goals,
                    source = M#match.source} || M <- Raw],
    {dedupe(Keyed), Teams}.

%% Base -> #{State => number of appearances}, over all stated names.
states_by_base(Raw) ->
    lists:foldl(
        fun(M, Acc) ->
            lists:foldl(fun({B, S}, A) -> add_state(B, S, A) end, Acc,
                        [M#match.home_key, M#match.away_key])
        end, #{}, Raw).

add_state(_B, undefined, Acc) -> Acc;
add_state(B, S, Acc) ->
    Counts = maps:get(B, Acc, #{}),
    Acc#{B => Counts#{S => maps:get(S, Counts, 0) + 1}}.

%% A state-less name takes its base's most frequent state; a base with no stated
%% variant keeps the plain base as its id.
id_of({Base, undefined}, States) ->
    case maps:get(Base, States, #{}) of
        Counts when map_size(Counts) > 0 ->
            brazil_soccer_names:team_id(Base, best_state(Counts));
        _ -> Base
    end;
id_of({Base, State}, _States) ->
    brazil_soccer_names:team_id(Base, State).

best_state(Counts) ->
    {_Count, State} = lists:max([{N, S} || {S, N} <- maps:to_list(Counts)]),
    State.

%% Team id -> {Base, Display, State}; the display gets the state appended only
%% when several ids share one base name. Match rows keep the plain name.
teams_of(Raw, States) ->
    Plain = lists:foldl(
        fun(M, Acc) ->
            lists:foldl(
                fun({{B, S}, D}, A) ->
                    Id = id_of({B, S}, States),
                    case maps:is_key(Id, A) of
                        true -> A;
                        false -> A#{Id => {B, D, state_of(Id)}}
                    end
                end, Acc,
                [{M#match.home_key, M#match.home}, {M#match.away_key, M#match.away}])
        end, #{}, Raw),
    Counts = maps:fold(fun(_Id, {B, _, _}, C) -> maps:update_with(B, fun(N) -> N + 1 end, 1, C) end,
                       #{}, Plain),
    maps:map(fun(_Id, {B, D, S}) ->
                 case maps:get(B, Counts) > 1 andalso S =/= undefined of
                     true -> {B, <<D/binary, " (", S/binary, ")">>, S};
                     false -> {B, D, S}
                 end
             end, Plain).

state_of(Id) ->
    case binary:split(Id, <<"-">>) of
        [_Base, State] -> State;
        _ -> undefined
    end.

%% League games: one meeting per ordered pair per season (round-robin, home and away).
%% Other competitions: one match per date and pairing.
dedupe(Matches) ->
    {Kept, _Seen} = lists:foldl(
        fun(M, {Acc, Seen}) ->
            Key = dedupe_key(M),
            case maps:is_key(Key, Seen) of
                true -> {Acc, Seen};
                false -> {[M | Acc], Seen#{Key => true}}
            end
        end, {[], #{}}, Matches),
    lists:reverse(Kept).

dedupe_key(#match{competition = <<"brasileirao">>} = M) ->
    {league, M#match.season, M#match.home_key, M#match.away_key};
dedupe_key(M) ->
    {M#match.date, M#match.home_key, M#match.away_key}.

read_players(Path) ->
    case brazil_soccer_csv:read_maps(Path) of
        {ok, Rows} -> [P || Row <- Rows, P <- [to_player(Row)], P =/= skip];
        {error, Reason} -> throw({load_error, {missing_or_unreadable, Path, Reason}})
    end.

to_player(R) ->
    case g(<<"Name">>, R) of
        <<>> -> skip;
        Name ->
            #player{id = g(<<"ID">>, R),
                    name = Name,
                    age = int_or_zero(g(<<"Age">>, R)),
                    nationality = g(<<"Nationality">>, R),
                    overall = int_or_zero(g(<<"Overall">>, R)),
                    potential = int_or_zero(g(<<"Potential">>, R)),
                    club = g(<<"Club">>, R),
                    position = g(<<"Position">>, R),
                    jersey = g(<<"Jersey Number">>, R),
                    height = g(<<"Height">>, R),
                    weight = g(<<"Weight">>, R),
                    value = g(<<"Value">>, R),
                    wage = g(<<"Wage">>, R),
                    foot = g(<<"Preferred Foot">>, R)}
    end.

int_or_zero(Bin) ->
    case brazil_soccer_names:to_int(Bin) of
        {ok, I} -> I;
        error -> 0
    end.
