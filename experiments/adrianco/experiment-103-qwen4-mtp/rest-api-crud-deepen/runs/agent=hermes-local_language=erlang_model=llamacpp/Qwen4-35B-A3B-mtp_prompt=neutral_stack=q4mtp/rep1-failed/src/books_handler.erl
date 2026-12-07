%% @doc Cowboy HTTP handler for the books REST API.
%%
%% A plain cowboy_handler (rather than cowboy_rest) is used so that exact
%% status codes and JSON error bodies are fully under our control.
%%
%% The route "mode" (health / collection / item / catchall) is passed in as the
%% cowboy_router opts and decides how the request is interpreted.
-module(books_handler).

-behaviour(cowboy_handler).

-export([init/2]).

-include("books.hrl").

init(Req0, _Opts) ->
    Req = handle(Req0),
    {ok, Req, #{}}.

%% ------------------------------------------------------------------
%% Routing
%%
%% The request path is parsed here directly rather than relying on
%% cowboy_router path bindings, so the mapping from URL to handler is
%% explicit and does not depend on binding-name semantics. The router
%% "mode" opt is intentionally ignored.
%% ------------------------------------------------------------------

handle(Req) ->
    Method = cowboy_req:method(Req),
    Path = cowboy_req:path(Req),
    case route_path(Path) of
        health -> handle_health(Method, Req);
        collection -> handle_collection(Method, Req);
        {item, IdBin} -> handle_item(Method, Req, IdBin);
        unknown -> not_found(Req)
    end.

route_path(<<"/health">>) -> health;
route_path(<<"/books">>) -> collection;
route_path(<<"/books/", Rest/binary>>) ->
    case binary:match(Rest, <<"/">>) of
        nomatch -> {item, Rest};
        _ -> unknown
    end;
route_path(_) -> unknown.

handle_health(<<"GET">>, Req) ->
    json_reply(Req, 200, #{<<"status">> => <<"ok">>});
handle_health(_, Req) ->
    method_not_allowed(Req, <<"GET">>).

handle_collection(<<"GET">>, Req) -> handle_list(Req);
handle_collection(<<"POST">>, Req) -> handle_create(Req);
handle_collection(_, Req) -> method_not_allowed(Req, <<"GET, POST">>).

handle_item(Method, Req, IdBin) ->
    case books_model:parse_id(IdBin) of
        {ok, Id} ->
            case Method of
                <<"GET">> -> do_get(Req, Id);
                <<"PUT">> -> do_put(Req, Id);
                <<"DELETE">> -> do_delete(Req, Id);
                _ -> method_not_allowed(Req, <<"GET, PUT, DELETE">>)
            end;
        error ->
            not_found(Req)
    end.

%% ------------------------------------------------------------------
%% Endpoint implementations
%% ------------------------------------------------------------------

do_get(Req, Id) ->
    case books_store:get(Id) of
        {ok, Rec} -> json_reply(Req, 200, books_model:to_json(Rec));
        {error, not_found} -> not_found(Req);
        {error, _} -> internal_error(Req)
    end.

do_put(Req, Id) ->
    case read_json_body(Req) of
        {ok, Term, Req1} ->
            case books_model:validate_book(Term) of
                {ok, Book} ->
                    case books_store:update(Id, Book) of
                        {ok, Rec} -> json_reply(Req1, 200, books_model:to_json(Rec));
                        {error, not_found} -> not_found(Req1);
                        {error, _} -> internal_error(Req1)
                    end;
                {error, Msg} -> bad_request(Req1, Msg)
            end;
        {error, Msg, Req1} -> bad_request(Req1, Msg)
    end.

do_delete(Req, Id) ->
    case books_store:delete(Id) of
        ok -> json_reply(Req, 200, #{<<"deleted">> => true, <<"id">> => Id});
        {error, not_found} -> not_found(Req);
        {error, _} -> internal_error(Req)
    end.

handle_list(Req) ->
    Filter = author_filter(cowboy_req:parse_qs(Req)),
    Result = case Filter of
        undefined -> books_store:all();
        {ok, F} -> books_store:filter_by_author(F)
    end,
    case Result of
        {ok, Recs} -> json_reply(Req, 200, [books_model:to_json(R) || R <- Recs]);
        {error, _} -> internal_error(Req)
    end.

handle_create(Req) ->
    case read_json_body(Req) of
        {ok, Term, Req1} ->
            case books_model:validate_book(Term) of
                {ok, Book} ->
                    case books_store:create(Book) of
                        {ok, #book{id = Id} = Rec} ->
                            Loc = iolist_to_binary(["/books/", integer_to_list(Id)]),
                            json_reply(Req1, 201, books_model:to_json(Rec), #{<<"location">> => Loc});
                        {error, _} -> internal_error(Req1)
                    end;
                {error, Msg} -> bad_request(Req1, Msg)
            end;
        {error, Msg, Req1} -> bad_request(Req1, Msg)
    end.

author_filter(Qs) ->
    case [V || {<<"author">>, V} <- Qs, is_binary(V)] of
        [V | _] ->
            case books_model:trim(V) of
                <<>> -> undefined;
                F -> {ok, F}
            end;
        [] ->
            undefined
    end.

%% ------------------------------------------------------------------
%% Request body / JSON helpers
%% ------------------------------------------------------------------

%% @doc Read the whole request body and decode it as JSON.
%% Returns {ok, Term, Req} or {error, Message, Req}.
read_json_body(Req0) ->
    {Bin, Req1} = read_body_loop(<<>>, Req0),
    case decode_json(Bin) of
        {ok, Term} -> {ok, Term, Req1};
        {error, _} -> {error, <<"request body must be valid JSON">>, Req1}
    end.

read_body_loop(Acc, Req) ->
    case cowboy_req:read_body(Req) of
        {ok, Bin, Req2} -> {<<Acc/binary, Bin/binary>>, Req2};
        {more, Bin, Req2} -> read_body_loop(<<Acc/binary, Bin/binary>>, Req2)
    end.

%% json:decode/1 returns the decoded term directly and THROWS on invalid input.
decode_json(Bin) ->
    try
        {ok, json:decode(Bin)}
    catch
        _:_ -> {error, invalid}
    end.

%% ------------------------------------------------------------------
%% Response helpers
%% ------------------------------------------------------------------

json_reply(Req, Status, Body) ->
    json_reply(Req, Status, Body, #{}).

json_reply(Req, Status, Body, ExtraHeaders) ->
    Headers = maps:merge(#{<<"content-type">> => <<"application/json">>}, ExtraHeaders),
    cowboy_req:reply(Status, Headers, json:encode(Body), Req).

not_found(Req) ->
    json_reply(Req, 404, #{<<"error">> => <<"not found">>}).

bad_request(Req, Msg) ->
    json_reply(Req, 400, #{<<"error">> => Msg}).

internal_error(Req) ->
    json_reply(Req, 500, #{<<"error">> => <<"internal server error">>}).

method_not_allowed(Req, Allowed) ->
    json_reply(Req, 405, #{<<"error">> => <<"method not allowed">>}, #{<<"allow">> => Allowed}).