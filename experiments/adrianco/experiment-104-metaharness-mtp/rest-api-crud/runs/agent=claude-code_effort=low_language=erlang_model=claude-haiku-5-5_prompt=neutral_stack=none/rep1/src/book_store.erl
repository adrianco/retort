%% Owns the SQLite connection and serialises all access to it.
-module(book_store).
-behaviour(gen_server).

-export([start_link/1, create/1, get/1, list/1, update/2, delete/1]).
-export([init/1, handle_call/3, handle_cast/2, handle_info/2, terminate/2]).

-define(SERVER, ?MODULE).
-define(COLUMNS, "id, title, author, year, isbn").

-type book() :: #{binary() => term()}.
-export_type([book/0]).

start_link(DbPath) ->
    gen_server:start_link({local, ?SERVER}, ?MODULE, DbPath, []).

%% Attrs is a validated map with keys title, author, year, isbn (year/isbn may be null).
-spec create(map()) -> {ok, book()} | {error, term()}.
create(Attrs) -> gen_server:call(?SERVER, {create, Attrs}).

-spec get(integer()) -> {ok, book()} | not_found.
get(Id) -> gen_server:call(?SERVER, {get, Id}).

-spec list(binary() | undefined) -> [book()].
list(Author) -> gen_server:call(?SERVER, {list, Author}).

-spec update(integer(), map()) -> {ok, book()} | not_found | {error, term()}.
update(Id, Attrs) -> gen_server:call(?SERVER, {update, Id, Attrs}).

-spec delete(integer()) -> ok | not_found.
delete(Id) -> gen_server:call(?SERVER, {delete, Id}).

init(DbPath) ->
    case esqlite3:open(DbPath) of
        {ok, Db} ->
            ok = migrate(Db),
            {ok, Db};
        {error, Reason} ->
            {stop, {db_open_failed, Reason}}
    end.

handle_call({create, Attrs}, _From, Db) ->
    Args = [maps:get(K, Attrs) || K <- [title, author, year, isbn]],
    Reply = case esqlite3:q(Db, "INSERT INTO books (title, author, year, isbn) VALUES (?1, ?2, ?3, ?4)", Args) of
        {error, Reason} ->
            {error, Reason};
        _ ->
            Id = esqlite3:last_insert_rowid(Db),
            fetch(Db, Id)
    end,
    {reply, Reply, Db};
handle_call({get, Id}, _From, Db) ->
    {reply, fetch(Db, Id), Db};
handle_call({list, undefined}, _From, Db) ->
    Rows = esqlite3:q(Db, "SELECT " ?COLUMNS " FROM books ORDER BY id", []),
    {reply, [row_to_book(R) || R <- Rows], Db};
handle_call({list, Author}, _From, Db) ->
    Rows = esqlite3:q(Db,
                      "SELECT " ?COLUMNS " FROM books WHERE author = ?1 COLLATE NOCASE ORDER BY id",
                      [Author]),
    {reply, [row_to_book(R) || R <- Rows], Db};
handle_call({update, Id, Attrs}, _From, Db) ->
    Reply = case fetch(Db, Id) of
        not_found ->
            not_found;
        {ok, _} ->
            Args = [maps:get(K, Attrs) || K <- [title, author, year, isbn]] ++ [Id],
            case esqlite3:q(Db,
                            "UPDATE books SET title = ?1, author = ?2, year = ?3, isbn = ?4 WHERE id = ?5",
                            Args) of
                {error, Reason} -> {error, Reason};
                _ -> fetch(Db, Id)
            end
    end,
    {reply, Reply, Db};
handle_call({delete, Id}, _From, Db) ->
    Reply = case fetch(Db, Id) of
        not_found ->
            not_found;
        {ok, _} ->
            esqlite3:q(Db, "DELETE FROM books WHERE id = ?1", [Id]),
            ok
    end,
    {reply, Reply, Db}.

handle_cast(_Msg, Db) ->
    {noreply, Db}.

handle_info(_Info, Db) ->
    {noreply, Db}.

terminate(_Reason, Db) ->
    esqlite3:close(Db),
    ok.

%% Internal

migrate(Db) ->
    [] = esqlite3:q(Db,
                    "CREATE TABLE IF NOT EXISTS books ("
                    "id INTEGER PRIMARY KEY AUTOINCREMENT, "
                    "title TEXT NOT NULL, "
                    "author TEXT NOT NULL, "
                    "year INTEGER, "
                    "isbn TEXT)", []),
    ok.

fetch(Db, Id) ->
    case esqlite3:q(Db, "SELECT " ?COLUMNS " FROM books WHERE id = ?1", [Id]) of
        [Row] -> {ok, row_to_book(Row)};
        [] -> not_found
    end.

row_to_book([Id, Title, Author, Year, Isbn]) ->
    #{<<"id">> => Id,
      <<"title">> => Title,
      <<"author">> => Author,
      <<"year">> => nullable(Year),
      <<"isbn">> => nullable(Isbn)}.

nullable(undefined) -> null;
nullable(null) -> null;
nullable(V) -> V.
