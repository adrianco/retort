%% Minimal HTTP/1.1 transport built on gen_tcp and OTP's http_bin packet mode.
%% One process per connection; every response closes the connection.
-module(books_http).
-behaviour(gen_server).

-export([start_link/1, port/0]).
-export([init/1, handle_call/3, handle_cast/2, handle_info/2]).

-define(MAX_BODY, 1048576).
-define(TIMEOUT, 5000).

%% Port 0 asks the OS for a free port; use port/0 to discover it.
start_link(Port) ->
    gen_server:start_link({local, ?MODULE}, ?MODULE, Port, []).

port() ->
    gen_server:call(?MODULE, port).

init(Port) ->
    {ok, Listen} = gen_tcp:listen(Port, [binary, {packet, http_bin}, {active, false},
                                          {reuseaddr, true}, {ip, {127, 0, 0, 1}}]),
    _ = spawn_link(fun() -> accept_loop(Listen) end),
    {ok, Listen}.

handle_call(port, _From, Listen) ->
    {ok, Port} = inet:port(Listen),
    {reply, Port, Listen};
handle_call(_Unknown, _From, Listen) ->
    {reply, {error, unknown_call}, Listen}.

handle_cast(_Msg, Listen) ->
    {noreply, Listen}.

handle_info(_Msg, Listen) ->
    {noreply, Listen}.

%% Internal

accept_loop(Listen) ->
    case gen_tcp:accept(Listen) of
        {ok, Sock} ->
            Pid = spawn(fun() ->
                receive go -> serve(Sock) end
            end),
            ok = gen_tcp:controlling_process(Sock, Pid),
            Pid ! go,
            accept_loop(Listen);
        {error, closed} ->
            ok;
        {error, _} ->
            timer:sleep(100),
            accept_loop(Listen)
    end.

serve(Sock) ->
    Result = case read_request(Sock) of
        {ok, Method, Segments, Query, Body} ->
            try books_api:handle(Method, Segments, Query, Body)
            catch Class:Reason:Stack ->
                logger:error("request failed: ~p:~p ~p", [Class, Reason, Stack]),
                {500, #{error => <<"internal server error">>}}
            end;
        {error, closed} ->
            none;
        {error, Status} ->
            {Status, #{error => list_to_binary(string:lowercase(reason(Status)))}}
    end,
    case Result of
        none -> ok;
        {Code, Payload} -> send(Sock, Code, Payload)
    end,
    gen_tcp:close(Sock).

read_request(Sock) ->
    case gen_tcp:recv(Sock, 0, ?TIMEOUT) of
        {ok, {http_request, Method, {abs_path, Target}, _Version}} ->
            case read_headers(Sock, #{}) of
                {ok, Headers} -> read_body(Sock, method_name(Method), Target, Headers);
                {error, _} = Err -> Err
            end;
        {ok, _} ->
            {error, 400};
        {error, _} ->
            {error, closed}
    end.

read_headers(Sock, Acc) ->
    case gen_tcp:recv(Sock, 0, ?TIMEOUT) of
        {ok, {http_header, _, Name, _, Value}} ->
            read_headers(Sock, Acc#{header_name(Name) => Value});
        {ok, http_eoh} ->
            {ok, Acc};
        _ ->
            {error, 400}
    end.

read_body(Sock, Method, Target, Headers) ->
    case content_length(Headers) of
        {ok, Len} when Len > ?MAX_BODY ->
            {error, 413};
        {ok, Len} ->
            ok = inet:setopts(Sock, [{packet, raw}]),
            case read_exact(Sock, Len) of
                {ok, Body} -> parse_target(Method, Target, Body);
                {error, _} -> {error, 400}
            end;
        error ->
            {error, 400}
    end.

read_exact(_Sock, 0) -> {ok, <<>>};
read_exact(Sock, Len) -> gen_tcp:recv(Sock, Len, ?TIMEOUT).

content_length(Headers) ->
    try binary_to_integer(maps:get(<<"content-length">>, Headers, <<"0">>)) of
        Len when Len >= 0 -> {ok, Len};
        _ -> error
    catch error:badarg -> error
    end.

parse_target(Method, Target, Body) ->
    {PathBin, QueryBin} = case binary:split(Target, <<"?">>) of
        [P] -> {P, <<>>};
        [P, Q] -> {P, Q}
    end,
    Segments = binary:split(PathBin, <<"/">>, [global, trim_all]),
    {ok, Method, Segments, parse_query(QueryBin), Body}.

parse_query(<<>>) ->
    #{};
parse_query(Query) ->
    try uri_string:dissect_query(Query) of
        Pairs when is_list(Pairs) ->
            maps:from_list([{K, V} || {K, V} <- Pairs, is_binary(K), is_binary(V)]);
        _ ->
            #{}
    catch
        error:_ -> #{}
    end.

method_name(M) when is_atom(M) -> atom_to_binary(M, latin1);
method_name(M) when is_binary(M) -> M.

header_name(N) when is_atom(N) -> header_name(atom_to_binary(N, latin1));
header_name(N) when is_binary(N) -> unicode:characters_to_binary(string:lowercase(N)).

send(Sock, Status, Payload) ->
    Body = case Payload of
        undefined -> <<>>;
        _ -> iolist_to_binary(json:encode(books_api:to_json(Payload)))
    end,
    Head = ["HTTP/1.1 ", integer_to_list(Status), " ", reason(Status), "\r\n",
            "Content-Type: application/json\r\n",
            "Content-Length: ", integer_to_list(byte_size(Body)), "\r\n",
            "Connection: close\r\n\r\n"],
    gen_tcp:send(Sock, [Head, Body]).

reason(200) -> "OK";
reason(201) -> "Created";
reason(204) -> "No Content";
reason(400) -> "Bad Request";
reason(404) -> "Not Found";
reason(405) -> "Method Not Allowed";
reason(413) -> "Payload Too Large";
reason(422) -> "Unprocessable Entity";
reason(500) -> "Internal Server Error".
