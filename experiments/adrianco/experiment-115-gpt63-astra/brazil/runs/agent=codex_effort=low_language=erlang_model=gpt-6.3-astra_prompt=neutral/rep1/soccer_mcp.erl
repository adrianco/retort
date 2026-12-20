-module(soccer_mcp).
-export([start/0,handle/2]).

start() ->
    io:setopts(standard_io,[binary,{encoding,unicode}]),
    loop(soccer_data:load()).
loop(DB) ->
    case io:get_line(standard_io,"") of
        eof -> ok;
        {error,_} -> ok;
        Line ->
            Reply=try handle(json:decode(Line),DB)
                  catch _:_ -> failure(null,-32700,<<"Parse error">>) end,
            case Reply of
                none -> ok;
                _ -> io:put_chars(standard_io,iolist_to_binary([json:encode(Reply),10]))
            end,
            loop(DB)
    end.
failure(Id,Code,Msg) -> #{jsonrpc=><<"2.0">>,id=>Id,error=>#{code=>Code,message=>Msg}}.
handle(#{<<"jsonrpc">>:= <<"2.0">>,<<"method">>:=Method}=R,DB) when is_binary(Method) ->
    case maps:find(<<"id">>,R) of
        error -> none;
        {ok,Id} ->
            try request(Method,maps:get(<<"params">>,R,#{}),DB) of
                unknown -> failure(Id,-32601,<<"Method not found">>);
                Result -> #{jsonrpc=><<"2.0">>,id=>Id,result=>Result}
            catch _:_ -> failure(Id,-32602,<<"Invalid tool or arguments">>) end
    end;
handle(_,_) -> failure(null,-32600,<<"Invalid request">>).

request(<<"initialize">>,P,_) ->
    V=maps:get(<<"protocolVersion">>,P,<<>>),
    Version=case lists:member(V,[<<"2024-11-05">>,<<"2025-03-26">>,<<"2025-06-18">>,<<"2025-11-25">>]) of
        true -> V; false -> <<"2025-06-18">> end,
    #{protocolVersion=>Version,capabilities=>#{tools=>#{}},
      serverInfo=>#{name=><<"brazilian-soccer">>,version=><<"1.0.0">>},
      instructions=><<"Use combined data by default. Standings are calculated only from available scores and can be incomplete. Rates are fractions. FIFA clubs are a historical snapshot. No individual match scorers are recorded.">>};
request(<<"ping">>,_,_) -> #{};
request(<<"tools/list">>,_,_) -> #{tools=>tools()};
request(<<"tools/call">>,#{<<"name">>:=Name}=P,DB) ->
    A=maps:get(<<"arguments">>,P,#{}),
    [#{inputSchema:=#{properties:=Props,required:=Required}}]=[T||#{name:=N}=T<-tools(),N=:=Name],
    true=lists:all(fun(K)->maps:is_key(K,A) end,Required),
    maps:foreach(fun(K,V)->validate(V,maps:get(K,Props)) end,A),
    Result=soccer:query(Name,A,DB),
    #{content=>[#{type=><<"text">>,text=>iolist_to_binary(json:encode(Result))}],structuredContent=>Result};
request(<<"tools/call">>,_,_) -> error(invalid);
request(_,_,_) -> unknown.

validate(V,#{enum:=L}) -> true=lists:member(V,L);
validate(V,#{type:=string}) -> true=is_binary(V);
validate(V,#{type:=integer}=P) -> true=is_integer(V) andalso V>=maps:get(minimum,P) andalso V=<maps:get(maximum,P);
validate(V,#{type:=boolean}) -> true=is_boolean(V);
validate(V,#{type:=array,items:=I}) -> lists:foreach(fun(X)->validate(X,I) end,V).

enum(S) -> #{type=>string,enum=>binary:split(S,<<" ">>,[global])}.
int(Min,Max) -> #{type=>integer,minimum=>Min,maximum=>Max}.
tool(Name,Description,Props,Required) ->
    #{name=>Name,description=>Description,inputSchema=>#{type=>object,additionalProperties=>false,
      properties=>maps:from_list([{atom_to_binary(K),V}||{K,V}<-maps:to_list(Props)]),required=>Required}}.
tools() ->
    S=#{type=>string},Date=S#{description=><<"Inclusive YYYY-MM-DD">>},Year=int(1900,2100),
    Page=#{limit=>(int(1,200))#{default=>20},offset=>int(0,1000000)},
    Filters=#{team=>S,opponent=>S,venue=>enum(<<"either home away">>),from=>Date,to=>Date,
      season=>Year,seasons=>#{type=>array,items=>Year},competition=>S#{description=><<"Serie A/B/C, Copa do Brasil or Libertadores">>},
      source=>enum(<<"combined history league cup lib extended">>),stage=>S#{description=><<"Round number or stage such as final">>},
      derby=>#{type=>boolean}},
    Matches=maps:merge(Filters,Page),
    [tool(<<"matches">>,<<"Fixtures and scores, latest first. Use team + opponent for head-to-head, biggest for victory margin, earliest for tournament progression. Derby covers selected Brazilian rivalries.">>,
          Matches#{order=>enum(<<"latest earliest biggest">>)},[]),
     tool(<<"records">>,<<"Standings (set competition and season), team records and head-to-head (team vs opponent). Group splits records. Sort descending.">>,
          Matches#{group=>enum(<<"all season competition venue">>),min_matches=>int(1,100000),
                   sort=>enum(<<"points wins win_rate goals_for goal_difference played">>)},[]),
     tool(<<"summary">>,<<"Aggregate goals per match, home win rate and fixture counts. Compare seasons with seasons array and group season.">>,
          Filters#{group=>enum(<<"all season competition">>)},[]),
     tool(<<"players">>,<<"FIFA attributes by descending overall. Name substring, nationality, club, position code or forward.">>,
          Page#{name=>S,club=>S,nationality=>S,position=>S},[]),
     tool(<<"club">>,<<"Join FIFA roster with match history and records by competition. Season filters matches only.">>,
          Matches,[<<"team">>])].
