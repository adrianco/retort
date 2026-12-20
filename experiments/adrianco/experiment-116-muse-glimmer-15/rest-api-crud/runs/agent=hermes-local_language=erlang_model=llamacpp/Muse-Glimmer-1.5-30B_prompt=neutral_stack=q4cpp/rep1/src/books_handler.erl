-module(books_handler).
-export([init/2]).

init(Req, #{collection := true} = State) ->
    handle_collection(Req, State);
init(Req, #{collection := false} = State) ->
    case cowboy_req:binding(id, Req) of
        undefined -> reply_json(404, #{<<"error">> => <<"book not found">>}, Req, State);
        IdBin ->
            case parse_id(IdBin) of
                {ok, Id} -> handle_single(Req, State, Id);
                error -> reply_json(400, #{<<"error">> => <<"id must be an integer">>}, Req, State)
            end
    end.

%% ------------------------------------------------------------------
%% /books
%% ------------------------------------------------------------------

handle_collection(Req, State) ->
    case cowboy_req:method(Req) of
        <<"GET">> ->
            Author = case lists:keyfind(<<"author">>, 1, cowboy_req:parse_qs(Req)) of
                         {_, V} when is_binary(V) -> V;
                         _ -> undefined
                     end,
            Books = case Author of
                        undefined -> books_store:list_all();
                        _ -> books_store:list_by_author(Author)
                    end,
            reply_json(200, Books, Req, State);
        <<"POST">> ->
            case read_json_body(Req) of
                {ok, Attrs} ->
                    case books_store:create(Attrs) of
                        {ok, Book} ->
                            Location = <<"/books/", (integer_to_binary(maps:get(<<"id">>, Book)))/binary>>,
                            reply_json(201, Book, Req, State, [{<<"location">>, Location}]);
                        {error, Msg} -> reply_json(400, #{<<"error">> => Msg}, Req, State)
                    end;
                {error, Msg} -> reply_json(400, #{<<"error">> => Msg}, Req, State)
            end;
        _ ->
            reply_json(405, #{<<"error">> => <<"method not allowed">>}, Req, State)
    end.

%% ------------------------------------------------------------------
%% /books/{id}
%% ------------------------------------------------------------------

handle_single(Req, State, Id) ->
    case cowboy_req:method(Req) of
        <<"GET">> ->
            case books_store:get_book(Id) of
                {ok, Book} -> reply_json(200, Book, Req, State);
                {error, not_found} -> reply_json(404, #{<<"error">> => <<"book not found">>}, Req, State)
            end;
        <<"PUT">> ->
            case read_json_body(Req) of
                {ok, Attrs} ->
                    case books_store:update(Id, Attrs) of
                        {ok, Book} -> reply_json(200, Book, Req, State);
                        {error, not_found} -> reply_json(404, #{<<"error">> => <<"book not found">>}, Req, State);
                        {error, Msg} -> reply_json(400, #{<<"error">> => Msg}, Req, State)
                    end;
                {error, Msg} -> reply_json(400, #{<<"error">> => Msg}, Req, State)
            end;
        <<"DELETE">> ->
            case books_store:delete(Id) of
                ok -> {ok, cowboy_req:reply(204, #{<<"content-type">> => <<"application/json">>},
                                            <<>>, Req), State};
                {error, not_found} -> reply_json(404, #{<<"error">> => <<"book not found">>}, Req, State)
            end;
        _ ->
            reply_json(405, #{<<"error">> => <<"method not allowed">>}, Req, State)
    end.

%% ------------------------------------------------------------------
%% Helpers
%% ------------------------------------------------------------------

parse_id(Bin) ->
    try {ok, list_to_integer(binary_to_list(Bin))}
    catch _:_ -> error
    end.

read_json_body(Req) ->
    case read_all_body(Req, <<>>) of
        {ok, <<>>} -> {error, <<"request body must be a JSON object">>};
        {ok, Body} ->
            try {ok, json:decode(Body)}
            catch _:_ -> {error, <<"invalid JSON">>}
            end;
        {error, _} = Err -> Err
    end.

read_all_body(Req, Acc) ->
    case cowboy_req:read_body(Req) of
        {ok, Chunk, _Req2} -> {ok, <<Acc/binary, Chunk/binary>>};
        {more, Chunk, Req2} -> read_all_body(Req2, <<Acc/binary, Chunk/binary>>)
    end.

reply_json(Status, Term, Req, State) ->
    reply_json(Status, Term, Req, State, []).

reply_json(Status, Term, Req, State, ExtraHeaders) ->
    Headers = maps:merge(#{<<"content-type">> => <<"application/json">>},
                         maps:from_list(ExtraHeaders)),
    {ok, cowboy_req:reply(Status, Headers, json:encode(Term), Req), State}.
