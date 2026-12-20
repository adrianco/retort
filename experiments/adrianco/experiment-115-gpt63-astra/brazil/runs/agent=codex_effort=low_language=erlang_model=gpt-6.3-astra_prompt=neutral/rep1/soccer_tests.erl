-module(soccer_tests).
-include_lib("eunit/include/eunit.hrl").

soccer_test_() ->
    {setup,fun soccer_data:load/0,fun(_)->ok end,fun(DB)->
        [{"Given all sources, each raw match feed is queryable",fun()->
            lists:foreach(fun({S,N})->
                ?assertMatch(#{total:=N},call(DB,matches,#{source=>S}))
            end,[{history,6886},{league,4180},{extended,10296},{cup,1337},{lib,1255}]),
            ?assertMatch(#{total:=18207},call(DB,players,#{}))
        end},
        {"Fla-Flu returns scored fixtures in both directions",fun()->
            #{items:=L}=call(DB,matches,#{team=><<"Flamengo-RJ">>,opponent=><<"Fluminense">>,derby=>true}),
            ?assertEqual(2,length(lists:usort([H||#{home:=H}<-L]))),
            [#{date:=_,home_goal:=X,away_goal:=Y,competition:=_}|_]=L,
            ?assert(is_integer(X) andalso is_integer(Y)),
            ?assertMatch(#{items:=[#{team:= <<"flamengo">>,wins:=_,draws:=_,losses:=_}]},
                call(DB,records,#{team=>flamengo,opponent=>fluminense}))
        end},
        {"Overlapping feeds yield one 2019 league table",fun()->
            A=#{competition=><<"Brasileirão"/utf8>>,season=>2019},
            ?assertMatch(#{total:=20,items:=[#{team:= <<"flamengo">>,played:=38,points:=90,wins:=28,goals_for:=86}|_]},call(DB,records,A)),
            ?assertMatch(#{overall:=#{played:=380}},call(DB,summary,A)),
            ?assertMatch(#{total:=380},call(DB,matches,A#{season=>2016}))
        end},
        {"Home and away split and long names",fun()->
            A=#{team=><<"Sport Club Corinthians Paulista">>,competition=><<"Serie A">>,season=>2022},
            ?assertMatch(#{total:=2},call(DB,records,A#{group=>venue})),
            ?assertMatch(#{items:=[#{played:=19}]},call(DB,records,A#{venue=>home})),
            ?assertMatch(#{items:=[#{played:=19}]},call(DB,records,A#{venue=>away}))
        end},
        {"Dates are inclusive and accents optional",fun()->
            A=#{team=><<"São Paulo"/utf8>>,from=><<"2023-09-24">>,to=><<"2023-09-24">>},
            ?assertMatch(#{items:=[#{home:= <<"sao paulo">>,home_goal:=1,away_goal:=1}]},call(DB,matches,A)),
            ?assertMatch(#{items:=[#{date:= <<"2003-03-29">>}|_]},call(DB,matches,#{source=>history,order=>earliest}))
        end},
        {"Final legs, stage and margin filters",fun()->
            ?assertMatch(#{total:=24},call(DB,matches,#{competition=><<"Copa do Brasil">>,stage=>final})),
            ?assertMatch(#{total:=1},call(DB,matches,#{competition=>libertadores,stage=>final,season=>2018,limit=>1,venue=>home,team=><<"River Plate">>})),
            #{items:=[#{home_goal:=X,away_goal:=Y}]}=call(DB,matches,#{order=>biggest,limit=>1}),
            ?assert(abs(X-Y)>=7)
        end},
        {"Compare seasons and rank teams",fun()->
            #{groups:=G}=call(DB,summary,#{seasons=>[2018,2019],group=>season}),
            ?assertEqual(2,map_size(G)),
            ?assertMatch(#{items:=[#{win_rate:=_}]},call(DB,records,#{venue=>away,sort=>win_rate,min_matches=>30,limit=>1})),
            ?assertMatch(#{items:=[#{goals_for:=_,goals_against:=_}]},call(DB,records,#{season=>2023,team=>palmeiras}))
        end},
        {"Brazilian players and cross-file Santos roster",fun()->
            ?assertMatch(#{items:=[#{<<"Name">>:= <<"Neymar Jr">>}|_]},call(DB,players,#{nationality=>brazilian})),
            ?assertMatch(#{total:=1},call(DB,players,#{name=><<"Neymar Jr">>})),
            #{players:=#{total:=20},matches:=#{total:=N},records:=#{total:=R}}=call(DB,club,#{team=>santos}),
            ?assert(N>0 andalso R>1),
            #{total:=F}=call(DB,players,#{club=>santos,position=>forward}),
            ?assert(F>0)
        end},
        {"Protocol discovery, notifications and validation",fun()->
            M=#{<<"jsonrpc">>=><<"2.0">>,<<"method">>=><<"tools/list">>},
            ?assertEqual(none,soccer_mcp:handle(M,DB)),
            #{result:=#{tools:=Tools}}=soccer_mcp:handle(M#{<<"id">>=>1},DB),
            ?assertEqual(5,length(Tools)),
            ?assertMatch(#{error:=#{code:= -32602}},rpc(DB,matches,#{offset=> -1}))
        end}]
    end}.

rpc(DB,Tool,A) ->
    Request=#{jsonrpc=><<"2.0">>,id=>1,method=><<"tools/call">>,params=>#{name=>Tool,arguments=>A}},
    soccer_mcp:handle(json:decode(iolist_to_binary(json:encode(Request))),DB).
call(DB,Tool,A) ->
    {Time,#{result:=#{structuredContent:=R}}}=timer:tc(fun()->rpc(DB,Tool,A) end),
    ?assert(Time<2000000),
    R.
