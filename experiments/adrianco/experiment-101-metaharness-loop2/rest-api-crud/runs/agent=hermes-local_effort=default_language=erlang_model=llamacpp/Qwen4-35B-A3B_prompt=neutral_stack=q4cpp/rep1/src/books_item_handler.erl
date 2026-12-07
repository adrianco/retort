-module(books_item_handler).

-behaviour(cowboy_handler).

-export([init/2]).

%% GET    /books/{id}  fetch a single book
%% PUT    /books/{id}  update a book (partial: only provided fields change)
%% DELETE /books/{id}  delete a book

-define(ALLOWED_METHODS, [<<"GET">>, <<"PUT">>, <<"DELETE">>]).

init(Req, State) ->
    Method = cowboy_req:method(Req),
    case books_http:parse_id(cowboy_req:binding(id, Req)) of
        {ok, Id} ->
            case Method of
                <<"GET">> -> handle_get(Id, Req, State);
                <<"PUT">> -> handle_put(Id, Req, State);
                <<"DELETE">> -> handle_delete(Id, Req, State);
                _ ->
                    {ok, books_http:method_not_allowed(Req, ?ALLOWED_METHODS), State}
            end;
        error ->
            %% Non-numeric id: treat it as a book that does not exist.
            {ok, books_http:error_reply(Req, 404, <<"book not found">>), State}
    end.

%% -- GET /books/{id} --------------------------------------------------------

handle_get(Id, Req, State) ->
    case books_store:get_book(Id) of
        {ok, Book} ->
            Body = books_json:encode(books_json:book_to_json(Book)),
            {ok, books_http:json_reply(Req, 200, Body), State};
        error ->
            {ok, books_http:error_reply(Req, 404, <<"book not found">>), State}
    end.

%% -- PUT /books/{id} --------------------------------------------------------

handle_put(Id, Req, State) ->
    case books_http:read_body(Req) of
        {ok, BodyBin, Req1} ->
            case books_json:decode(BodyBin) of
                {ok, Params} ->
                    case books_json:validate_update(Params) of
                        {ok, Fields} ->
                            case books_store:update_book(Id, Fields) of
                                {ok, Book} ->
                                    Body = books_json:encode(books_json:book_to_json(Book)),
                                    {ok, books_http:json_reply(Req1, 200, Body), State};
                                {error, not_found} ->
                                    {ok, books_http:error_reply(Req1, 404, <<"book not found">>), State};
                                {error, Reason} ->
                                    logger:error("books: failed to update book ~0p: ~0p", [Id, Reason]),
                                    {ok, books_http:error_reply(Req1, 500, <<"internal error">>), State}
                            end;
                        {error, Message} ->
                            {ok, books_http:error_reply(Req1, 400, Message), State}
                    end;
                {error, Message} ->
                    {ok, books_http:error_reply(Req1, 400, Message), State}
            end;
        {error, too_large, Req1} ->
            {ok, books_http:error_reply(Req1, 413, <<"payload too large">>), State}
    end.

%% -- DELETE /books/{id} -----------------------------------------------------

handle_delete(Id, Req, State) ->
    case books_store:delete_book(Id) of
        ok ->
            {ok, cowboy_req:reply(204, Req), State};
        {error, not_found} ->
            {ok, books_http:error_reply(Req, 404, <<"book not found">>), State};
        {error, Reason} ->
            logger:error("books: failed to delete book ~0p: ~0p", [Id, Reason]),
            {ok, books_http:error_reply(Req, 500, <<"internal error">>), State}
    end.