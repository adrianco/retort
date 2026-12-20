-module(soccer).
-export([query/3]).
-import(soccer_data,[norm/1,team/1,competition/1]).

query(<<"players">>,A,{_,_,Players}) ->
    Name=norm(getv(name,A,<<>>)),Club=team(getv(club,A,<<>>)),
    Nat=case norm(getv(nationality,A,<<>>)) of <<"brazilian">> -> <<"brazil">>; N -> N end,
    Pos=norm(getv(position,A,<<>>)),
    Ps=[P || {PN,PC,Country,P}<-Players,contains(PN,Name),
        (Club=:= <<>> orelse PC=:=Club orelse (Club=:= <<"flamengo">> andalso contains(PC,Club))),
        (Nat=:= <<>> orelse Country=:=Nat),position(Pos,maps:get(<<"Position">>,P))],
    page(lists:sort(fun(X,Y)->maps:get(<<"Overall">>,X)>=maps:get(<<"Overall">>,Y) end,Ps),A);
query(<<"club">>,#{<<"team">>:=T}=A,DB) ->
    #{players=>query(<<"players">>,A#{<<"club">>=>T},DB),
      records=>query(<<"records">>,A#{<<"group">>=><<"competition">>},DB),
      matches=>query(<<"matches">>,A,DB)};
query(Tool,A,{Raw,Combined,_}) ->
    Source=getv(source,A,<<"combined">>),
    Rows=case Source of <<"combined">> -> Combined; _ -> [M||#{source:=S}=M<-Raw,atom_to_binary(S)=:=Source] end,
    Team=team(getv(team,A,<<>>)),Opponent=team(getv(opponent,A,<<>>)),
    Venue=getv(venue,A,<<"either">>),Comp=competition(getv(competition,A,<<>>)),
    Seasons=getv(seasons,A,[getv(season,A,any)]),
    From=getv(from,A,<<>>),To=getv(to,A,<<"9999">>),Stage=norm(getv(stage,A,<<>>)),
    Derby=getv(derby,A,false),
    Matches=[M || #{home:=H,away:=V,competition:=C,season:=Y,date:=D}=M<-Rows,
        (Comp=:= <<>> orelse Comp=:=C),
        (Seasons=:=[any] orelse lists:member(Y,Seasons)),
        ((D=:=null andalso From=:= <<>> andalso To=:= <<"9999">>) orelse (D>=From andalso D=<To)),
        ((Venue=/= <<"away">> andalso same(Team,H) andalso same(Opponent,V)) orelse
         (Venue=/= <<"home">> andalso same(Team,V) andalso same(Opponent,H))),
        (not Derby orelse rivals(H,V)),stage(Stage,M)],
    Played=[M||#{home_goal:=X,away_goal:=Y} = M<-Matches,is_integer(X),is_integer(Y)],
    result(Tool,A,Matches,Played,Team,Venue).

getv(K,A,D) -> maps:get(atom_to_binary(K),A,D).
same(<<>>,_) -> true;
same(T,T) -> true;
same(_,_) -> false.
contains(_,<<>>) -> true;
contains(B,Q) -> binary:match(B,Q)=/=nomatch.
position(<<>>,_) -> true;
position(<<"forward">>,P) -> lists:member(P,[<<"ST">>,<<"LW">>,<<"RW">>,<<"CF">>,<<"LF">>,<<"RF">>,<<"LS">>,<<"RS">>]);
position(Q,P) -> Q=:=norm(P).

stage(<<>>,_) -> true;
stage(<<"finals">>,M) -> stage(<<"final">>,M);
stage(<<"final">>,#{source:=cup,season:=Y,stage:=R}) ->
    R=:=case Y of 2012 -> <<"6">>; 2016 -> <<"7">>; _ -> <<"8">> end;
stage(_,#{stage:=null}) -> false;
stage(Q,#{stage:=R}) -> Q=:=norm(R).

rivals(H,V) ->
    lists:any(fun(G)->lists:member(H,G) andalso lists:member(V,G) end,
     [[<<"flamengo">>,<<"fluminense">>,<<"vasco">>,<<"botafogo">>],
      [<<"santos">>,<<"palmeiras">>,<<"corinthians">>,<<"sao paulo">>],
      [<<"gremio">>,<<"internacional">>],[<<"atletico mineiro">>,<<"cruzeiro">>],
      [<<"bahia">>,<<"vitoria">>],[<<"ceara">>,<<"fortaleza">>],
      [<<"athletico paranaense">>,<<"coritiba">>],[<<"sport">>,<<"nautico">>,<<"santa cruz">>]]).

page(L,A) ->
    Offset=getv(offset,A,0),Limit=getv(limit,A,20),
    true=is_integer(Offset) andalso Offset>=0 andalso is_integer(Limit) andalso Limit>0 andalso Limit=<200,
    #{total=>length(L),items=>lists:sublist(L,Offset+1,Limit)}.
result(<<"matches">>,A,Ms,Ps,_,_) ->
    L=case getv(order,A,<<"latest">>) of
        <<"biggest">> -> lists:reverse(lists:sort(fun(M,N)->margin(M)=<margin(N) end,Ps));
        <<"earliest">> -> lists:sort(fun(M,N)->maps:get(date,M)=<maps:get(date,N) end,Ms);
        <<"latest">> -> lists:sort(fun(M,N)->maps:get(date,M)>=maps:get(date,N) end,Ms)
    end,
    page(L,A);
result(<<"summary">>,A,Ms,Ps,_,_) ->
    G=getv(group,A,<<"all">>),
    Groups=maps:groups_from_list(fun(M)->group(G,M) end,Ps),
    #{fixtures=>length(Ms),overall=>summary(Ps),groups=>maps:map(fun(_,L)->summary(L) end,Groups)};
result(<<"records">>,A,_,Ps,T,Venue) ->
    G=getv(group,A,<<"all">>),
    Rows=[{Team,group(G,M#{venue=>Side}),F,B} ||
          #{home:=H,away:=V,home_goal:=X,away_goal:=Y}=M<-Ps,
          {Team,Side,F,B}<-[{H,<<"home">>,X,Y},{V,<<"away">>,Y,X}],
          same(T,Team),(Venue=:= <<"either">> orelse Venue=:=Side)],
    Groups=maps:groups_from_list(fun({Name,K,_,_})->{Name,K} end,Rows),
    Min=getv(min_matches,A,1),Sort=getv(sort,A,<<"points">>),
    Records=[record_stats(Name,K,L)||{{Name,K},L}<-maps:to_list(Groups),length(L)>=Min],
    page(lists:sort(fun(X,Y)->rank(Sort,X)>=rank(Sort,Y) end,Records),A).
margin(#{home_goal:=X,away_goal:=Y}) -> abs(X-Y).
group(<<"all">>,_) -> <<"all">>;
group(<<"season">>,#{season:=null}) -> <<"unknown">>;
group(<<"season">>,#{season:=Y}) -> integer_to_binary(Y);
group(<<"competition">>,M) -> maps:get(competition,M);
group(<<"venue">>,M) -> maps:get(venue,M).
rank(S,R) -> {maps:get(binary_to_existing_atom(S),R),maps:get(wins,R),maps:get(goal_difference,R),maps:get(goals_for,R)}.
ratio(_,0) -> null;
ratio(X,N) -> X/N.
summary(L) ->
    N=length(L),Goals=lists:sum([X+Y||#{home_goal:=X,away_goal:=Y}<-L]),
    Wins=length([ok||#{home_goal:=X,away_goal:=Y}<-L,X>Y]),
    #{played=>N,goals=>Goals,goals_per_match=>ratio(Goals,N),home_win_rate=>ratio(Wins,N)}.
record_stats(Name,K,L) ->
    N=length(L),W=length([ok||{_,_,X,Y}<-L,X>Y]),D=length([ok||{_,_,X,Y}<-L,X=:=Y]),
    F=lists:sum([X||{_,_,X,_}<-L]),B=lists:sum([Y||{_,_,_,Y}<-L]),
    #{team=>Name,group=>K,played=>N,wins=>W,draws=>D,losses=>N-W-D,points=>3*W+D,
      goals_for=>F,goals_against=>B,goal_difference=>F-B,win_rate=>W/N}.
