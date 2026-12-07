-module(books_handler).

%% Plain cowboy handler: all routing and status-code decisions happen here
%% so that every response is JSON with an explicit HTTP status.

-behaviour(cowboy_handler).

-export([init/2]).

-define(JSON, <<"application/json">>).

init(Req0, State) ->
    Req = dispatch(cowboy_req:method(Req0), cowboy_req:path(Req0), Req0),
    {ok, Req, State}.

%% ---- routing ----------------------------------------------------------

dispatch(Method, Path, Req) ->
    case route(Path) of
        health -> handle_health(Method, Req);
        books -> handle_books(Method, Req);
        {book, Id} -> handle_item(Method, Id, Req);
        unknown -> send_error(Req, 404, <<"not found">>)
    end.

route(<<"/health">>) -> health;
route(<<"/books">>) -> books;
route(<<"/books/", Rest/binary>>) ->
    case binary:split(Rest, <<"/">>) of
        [IdStr] ->
            case parse_id(IdStr) of
                {ok, Id} -> {book, Id};
                error -> unknown
            end;
        _Segments ->
            unknown
    end;
route(_Other) ->
    unknown.

parse_id(S) ->
    try binary_to_integer(S) of
        N when N > 0 -> {ok, N};
        _NonPositive -> error
    catch
        error:badarg -> error
    end.

%% ---- endpoints --------------------------------------------------------

handle_health(<<"GET">>, Req) ->
    send_json(Req, 200, #{<<"status">> => <<"ok">>});
handle_health(_Method, Req) ->
    send_error(Req, 405, <<"method not allowed">>, #{<<"allow">> => <<"GET">>}).

handle_books(<<"GET">>, Req) ->
    Books = books_store:list_books(author_filter(cowboy_req:parse_qs(Req))),
    send_json(Req, 200, Books);
handle_books(<<"POST">>, Req) ->
    case read_json_object(Req) of
        {ok, Params, Req2} ->
            case books_store:create_book(Params) of
                {ok, Book} ->
                    Id = maps:get(<<"id">>, Book),
                    Location = <<"/books/", (integer_to_binary(Id))/binary>>,
                    cowboy_req:reply(201,
                                     #{<<"content-type">> => ?JSON,
                                       <<"location">> => Location},
                                     json:encode(Book),
                                     Req2);
                {error, Reason} ->
                    send_store_error(Req2, Reason)
            end;
        {error, Msg, Req2} ->
            send_error(Req2, 400, Msg)
    end;
handle_books(_Method, Req) ->
    send_error(Req, 405, <<"method not allowed">>,
               #{<<"allow">> => <<"GET, POST">>}).

handle_item(<<"GET">>, Id, Req) ->
    case books_store:get_book(Id) of
        {ok, Book} -> send_json(Req, 200, Book);
        {error, Reason} -> send_store_error(Req, Reason)
    end;
handle_item(<<"PUT">>, Id, Req) ->
    case read_json_object(Req) of
        {ok, Params, Req2} ->
            case books_store:update_book(Id, Params) of
                {ok, Book} -> send_json(Req2, 200, Book);
                {error, Reason} -> send_store_error(Req2, Reason)
            end;
        {error, Msg, Req2} ->
            send_error(Req2, 400, Msg)
    end;
handle_item(<<"DELETE">>, Id, Req) ->
    case books_store:delete_book(Id) of
        ok -> cowboy_req:reply(204, #{}, <<>>, Req);
        {error, Reason} -> send_store_error(Req, Reason)
    end;
handle_item(_Method, _Id, Req) ->
    send_error(Req, 405, <<"method not allowed">>,
               #{<<"allow">> => <<"GET, PUT, DELETE">>}).

%% ---- helpers ----------------------------------------------------------

author_filter(Query) ->
    %% cowboy_req:parse_qs/1 returns a valueless key (e.g. ?author) as the
    %% atom true, so guard on is_binary.
    case [V || {<<"author">>, V} <- Query, is_binary(V)] of
        [V | _] -> V;
        [] -> <<>>
    end.

read_json_object(Req) ->
    {ok, Body, Req2} = read_body(Req),
    case Body of
        <<>> ->
            {error, <<"request body must be a JSON object">>, Req2};
        _ ->
            try json:decode(Body) of
                Map when is_map(Map) -> {ok, Map, Req2};
                _NotAMap -> {error, <<"request body must be a JSON object">>, Req2}
            catch
                _:_Any -> {error, <<"request body is not valid JSON">>, Req2}
            end
    end.

read_body(Req) ->
    case cowboy_req:read_body(Req) of
        {ok, Body, Req2} -> {ok, Body, Req2};
        {more, Body, Req2} -> read_body_more(Body, Req2)
    end.

read_body_more(Acc, Req) ->
    case cowboy_req:read_body(Req) of
        {ok, Body, Req2} -> {ok, <<Acc/binary, Body/binary>>, Req2};
        {more, Body, Req2} -> read_body_more(<<Acc/binary, Body/binary>>, Req2)
    end.

send_json(Req, Status, Body) ->
    cowboy_req:reply(Status, #{<<"content-type">> => ?JSON}, json:encode(Body), Req).

send_error(Req, Status, Msg) ->
    send_error(Req, Status, Msg, #{}).

send_error(Req, Status, Msg, ExtraHeaders) ->
    Headers = maps:merge(#{<<"content-type">> => ?JSON}, ExtraHeaders),
    cowboy_req:reply(Status, Headers, json:encode(#{<<"error">> => Msg}), Req).

%% not_found -> 404; a validation message (binary) -> 400; anything else
%% (e.g. an internal mnesia reason) -> 500.
send_store_error(Req, not_found) ->
    send_error(Req, 404, <<"book not found">>);
send_store_error(Req, Msg) when is_binary(Msg) ->
    send_error(Req, 400, Msg);
send_store_error(Req, _Reason) ->
    send_error(Req, 500, <<"internal storage error">>).