-module(books_handler).

-export([init/2]).

%% Plain cowboy_handler: full control over status codes and JSON bodies.

init(Req, State) ->
    Method = cowboy_req:method(Req),
    Bindings = cowboy_req:bindings(Req),
    Path = cowboy_req:path(Req),
    try route(Method, Bindings, Path, Req)
    catch
        _:_ -> reply(500, #{<<"error">> => <<"internal server error">>}, Req)
    end,
    {ok, Req, State}.

%% ------------------------------------------------------------------
%% Routing
%% ------------------------------------------------------------------

route(_Method, _, <<"/health">>, Req) ->
    case cowboy_req:method(Req) of
        <<"GET">> -> reply(200, #{<<"status">> => <<"ok">>}, Req);
        _ -> method_not_allowed(Req)
    end;
route(<<"GET">>, #{}, <<"/books">>, Req) ->
    Filter = author_filter(Req),
    Books = case Filter of
        undefined -> books_store:list_all();
        _ -> books_store:list_by_author(Filter)
    end,
    reply(200, Books, Req);
route(<<"POST">>, #{}, <<"/books">>, Req) ->
    with_body(fun(Body, Req2) ->
        case parse_and_validate(Body) of
            {ok, Params} ->
                case books_store:create(Params) of
                    {ok, Book} -> reply(201, Book, Req2);
                    {error, _} -> reply(500, #{<<"error">> => <<"failed to create book">>}, Req2)
                end;
            {error, Msg} -> reply(400, #{<<"error">> => Msg}, Req2)
        end
    end, Req);
route(<<"GET">>, #{id := IdBin}, <<"/books/", _/binary>>, Req) ->
    case parse_id(IdBin) of
        {ok, Id} ->
            case books_store:get(Id) of
                {ok, Book} -> reply(200, Book, Req);
                not_found -> not_found(Req);
                {error, _} -> reply(500, #{<<"error">> => <<"internal server error">>}, Req)
            end;
        error -> not_found(Req)
    end;
route(<<"PUT">>, #{id := IdBin}, <<"/books/", _/binary>>, Req) ->
    case parse_id(IdBin) of
        {ok, Id} ->
            with_body(fun(Body, Req2) ->
                case parse_and_validate(Body) of
                    {ok, Params} ->
                        case books_store:update(Id, Params) of
                            {ok, Book} -> reply(200, Book, Req2);
                            not_found -> not_found(Req2);
                            {error, _} -> reply(500, #{<<"error">> => <<"failed to update book">>}, Req2)
                        end;
                    {error, Msg} -> reply(400, #{<<"error">> => Msg}, Req2)
                end
            end, Req);
        error -> not_found(Req)
    end;
route(<<"DELETE">>, #{id := IdBin}, <<"/books/", _/binary>>, Req) ->
    case parse_id(IdBin) of
        {ok, Id} ->
            case books_store:delete(Id) of
                {ok, deleted} -> cowboy_req:reply(204, #{<<"content-type">> => <<"text/plain">>}, <<>>, Req);
                not_found -> not_found(Req);
                {error, _} -> reply(500, #{<<"error">> => <<"internal server error">>}, Req)
            end;
        error -> not_found(Req)
    end;
route(Method, _, _, Req) ->
    %% Known path with wrong method -> 405, otherwise 404.
    case Method =:= <<"GET">> orelse Method =:= <<"POST">> orelse Method =:= <<"PUT">> orelse Method =:= <<"DELETE">> of
        true -> not_found(Req);
        false -> method_not_allowed(Req)
    end.

%% ------------------------------------------------------------------
%% Body / validation
%% ------------------------------------------------------------------

with_body(Fun, Req) ->
    {ok, Body, Req2} = read_all_body(Req),
    Fun(Body, Req2),
    Req2.

read_all_body(Req) ->
    case cowboy_req:read_body(Req) of
        {ok, Body, Req2} -> {ok, Body, Req2};
        {more, Part, Req2} ->
            {ok, Rest, Req3} = read_all_body(Req2),
            {ok, <<Part/binary, Rest/binary>>, Req3}
    end.

parse_and_validate(<<>>) -> {error, <<"request body must be a JSON object">>};
parse_and_validate(Body) ->
    try json:decode(Body) of
        Map when is_map(Map) -> validate(Map);
        _ -> {error, <<"request body must be a JSON object">>}
    catch
        _:_ -> {error, <<"invalid JSON">>}
    end.

validate(Map) ->
    Title = maps:get(<<"title">>, Map, undefined),
    Author = maps:get(<<"author">>, Map, undefined),
    Year = maps:get(<<"year">>, Map, undefined),
    Isbn = maps:get(<<"isbn">>, Map, undefined),
    Cond = fun(V) when is_binary(V) -> trim(V) =/= <<>>; (_) -> false end,
    case Cond(Title) andalso Cond(Author) of
        false -> {error, <<"title and author are required and must be non-empty strings">>};
        true ->
            case is_integer(Year) orelse Year =:= undefined orelse Year =:= null of
                false -> {error, <<"year must be an integer">>};
                true ->
                    case is_binary(Isbn) orelse Isbn =:= undefined orelse Isbn =:= null of
                        false -> {error, <<"isbn must be a string">>};
                        true ->
                            Params = #{title => trim(Title), author => trim(Author)},
                            Params1 = case Year of undefined -> Params; null -> Params; _ -> Params#{year => Year} end,
                            Params2 = case Isbn of undefined -> Params1; null -> Params1; _ -> Params1#{isbn => trim(Isbn)} end,
                            {ok, Params2}
                    end
            end
    end.

%% ------------------------------------------------------------------
%% Helpers
%% ------------------------------------------------------------------

author_filter(Req) ->
    case [V || {<<"author">>, V} <- cowboy_req:parse_qs(Req), is_binary(V)] of
        [] -> undefined;
        [V | _] -> V
    end.

parse_id(Bin) ->
    case catch list_to_integer(binary_to_list(Bin)) of
        {'EXIT', _} -> error;
        N when N > 0 -> {ok, N};
        _ -> error
    end.

trim(Bin) ->
    list_to_binary(string:trim(binary_to_list(Bin))).

reply(Status, Body, Req) ->
    cowboy_req:reply(Status, #{<<"content-type">> => <<"application/json">>},
                     json:encode(Body), Req).

not_found(Req) ->
    reply(404, #{<<"error">> => <<"not found">>}, Req).

method_not_allowed(Req) ->
    cowboy_req:reply(405, #{<<"content-type">> => <<"application/json">>},
                     json:encode(#{<<"error">> => <<"method not allowed">>}), Req).
