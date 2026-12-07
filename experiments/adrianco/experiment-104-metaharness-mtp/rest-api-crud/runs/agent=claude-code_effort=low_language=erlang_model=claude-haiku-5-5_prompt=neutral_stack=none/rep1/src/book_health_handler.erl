-module(book_health_handler).
-behaviour(cowboy_handler).

-export([init/2]).

init(Req0, State) ->
    Req = case cowboy_req:method(Req0) of
        <<"GET">> -> book_json:reply(200, #{<<"status">> => <<"ok">>}, Req0);
        _ -> book_json:fail(405, <<"method not allowed">>, Req0)
    end,
    {ok, Req, State}.
