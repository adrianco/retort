-module(books_handler).
-behaviour(cowboy_handler).
-export([init/2]).

init(Req, State) ->
    Method = cowboy_req:method(Req),
    Path = cowboy_req:path(Req),
    try dispatch(Method, Path, Req) of
        {Status, Headers, Body} ->
            {ok, cowboy_req:reply(Status, Headers, Body, Req), State}
    catch
        Class:Reason:Stack ->
            io:format("handler crash ~p:~p~n~p~n", [Class, Reason, Stack]),
            {ok, cowboy_req:reply(500, #{<<"content-type">> => <<"application/json">>},
                                  jsx:encode(#{<<"error">> => <<"internal error">>}), Req), State}
    end.

dispatch(<<"GET">>, <<"/health">>, _Req) ->
    {200, json_headers(), jsx:encode(#{<<"status">> => <<"ok">>})};
dispatch(<<"GET">>, <<"/books">>, Req) ->
    Filter = case lists:keyfind(<<"author">>, 1, cowboy_req:parse_qs(Req)) of
                 {_, V} when is_binary(V), V =/= <<>> -> V;
                 _ -> undefined
             end,
    {200, json_headers(), jsx:encode(books_store:list(Filter))};
dispatch(<<"POST">>, <<"/books">>, Req) ->
    case read_json(Req) of
        {error, Msg} -> bad_request(Msg);
        {ok, Attrs} ->
            case books_store:create(Attrs) of
                {ok, Book} ->
                    Id = maps:get(<<"id">>, Book),
                    {201, json_headers(#{<<"location">> => <<"/books/", (integer_to_binary(Id))/binary>>}),
                     jsx:encode(Book)};
                {error, Msg} -> bad_request(Msg)
            end
    end;
dispatch(<<"GET">>, <<"/books/", Rest/binary>>, _Req) ->
    case parse_id(Rest) of
        error -> not_found();
        {ok, Id} ->
            case books_store:get(Id) of
                {ok, Book} -> {200, json_headers(), jsx:encode(Book)};
                {error, not_found} -> not_found()
            end
    end;
dispatch(<<"PUT">>, <<"/books/", Rest/binary>>, Req) ->
    case parse_id(Rest) of
        error -> not_found();
        {ok, Id} ->
            case read_json(Req) of
                {error, Msg} -> bad_request(Msg);
                {ok, Attrs} ->
                    case books_store:update(Id, Attrs) of
                        {ok, Book} -> {200, json_headers(), jsx:encode(Book)};
                        {error, not_found} -> not_found();
                        {error, Msg} -> bad_request(Msg)
                    end
            end
    end;
dispatch(<<"DELETE">>, <<"/books/", Rest/binary>>, _Req) ->
    case parse_id(Rest) of
        error -> not_found();
        {ok, Id} ->
            case books_store:delete(Id) of
                ok -> {204, #{}, <<>>};
                {error, not_found} -> not_found()
            end
    end;
dispatch(_Method, _Path, _Req) ->
    {404, json_headers(), jsx:encode(#{<<"error">> => <<"not found">>})}.

json_headers() -> #{<<"content-type">> => <<"application/json">>}.
json_headers(Extra) -> maps:merge(json_headers(), Extra).

bad_request(Msg) ->
    {400, json_headers(), jsx:encode(#{<<"error">> => Msg})}.

not_found() ->
    {404, json_headers(), jsx:encode(#{<<"error">> => <<"not found">>})}.

parse_id(Bin) ->
    try {ok, binary_to_integer(Bin)} catch _:_ -> error end.

read_json(Req) ->
    case read_body(Req, <<>>) of
        {ok, <<>>} -> {error, <<"request body must be a JSON object">>};
        {ok, Body} ->
            try jsx:decode(Body, [{return_maps, true}]) of
                M when is_map(M) -> {ok, to_atom_map(M)};
                _ -> {error, <<"request body must be a JSON object">>}
            catch _:_ -> {error, <<"invalid JSON">>}
            end
    end.

read_body(Req, Acc) ->
    case cowboy_req:read_body(Req) of
        {ok, Data, _Req2} -> {ok, <<Acc/binary, Data/binary>>};
        {more, Data, Req2} -> read_body(Req2, <<Acc/binary, Data/binary>>)
    end.

to_atom_map(M) ->
    maps:from_list([{list_to_atom(binary_to_list(K)),
                     case V of null -> undefined; _ -> V end}
                    || {K, V} <- maps:to_list(M)]).
