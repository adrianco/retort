-module(soccer_data).
-export([load/0, norm/1, team/1, competition/1]).

load() ->
    Raw = lists:append([read(S,F) || {S,F} <-
        [{league,"Brasileirao_Matches"}, {history,"novo_campeonato_brasileiro"},
         {cup,"Brazilian_Cup_Matches"}, {lib,"Libertadores_Matches"},
         {extended,"BR-Football-Dataset"}]]),
    Combined=lists:foldl(fun merge/2,#{},Raw),
    {Raw,maps:values(Combined),read(fifa,"fifa_data")}.

read(S,F) ->
    {ok,B}=file:read_file("data/kaggle/"++F++".csv"),
    [Header|Rows]=binary:split(binary:replace(B,<<"\r">>,<<>>,[global]),<<"\n">>,[global]),
    Keys=tl(csv(Header)),
    [row(S,csv(R),Keys) || R<-Rows,R=/= <<>>].

csv(B) ->
    case binary:match(B,<<"\"">>) of
        nomatch -> binary:split(B,<<",">>,[global]);
        _ -> fields(B,false,[],[])
    end.
fields(<<>>,_,A,L) -> lists:reverse([list_to_binary(lists:reverse(A))|L]);
fields(<<$", $",R/binary>>,true,A,L) -> fields(R,true,[$"|A],L);
fields(<<$",R/binary>>,Q,A,L) -> fields(R,not Q,A,L);
fields(<<$,,R/binary>>,false,A,L) -> fields(R,false,[],[list_to_binary(lists:reverse(A))|L]);
fields(<<C,R/binary>>,Q,A,L) -> fields(R,Q,[C|A],L).

norm(B) ->
    unicode:characters_to_binary([C || C<-string:casefold(unicode:characters_to_nfd_list(string:trim(B))),
                                     C<768 orelse C>879]).
team(B) ->
    N=norm(B),
    K=re:replace(N,<<"( *- *| )(ac|al|ap|am|ba|ce|df|es|go|ma|mg|ms|mt|pa|pb|pe|pi|pr|rj|rn|ro|rr|rs|sc|se|sp|to)$| fc$">>,<<"">>,[{return,binary}]),
    maps:get(N,aliases(),maps:get(K,aliases(),K)).
aliases() ->
    #{<<"sport club do recife">>=><<"sport">>, <<"ceara sporting club">>=><<"ceara">>,
      <<"america fc (minas gerais)">>=><<"america">>,
      <<"sport club corinthians paulista">>=><<"corinthians">>,
      <<"clube de regatas do flamengo">>=><<"flamengo">>,
      <<"sociedade esportiva palmeiras">>=><<"palmeiras">>,
      <<"sao paulo futebol clube">>=><<"sao paulo">>,
      <<"fortaleza esporte clube">>=><<"fortaleza">>,
      <<"atletico-go">>=><<"atletico goianiense">>, <<"atletico - go">>=><<"atletico goianiense">>,
      <<"atletico go">>=><<"atletico goianiense">>, <<"atletico">>=><<"atletico mineiro">>,
      <<"atletico-pr">>=><<"athletico paranaense">>, <<"atletico - pr">>=><<"athletico paranaense">>,
      <<"athletico">>=><<"athletico paranaense">>, <<"atletico paranaense">>=><<"athletico paranaense">>,
      <<"america-rn">>=><<"america rn">>, <<"america - rn">>=><<"america rn">>,
      <<"vasco da gama">>=><<"vasco">>, <<"red bull bragantino">>=><<"bragantino">>,
      <<"sport recife">>=><<"sport">>, <<"ec bahia">>=><<"bahia">>, <<"ec juventude">>=><<"juventude">>}.
competition(B) ->
    case norm(B) of
        <<"brasileirao",_/binary>> -> <<"serie a">>;
        <<"campeonato brasileiro">> -> <<"serie a">>;
        <<"libertadores">> -> <<"copa libertadores">>;
        C -> C
    end.
num(B) ->
    try binary_to_integer(hd(binary:split(B,<<".">>))) catch error:badarg -> null end.
date(<<D:2/binary,"/",M:2/binary,"/",Y:4/binary>>) -> <<Y/binary,"-",M/binary,"-",D/binary>>;
date(<<D:10/binary,_/binary>>) -> D;
date(_) -> null.

row(fifa,[_|Values],Keys) ->
    P=maps:from_list(lists:zip(Keys,Values)),
    {norm(maps:get(<<"Name">>,P)),team(maps:get(<<"Club">>,P)),norm(maps:get(<<"Nationality">>,P)),
     P#{<<"Overall">>:=num(maps:get(<<"Overall">>,P)),<<"Age">>:=num(maps:get(<<"Age">>,P)),
        <<"Potential">>:=num(maps:get(<<"Potential">>,P))}};
row(league,[D,H,_,A,_,X,Y,S,R],_) -> match(league,<<"serie a">>,D,H,A,X,Y,num(S),R);
row(history,[_,D,S,R,H,A,X,Y,_,_,_,Venue|_],_) ->
    (match(history,<<"serie a">>,D,H,A,X,Y,num(S),R))#{arena=>Venue};
row(cup,[R,D,H,A,X,Y,S],_) ->
    match(cup,<<"copa do brasil">>,D,H,A,X,Y,num(S),R);
row(lib,[D,H,A,X,Y,S,R],_) ->
    match(lib,<<"copa libertadores">>,D,H,A,X,Y,num(S),R);
row(extended,[C,H,X,Y,A,HC,AC,HA,AA,HS,AS,T,D,HD,AD,HR,AR,TC],_) ->
    Year=case D of <<"2021-0",M,_/binary>> when M=<$2 orelse (M=:=$3 andalso C=:= <<"Copa do Brasil">> andalso D=< <<"2021-03-08">>) -> 2020;
                   <<Z:4/binary,_/binary>> -> num(Z) end,
    %% The extended feed lacks rounds. These are the two remaining legs
    %% after the semifinals in each season beyond the staged cup feed.
    Stage=case C=:= <<"Copa do Brasil">> andalso lists:member(D,[
        <<"2021-12-12">>,<<"2021-12-16">>,<<"2022-10-13">>,<<"2022-10-20">>,
        <<"2023-09-17">>,<<"2023-09-24">>]) of
        true -> <<"final">>; false -> null
    end,
    (match(extended,competition(C),D,H,A,X,Y,Year,Stage))#{
      time=>T,home_corner=>num(HC),away_corner=>num(AC),home_attack=>num(HA),away_attack=>num(AA),
      home_shots=>num(HS),away_shots=>num(AS),total_corners=>num(TC),
      ht_diff=>HD,at_diff=>AD,ht_result=>HR,at_result=>AR}.

match(Source,C,D,H,A,X,Y,S,R) ->
    #{source=>Source,competition=>C,date=>date(D),home=>team(H),away=>team(A),
      home_team=>H,away_team=>A,home_goal=>num(X),away_goal=>num(Y),season=>S,stage=>R}.

%% League fixtures have one home leg per pair. Cup kickoffs may cross midnight.
merge(#{competition:=C,season:=S,home:=H,away:=A,date:=D}=M,Acc) ->
    Key={C,S,H,A},
    K=case C of
        <<"serie a">> -> Key;
        _ when D=:=null -> {Key,D};
        _ ->
            Day=calendar:date_to_gregorian_days(list_to_tuple([num(I)||I<-binary:split(D,<<"-">>,[global])])),
            hd([{Key,N} || N<-[Day,Day-1,Day+1],maps:is_key({Key,N},Acc)]++[{Key,Day}])
    end,
    %% The league schedule is complete for 2012-22, even when scores are absent.
    case M of
        #{source:=extended,competition:= <<"serie a">>} when S>=2012,S=<2022,
                                                           not is_map_key(K,Acc) -> Acc;
        _ -> maps:update_with(K,fun(Old)->combine(Old,M) end,M,Acc)
    end.

combine(Old,M) ->
        case {maps:get(home_goal,Old),maps:get(home_goal,M)} of
            {null,X} when is_integer(X) -> (maps:merge(Old,M))#{stage:=maps:get(stage,Old)};
            _ -> maps:merge(M,Old)
        end.
