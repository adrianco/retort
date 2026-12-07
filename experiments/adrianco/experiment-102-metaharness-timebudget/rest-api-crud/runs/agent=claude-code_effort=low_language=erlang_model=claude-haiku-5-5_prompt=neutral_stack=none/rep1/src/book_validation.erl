%%% @doc Input validation for book payloads. Title and author are required;
%%% year and isbn are optional. Returns normalised attributes or a list of
%%% human-readable error messages.
-module(book_validation).

-export([validate/1]).

-define(MAX_TEXT_LENGTH, 255).

-type attrs() :: #{title := binary(), author := binary(),
                    year := integer() | undefined, isbn := binary() | undefined}.

-spec validate(term()) -> {ok, attrs()} | {error, [binary()]}.
validate(Input) when is_map(Input) ->
    Results = {text(<<"title">>, Input), text(<<"author">>, Input),
               year(Input), isbn(Input)},
    case Results of
        {{ok, T}, {ok, A}, {ok, Y}, {ok, I}} ->
            {ok, #{title => T, author => A, year => Y, isbn => I}};
        _ ->
            {error, [Msg || {error, Msg} <- tuple_to_list(Results)]}
    end;
validate(_) ->
    {error, [<<"request body must be a JSON object">>]}.

%%% Field checks

text(Field, Input) ->
    case maps:get(Field, Input, null) of
        null ->
            {error, <<Field/binary, " is required">>};
        V when is_binary(V) ->
            case string:trim(V) of
                <<>> -> {error, <<Field/binary, " is required">>};
                T when byte_size(T) > ?MAX_TEXT_LENGTH ->
                    {error, <<Field/binary, " must be at most 255 characters">>};
                T -> {ok, T}
            end;
        _ ->
            {error, <<Field/binary, " must be a string">>}
    end.

year(Input) ->
    case maps:get(<<"year">>, Input, null) of
        null -> {ok, undefined};
        Y when is_integer(Y), Y >= 0, Y =< 9999 -> {ok, Y};
        _ -> {error, <<"year must be an integer between 0 and 9999">>}
    end.

isbn(Input) ->
    case maps:get(<<"isbn">>, Input, null) of
        null -> {ok, undefined};
        V when is_binary(V) ->
            Digits = binary:replace(string:trim(V), [<<"-">>, <<" ">>], <<>>, [global]),
            case valid_isbn(Digits) of
                true -> {ok, Digits};
                false -> {error, <<"isbn must be a valid ISBN-10 or ISBN-13">>}
            end;
        _ ->
            {error, <<"isbn must be a string">>}
    end.

valid_isbn(<<>>) -> false;
valid_isbn(B) when byte_size(B) =:= 10 ->
    <<Body:9/binary, Last>> = B,
    all_digits(Body) andalso (Last =:= $X orelse Last =:= $x orelse is_digit(Last));
valid_isbn(B) when byte_size(B) =:= 13 -> all_digits(B);
valid_isbn(_) -> false.

all_digits(B) -> lists:all(fun is_digit/1, binary_to_list(B)).

is_digit(C) -> C >= $0 andalso C =< $9.
