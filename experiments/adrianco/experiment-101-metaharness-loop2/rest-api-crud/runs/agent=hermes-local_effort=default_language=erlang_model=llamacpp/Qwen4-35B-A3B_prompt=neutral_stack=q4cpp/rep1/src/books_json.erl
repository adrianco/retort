-module(books_json).

-export([
    encode/1,
    decode/1,
    book_to_json/1,
    validate_create/1,
    validate_update/1
]).

%% Pure JSON encode/decode/validation helpers. Everything here is free of
%% HTTP and storage concerns so it can be unit-tested in isolation.

%% -- encoding / decoding ----------------------------------------------------

%% @doc Encodes any JSON-able term to a binary using the OTP built-in json
%% module (no external JSON dependency needed on OTP >= 27).
-spec encode(term()) -> binary().
encode(Term) ->
    iolist_to_binary(json:encode(Term)).

%% @doc Decodes a request body. Returns {ok, Map} with binary keys, or
%% {error, Message}. Anything that is not a JSON object (invalid syntax,
%% arrays, scalars, empty bodies) is rejected.
-spec decode(binary()) -> {ok, map()} | {error, binary()}.
decode(Bin) when is_binary(Bin) ->
    try json:decode(Bin) of
        Map when is_map(Map) -> {ok, Map};
        _Other -> {error, <<"request body must be a JSON object">>}
    catch
        _Class:_Reason -> {error, <<"invalid JSON">>}
    end;
decode(_NotBinary) ->
    {error, <<"invalid JSON">>}.

%% @doc Converts a store book map (atom keys, `undefined' for missing
%% optional fields) into its JSON representation (binary keys, null).
-spec book_to_json(map()) -> map().
book_to_json(Book) ->
    #{
        <<"id">> => maps:get(id, Book),
        <<"title">> => maps:get(title, Book),
        <<"author">> => maps:get(author, Book),
        <<"year">> => json_value(maps:get(year, Book, undefined)),
        <<"isbn">> => json_value(maps:get(isbn, Book, undefined))
    }.

json_value(undefined) -> null;
json_value(V) -> V.

%% -- validation: POST /books ------------------------------------------------

%% @doc Validates and normalizes a create payload.
%% Returns {ok, #{title => binary(), author => binary(),
%%                year => integer() | undefined, isbn => binary() | undefined}}
%% | {error, Message}.
-spec validate_create(map() | term()) -> {ok, map()} | {error, binary()}.
validate_create(Map) when is_map(Map) ->
    case required_binary(Map, <<"title">>) of
        {ok, Title} ->
            case required_binary(Map, <<"author">>) of
                {ok, Author} ->
                    case optional_year(Map) of
                        {ok, Year} ->
                            case optional_isbn(Map) of
                                {ok, Isbn} ->
                                    {ok, #{
                                        title => Title,
                                        author => Author,
                                        year => Year,
                                        isbn => Isbn
                                    }};
                                Error ->
                                    Error
                            end;
                        Error ->
                            Error
                    end;
                Error ->
                    Error
            end;
        Error ->
            Error
    end;
validate_create(_NotAMap) ->
    {error, <<"request body must be a JSON object">>}.

%% -- validation: PUT /books/{id} --------------------------------------------

%% @doc Validates a (partial) update payload. Returns {ok, Fields} where
%% Fields contains only the keys that were actually provided, normalized to
%% atom keys. An empty object is a valid no-op update.
-spec validate_update(map() | term()) -> {ok, map()} | {error, binary()}.
validate_update(Map) when is_map(Map) ->
    case optional_binary_update(Map, <<"title">>, title) of
        {ok, TitleFields} ->
            case optional_binary_update(Map, <<"author">>, author) of
                {ok, AuthorFields} ->
                    case optional_year_update(Map) of
                        {ok, YearFields} ->
                            case optional_isbn_update(Map) of
                                {ok, IsbnFields} ->
                                    {ok, maps:merge(
                                        maps:merge(maps:merge(TitleFields, AuthorFields), YearFields),
                                        IsbnFields
                                    )};
                                Error ->
                                    Error
                            end;
                        Error ->
                            Error
                    end;
                Error ->
                    Error
            end;
        Error ->
            Error
    end;
validate_update(_NotAMap) ->
    {error, <<"request body must be a JSON object">>}.

%% -- validation helpers -----------------------------------------------------

required_binary(Map, Key) ->
    case maps:find(Key, Map) of
        error -> {error, field_required(Key)};
        {ok, null} -> {error, field_required(Key)};
        {ok, V} when is_binary(V) ->
            case trim(V) of
                <<>> -> {error, field_required(Key)};
                Trimmed -> {ok, Trimmed}
            end;
        {ok, _V} -> {error, field_must_be_string(Key)}
    end.

optional_binary_update(Map, JsonKey, AtomKey) ->
    case maps:find(JsonKey, Map) of
        error -> {ok, #{}};
        {ok, null} -> {error, field_must_be_string(JsonKey)};
        {ok, V} when is_binary(V) ->
            case trim(V) of
                <<>> -> {error, field_required(JsonKey)};
                Trimmed -> {ok, #{AtomKey => Trimmed}}
            end;
        {ok, _V} -> {error, field_must_be_string(JsonKey)}
    end.

optional_year(Map) ->
    case maps:find(<<"year">>, Map) of
        error -> {ok, undefined};
        {ok, null} -> {ok, undefined};
        {ok, V} -> year_value(V)
    end.

optional_year_update(Map) ->
    case maps:find(<<"year">>, Map) of
        error -> {ok, #{}};
        {ok, null} -> {ok, #{year => undefined}};
        {ok, V} ->
            case year_value(V) of
                {ok, Year} -> {ok, #{year => Year}};
                Error -> Error
            end
    end.

year_value(V) when is_integer(V), V >= 0, V =< 9999 -> {ok, V};
year_value(V) when is_binary(V) ->
    case trim(V) of
        <<>> -> {ok, undefined};
        T ->
            try binary_to_integer(T) of
                I when I >= 0, I =< 9999 -> {ok, I};
                _OutOf -> {error, <<"year must be an integer">>}
            catch
                error:_ -> {error, <<"year must be an integer">>}
            end
    end;
year_value(_V) -> {error, <<"year must be an integer">>}.

optional_isbn(Map) ->
    case maps:find(<<"isbn">>, Map) of
        error -> {ok, undefined};
        {ok, null} -> {ok, undefined};
        {ok, V} when is_binary(V) -> isbn_binary(V);
        {ok, _V} -> {error, <<"isbn must be a string">>}
    end.

optional_isbn_update(Map) ->
    case maps:find(<<"isbn">>, Map) of
        error -> {ok, #{}};
        {ok, null} -> {ok, #{isbn => undefined}};
        {ok, V} when is_binary(V) ->
            case isbn_binary(V) of
                {ok, undefined} -> {ok, #{isbn => undefined}};
                {ok, Isbn} -> {ok, #{isbn => Isbn}};
                Error -> Error
            end;
        {ok, _V} -> {error, <<"isbn must be a string">>}
    end.

isbn_binary(V) ->
    case trim(V) of
        <<>> -> {ok, undefined};
        T -> {ok, T}
    end.

field_required(Key) -> <<Key/binary, " is required">>.
field_must_be_string(Key) -> <<Key/binary, " must be a string">>.

%% binary:trim/1 does not exist in Erlang; string:trim/1 on a byte list only
%% strips ASCII whitespace and is UTF-8 safe.
trim(B) ->
    list_to_binary(string:trim(binary_to_list(B))).