-module(book_health_handler).

-export([init/2]).

init(Req0, State) ->
    Req = case cowboy_req:method(Req0) of
              <<"GET">> -> check(Req0);
              _ -> book_http:reply_error(405, <<"method not allowed">>, Req0)
          end,
    {ok, Req, State}.

check(Req) ->
    case book_store:ping() of
        ok ->
            book_http:reply_json(200, #{<<"status">> => <<"ok">>,
                                        <<"database">> => <<"ok">>}, Req);
        {error, _} ->
            book_http:reply_json(503, #{<<"status">> => <<"unavailable">>,
                                        <<"database">> => <<"error">>}, Req)
    end.
