-module(health_handler).

-behaviour(cowboy_handler).

-export([init/2]).

%% GET /health -> 200 {"status":"ok"}

init(Req, State) ->
    case cowboy_req:method(Req) of
        <<"GET">> ->
            Body = books_json:encode(#{<<"status">> => <<"ok">>}),
            {ok, books_http:json_reply(Req, 200, Body), State};
        _ ->
            {ok, books_http:method_not_allowed(Req, [<<"GET">>]), State}
    end.