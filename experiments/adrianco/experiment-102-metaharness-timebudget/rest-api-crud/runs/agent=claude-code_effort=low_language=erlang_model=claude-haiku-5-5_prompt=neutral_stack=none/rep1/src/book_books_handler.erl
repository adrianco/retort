%%% @doc /books — list (GET, optional ?author= filter) and create (POST).
-module(book_books_handler).

-export([init/2]).

init(Req0, State) ->
    Req = case cowboy_req:method(Req0) of
              <<"GET">> -> list(Req0);
              <<"POST">> -> create(Req0);
              _ -> cowboy_req:reply(405, #{<<"allow">> => <<"GET, POST">>}, <<>>, Req0)
          end,
    {ok, Req, State}.

list(Req) ->
    Qs = cowboy_req:parse_qs(Req),
    Filter = case lists:keyfind(<<"author">>, 1, Qs) of
                 {_, Author} when Author =/= <<>> -> #{author => Author};
                 _ -> #{}
             end,
    Books = book_store:list(Filter),
    book_http:reply_json(200, [book_http:book_to_json(B) || B <- Books], Req).

create(Req0) ->
    case book_http:read_json_body(Req0) of
        {error, Msg, Req} ->
            book_http:reply_error(400, Msg, Req);
        {ok, Input, Req} ->
            case book_validation:validate(Input) of
                {error, Errors} ->
                    book_http:reply_error(422, Errors, Req);
                {ok, Attrs} ->
                    case book_store:insert(Attrs) of
                        {ok, Book} ->
                            Json = book_http:book_to_json(Book),
                            Location = iolist_to_binary(
                                         [<<"/books/">>, integer_to_binary(maps:get(id, Book))]),
                            Req2 = cowboy_req:set_resp_header(<<"location">>, Location, Req),
                            book_http:reply_json(201, Json, Req2);
                        {error, _} ->
                            book_http:reply_error(500, <<"database error">>, Req)
                    end
            end
    end.
