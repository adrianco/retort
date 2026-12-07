%% @doc Pure book-domain logic: request validation and JSON mapping.
%% Kept free of HTTP and storage concerns so it can be unit-tested directly.
-module(books_model).

-export([
    validate_book/1,
    to_json/1,
    parse_id/1,
    trim/1
]).

-include("books.hrl").

-type book_params() :: #{
    title := binary(),
    author := binary(),
    year := integer() | undefined,
    isbn := binary() | undefined
}.

%% @doc Validate a decoded JSON request body (must be a JSON object).
%% Returns {ok, Params} with atom keys, or {error, Message} where Message is a
%% binary suitable for a JSON error response.
-spec validate_book(term()) -> {ok, book_params()} | {error, binary()}.
validate_book(Term) when is_map(Term) ->
    try
        {ok, do_validate(Term)}
    catch
        throw:{invalid, Msg} -> {error, Msg}
    end;
validate_book(_) ->
    {error, <<"request body must be a JSON object">>}.

do_validate(Term) ->
    Title = req_string(Term, <<"title">>, <<"title is required and must be a non-empty string">>),
    Author = req_string(Term, <<"author">>, <<"author is required and must be a non-empty string">>),
    Year = opt_integer(Term, <<"year">>),
    Isbn = opt_string(Term, <<"isbn">>, <<"isbn must be a string">>),
    #{title => Title, author => Author, year => Year, isbn => Isbn}.

%% @doc Render a book record as a map with binary keys, ready for json:encode/1.
%% Absent optional fields are encoded as JSON null.
-spec to_json(#book{}) -> map().
to_json(#book{id = Id, title = Title, author = Author, year = Year, isbn = Isbn}) ->
    #{
        <<"id">> => Id,
        <<"title">> => Title,
        <<"author">> => Author,
        <<"year">> => null_or(Year),
        <<"isbn">> => null_or(Isbn)
    }.

%% @doc Parse a path-segment book id. Returns {ok, Id} or error.
-spec parse_id(binary()) -> {ok, integer()} | error.
parse_id(B) when is_binary(B) ->
    case is_digits(B) of
        true -> {ok, binary_to_integer(B)};
        false -> error
    end;
parse_id(_) ->
    error.

%% @doc Trim ASCII whitespace from a binary (UTF-8 safe).
-spec trim(binary()) -> binary().
trim(B) when is_binary(B) ->
    list_to_binary(string:trim(binary_to_list(B))).

%% ------------------------------------------------------------------
%% Internal
%% ------------------------------------------------------------------

req_string(Term, Key, Msg) ->
    case maps:find(Key, Term) of
        error -> throw({invalid, Msg});
        {ok, null} -> throw({invalid, Msg});
        {ok, V} when is_binary(V) ->
            case trim(V) of
                <<>> -> throw({invalid, Msg});
                Trimmed -> Trimmed
            end;
        {ok, _} -> throw({invalid, Msg})
    end.

opt_integer(Term, Key) ->
    case maps:find(Key, Term) of
        error -> undefined;
        {ok, null} -> undefined;
        {ok, V} when is_integer(V) -> V;
        {ok, V} when is_binary(V) ->
            case is_digits(V) of
                true -> binary_to_integer(V);
                false -> throw({invalid, <<"year must be an integer">>})
            end;
        {ok, _} -> throw({invalid, <<"year must be an integer">>})
    end.

opt_string(Term, Key, Msg) ->
    case maps:find(Key, Term) of
        error -> undefined;
        {ok, null} -> undefined;
        {ok, V} when is_binary(V) -> V;
        {ok, _} -> throw({invalid, Msg})
    end.

null_or(undefined) -> null;
null_or(V) -> V.

is_digits(B) when is_binary(B), byte_size(B) > 0 ->
    lists:all(fun(C) -> C >= $0 andalso C =< $9 end, binary_to_list(B));
is_digits(_) ->
    false.