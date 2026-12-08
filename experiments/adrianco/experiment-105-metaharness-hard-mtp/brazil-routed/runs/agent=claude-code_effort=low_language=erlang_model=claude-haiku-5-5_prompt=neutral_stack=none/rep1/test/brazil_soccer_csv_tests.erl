%% Context: BDD-style unit tests for the CSV reader (quoting, BOM, CRLF, UTF-8).
-module(brazil_soccer_csv_tests).
-include_lib("eunit/include/eunit.hrl").

quoted_fields_test_() ->
    {"Given quoted fields with commas and doubled quotes, When parsed, Then values are preserved",
     ?_assertEqual([[<<"a">>, <<"b, c">>, <<"say \"hi\"">>]],
                   brazil_soccer_csv:parse(<<"a,\"b, c\",\"say \"\"hi\"\"\"\n">>))}.

crlf_and_bom_test_() ->
    {"Given a UTF-8 BOM and CRLF endings, When parsed, Then no BOM or CR leaks into fields",
     ?_assertEqual([[<<"id">>, <<"name">>], [<<"1">>, <<"São Paulo"/utf8>>]],
                   brazil_soccer_csv:parse(<<239, 187, 191, "id,name\r\n1,São Paulo\r\n"/utf8>>))}.

maps_test_() ->
    {"Given a header and a short row, When mapped, Then missing cells are empty",
     ?_assertEqual([#{<<"id">> => <<"1">>, <<"name">> => <<"x">>, <<"club">> => <<>>}],
                   brazil_soccer_csv:maps(brazil_soccer_csv:parse(<<"id,name,club\n1,x\n">>)))}.

blank_lines_test_() ->
    {"Given blank lines, When parsed, Then they are skipped",
     ?_assertEqual([[<<"a">>], [<<"b">>]], brazil_soccer_csv:parse(<<"a\n\nb\n">>))}.
