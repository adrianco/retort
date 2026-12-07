%% /books/{id}
-module(book_item_handler).
-behaviour(cowboy_handler).

-export([init/2]).

init(Req0, State) ->
    Req = case parse_id(cowboy_req:binding(id, Req0)) of
        {ok, Id} -> dispatch(cowboy_req:method(Req0), Id, Req0);
        error -> book_json:fail(404, <<"book not found">>, Req0)
    end,
    {ok, Req, State}.

dispatch(<<"GET">>, Id, Req) ->
    case book_store:get(Id) of
        {ok, Book} -> book_json:reply(200, Book, Req);
        not_found -> book_json:fail(404, <<"book not found">>, Req)
    end;
dispatch(<<"PUT">>, Id, Req0) ->
    case book_json:read_object(Req0) of
        {error, Req} ->
            book_json:fail(400, <<"malformed JSON body">>, Req);
        {ok, Body, Req} ->
            case book_validate:book(Body) of
                {error, Errors} ->
                    book_json:fail(400, Errors, Req);
                {ok, Attrs} ->
                    case book_store:update(Id, Attrs) of
                        {ok, Book} -> book_json:reply(200, Book, Req);
                        not_found -> book_json:fail(404, <<"book not found">>, Req)
                    end
            end
    end;
dispatch(<<"DELETE">>, Id, Req) ->
    case book_store:delete(Id) of
        ok -> cowboy_req:reply(204, Req);
        not_found -> book_json:fail(404, <<"book not found">>, Req)
    end;
dispatch(_, _Id, Req) ->
    book_json:fail(405, <<"method not allowed">>, Req).

parse_id(Bin) ->
    try binary_to_integer(Bin) of
        Id when Id > 0 -> {ok, Id};
        _ -> error
    catch
        error:badarg -> error
    end.
