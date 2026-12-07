-ifndef(BOOKS_HRL).
-define(BOOKS_HRL, true).

%% A book row. `year' and `isbn' are optional (undefined when absent);
%% they are rendered as JSON null in API responses.
-record(book, {
    id :: integer() | undefined,
    title :: binary() | undefined,
    author :: binary() | undefined,
    year :: integer() | undefined,
    isbn :: binary() | undefined
}).

-endif.