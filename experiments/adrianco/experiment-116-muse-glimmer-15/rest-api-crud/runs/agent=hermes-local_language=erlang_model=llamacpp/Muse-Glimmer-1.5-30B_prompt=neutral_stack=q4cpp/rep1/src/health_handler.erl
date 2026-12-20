-module(health_handler).
-export([init/2]).

init(Req, State) ->
    case cowboy_req:method(Req) of
        <<"GET">> ->
            {ok, cowboy_req:reply(200, #{<<"content-type">> => <<"application/json">>},
                                  json:encode(#{<<"status">> => <<"ok">>}), Req), State};
        _ ->
            {ok, cowboy_req:reply(405, #{<<"content-type">> => <<"application/json">>},
                                  json:encode(#{<<"error">> => <<"method not allowed">>}), Req), State}
    end.
