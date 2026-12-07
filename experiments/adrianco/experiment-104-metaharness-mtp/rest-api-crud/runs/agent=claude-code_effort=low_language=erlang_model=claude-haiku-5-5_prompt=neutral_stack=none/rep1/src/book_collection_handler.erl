%% /books
-module(book_collection_handler).
-behaviour(cowboy_handler).

-export([init/2]).

init(Req0, State) ->
    Req = case cowboy_req:method(Req0) of
        <<"GET">> -> list_books(Req0);
        <<"POST">> -> create_book(Req0);
        _ -> book_json:fail(405, <<"method not allowed">>, Req0)
    end,
    {ok, Req, State}.

list_books(Req) ->
    Qs = cowboy_req:parse_qs(Req),
    Author = proplists:get_value(<<"author">>, Qs),
    Books = book_store:list(Author),
    book_json:reply(200, Books, Req).

create_book(Req0) ->
    case book_json:read_object(Req0) of
        {error, Req} ->
            book_json:fail(400, <<"malformed JSON body">>, Req);
        {ok, Body, Req} ->
            case book_validate:book(Body) of
                {error, Errors} ->
                    book_json:fail(400, Errors, Req);
                {ok, Attrs} ->
                    {ok, Book} = book_store:create(Attrs),
                    Id = maps:get(<<"id">>, Book),
                    Req2 = cowboy_req:set_resp_header(
                             <<"location">>,
                             <<"/books/", (integer_to_binary(Id))/binary>>, Req),
                    book_json:reply(201, Book, Req2)
            end
    end.
