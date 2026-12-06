%%%-------------------------------------------------------------------
%% @doc Cowboy handler for the Book API REST endpoints
%% @end
%%%-------------------------------------------------------------------
-module(book_http).

-behaviour(cowboy_handler).

-export([init/2]).
-export([handle/2]).
-export([terminate/2]).

init(Ref, _Opts) ->
    {ok, Ref, #{}}.

handle(Req, State) ->
    {Method, Path} = {cowboy_req:method(Req), cowboy_req:path(Req)},
    case dispatch(Method, Path, Req) of
        {ok, Req2, NewState} ->
            {ok, Req2, NewState};
        {ResponseCode, ResponseHeaders, Body} ->
            Req2 = cowboy_req:reply(ResponseCode, ResponseHeaders, Body, Req),
            {ok, Req2, State};
        {error, _Reason} ->
            Req2 = cowboy_req:reply(500, [], <<>>, Req),
            {ok, Req2, State}
    end.

terminate(_Reason, _State) ->
    ok.

%% -------------------------------------------------------------------
%% Routing
%% -------------------------------------------------------------------

dispatch('GET', "/health", _Req) ->
    {200, [], jsx:encode(#{status => healthy})};

dispatch('GET', "/books", Req) ->
    handle_list_books(Req);

dispatch('GET', "/books/" ++ IdStr, Req) ->
    handle_get_book(IdStr, Req);

dispatch('PUT', "/books/" ++ IdStr, Req) ->
    handle_update_book(IdStr, Req);

dispatch('DELETE', "/books/" ++ IdStr, Req) ->
    handle_delete_book(IdStr, Req);

dispatch('POST', "/books", Req) ->
    handle_create_book(Req);

dispatch(_Method, _Path, _Req) ->
    {404, [], jsx:encode(#{error => not_found})}.

%% --- POST /books ---
handle_create_book(Req) ->
    {ok, Qs, _Req2} = cowboy_req:parse_qs(Req),
    Title = get_qs_param(title, Qs),
    Author = get_qs_param(author, Qs),
    case validate_create(Title, Author) of
        {ok, Props} ->
            case book_db:insert_book(Props) of
                {ok, Id} ->
                    case book_db:get_book(Id) of
                        {ok, Book} ->
                            {201, [{"content-type", "application/json"}],
                             jsx:encode(Book)};
                        {error, Reason} ->
                            {500, [], jsx:encode(#{error => Reason})}
                    end;
                {error, Reason} ->
                    {409, [], jsx:encode(#{error => Reason})}
            end;
        {error, Reason} ->
            {400, [], jsx:encode(#{error => Reason})}
    end.

%% --- GET /books ---
handle_list_books(Req) ->
    {ok, Qs, _Req2} = cowboy_req:parse_qs(Req),
    case lists:member({author, undefined}, Qs) of
        true ->
            case book_db:get_all_books() of
                {ok, Books} ->
                    {200, [{"content-type", "application/json"}],
                     jsx:encode(#{books => Books})};
                {error, Reason} ->
                    {500, [], jsx:encode(#{error => Reason})}
            end;
        false ->
            Author = get_qs_param(author, Qs),
            case book_db:get_all_books_by_author(Author) of
                {ok, Books} ->
                    {200, [{"content-type", "application/json"}],
                     jsx:encode(#{books => Books})};
                {error, Reason} ->
                    {500, [], jsx:encode(#{error => Reason})}
            end
    end.

%% --- GET /books/{id} ---
handle_get_book(IdStr, _Req) ->
    case string:to_integer(IdStr) of
        {Id, ""} ->
            case book_db:get_book(Id) of
                {ok, Book} ->
                    {200, [{"content-type", "application/json"}],
                     jsx:encode(Book)};
                {error, not_found} ->
                    {404, [], jsx:encode(#{error => not_found})};
                {error, Reason} ->
                    {500, [], jsx:encode(#{error => Reason})}
            end;
        _ ->
            {400, [], jsx:encode(#{error => invalid_id})}
    end.

%% --- PUT /books/{id} ---
handle_update_book(IdStr, Req) ->
    case string:to_integer(IdStr) of
        {Id, ""} ->
            {ok, Qs, _Req2} = cowboy_req:parse_qs(Req),
            Title = get_qs_param(title, Qs),
            Author = get_qs_param(author, Qs),
            Year = get_qs_param(year, Qs),
            ISBN = get_qs_param(isbn, Qs),
            Props = maps:from_list([
                {title, Title},
                {author, Author},
                {year, Year},
                {isbn, ISBN}
            ]),
            case book_db:update_book(Id, Props) of
                {ok, Book} ->
                    {200, [{"content-type", "application/json"}],
                     jsx:encode(Book)};
                {error, not_found} ->
                    {404, [], jsx:encode(#{error => not_found})};
                {error, no_fields_to_update} ->
                    {400, [], jsx:encode(#{error => no_fields_to_update})};
                {error, Reason} ->
                    {500, [], jsx:encode(#{error => Reason})}
            end;
        _ ->
            {400, [], jsx:encode(#{error => invalid_id})}
    end.

%% --- DELETE /books/{id} ---
handle_delete_book(IdStr, _Req) ->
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
%% Helpers
%% -------------------------------------------------------------------

get_qs_param(Key, Qs) ->
    case lists:keyfind(Key, 1, Qs) of
        {Key, Value} -> Value;
        false -> undefined
    end.

validate_create(Title, Author) ->
    case {Title, Author} of
        {undefined, _} ->
            {error, "title is required"};
        {_, undefined} ->
            {error, "author is required"};
        {[], _} ->
            {error, "title is required"};
        {_, []} ->
            {error, "author is required"};
        _ ->
            Year = case get_qs_param(year, [{year, undefined}]) of
                undefined -> undefined;
                Y when is_list(Y), Y =/= "" ->
                    case string:to_integer(Y) of
                        {YInt, ""} -> YInt;
                        _ -> undefined
                    end;
                _ -> undefined
            end,
            ISBN = case get_qs_param(isbn, [{isbn, undefined}]) of
                undefined -> undefined;
                I when is_list(I), I =/= "" -> I;
                _ -> undefined
            end,
            Props = maps:from_list([
                {title, Title},
                {author, Author},
                {year, Year},
                {isbn, ISBN}
            ]),
            {ok, Props}
    end.
