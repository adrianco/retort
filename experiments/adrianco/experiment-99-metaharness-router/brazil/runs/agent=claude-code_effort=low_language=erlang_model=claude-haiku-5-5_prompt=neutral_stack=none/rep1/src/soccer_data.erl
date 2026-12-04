%%% @doc Loads the Kaggle CSV files into normalised in-memory maps.
%%%
%%% Result: `#{matches => [Match], players => [Player]}'.
%%%
%%% Match: `#{source, competition, comp_key, date (ISO), season, round,
%%%           home, away (display), home_key, away_key (normalised),
%%%           home_goals, away_goals}'.
%%%
%%% Matches that appear in several files (e.g. 2012-2019 Brasileirão rows are
%%% in both the 2012+ and 2003-2019 files) are kept once: the first occurrence
%%% wins, keyed on (date, home_key, away_key).
-module(soccer_data).

-export([load/1, competition_label/1]).

-spec load(file:filename()) -> {ok, map()} | {error, term()}.
load(Dir) ->
    try
        Matches = load_matches(Dir),
        Players = load_players(Dir),
        {ok, #{matches => Matches, players => Players}}
    catch
        throw:{load_error, Reason} -> {error, Reason}
    end.

%% @doc Maps any competition name to the canonical label used in matches.
-spec competition_label(binary()) -> binary().
competition_label(Raw) ->
    N = soccer_text:norm(Raw),
    case {contains(N, <<"libertadores">>), contains(N, <<"copa do brasil">>),
          contains(N, <<"brasileir">>), N} of
        {true, _, _, _} -> <<"Copa Libertadores">>;
        {_, true, _, _} -> <<"Copa do Brasil">>;
        {_, _, true, _} -> <<"Brasileirão Série A"/utf8>>;
        {_, _, _, <<"serie a">>} -> <<"Brasileirão Série A"/utf8>>;
        _ -> soccer_text:clean_name(Raw)
    end.

contains(Haystack, Needle) ->
    binary:match(Haystack, Needle) =/= nomatch.

%% --- matches ----------------------------------------------------------------

load_matches(Dir) ->
    Sources = [
        {"Brasileirao_Matches.csv", fun brasileirao_row/1},
        {"Brazilian_Cup_Matches.csv", fun cup_row/1},
        {"Libertadores_Matches.csv", fun libertadores_row/1},
        {"BR-Football-Dataset.csv", fun extended_row/1},
        {"novo_campeonato_brasileiro.csv", fun historical_row/1}
    ],
    Candidates = [M || {File, Parse} <- Sources,
                       Row <- read_csv(Dir, File),
                       {ok, M} <- [Parse(Row)]],
    dedupe(Candidates).

brasileirao_row(R) ->
    with_states(make_match(<<"brasileirao">>, <<"Brasileirão Série A"/utf8>>,
                           field(R, <<"datetime">>), field(R, <<"season">>), field(R, <<"round">>),
                           field(R, <<"home_team">>), field(R, <<"away_team">>),
                           field(R, <<"home_goal">>), field(R, <<"away_goal">>)),
                field(R, <<"home_team_state">>), field(R, <<"away_team_state">>)).

cup_row(R) ->
    make_match(<<"cup">>, <<"Copa do Brasil">>,
               field(R, <<"datetime">>), field(R, <<"season">>), field(R, <<"round">>),
               field(R, <<"home_team">>), field(R, <<"away_team">>),
               field(R, <<"home_goal">>), field(R, <<"away_goal">>)).

libertadores_row(R) ->
    make_match(<<"libertadores">>, <<"Copa Libertadores">>,
               field(R, <<"datetime">>), field(R, <<"season">>), field(R, <<"stage">>),
               field(R, <<"home_team">>), field(R, <<"away_team">>),
               field(R, <<"home_goal">>), field(R, <<"away_goal">>)).

%% The extended file's "Serie A" rows re-describe the Brasileirão seasons already
%% covered by the two authoritative Brasileirão files (2003-2023), with different
%% name/date spellings, so they are skipped to avoid double counting.
%% Its Serie B / Serie C rows and Copa do Brasil rows are kept.
extended_row(R) ->
    Tournament = field(R, <<"tournament">>),
    case soccer_text:norm(Tournament) of
        <<"serie a">> ->
            error;
        _ ->
            make_match(<<"extended">>, competition_label(Tournament),
                       field(R, <<"date">>), <<>>, <<>>,
                       field(R, <<"home">>), field(R, <<"away">>),
                       field(R, <<"home_goal">>), field(R, <<"away_goal">>))
    end.

historical_row(R) ->
    with_states(make_match(<<"historical">>, <<"Brasileirão Série A"/utf8>>,
                           field(R, <<"Data">>), field(R, <<"Ano">>), field(R, <<"Rodada">>),
                           field(R, <<"Equipe_mandante">>), field(R, <<"Equipe_visitante">>),
                           field(R, <<"Gols_mandante">>), field(R, <<"Gols_visitante">>)),
                field(R, <<"Mandante_UF">>), field(R, <<"Visitante_UF">>)).

%% Prefer the explicit state column when the file has one; otherwise keep the
%% state parsed from the team name (e.g. "Palmeiras-SP").
with_states({ok, M}, HomeUF, AwayUF) ->
    {ok, M#{home_state := pick_state(HomeUF, maps:get(home_state, M)),
            away_state := pick_state(AwayUF, maps:get(away_state, M))}};
with_states(error, _HomeUF, _AwayUF) ->
    error.

pick_state(<<>>, Parsed) -> Parsed;
pick_state(UF, _Parsed) -> soccer_text:trim(UF).

make_match(Source, Competition, DateRaw, SeasonRaw, Round, Home, Away, HomeGoals, AwayGoals) ->
    Date = soccer_text:parse_date(DateRaw),
    HG = soccer_text:to_int(HomeGoals),
    AG = soccer_text:to_int(AwayGoals),
    Valid = Date =/= error andalso is_integer(HG) andalso is_integer(AG)
        andalso Home =/= <<>> andalso Away =/= <<>>,
    case Valid of
        true ->
            {ok, #{source => Source,
                   competition => Competition,
                   comp_key => soccer_text:norm(Competition),
                   date => Date,
                   season => season_of(SeasonRaw, Date),
                   round => soccer_text:trim(Round),
                   home => soccer_text:clean_name(Home),
                   away => soccer_text:clean_name(Away),
                   home_key => soccer_text:norm(Home),
                   away_key => soccer_text:norm(Away),
                   home_state => state_of(Home),
                   away_state => state_of(Away),
                   home_goals => HG,
                   away_goals => AG}};
        false ->
            error
    end.

state_of(Name) ->
    {_Base, State} = soccer_text:split_state(Name),
    State.

season_of(Raw, Date) ->
    case soccer_text:to_int(Raw) of
        undefined -> binary_to_integer(binary:part(Date, 0, 4));
        Season -> Season
    end.

%% Two rows are the same game when they fall on the same or adjacent day and
%% involve the same two clubs, allowing for naming variants ("Vasco" vs
%% "Vasco da Gama") and missing states. The sources disagree on kick-off
%% dates by a day for a few fixtures.
dedupe(Matches) ->
    {_, Kept} = lists:foldl(
                  fun(M, {ByDay, Acc}) ->
                          Day = day_number(maps:get(date, M)),
                          Near = lists:append([maps:get(D, ByDay, []) || D <- [Day - 1, Day, Day + 1]]),
                          case lists:any(fun(E) -> same_game(E, M) end, Near) of
                              true -> {ByDay, Acc};
                              false -> {ByDay#{Day => [M | maps:get(Day, ByDay, [])]}, [M | Acc]}
                          end
                  end, {#{}, []}, Matches),
    lists:reverse(Kept).

day_number(<<Y:4/binary, $-, M:2/binary, $-, D:2/binary>>) ->
    calendar:date_to_gregorian_days(binary_to_integer(Y), binary_to_integer(M), binary_to_integer(D)).

same_game(A, B) ->
    (same_club(A, home, B, home) andalso same_club(A, away, B, away)) orelse
        (same_club(A, home, B, away) andalso same_club(A, away, B, home)).

same_club(A, SideA, B, SideB) ->
    KA = maps:get(key_field(SideA), A),
    KB = maps:get(key_field(SideB), B),
    SA = maps:get(state_field(SideA), A),
    SB = maps:get(state_field(SideB), B),
    (SA =:= <<>> orelse SB =:= <<>> orelse SA =:= SB) andalso
        (KA =:= KB orelse soccer_text:team_matches(KA, KB) orelse soccer_text:team_matches(KB, KA)).

key_field(home) -> home_key;
key_field(away) -> away_key.

state_field(home) -> home_state;
state_field(away) -> away_state.

%% --- players ----------------------------------------------------------------

load_players(Dir) ->
    [P || Row <- read_csv(Dir, "fifa_data.csv"), {ok, P} <- [player_row(Row)]].

player_row(R) ->
    case soccer_text:to_int(field(R, <<"ID">>)) of
        undefined ->
            error;
        Id ->
            Name = field(R, <<"Name">>),
            Nationality = field(R, <<"Nationality">>),
            Club = field(R, <<"Club">>),
            {ok, #{id => Id,
                   name => Name,
                   name_key => soccer_text:norm(Name),
                   age => soccer_text:to_int(field(R, <<"Age">>)),
                   nationality => Nationality,
                   nationality_key => soccer_text:norm(Nationality),
                   overall => soccer_text:to_int(field(R, <<"Overall">>)),
                   potential => soccer_text:to_int(field(R, <<"Potential">>)),
                   club => Club,
                   club_key => soccer_text:norm(Club),
                   position => field(R, <<"Position">>),
                   jersey_number => soccer_text:to_int(field(R, <<"Jersey Number">>)),
                   value => field(R, <<"Value">>),
                   height => field(R, <<"Height">>),
                   weight => field(R, <<"Weight">>)}}
    end.

%% --- csv plumbing -----------------------------------------------------------

read_csv(Dir, File) ->
    Path = filename:join(Dir, File),
    case file:read_file(Path) of
        {ok, Bin} ->
            [Header | Rows] = soccer_csv:parse(strip_bom(Bin)),
            [row_map(Header, Values) || Values <- Rows];
        {error, Reason} ->
            throw({load_error, {Path, Reason}})
    end.

strip_bom(<<16#EF, 16#BB, 16#BF, Rest/binary>>) -> Rest;
strip_bom(Bin) -> Bin.

row_map(Header, Values) ->
    N = length(Header),
    Padded = lists:sublist(Values ++ lists:duplicate(N, <<>>), N),
    maps:from_list(lists:zip(Header, Padded)).

field(Row, Key) ->
    maps:get(Key, Row, <<>>).
