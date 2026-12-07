-module(soccer_data).
-export([load/1, csv/1, fold/1, team/1, competition/1, date/1, number/1]).

load(Directory) ->
    Files = [<<"Brasileirao_Matches.csv">>, <<"novo_campeonato_brasileiro.csv">>,
             <<"Brazilian_Cup_Matches.csv">>, <<"Libertadores_Matches.csv">>,
             <<"BR-Football-Dataset.csv">>, <<"fifa_data.csv">>],
    [League, Historical, Cup, Libertadores, Extended, Players] =
        [read(Directory, File) || File <- Files],
    Finals = #{2012 => 6, 2013 => 8, 2014 => 8, 2015 => 8, 2016 => 7,
               2017 => 8, 2018 => 8, 2019 => 8, 2020 => 8, 2021 => 7},
    MatchLists = [
        [standard(R, <<"serie a">>) || R <- League],
        [historical(R) || R <- Historical],
        [cup(R, Finals) || R <- Cup],
        [standard(R, <<"libertadores">>) || R <- Libertadores],
        [extended(R) || R <- Extended]],
    BySource = maps:from_list(lists:zip(lists:droplast(Files), MatchLists)),
    Raw = lists:append([[M#{sources => [File]} || M <- Matches]
                        || {File, Matches} <- lists:zip(lists:droplast(Files), MatchLists)]),
    Matches = resolve_rescheduled(maps:values(lists:foldl(fun merge_fixture/2, #{}, Raw))),
    Clubs = lists:foldl(fun(#{home := H, away := A, competition := Competition}, Acc) ->
        case Competition of
            <<"libertadores">> -> Acc;
            _ -> Acc#{H => true, A => true}
        end
    end, #{}, Matches),
    #{matches => Matches, sources => BySource, players => [player(R) || R <- Players],
      brazilian_clubs => Clubs, counts => maps:from_list(
          lists:zip(Files, [length(L) || L <- MatchLists ++ [Players]]))}.

read(Directory, File) ->
    {ok, Bytes} = file:read_file(filename:join(Directory, binary_to_list(File))),
    [Header | Rows] = csv(Bytes),
    [maps:from_list(lists:zip(Header, R)) || R <- Rows].

csv(<<239,187,191,Rest/binary>>) -> csv(Rest);
csv(Bytes) -> csv(Bytes, plain, [], [], []).

csv(<<>>, plain, [], [], Rows) -> lists:reverse(Rows);
csv(<<>>, plain, Field, Row, Rows) -> lists:reverse([finish_row(Field, Row) | Rows]);
csv(<<"\r\n", Rest/binary>>, plain, F, R, Rows) ->
    csv(Rest, plain, [], [], [finish_row(F, R) | Rows]);
csv(<<$\n, Rest/binary>>, plain, F, R, Rows) ->
    csv(Rest, plain, [], [], [finish_row(F, R) | Rows]);
csv(<<$,, Rest/binary>>, plain, F, R, Rows) ->
    csv(Rest, plain, [], [finish_field(F) | R], Rows);
csv(<<$", Rest/binary>>, plain, [], R, Rows) ->
    csv(Rest, quoted, [], R, Rows);
csv(<<$", $", Rest/binary>>, quoted, F, R, Rows) ->
    csv(Rest, quoted, [$" | F], R, Rows);
csv(<<$", Rest/binary>>, quoted, F, R, Rows) ->
    csv(Rest, plain, F, R, Rows);
csv(<<C, Rest/binary>>, Mode, F, R, Rows) ->
    csv(Rest, Mode, [C | F], R, Rows).

finish_field(Field) -> list_to_binary(lists:reverse(Field)).
finish_row(Field, Row) -> lists:reverse([finish_field(Field) | Row]).

get(Key, Row) -> maps:get(Key, Row, <<>>).

fold(Text) ->
    Nfd = unicode:characters_to_nfd_binary(string:casefold(string:trim(Text))),
    re:replace(Nfd, <<"\\p{M}+">>, <<>>, [global, unicode, {return, binary}]).

team(Text) ->
    Normalized = re:replace(fold(Text), <<"[^a-z0-9]+">>, <<" ">>,
                            [global, {return, binary}]),
    Name = string:trim(Normalized),
    case maps:find(Name, aliases()) of
        {ok, Alias} -> Alias;
        error ->
            City = re:replace(Name, <<" (ac|al|am|ap|ba|ce|df|es|go|ma|mg|ms|mt|pa|pb|pe|pi|pr|rj|rn|ro|rr|rs|sc|se|sp|to)$">>,
                              <<>>, [{return, binary}]),
            maps:get(City, aliases(), City)
    end.

aliases() ->
    #{
      <<"sport club corinthians paulista">> => <<"corinthians">>,
      <<"sc corinthians paulista">> => <<"corinthians">>,
      <<"corinthians paulista">> => <<"corinthians">>,
      <<"clube de regatas do flamengo">> => <<"flamengo">>,
      <<"cr flamengo">> => <<"flamengo">>,
      <<"fluminense fc">> => <<"fluminense">>,
      <<"fluminense football club">> => <<"fluminense">>,
      <<"sociedade esportiva palmeiras">> => <<"palmeiras">>,
      <<"se palmeiras">> => <<"palmeiras">>,
      <<"sao paulo fc">> => <<"sao paulo">>,
      <<"sao paulo futebol clube">> => <<"sao paulo">>,
      <<"santos fc">> => <<"santos">>,
      <<"gremio fbpa">> => <<"gremio">>,
      <<"sport club internacional">> => <<"internacional">>,
      <<"vasco">> => <<"vasco da gama">>,
      <<"cr vasco da gama">> => <<"vasco da gama">>,
      <<"botafogo fr">> => <<"botafogo">>,
      <<"botafogo pb">> => <<"botafogo pb">>,
      <<"botafogo sp">> => <<"botafogo sp">>,
      <<"juventude ma">> => <<"juventude ma">>,
      <<"atletico ac">> => <<"atletico ac">>,
      <<"atletico ba">> => <<"atletico ba">>,
      <<"atletico es">> => <<"atletico es">>,
      <<"guarani ce">> => <<"guarani ce">>,
      <<"santa cruz rn">> => <<"santa cruz rn">>,
      <<"santa cruz rs">> => <<"santa cruz rs">>,
      <<"comercial pi">> => <<"comercial pi">>,
      <<"comercial ms">> => <<"comercial ms">>,
      <<"rio branco es">> => <<"rio branco es">>,
      <<"rio branco ac">> => <<"rio branco ac">>,
      <<"flamengo pi">> => <<"flamengo pi">>,
      <<"internacional sc">> => <<"internacional sc">>,
      <<"sao raimundo rr">> => <<"sao raimundo rr">>,
      <<"sao raimundo pa">> => <<"sao raimundo pa">>,
      <<"santos ap">> => <<"santos ap">>,
      <<"operario mt">> => <<"operario mt">>,
      <<"operario pr">> => <<"operario pr">>,
      <<"operario ms">> => <<"operario ms">>,
      <<"ypiranga ap">> => <<"ypiranga ap">>,
      <<"atletico mg">> => <<"atletico mineiro">>,
      <<"atletico go">> => <<"atletico goianiense">>,
      <<"atletico pr">> => <<"athletico paranaense">>,
      <<"athletico pr">> => <<"athletico paranaense">>,
      <<"athletico">> => <<"athletico paranaense">>,
      <<"atletico paranaense">> => <<"athletico paranaense">>,
      <<"america mg">> => <<"america mg">>,
      <<"america rn">> => <<"america rn">>,
      <<"red bull bragantino">> => <<"bragantino">>,
      <<"bragantino pa">> => <<"bragantino pa">>,
      <<"vila nova mg">> => <<"vila nova mg">>,
      <<"ec bahia">> => <<"bahia">>,
      <<"ec juventude">> => <<"juventude">>,
      <<"sport recife">> => <<"sport">>,
      <<"nautico capibaribe">> => <<"nautico">>,
      <<"fortaleza esporte clube">> => <<"fortaleza">>,
      <<"fortaleza fc">> => <<"fortaleza">>,
      <<"fortaleza ec">> => <<"fortaleza">>,
      <<"santa cruz fc">> => <<"santa cruz">>,
      <<"brasil rs">> => <<"brasil de pelotas">>,
      <<"clube do remo">> => <<"remo">>,
      <<"ad confianca">> => <<"confianca">>,
      <<"a s a">> => <<"asa">>,
      <<"boavista sport club antigo esporte clube barreira">> => <<"boavista">>,
      <<"nacional uru">> => <<"nacional uru">>,
      <<"nacional am">> => <<"nacional am">>,
      <<"libertad par">> => <<"libertad">>
     }.

competition(Text) ->
    case fold(Text) of
        <<"brasileirao">> -> <<"serie a">>;
        <<"brasileirao ", _/binary>> -> <<"serie a">>;
        <<"copa libertadores">> -> <<"libertadores">>;
        Other -> Other
    end.

number(Text) ->
    case string:to_integer(Text) of
        {Int, <<>>} -> Int;
        {Int, <<".0">>} -> Int;
        _ -> null
    end.

date(<<Y:4/binary, "-", M:2/binary, "-", D:2/binary, _/binary>>) ->
    valid_date(Y, M, D);
date(<<D:2/binary, "/", M:2/binary, "/", Y:4/binary, _/binary>>) ->
    valid_date(Y, M, D);
date(_) -> null.

valid_date(Y, M, D) ->
    case calendar:valid_date({number(Y), number(M), number(D)}) of
        true -> <<Y/binary, "-", M/binary, "-", D/binary>>;
        false -> null
    end.

match(Home, Away, HomeGoals, AwayGoals, Date, Season, Competition) ->
    #{home => team(Home), away => team(Away), home_name => Home, away_name => Away,
      home_goals => number(HomeGoals), away_goals => number(AwayGoals),
      date => date(Date), season => Season, competition => Competition}.

standard(R, Competition) ->
    Datetime = get(<<"datetime">>, R),
    Season = number(get(<<"season">>, R)),
    M = match(get(<<"home_team">>, R), get(<<"away_team">>, R), get(<<"home_goal">>, R),
              get(<<"away_goal">>, R), Datetime, Season, Competition),
    M#{home_state => optional(get(<<"home_team_state">>, R)),
       away_state => optional(get(<<"away_team_state">>, R)),
       round => number(get(<<"round">>, R)), stage => optional(get(<<"stage">>, R)),
       kickoff => case Datetime of <<_:10/binary, " ", Time/binary>> -> Time; _ -> null end}.

cup(R, Finals) ->
    M = #{season := Season, round := Round} = standard(R, <<"copa do brasil">>),
    Stage = case maps:get(Season, Finals) - Round of
        0 -> <<"final">>;
        1 -> <<"semifinals">>;
        2 -> <<"quarterfinals">>;
        3 when Season >= 2013 -> <<"round of 16">>;
        _ -> null
    end,
    M#{stage => Stage}.

historical(R) ->
    M = match(get(<<"Equipe_mandante">>, R), get(<<"Equipe_visitante">>, R),
              get(<<"Gols_mandante">>, R), get(<<"Gols_visitante">>, R), get(<<"Data">>, R),
              number(get(<<"Ano">>, R)), <<"serie a">>),
    M#{round => number(get(<<"Rodada">>, R)), stadium => get(<<"Arena">>, R),
       historical_id => get(<<"ID">>, R), home_state => get(<<"Mandante_UF">>, R),
       away_state => get(<<"Visitante_UF">>, R), source_winner => get(<<"Vencedor">>, R)}.

extended(R) ->
    Date = get(<<"date">>, R),
    Competition = competition(get(<<"tournament">>, R)),
    Season = extended_season(Date, Competition),
    M = match(get(<<"home">>, R), get(<<"away">>, R), get(<<"home_goal">>, R),
              get(<<"away_goal">>, R), Date, Season, Competition),
    Keys = [<<"home_corner">>, <<"away_corner">>, <<"home_attack">>, <<"away_attack">>,
            <<"home_shots">>, <<"away_shots">>, <<"total_corners">>, <<"ht_diff">>, <<"at_diff">>],
    Stats = maps:merge(maps:with([<<"ht_result">>, <<"at_result">>], R),
                       maps:map(fun(_, V) -> number(V) end, maps:with(Keys, R))),
    M#{kickoff => get(<<"time">>, R), statistics => Stats,
       stage => extended_stage(Date, Competition)}.

extended_season(<<"2021-", Month:2/binary, _/binary>>, Competition)
  when Month =< <<"02">>, Competition =/= <<"copa do brasil">> -> 2020;
extended_season(Date, <<"copa do brasil">>)
  when Date >= <<"2021-02-28">>, Date =< <<"2021-03-08">> -> 2020;
extended_season(<<Y:4/binary, _/binary>>, _) -> number(Y);
extended_season(_, _) -> null.

% The extended CSV has no stage column. These are the final-leg dates in that file.
extended_stage(Date, <<"copa do brasil">>) ->
    case lists:member(Date, [<<"2021-02-28">>, <<"2021-03-07">>,
                             <<"2021-12-12">>, <<"2021-12-16">>,
                             <<"2022-10-13">>, <<"2022-10-20">>,
                             <<"2023-09-17">>, <<"2023-09-24">>]) of
        true -> <<"final">>;
        false -> null
    end;
extended_stage(_, _) -> null.

optional(<<>>) -> null;
optional(Value) -> Value.

merge_fixture(M = #{competition := C, season := Y, home := H, away := A, date := D}, Acc) ->
    Prefix = {C, Y, H, A},
    Dates = candidate_dates(D),
    DatedKey = {Prefix, D},
    Candidates = [DatedKey | [{Prefix, Date} || Date <- Dates]],
    Key = case [K || K <- Candidates, maps:is_key(K, Acc)] of
        [Existing | _] -> Existing;
        [] -> DatedKey
    end,
    maps:update_with(Key, fun(Old) -> combine(Old, M) end, M, Acc).

% A Serie A team hosts the same opponent once per league season. If a
% placeholder survives date matching, attach it to the completed fixture.
resolve_rescheduled(Matches) ->
    {League, Other} = lists:partition(fun(#{competition := C}) -> C =:= <<"serie a">> end, Matches),
    Groups = lists:foldl(fun(M = #{season := Y, home := H, away := A}, Acc) ->
        maps:update_with({Y, H, A}, fun(Ms) -> [M | Ms] end, [M], Acc)
    end, #{}, League),
    maps:fold(fun(_, Group, Acc) ->
        case lists:partition(fun(#{home_goals := H, away_goals := A}) ->
            is_integer(H) andalso is_integer(A)
        end, Group) of
            {[Played], Placeholders} -> [lists:foldl(fun(P, M) -> combine(M, P) end, Played, Placeholders) | Acc];
            _ -> Group ++ Acc
        end
    end, Other, Groups).

candidate_dates(null) -> [];
candidate_dates(<<Y:4/binary, "-", M:2/binary, "-", D:2/binary>>) ->
    Day = calendar:date_to_gregorian_days({number(Y), number(M), number(D)}),
    [iso_day(Day + Delta) || Delta <- [-1, 1]].

iso_day(Day) ->
    {Y, M, D} = calendar:gregorian_days_to_date(Day),
    iolist_to_binary(io_lib:format("~4..0B-~2..0B-~2..0B", [Y, M, D])).

combine(Old, New) ->
    Filled = maps:fold(fun(Key, Value, Acc) ->
        case maps:get(Key, Acc, null) of
            null -> Acc#{Key => Value};
            _ -> Acc
        end
    end, Old, New),
    Filled#{sources => lists:usort(maps:get(sources, Old) ++ maps:get(sources, New))}.

player(R) ->
    Keys = [<<"ID">>, <<"Age">>, <<"Overall">>, <<"Potential">>, <<"Jersey Number">>],
    Values = maps:map(fun(_, V) -> number(V) end, maps:with(Keys, R)),
    Attributes = maps:without(Keys ++ [<<>>, <<"Name">>, <<"Nationality">>, <<"Club">>,
                         <<"Position">>, <<"Photo">>, <<"Flag">>, <<"Club Logo">>], R),
    Name = get(<<"Name">>, R),
    Nationality = get(<<"Nationality">>, R),
    Club = get(<<"Club">>, R),
    #{id => get(<<"ID">>, Values), name => Name, name_key => fold(Name),
      nationality => Nationality, nationality_key => fold(Nationality),
      club => Club, club_key => team(Club), position => get(<<"Position">>, R),
      age => get(<<"Age">>, Values), overall => get(<<"Overall">>, Values),
      potential => get(<<"Potential">>, Values), jersey_number => get(<<"Jersey Number">>, Values),
      attributes => Attributes}.
