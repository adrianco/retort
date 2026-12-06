-module(books_handler).

%% Cowboy REST handler for the book collection API.
%%
%% Routes (wired up in books_sup):
%%
%%   GET    /health     -> 200 {"status":"ok"}
%%   GET    /books      -> 200 [book, ...]  (optional ?author= filter)
%%   POST   /books      -> 201 book + Location header | 400 on validation error
%%   GET    /books/{id} -> 200 book | 404 | 400 on non-numeric id
%%   PUT    /books/{id} -> 200 book | 400 | 404
%%   DELETE /books/{id} -> 204 | 404
%%
%% All error responses are JSON: {"error": "<message>"}.

-behaviour(cowboy_rest).

-export([init/2]).
-export([terminate/3]).
-export([allowed_methods/2]).
-export([malformed_request/2]).
-export([content_types_provided/2]).
-export([content_types_accepted/2]).
-export([to_json/2]).
-export([from_json/2]).
-export([delete_resource/2]).

-define(JSON, <<"application/json">>).

%% -- cowboy_rest callbacks ------------------------------------------------------------------------------------------

init(Req, Opts) ->
    %% Returning {cowboy_rest, Req, State} hands the request over to the
    %% cowboy_rest state machine. Returning {ok, ...} here would mean
    %% "request already handled" and cowboy would answer with a bare 204.
    {cowboy_rest, Req, route_state(Req, Opts)}.

terminate(_Reason, _Req, _State) ->
    ok.

allowed_methods(Req, #{kind := Kind} = State) ->
    Methods = case Kind of
        health ->
            [<<"GET">>, <<"HEAD">>, <<"OPTIONS">>];
        collection ->
            [<<"GET">>, <<"HEAD">>, <<"POST">>, <<"OPTIONS">>];
        item ->
            [<<"GET">>, <<"HEAD">>, <<"PUT">>, <<"DELETE">>, <<"OPTIONS">>]
    end,
    {Methods, Req, State}.

%% A non-numeric {id} path segment can never name a book.
malformed_request(Req, #{invalid_id := true} = State) ->
    reply_json(Req, 400, <<"invalid book id">>, State);
malformed_request(Req, State) ->
    {false, Req, State}.

content_types_provided(Req, State) ->
    {[{?JSON, to_json}], Req, State}.

%% The '*' catch-all accepts any request content type (including a
%% missing Content-Type header), so clients are not forced to set one.
content_types_accepted(Req, State) ->
    {[{'*', from_json}], Req, State}.

to_json(Req, #{kind := health} = State) ->
    {jsx:encode(#{<<"status">> => <<"ok">>}), Req, State};
to_json(Req, #{kind := collection} = State) ->
    Books = case author_filter(Req) of
        {ok, Filter} ->
            books_store:filter_by_author(Filter);
        undefined ->
            books_store:all()
    end,
    Body = jsx:encode([books_store:to_map(Book) || Book <- Books]),
    {Body, Req, State};
to_json(Req, #{kind := item, id := Id} = State) ->
    case books_store:get(Id) of
        {ok, Book} ->
            {jsx:encode(books_store:to_map(Book)), Req, State};
        error ->
            reply_json(Req, 404, <<"book not found">>, State)
    end.

from_json(Req, #{kind := collection} = State) ->
    with_json_body(Req, State, fun(Params, Req2) ->
        case books_validate:validate(Params) of
            {ok, Fields} ->
                case books_store:create(Fields) of
                    {ok, Book} ->
                        Map = books_store:to_map(Book),
                        Id = maps:get(<<"id">>, Map),
                        Location = <<"/books/", (integer_to_binary(Id))/binary>>,
                        Req3 = cowboy_req:set_resp_body(jsx:encode(Map), Req2),
                        {{created, Location}, Req3, State};
                    {error, _Reason} ->
                        reply_json(Req2, 500, <<"internal error">>, State)
                end;
            {error, Message} ->
                reply_json(Req2, 400, Message, State)
        end
    end);
from_json(Req, #{kind := item, id := Id} = State) ->
    with_json_body(Req, State, fun(Params, Req2) ->
        case books_validate:validate(Params) of
            {ok, Fields} ->
                case books_store:update(Id, Fields) of
                    {ok, Book} ->
                        Req3 = cowboy_req:set_resp_body(jsx:encode(books_store:to_map(Book)), Req2),
                        {true, Req3, State};
                    {error, not_found} ->
                        reply_json(Req2, 404, <<"book not found">>, State);
                    {error, _Reason} ->
                        reply_json(Req2, 500, <<"internal error">>, State)
                end;
            {error, Message} ->
                reply_json(Req2, 400, Message, State)
        end
    end).

delete_resource(Req, #{kind := item, id := Id} = State) ->
    case books_store:delete(Id) of
        ok ->
            %% Returning true here leads cowboy_rest to delete_completed
            %% and, since no response body is set, an automatic 204.
            {true, Req, State};
        {error, not_found} ->
            reply_json(Req, 404, <<"book not found">>, State);
        {error, _Reason} ->
            reply_json(Req, 500, <<"internal error">>, State)
    end;
delete_resource(Req, State) ->
    %% Unreachable: DELETE is not an allowed method on other routes.
    {true, Req, State}.

%% -- Internal helpers -----------------------------------------------------------------------------------------------

route_state(Req, Opts) ->
    case Opts of
        [health] ->
            #{kind => health};
        [collection] ->
            #{kind => collection};
        [item] ->
            case cowboy_req:binding(id, Req) of
                IdBin when is_binary(IdBin) ->
                    case parse_id(IdBin) of
                        {ok, Id} ->
                            #{kind => item, id => Id};
                        error ->
                            #{kind => item, invalid_id => true}
                    end;
                undefined ->
                    #{kind => item, invalid_id => true}
            end;
        _Other ->
            #{kind => collection}
    end.

parse_id(Bin) when is_binary(Bin) ->
    Str = string:trim(binary_to_list(Bin)),
    case string:to_integer(Str) of
        {Id, Rest} when is_integer(Id) ->
            case string:trim(Rest) of
                "" ->
                    {ok, Id};
                _ ->
                    error
            end;
        _ ->
            error
    end.

%% Extract the ?author= query parameter (percent-decoded by cowboy).
%% Returns {ok, Filter} or undefined when the filter is absent or a
%% valueless flag (?author).
author_filter(Req) ->
    try cowboy_req:parse_qs(Req) of
        Pairs ->
            case [{K, V} || {K, V} <- Pairs, K =:= <<"author">>] of
                [{_, V} | _] when is_binary(V) ->
                    {ok, V};
                _ ->
                    undefined
            end
    catch
        _:_ ->
            undefined
    end.

%% Read the request body, decode it as JSON, and hand the decoded term
%% to Fun. Handles invalid JSON, empty bodies, and read timeouts.
with_json_body(Req, State, Fun) ->
    case read_body(Req) of
        {ok, Body, Req2} ->
            case decode_json(Body) of
                {ok, Params} ->
                    Fun(Params, Req2);
                error ->
                    Message = case Body of
                        <<>> ->
                            <<"request body is required">>;
                        _ ->
                            <<"invalid JSON body">>
                    end,
                    reply_json(Req2, 400, Message, State)
            end;
        {error, timeout} ->
            reply_json(Req, 408, <<"timeout reading request body">>, State)
    end.

read_body(Req) ->
    try cowboy_req:read_body(Req) of
        {ok, Body, Req2} ->
            {ok, Body, Req2};
        {more, _Partial, Req2} ->
            read_body(Req2)
    catch
        exit:timeout ->
            {error, timeout}
    end.

decode_json(Body) ->
    try jsx:decode(Body, [return_maps]) of
        Term ->
            {ok, Term}
    catch
        _:_ ->
            error
    end.

%% Send a JSON error response immediately and stop the REST machine.
reply_json(Req, Status, Message, State) ->
    Body = jsx:encode(#{<<"error">> => Message}),
    Req2 = cowboy_req:reply(Status, #{<<"content-type">> => ?JSON}, Body, Req),
    {stop, Req2, State}.