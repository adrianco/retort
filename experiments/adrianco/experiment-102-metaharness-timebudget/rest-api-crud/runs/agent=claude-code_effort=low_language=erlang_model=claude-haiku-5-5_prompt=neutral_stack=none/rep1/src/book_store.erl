%%% @doc Persistence for books, backed by a single SQLite connection owned by
%%% this gen_server. All access is serialised through the process.
-module(book_store).
-behaviour(gen_server).

-export([start_link/1,
         insert/1, get/1, list/1, update/2, delete/1, ping/0]).
-export([init/1, handle_call/3, handle_cast/2, handle_info/2, terminate/2]).

-export_type([book/0]).

-type book() :: #{id := pos_integer(),
                   title := binary(),
                   author := binary(),
                   year := integer() | undefined,
                   isbn := binary() | undefined}.

-type attrs() :: #{title := binary(),
                    author := binary(),
                    year := integer() | undefined,
                    isbn := binary() | undefined}.

-define(SCHEMA,
        "CREATE TABLE IF NOT EXISTS books ("
        " id INTEGER PRIMARY KEY AUTOINCREMENT,"
        " title TEXT NOT NULL,"
        " author TEXT NOT NULL,"
        " year INTEGER,"
        " isbn TEXT)").

-define(COLUMNS, "id, title, author, year, isbn").

%%% API

-spec start_link(string() | binary()) -> gen_server:start_ret().
start_link(DbPath) ->
    gen_server:start_link({local, ?MODULE}, ?MODULE, DbPath, []).

-spec insert(attrs()) -> {ok, book()} | {error, term()}.
insert(Attrs) -> gen_server:call(?MODULE, {insert, Attrs}).

-spec get(integer()) -> {ok, book()} | not_found.
get(Id) -> gen_server:call(?MODULE, {get, Id}).

-spec list(map()) -> [book()].
list(Filter) -> gen_server:call(?MODULE, {list, Filter}).

-spec update(integer(), attrs()) -> {ok, book()} | not_found.
update(Id, Attrs) -> gen_server:call(?MODULE, {update, Id, Attrs}).

-spec delete(integer()) -> ok | not_found.
delete(Id) -> gen_server:call(?MODULE, {delete, Id}).

-spec ping() -> ok | {error, term()}.
ping() -> gen_server:call(?MODULE, ping).

%%% gen_server callbacks

init(DbPath) ->
    process_flag(trap_exit, true),
    {ok, Conn} = esqlite3:open(DbPath),
    ok = esqlite3:exec(Conn, ?SCHEMA),
    {ok, #{conn => Conn}}.

handle_call({insert, Attrs}, _From, #{conn := Conn} = State) ->
    Reply = case run(Conn,
                     "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)",
                     args(Attrs)) of
                ok ->
                    Id = esqlite3:last_insert_rowid(Conn),
                    fetch(Conn, Id);
                {error, _} = Err ->
                    Err
            end,
    {reply, Reply, State};
handle_call({get, Id}, _From, #{conn := Conn} = State) ->
    {reply, fetch(Conn, Id), State};
handle_call({list, Filter}, _From, #{conn := Conn} = State) ->
    {Sql, Args} = list_query(Filter),
    Rows = query(Conn, "SELECT " ?COLUMNS " FROM books" ++ Sql ++ " ORDER BY id", Args),
    {reply, [row_to_book(R) || R <- Rows], State};
handle_call({update, Id, Attrs}, _From, #{conn := Conn} = State) ->
    Reply = case run(Conn,
                     "UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?",
                     args(Attrs) ++ [Id]) of
                ok ->
                    case esqlite3:changes(Conn) of
                        0 -> not_found;
                        _ -> fetch(Conn, Id)
                    end;
                {error, _} = Err ->
                    Err
            end,
    {reply, Reply, State};
handle_call({delete, Id}, _From, #{conn := Conn} = State) ->
    Reply = case run(Conn, "DELETE FROM books WHERE id = ?", [Id]) of
                ok ->
                    case esqlite3:changes(Conn) of
                        0 -> not_found;
                        _ -> ok
                    end;
                {error, _} = Err -> Err
            end,
    {reply, Reply, State};
handle_call(ping, _From, #{conn := Conn} = State) ->
    Reply = case query(Conn, "SELECT 1", []) of
                [[1]] -> ok;
                Other -> {error, Other}
            end,
    {reply, Reply, State}.

handle_cast(_Msg, State) ->
    {noreply, State}.

handle_info(_Msg, State) ->
    {noreply, State}.

terminate(_Reason, #{conn := Conn}) ->
    _ = esqlite3:close(Conn),
    ok.

%%% Internal

args(#{title := T, author := A, year := Y, isbn := I}) ->
    [T, A, Y, I].

list_query(Filter) ->
    case maps:get(author, Filter, undefined) of
        undefined -> {"", []};
        Author -> {" WHERE author = ? COLLATE NOCASE", [Author]}
    end.

%% esqlite3 returns a result set as a list of rows; NULL cells are normalised
%% by row_to_book/1.
query(Conn, Sql, Args) ->
    case esqlite3:q(Conn, Sql, Args) of
        Rows when is_list(Rows) -> Rows;
        {error, _} = Err -> Err
    end.

run(Conn, Sql, Args) ->
    case esqlite3:q(Conn, Sql, Args) of
        {error, _} = Err -> Err;
        _ -> ok
    end.

fetch(Conn, Id) ->
    case query(Conn, "SELECT " ?COLUMNS " FROM books WHERE id = ?", [Id]) of
        [Row] -> {ok, row_to_book(Row)};
        [] -> not_found;
        {error, _} = Err -> Err
    end.

row_to_book([Id, Title, Author, Year, Isbn]) ->
    #{id => Id,
      title => Title,
      author => Author,
      year => null_to_undef(Year),
      isbn => null_to_undef(Isbn)}.

null_to_undef(null) -> undefined;
null_to_undef(V) -> V.
