%%% @doc /books/{id} — get (GET), replace (PUT) and delete (DELETE).
-module(book_item_handler).

-export([init/2]).

init(Req0, State) ->
    Req = case parse_id(cowboy_req:binding(id, Req0)) of
              {ok, Id} -> dispatch(cowboy_req:method(Req0), Id, Req0);
              error -> book_http:reply_error(404, <<"book not found">>, Req0)
          end,
    {ok, Req, State}.

dispatch(<<"GET">>, Id, Req) ->
    case book_store:get(Id) of
        {ok, Book} -> book_http:reply_json(200, book_http:book_to_json(Book), Req);
        not_found -> not_found(Req)
    end;
dispatch(<<"PUT">>, Id, Req0) ->
    case book_http:read_json_body(Req0) of
        {error, Msg, Req} ->
            book_http:reply_error(400, Msg, Req);
        {ok, Input, Req} ->
            case book_validation:validate(Input) of
                {error, Errors} ->
                    book_http:reply_error(422, Errors, Req);
                {ok, Attrs} ->
                    case book_store:update(Id, Attrs) of
                        {ok, Book} -> book_http:reply_json(200, book_http:book_to_json(Book), Req);
                        not_found -> not_found(Req);
                        {error, _} -> book_http:reply_error(500, <<"database error">>, Req)
                    end
            end
    end;
dispatch(<<"DELETE">>, Id, Req) ->
    case book_store:delete(Id) of
        ok -> cowboy_req:reply(204, Req);
        not_found -> not_found(Req);
        {error, _} -> book_http:reply_error(500, <<"database error">>, Req)
    end;
dispatch(_, _Id, Req) ->
    cowboy_req:reply(405, #{<<"allow">> => <<"GET, PUT, DELETE">>}, <<>>, Req).

not_found(Req) ->
    book_http:reply_error(404, <<"book not found">>, Req).

parse_id(undefined) -> error;
parse_id(Bin) ->
    try binary_to_integer(Bin) of
        Id when Id > 0 -> {ok, Id};
        _ -> error
    catch
        error:badarg -> error
    end.
