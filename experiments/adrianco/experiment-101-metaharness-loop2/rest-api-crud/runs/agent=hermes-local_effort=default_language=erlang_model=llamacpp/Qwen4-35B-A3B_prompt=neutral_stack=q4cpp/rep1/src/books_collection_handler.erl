-module(books_collection_handler).

-behaviour(cowboy_handler).

-export([init/2]).

%% GET  /books        list all books (optional ?author= substring filter)
%% POST /books        create a book

init(Req, State) ->
    case cowboy_req:method(Req) of
        <<"GET">> -> handle_list(Req, State);
        <<"POST">> -> handle_create(Req, State);
        _Method ->
            {ok, books_http:method_not_allowed(Req, [<<"GET">>, <<"POST">>]), State}
    end.

%% -- GET /books -------------------------------------------------------------

handle_list(Req, State) ->
    %% parse_qs/1 returns [{binary(), binary() | true}]; a valueless key
    %% (e.g. ?author) comes back as the atom true and is treated as absent.
    QsValues = cowboy_req:parse_qs(Req),
    Books = case lists:keyfind(<<"author">>, 1, QsValues) of
        {<<"author">>, AuthorFilter} when is_binary(AuthorFilter) ->
            books_store:books_by_author(AuthorFilter);
        _ ->
            books_store:all_books()
    end,
    Body = books_json:encode([books_json:book_to_json(B) || B <- Books]),
    {ok, books_http:json_reply(Req, 200, Body), State}.

%% -- POST /books ------------------------------------------------------------

handle_create(Req, State) ->
    case books_http:read_body(Req) of
        {ok, BodyBin, Req1} ->
            case books_json:decode(BodyBin) of
                {ok, Params} ->
                    case books_json:validate_create(Params) of
                        {ok, Book} ->
                            case books_store:create_book(Book) of
                                {ok, Id, Created} ->
                                    Location = <<"/books/", (integer_to_binary(Id))/binary>>,
                                    Headers = #{<<"location">> => Location},
                                    RespBody = books_json:encode(books_json:book_to_json(Created)),
                                    {ok, books_http:json_reply(Req1, 201, Headers, RespBody), State};
                                {error, Reason} ->
                                    logger:error("books: failed to create book: ~0p", [Reason]),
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