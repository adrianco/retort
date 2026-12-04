%% Routing and request handling, independent of the transport.
%% handle/4 takes an HTTP method, path segments, decoded query map and raw
%% body, and returns {HttpStatus, Payload}. Payload is a term encodable as JSON,
%% or undefined for responses with no body.
-module(books_api).

-export([handle/4, to_json/1]).

-spec handle(binary(), [binary()], map(), binary()) -> {non_neg_integer(), term()}.
handle(<<"GET">>, [<<"health">>], _Query, _Body) ->
    {200, #{status => <<"ok">>}};
handle(<<"POST">>, [<<"books">>], _Query, Body) ->
    with_body(Body, fun(Attrs) ->
        {ok, Book} = books_store:create(Attrs),
        {201, Book}
    end);
handle(<<"GET">>, [<<"books">>], Query, _Body) ->
    Author = case maps:get(<<"author">>, Query, undefined) of
        V when is_binary(V) -> V;
        _ -> undefined
    end,
    {200, books_store:list(Author)};
handle(<<"GET">>, [<<"books">>, IdBin], _Query, _Body) ->
    with_id(IdBin, fun(Id) ->
        case books_store:fetch(Id) of
            {ok, Book} -> {200, Book};
            not_found -> not_found()
        end
    end);
handle(<<"PUT">>, [<<"books">>, IdBin], _Query, Body) ->
    with_id(IdBin, fun(Id) ->
        with_body(Body, fun(Attrs) ->
            case books_store:update(Id, Attrs) of
                {ok, Book} -> {200, Book};
                not_found -> not_found()
            end
        end)
    end);
handle(<<"DELETE">>, [<<"books">>, IdBin], _Query, _Body) ->
    with_id(IdBin, fun(Id) ->
        case books_store:delete(Id) of
            ok -> {204, undefined};
            not_found -> not_found()
        end
    end);
handle(_, [<<"books">>], _Query, _Body) ->
    {405, #{error => <<"method not allowed">>}};
handle(_, [<<"books">>, _], _Query, _Body) ->
    {405, #{error => <<"method not allowed">>}};
handle(_, _, _Query, _Body) ->
    not_found().

%% Converts atom keys to binaries so the result encodes cleanly as JSON.
-spec to_json(term()) -> term().
to_json(Map) when is_map(Map) ->
    maps:from_list([{json_key(K), to_json(V)} || {K, V} <- maps:to_list(Map)]);
to_json(List) when is_list(List) ->
    [to_json(X) || X <- List];
to_json(Other) ->
    Other.

%% Internal

json_key(K) when is_atom(K) -> atom_to_binary(K, utf8);
json_key(K) -> K.

not_found() ->
    {404, #{error => <<"not found">>}}.

with_id(IdBin, Fun) ->
    try binary_to_integer(IdBin) of
        Id when Id > 0 -> Fun(Id);
        _ -> not_found()
    catch
        error:badarg -> not_found()
    end.

with_body(Body, Fun) ->
    case decode(Body) of
        {ok, Input} ->
            case books_validate:validate(Input) of
                {ok, Attrs} -> Fun(Attrs);
                {error, Errors} ->
                    {422, #{error => <<"validation failed">>, details => Errors}}
            end;
        error ->
            {400, #{error => <<"request body must be valid JSON">>}}
    end.

decode(<<>>) ->
    error;
decode(Body) ->
    try {ok, json:decode(Body)}
    catch error:_ -> error
    end.
