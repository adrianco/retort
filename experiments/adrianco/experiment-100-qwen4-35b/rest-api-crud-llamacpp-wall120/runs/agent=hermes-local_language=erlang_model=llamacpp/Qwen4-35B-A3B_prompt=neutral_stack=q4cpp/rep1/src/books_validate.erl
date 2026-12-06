-module(books_validate).

%% Input validation and normalisation for book payloads.
%%
%% All functions accept a map with binary keys (as produced by
%% jsx:decode/2 with the `return_maps' option) and return either
%% {ok, Fields} with atom-keyed normalised fields, or
%% {error, Message} with a human readable binary message.

-export([validate/1]).

-type fields() :: #{
    title := binary(),
    author := binary(),
    year := integer() | undefined,
    isbn := binary() | undefined
}.

-export_type([fields/0]).

-spec validate(map() | term()) -> {ok, fields()} | {error, binary()}.
validate(Params) when is_map(Params) ->
    case string_field(Params, <<"title">>, <<"title is required">>, <<"title must be a string">>) of
        {error, _} = Error ->
            Error;
        {ok, Title} ->
            case string_field(Params, <<"author">>, <<"author is required">>, <<"author must be a string">>) of
                {error, _} = Error ->
                    Error;
                {ok, Author} ->
                    case year_field(Params) of
                        {error, _} = Error ->
                            Error;
                        {ok, Year} ->
                            case isbn_field(Params) of
                                {error, _} = Error ->
                                    Error;
                                {ok, Isbn} ->
                                    {ok, #{
                                        title => Title,
                                        author => Author,
                                        year => Year,
                                        isbn => Isbn
                                    }}
                            end
                    end
            end
    end;
validate(_Other) ->
    {error, <<"request body must be a JSON object">>}.

%% -- Field helpers -------------------------------------------------------------------------------------------------

%% A required string field: must be present, not null, and a non-empty
%% (after trimming) binary. The trimmed value is returned.
string_field(Params, Key, RequiredMsg, TypeMsg) ->
    case maps:find(Key, Params) of
        error ->
            {error, RequiredMsg};
        {ok, null} ->
            {error, RequiredMsg};
        {ok, Value} when is_binary(Value) ->
            case trim(Value) of
                <<>> ->
                    {error, RequiredMsg};
                Trimmed ->
                    {ok, Trimmed}
            end;
        {ok, _Other} ->
            {error, TypeMsg}
    end.

%% Trim ASCII whitespace from both ends of a binary. Implemented via
%% string:trim/1 on the byte list so that UTF-8 multi-byte sequences
%% (bytes >= 16#80) are never touched.
trim(Bin) when is_binary(Bin) ->
    list_to_binary(string:trim(binary_to_list(Bin))).

%% An optional integer year. Accepts a JSON number, or a string that
%% contains only an integer (optionally surrounded by whitespace).
%% Missing or null means "no year".
year_field(Params) ->
    case maps:find(<<"year">>, Params) of
        error ->
            {ok, undefined};
        {ok, null} ->
            {ok, undefined};
        {ok, Year} when is_integer(Year) ->
            {ok, Year};
        {ok, Year} when is_binary(Year) ->
            case trim(Year) of
                <<>> ->
                    {ok, undefined};
                Trimmed ->
                    case parse_integer(Trimmed) of
                        {ok, Int} ->
                            {ok, Int};
                        error ->
                            {error, <<"year must be an integer">>}
                    end
            end;
        {ok, _Other} ->
            {error, <<"year must be an integer">>}
    end.

%% An optional ISBN string. Missing, null, or empty (after trimming)
%% means "no ISBN". The trimmed value is returned.
isbn_field(Params) ->
    case maps:find(<<"isbn">>, Params) of
        error ->
            {ok, undefined};
        {ok, null} ->
            {ok, undefined};
        {ok, Value} when is_binary(Value) ->
            case trim(Value) of
                <<>> ->
                    {ok, undefined};
                Trimmed ->
                    {ok, Trimmed}
            end;
        {ok, _Other} ->
            {error, <<"isbn must be a string">>}
    end.

parse_integer(Bin) when is_binary(Bin) ->
    Str = string:trim(binary_to_list(Bin)),
    case string:to_integer(Str) of
        {Int, Rest} when is_integer(Int) ->
            case string:trim(Rest) of
                "" ->
                    {ok, Int};
                _ ->
                    error
            end;
        _ ->
            error
    end.