%% Input validation for book payloads.
%% title and author are required non-empty strings.
%% year is an optional integer in 0..9999; isbn is an optional string.
%% Missing or null optional fields are normalised to null.
-module(books_validate).

-export([validate/1]).

-spec validate(term()) -> {ok, map()} | {error, [map()]}.
validate(Input) when is_map(Input) ->
    Fields = [
        {title, fun required_string/2},
        {author, fun required_string/2},
        {year, fun optional_year/2},
        {isbn, fun optional_string/2}
    ],
    {Attrs, Errors} = lists:foldl(
        fun({Field, Check}, {AccAttrs, AccErrs}) ->
            case Check(atom_to_binary(Field, utf8), Input) of
                {ok, Value} -> {AccAttrs#{Field => Value}, AccErrs};
                {error, Msg} -> {AccAttrs, [#{field => Field, message => Msg} | AccErrs]}
            end
        end,
        {#{}, []},
        Fields),
    case Errors of
        [] -> {ok, Attrs};
        _ -> {error, lists:reverse(Errors)}
    end;
validate(_) ->
    {error, [#{field => body, message => <<"must be a JSON object">>}]}.

required_string(Key, Input) ->
    case maps:find(Key, Input) of
        {ok, V} when is_binary(V) ->
            case trim(V) of
                <<>> -> {error, <<"must not be empty">>};
                T -> {ok, T}
            end;
        {ok, null} -> {error, <<"is required">>};
        {ok, _} -> {error, <<"must be a string">>};
        error -> {error, <<"is required">>}
    end.

optional_string(Key, Input) ->
    case maps:get(Key, Input, null) of
        null -> {ok, null};
        V when is_binary(V) ->
            case trim(V) of
                <<>> -> {ok, null};
                T -> {ok, T}
            end;
        _ -> {error, <<"must be a string">>}
    end.

optional_year(Key, Input) ->
    case maps:get(Key, Input, null) of
        null -> {ok, null};
        V when is_integer(V), V >= 0, V =< 9999 -> {ok, V};
        _ -> {error, <<"must be an integer between 0 and 9999">>}
    end.

trim(V) ->
    unicode:characters_to_binary(string:trim(V)).
