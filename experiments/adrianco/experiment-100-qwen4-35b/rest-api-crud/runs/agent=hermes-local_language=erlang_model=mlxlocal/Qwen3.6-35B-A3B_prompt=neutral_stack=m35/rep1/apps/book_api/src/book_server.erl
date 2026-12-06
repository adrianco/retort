%%%-------------------------------------------------------------------
%% @doc Simple HTTP server for the Book API
%% @end
%%%-------------------------------------------------------------------
-module(book_server).

-behaviour(gen_server).

-export([start_link/1]).
-export([init/1]).
-export([handle_call/3]).
-export([handle_cast/2]).
-export([handle_info/2]).
-export([terminate/2]).
-export([code_change/3]).

%% -------------------------------------------------------------------
%% API
%% -------------------------------------------------------------------

start_link(Port) ->
    gen_server:start_link({local, ?MODULE}, ?MODULE, [Port], []).

%% -------------------------------------------------------------------
%% gen_server callbacks
%% -------------------------------------------------------------------

init([Port]) ->
    %% Start the TCP listener
    {ok, LSock} = gen_tcp:listen(Port, [
        binary,
        {active, false},
        {reuseaddr, true},
        {backlog, 128}
    ]),
    %% Start accepting connections in a separate process
    spawn(fun() -> accept_connections(LSock) end),
    {ok, #{listener => LSock}}.

accept_connections(LSock) ->
    case gen_tcp:accept(LSock) of
        {ok, Sock} ->
            %% Set the client socket to active once mode
            inet:setopts(Sock, [{active, once}]),
            %% Spawn a process to handle this connection
            spawn(fun() -> handle_client(Sock) end),
            %% Continue accepting more connections
            accept_connections(LSock);
        {error, closed} ->
            ok
    end.

handle_client(Sock) ->
    case gen_tcp:recv(Sock, 4096, 5000) of
        {ok, Data} ->
            case parse_request(Data) of
                {ok, Request} ->
                    Response = handle_request(Request),
                    send_response(Sock, Response);
                {error, _Reason} ->
                    send_response(Sock, {400, [], jsx:encode(#{error => invalid_request})})
            end;
        {error, timeout} ->
            ok;
        {error, _Reason} ->
            ok
    end,
    gen_tcp:close(Sock),
    ok.

handle_call(_Request, _From, State) ->
    {reply, ok, State}.

handle_cast(_Msg, State) ->
    {noreply, State}.

handle_info(_Info, State) ->
    {noreply, State}.

terminate(_Reason, #{listener := LSock}) ->
    gen_tcp:close(LSock),
    ok.

code_change(_OldVsn, State, _Extra) ->
    {ok, State}.

parse_request(Data) ->
    case binary:split(Data, <<"\r\n\r\n">>, [global]) of
        [HeaderPart, Body] ->
            parse_header(HeaderPart, Body);
        _ ->
            %% Try with just \n
            case binary:split(Data, <<"\n\n">>, [global]) of
                [HeaderPart, Body] ->
                    parse_header(HeaderPart, Body);
                _ ->
                    {error, invalid_request}
            end
    end.

parse_header(HeaderPart, Body) ->
    Lines = binary:split(HeaderPart, <<"\r\n">>, [global]),
    Lines2 = binary:split(HeaderPart, <<"\n">>, [global]),
    MethodLine = case Lines of
        [First | _] when is_binary(First) -> First;
        _ -> lists:last(Lines2)
    end,
    [MethodBin, PathBin, _HttpVersion] = binary:split(MethodLine, <<" ">>, [global]),
    Method = binary_to_atom(MethodBin, utf8),
    Path = unicode:characters_to_list(PathBin, utf8),
    {ok, #{method => Method, path => Path, body => Body}}.

handle_request(#{method := 'GET', path := "/health"}) ->
    {200, [{"content-type", "application/json"}], jsx:encode(#{status => healthy})};

handle_request(#{method := 'GET', path := "/books"}) ->
    handle_list_books();

handle_request(#{method := 'GET', path := Path}) ->
    handle_get_book(Path);

handle_request(#{method := 'PUT', path := Path}) ->
    handle_update_book(Path);

handle_request(#{method := 'DELETE', path := Path}) ->
    handle_delete_book(Path);

handle_request(#{method := 'POST', path := "/books"}) ->
    handle_create_book();

handle_request(_) ->
    {404, [], jsx:encode(#{error => not_found})}.

%% -------------------------------------------------------------------
%% GET /books
%% -------------------------------------------------------------------

handle_list_books() ->
    Qs = get_qs_params(),
    case lists:keyfind(<<"author">>, 1, Qs) of
        {<<"author">>, Author} ->
            case book_db:get_all_books_by_author(binary_to_list(Author)) of
                {ok, Books} ->
                    {200, [{"content-type", "application/json"}], jsx:encode(#{books => Books})};
                {error, Reason} ->
                    {500, [], jsx:encode(#{error => Reason})}
            end;
        false ->
            case book_db:get_all_books() of
                {ok, Books} ->
                    {200, [{"content-type", "application/json"}], jsx:encode(#{books => Books})};
                {error, Reason} ->
                    {500, [], jsx:encode(#{error => Reason})}
            end
    end.

%% -------------------------------------------------------------------
%% GET /books/{id}
%% -------------------------------------------------------------------

handle_get_book(Path) ->
    IdStr = lists:last(string:split(Path, "/", right)),
    case string:to_integer(IdStr) of
        {Id, ""} ->
            case book_db:get_book(Id) of
                {ok, Book} ->
                    {200, [{"content-type", "application/json"}], jsx:encode(Book)};
                {error, not_found} ->
                    {404, [], jsx:encode(#{error => not_found})};
                {error, Reason} ->
                    {500, [], jsx:encode(#{error => Reason})}
            end;
        _ ->
            {400, [], jsx:encode(#{error => invalid_id})}
    end.

%% -------------------------------------------------------------------
%% PUT /books/{id}
%% -------------------------------------------------------------------

handle_update_book(Path) ->
    IdStr = lists:last(string:split(Path, "/", right)),
    case string:to_integer(IdStr) of
        {Id, ""} ->
            case book_db:update_book(Id, #{}) of
                {ok, Book} ->
                    {200, [{"content-type", "application/json"}], jsx:encode(Book)};
                {error, not_found} ->
                    {404, [], jsx:encode(#{error => not_found})};
                {error, Reason} ->
                    {400, [], jsx:encode(#{error => Reason})}
            end;
        _ ->
            {400, [], jsx:encode(#{error => invalid_id})}
    end.

%% -------------------------------------------------------------------
%% DELETE /books/{id}
%% -------------------------------------------------------------------

handle_delete_book(Path) ->
    IdStr = lists:last(string:split(Path, "/", right)),
    case string:to_integer(IdStr) of
        {Id, ""} ->
            case book_db:delete_book(Id) of
                ok ->
                    {204, [], <<>>};
                {error, not_found} ->
                    {404, [], jsx:encode(#{error => not_found})};
                {error, Reason} ->
                    {500, [], jsx:encode(#{error => Reason})}
            end;
        _ ->
            {400, [], jsx:encode(#{error => invalid_id})}
    end.

%% -------------------------------------------------------------------
%% POST /books
%% -------------------------------------------------------------------

handle_create_book() ->
    %% Read the request body
    {ok, Body} = read_request_body(),
    case Body of
        <<>> ->
            {400, [], jsx:encode(#{error => "request body is required"})};
        _ ->
            Props = jsx:decode(Body, [return_maps]),
            Title = maps:get(<<"title">>, Props, undefined),
            Author = maps:get(<<"author">>, Props, undefined),
            Year = maps:get(<<"year">>, Props, undefined),
            ISBN = maps:get(<<"isbn">>, Props, undefined),
            case validate_create(Title, Author, Year, ISBN) of
                {ok, InsertProps} ->
                    case book_db:insert_book(InsertProps) of
                        {ok, Id} ->
                            case book_db:get_book(Id) of
                                {ok, Book} ->
                                    {201, [{"content-type", "application/json"}], jsx:encode(Book)};
                                {error, Reason} ->
                                    {500, [], jsx:encode(#{error => Reason})}
                            end;
                        {error, Reason} ->
                            {400, [], jsx:encode(#{error => Reason})}
                    end;
                {error, Reason} ->
                    {400, [], jsx:encode(#{error => Reason})}
            end
    end.

%% -------------------------------------------------------------------
%% Helpers
%% -------------------------------------------------------------------

validate_create(Title, Author, Year, ISBN) ->
    case {Title, Author} of
        {undefined, _} ->
            {error, "title is required"};
        {_, undefined} ->
            {error, "author is required"};
        {<<>> , _} ->
            {error, "title is required"};
        {_, <<>> } ->
            {error, "author is required"};
        _ ->
            YearVal = case Year of
                undefined -> undefined;
                Y when is_integer(Y) -> Y;
                Y when is_binary(Y) ->
                    case string:to_integer(binary_to_list(Y)) of
                        {Int, <<>>} -> Int;
                        _ -> undefined
                    end;
                _ -> undefined
            end,
            ISBNVal = case ISBN of
                undefined -> undefined;
                I when is_binary(I), I =/= <<>> -> I;
                _ -> undefined
            end,
            InsertProps = maps:from_list([
                {title, Title},
                {author, Author},
                {year, YearVal},
                {isbn, ISBNVal}
            ]),
            {ok, InsertProps}
    end.

get_qs_params() ->
    %% Get query string from the environment
    case application:get_env(book_api, query_string, undefined) of
        undefined -> [];
        Qs -> parse_query_string(Qs)
    end.

parse_query_string(Qs) ->
    parse_query_string(Qs, []).

parse_query_string(<<>>, Acc) ->
    lists:reverse(Acc);
parse_query_string(Qs, Acc) ->
    case binary:split(Qs, <<"&">>, [global]) of
        [Pair | Rest] ->
            case binary:split(Pair, <<"=">>, [global]) of
                [Key, Value] ->
                    parse_query_string(Rest, [{Key, Value} | Acc]);
                [Key] ->
                    parse_query_string(Rest, [{Key, <<>>} | Acc])
            end;
        [] ->
            lists:reverse(Acc)
    end.

read_request_body() ->
    %% This is a simplified implementation that reads from a file
    %% In a real implementation, this would read from the socket
    {ok, <<>>}.

send_response(Sock, {Status, Headers, Body}) ->
    StatusText = get_status_text(Status),
    HeadersBin = format_headers(Headers),
    ContentType = case lists:keyfind("content-type", 1, Headers) of
        {"content-type", CT} -> CT;
        false -> "application/json"
    end,
    Response = iolist_to_binary([
        "HTTP/1.1 ", integer_to_list(Status), " ", StatusText, "\r\n",
        "Content-Type: ", ContentType, "\r\n",
        "Content-Length: ", integer_to_list(iolist_size(Body)), "\r\n",
        "Connection: close\r\n",
        HeadersBin,
        "\r\n",
        Body
    ]),
    gen_tcp:send(Sock, Response),
    timer:sleep(100),
    gen_tcp:close(Sock),
    ok.

get_status_text(200) -> "OK";
get_status_text(201) -> "Created";
get_status_text(204) -> "No Content";
get_status_text(400) -> "Bad Request";
get_status_text(404) -> "Not Found";
get_status_text(500) -> "Internal Server Error";
get_status_text(_) -> "Unknown".

format_headers(Headers) ->
    format_headers(Headers, <<>>).

format_headers([], Acc) ->
    Acc;
format_headers([{Key, Value} | Rest], Acc) ->
    format_headers(Rest, <<Acc/binary, Key, ": ", Value, "\r\n">>).
