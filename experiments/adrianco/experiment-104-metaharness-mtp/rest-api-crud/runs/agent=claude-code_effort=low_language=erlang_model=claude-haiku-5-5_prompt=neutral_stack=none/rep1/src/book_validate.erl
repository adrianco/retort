%% Input validation for book create/update payloads.
-module(book_validate).

-export([book/1]).

%% Takes the decoded JSON body. Returns normalised attributes or a list of
%% human-readable error messages.
-spec book(term()) -> {ok, map()} | {error, [binary()]}.
book(Body) when is_map(Body) ->
    Title = required_string(<<"title">>, Body),
    Author = required_string(<<"author">>, Body),
    Year = optional_year(Body),
    Isbn = optional_string(<<"isbn">>, Body),
    case [E || {error, E} <- [Title, Author, Year, Isbn]] of
        [] ->
            {ok, #{title => value(Title), author => value(Author),
                   year => value(Year), isbn => value(Isbn)}};
        Errors ->
            {error, Errors}
    end;
book(_) ->
    {error, [<<"request body must be a JSON object">>]}.

value({ok, V}) -> V;
value(null) -> null.

required_string(Key, Body) ->
    case maps:get(Key, Body, undefined) of
        undefined -> {error, <<Key/binary, " is required">>};
        V when is_binary(V) ->
            case string:trim(V) of
                <<>> -> {error, <<Key/binary, " must not be empty">>};
                Trimmed -> {ok, Trimmed}
            end;
        _ -> {error, <<Key/binary, " must be a string">>}
    end.

optional_string(Key, Body) ->
    case maps:get(Key, Body, null) of
        null -> null;
        V when is_binary(V) -> {ok, V};
        _ -> {error, <<Key/binary, " must be a string or null">>}
    end.

optional_year(Body) ->
    case maps:get(<<"year">>, Body, null) of
        null -> null;
        V when is_integer(V), V >= 0, V =< 9999 -> {ok, V};
        _ -> {error, <<"year must be an integer between 0 and 9999">>}
    end.
