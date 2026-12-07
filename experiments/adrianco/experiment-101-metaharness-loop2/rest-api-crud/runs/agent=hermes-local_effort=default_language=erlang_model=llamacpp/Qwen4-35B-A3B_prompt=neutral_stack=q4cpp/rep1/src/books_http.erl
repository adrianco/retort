-module(books_http).

-export([
    json_reply/3,
    json_reply/4,
    error_reply/3,
    method_not_allowed/2,
    read_body/1,
    parse_id/1
]).

%% Shared HTTP plumbing for the book API handlers.

-define(MAX_BODY_SIZE, 1048576). %% 1 MiB is plenty for book JSON payloads.

%% -- responses --------------------------------------------------------------

json_reply(Req, Status, Body) ->
    json_reply(Req, Status, #{}, Body).

json_reply(Req, Status, ExtraHeaders, Body) ->
    Headers = maps:merge(
        #{<<"content-type">> => <<"application/json; charset=utf-8">>},
        ExtraHeaders
    ),
    cowboy_req:reply(Status, Headers, Body, Req).

%% @doc Replies with a JSON error object: {"error": "<message>"}.
error_reply(Req, Status, Message) when is_binary(Message) ->
    Body = books_json:encode(#{<<"error">> => Message}),
    json_reply(Req, Status, Body).

%% @doc 405 with a proper Allow header (comma-joined, per RFC 9110).
method_not_allowed(Req, AllowedMethods) ->
    Allow = iolist_to_binary(
        string:join([binary_to_list(M) || M <- AllowedMethods], ", ")
    ),
    cowboy_req:reply(405, #{<<"allow">> => Allow}, <<>>, Req).

%% -- request body -----------------------------------------------------------

%% @doc Reads the complete request body, looping over partial reads.
%% Returns {ok, Body, Req1} | {error, too_large, Req1}.
read_body(Req) ->
    read_body(Req, <<>>).

read_body(Req, Acc) ->
    case byte_size(Acc) > ?MAX_BODY_SIZE of
        true ->
            {error, too_large, Req};
        false ->
            case cowboy_req:read_body(Req) of
                {ok, Bin, Req1} ->
                    {ok, <<Acc/binary, Bin/binary>>, Req1};
                {more, Bin, Req1} ->
                    read_body(Req1, <<Acc/binary, Bin/binary>>)
            end
    end.

%% -- path ids ---------------------------------------------------------------

%% @doc Parses a :id path binding into a positive-context integer.
%% Returns {ok, Id} | error (anything non-numeric is treated as "not found").
parse_id(Bin) when is_binary(Bin) ->
    try {ok, binary_to_integer(Bin)} of
        Id -> Id
    catch
        error:_ -> error
    end;
parse_id(_NotBinary) ->
    error.