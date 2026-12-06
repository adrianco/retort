%% @doc HTTP layer for the book collection API.
%%
%% Handles routing decisions, JSON (de)serialization, request
%% validation and HTTP status codes. Persistence lives in
%% `books_store'.
%%
%% Cowboy 2.x plain handlers do all of their work in `init/2' (there is
%% no `handle/2' callback); the reply is sent there and
%% `{ok, Req, State}' is returned.
-module(books_handler).

-export([init/2, terminate/3]).

-define(JSON_TYPE, <<"application/json">>).

%% --------------------------------------------------------------------
%% Cowboy handler callbacks
%% --------------------------------------------------------------------

init(Req0, State) ->
    Method = cowboy_req:method(Req0),
    Path = cowboy_req:path(Req0),
    Req = handle_request(Method, Path, Req0),
    {ok, Req, State}.

terminate(_Reason, _Req, _State) ->
    ok.

%% --------------------------------------------------------------------
%% Dispatch
%% --------------------------------------------------------------------

handle_request(Method, Path, Req) ->
    case allowed_methods(Path) of
        undefined ->
            %% Unknown path (the catch-all route lands here).
            send_json(Req, 404, #{}, #{<<"error">> => <<"not found">>});
        Allowed ->
            case lists:member(Method, Allowed) of
                false ->
                    send_json(Req, 405,
                              #{<<"allow">> => join_methods(Allowed)},
                              #{<<"error">> => <<"method not allowed">>});
                true ->
                    dispatch(Method, Path, Req)
            end
    end.

%% Methods permitted per known path; `undefined' means "not a known
%% path". The `/books/:id' route guarantees a single, non-empty segment,
%% but the guards below keep the behaviour sane for anything that does
%% reach us (e.g. via the catch-all route).
allowed_methods(<<"/books">>) ->
    [<<"GET">>, <<"POST">>, <<"HEAD">>, <<"OPTIONS">>];
allowed_methods(<<"/health">>) ->
    [<<"GET">>, <<"HEAD">>, <<"OPTIONS">>];
allowed_methods(<<"/books/", Id/binary>>) when byte_size(Id) > 0 ->
    case binary:match(Id, <<"/">>) of
        nomatch -> [<<"GET">>, <<"PUT">>, <<"DELETE">>, <<"HEAD">>, <<"OPTIONS">>];
        {_Position, _Length} -> undefined
    end;
allowed_methods(_Path) ->
    undefined.

dispatch(<<"GET">>, <<"/health">>, Req) ->
    send_response(Req, true, health_response());
dispatch(<<"GET">>, <<"/books">>, Req) ->
    send_response(Req, true, list_response(Req));
dispatch(<<"POST">>, <<"/books">>, Req) ->
    send_response(Req, true, create_response(Req));
dispatch(<<"GET">>, <<"/books/", Id/binary>>, Req) ->
    send_response(Req, true, get_response(Id));
dispatch(<<"PUT">>, <<"/books/", Id/binary>>, Req) ->
    send_response(Req, true, update_response(Id, Req));
dispatch(<<"DELETE">>, <<"/books/", Id/binary>>, Req) ->
    send_response(Req, true, delete_response(Id));
dispatch(<<"HEAD">>, Path, Req) ->
    %% Identical to GET, except that no body is sent.
    send_response(Req, false, head_response(Path, Req));
dispatch(<<"OPTIONS">>, Path, Req) ->
    options_response(Path, Req);
dispatch(_Method, _Path, Req) ->
    send_json(Req, 404, #{}, #{<<"error">> => <<"not found">>}).

head_response(<<"/health">>, _Req) -> health_response();
head_response(<<"/books">>, Req) -> list_response(Req);
head_response(<<"/books/", Id/binary>>, _Req) -> get_response(Id);
head_response(_Path, _Req) -> {404, #{}, {json, #{<<"error">> => <<"not found">>}}}.

options_response(Path, Req) ->
    case allowed_methods(Path) of
        undefined ->
            send_json(Req, 404, #{}, #{<<"error">> => <<"not found">>});
        Allowed ->
            cowboy_req:reply(200, #{<<"allow">> => join_methods(Allowed)}, <<>>, Req)
    end.

%% --------------------------------------------------------------------
%% Endpoint implementations (return {Status, Headers, BodySpec})
%% --------------------------------------------------------------------

health_response() ->
    {200, #{}, {json, #{<<"status">> => <<"ok">>}}}.

list_response(Req) ->
    Result =
        case author_filter(Req) of
            undefined -> books_store:list();
            Filter -> books_store:list_by_author(Filter)
        end,
    case Result of
        {ok, Books} ->
            {200, #{}, {json, [books_store:to_map(Book) || Book <- Books]}};
        {error, Reason} ->
            internal_error(Reason)
    end.

create_response(Req) ->
    with_json_body(Req, fun(Props) ->
        case validate_book(Props) of
            {ok, BookProps} ->
                case books_store:create(BookProps) of
                    {ok, Book} ->
                        BookMap = books_store:to_map(Book),
                        Id = maps:get(<<"id">>, BookMap),
                        {201, #{<<"location">> => location(Id)}, {json, BookMap}};
                    {error, Reason} ->
                        internal_error(Reason)
                end;
            {error, Message} ->
                {400, #{}, {json, #{<<"error">> => Message}}}
        end
    end).

get_response(IdBin) ->
    with_id(IdBin, fun(Id) ->
        case books_store:get(Id) of
            {ok, Book} ->
                {200, #{}, {json, books_store:to_map(Book)}};
            {error, not_found} ->
                {404, #{}, {json, #{<<"error">> => <<"book not found">>}}};
            {error, Reason} ->
                internal_error(Reason)
        end
    end).

update_response(IdBin, Req) ->
    with_id(IdBin, fun(Id) ->
        with_json_body(Req, fun(Props) ->
            case validate_book(Props) of
                {ok, BookProps} ->
                    case books_store:update(Id, BookProps) of
                        {ok, Book} ->
                            {200, #{}, {json, books_store:to_map(Book)}};
                        {error, not_found} ->
                            {404, #{}, {json, #{<<"error">> => <<"book not found">>}}};
                        {error, Reason} ->
                            internal_error(Reason)
                    end;
                {error, Message} ->
                    {400, #{}, {json, #{<<"error">> => Message}}}
            end
        end)
    end).

delete_response(IdBin) ->
    with_id(IdBin, fun(Id) ->
        case books_store:delete(Id) of
            ok ->
                {204, #{}, none};
            {error, not_found} ->
                {404, #{}, {json, #{<<"error">> => <<"book not found">>}}};
            {error, Reason} ->
                internal_error(Reason)
        end
    end).

%% --------------------------------------------------------------------
%% Validation
%% --------------------------------------------------------------------

%% PUT is a full replacement: title and author remain required and
%% omitted optional fields are cleared.
validate_book(Props) when is_map(Props) ->
    case {text_field(<<"title">>, Props), text_field(<<"author">>, Props)} of
        {{ok, Title}, {ok, Author}} ->
            case year_field(Props) of
                {ok, Year} ->
                    case isbn_field(Props) of
                        {ok, Isbn} ->
                            {ok, #{title => Title, author => Author,
                                   year => Year, isbn => Isbn}};
                        Error -> Error
                    end;
                Error -> Error
            end;
        {{error, Message}, _} -> {error, Message};
        {_, {error, Message}} -> {error, Message}
    end.

%% Required, non-empty string field.
text_field(Key, Props) ->
    case maps:find(Key, Props) of
        error -> {error, required_message(Key)};
        {ok, undefined} -> {error, required_message(Key)};
        {ok, Value} when is_binary(Value) ->
            case string:trim(Value) of
                <<>> -> {error, empty_message(Key)};
                _Trimmed -> {ok, Value}
            end;
        {ok, _Value} -> {error, string_message(Key)}
    end.

%% Optional integer year; a string of digits is accepted and converted.
year_field(Props) ->
    case maps:find(<<"year">>, Props) of
        error -> {ok, undefined};
        {ok, undefined} -> {ok, undefined};
        {ok, Year} when is_integer(Year) -> {ok, Year};
        {ok, Year} when is_binary(Year) ->
            case parse_integer(Year) of
                {ok, Int} -> {ok, Int};
                error -> {error, integer_message(<<"year">>)}
            end;
        {ok, _Value} -> {error, integer_message(<<"year">>)}
    end.

%% Optional string ISBN; an integer is accepted and converted.
isbn_field(Props) ->
    case maps:find(<<"isbn">>, Props) of
        error -> {ok, undefined};
        {ok, undefined} -> {ok, undefined};
        {ok, Isbn} when is_binary(Isbn) ->
            case string:trim(Isbn) of
                <<>> -> {error, empty_message(<<"isbn">>)};
                _Trimmed -> {ok, Isbn}
            end;
        {ok, Isbn} when is_integer(Isbn) ->
            {ok, integer_to_binary(Isbn)};
        {ok, _Value} -> {error, string_message(<<"isbn">>)}
    end.

required_message(Key) -> <<Key/binary, " is required">>.
empty_message(Key) -> <<Key/binary, " must not be empty">>.
string_message(Key) -> <<Key/binary, " must be a string">>.
integer_message(Key) -> <<Key/binary, " must be an integer">>.

parse_integer(Bin) ->
    case string:to_integer(binary_to_list(Bin)) of
        {Int, ""} -> {ok, Int};
        _Other -> error
    end.

%% --------------------------------------------------------------------
%% Request helpers
%% --------------------------------------------------------------------

with_id(IdBin, Fun) ->
    case parse_id(IdBin) of
        {ok, Id} -> Fun(Id);
        error -> {400, #{}, {json, #{<<"error">> => <<"book id must be an integer">>}}}
    end.

parse_id(Bin) ->
    case parse_integer(Bin) of
        {ok, Id} -> {ok, Id};
        error -> error
    end.

with_json_body(Req, Fun) ->
    case read_json_body(Req) of
        {ok, Props} -> Fun(Props);
        {error, Message} -> {400, #{}, {json, #{<<"error">> => Message}}}
    end.

read_json_body(Req) ->
    case read_raw_body(Req) of
        {ok, Body} -> decode_json(Body);
        {error, Message} -> {error, Message}
    end.

%% cowboy_req:read_body/1 returns {ok, Body, Req} once the body is
%% complete, or {more, Window, Req} on a read timeout; the windows must
%% be accumulated until completion.
read_raw_body(Req) ->
    case cowboy_req:read_body(Req) of
        {ok, Body, _Req1} -> {ok, Body};
        {more, Body, Req1} -> read_raw_body_more(Req1, Body)
    end.

read_raw_body_more(Req, Acc) ->
    case cowboy_req:read_body(Req) of
        {ok, Body, _Req1} -> {ok, <<Acc/binary, Body/binary>>};
        {more, Body, Req1} -> read_raw_body_more(Req1, <<Acc/binary, Body/binary>>)
    end.

decode_json(Body) ->
    try jsx:decode(Body, [return_maps]) of
        Props when is_map(Props) -> {ok, Props};
        _Other -> {error, <<"request body must be a JSON object">>}
    catch
        _Class:_Reason -> {error, <<"request body contains invalid JSON">>}
    end.

author_filter(Req) ->
    Qs = cowboy_req:parse_qs(Req),
    case lists:keyfind(<<"author">>, 1, Qs) of
        {_, Filter} when is_binary(Filter), Filter =/= <<>> -> Filter;
        _Other -> undefined
    end.

location(Id) ->
    iolist_to_binary([<<"/books/">>, integer_to_binary(Id)]).

join_methods(Methods) ->
    iolist_to_binary(string:join([binary_to_list(Method) || Method <- Methods], ", ")).

internal_error(_Reason) ->
    {500, #{}, {json, #{<<"error">> => <<"internal server error">>}}}.

%% --------------------------------------------------------------------
%% Response sending
%% --------------------------------------------------------------------

send_response(Req, SendBody, {Status, Headers, BodySpec}) ->
    AllHeaders =
        case BodySpec of
            {json, _Term} -> maps:merge(#{<<"content-type">> => ?JSON_TYPE}, Headers);
            none -> Headers
        end,
    Body =
        case {SendBody, BodySpec} of
            {true, {json, Term}} -> jsx:encode(Term);
            _Other -> <<>>
        end,
    cowboy_req:reply(Status, AllHeaders, Body, Req).

send_json(Req, Status, Headers, Term) ->
    send_response(Req, true, {Status, Headers, {json, Term}}).