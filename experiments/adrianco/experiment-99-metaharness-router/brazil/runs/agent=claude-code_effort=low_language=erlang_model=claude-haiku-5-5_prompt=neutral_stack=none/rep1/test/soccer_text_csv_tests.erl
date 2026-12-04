%%% @doc Unit tests for CSV parsing, team-name normalisation, date and integer
%%% parsing, and competition labels. Written as Given/When/Then scenarios.
-module(soccer_text_csv_tests).

-include_lib("eunit/include/eunit.hrl").

%% --- CSV --------------------------------------------------------------------

csv_test_() ->
    [
     {"Given quoted fields with commas, When parsed, Then commas stay inside the field",
      ?_assertEqual([[<<"a">>, <<"Sport Club, Recife">>, <<"c">>]],
                    soccer_csv:parse(<<"a,\"Sport Club, Recife\",c\n">>))},
     {"Given doubled quotes, When parsed, Then they unescape to a single quote",
      ?_assertEqual([[<<"say \"hi\"">>]], soccer_csv:parse(<<"\"say \"\"hi\"\"\"\n">>))},
     {"Given CRLF line endings and a blank line, When parsed, Then rows are returned without blanks",
      ?_assertEqual([[<<"x">>, <<"y">>], [<<"1">>, <<"2">>]],
                    soccer_csv:parse(<<"x,y\r\n\r\n1,2\r\n">>))},
     {"Given an empty trailing field, When parsed, Then it is an empty binary",
      ?_assertEqual([[<<"a">>, <<>>]], soccer_csv:parse(<<"a,\n">>))}
    ].

%% --- team names -------------------------------------------------------------

clean_name_test_() ->
    [
     {"Given a state suffix, When cleaned, Then the suffix is dropped",
      ?_assertEqual(<<"Palmeiras">>, soccer_text:clean_name(<<"Palmeiras-SP">>))},
     {"Given a spaced state suffix, When cleaned, Then it is dropped",
      ?_assertEqual(<<"América"/utf8>>, soccer_text:clean_name(<<"América - MG"/utf8>>))},
     {"Given a parenthetical country code, When cleaned, Then it is dropped",
      ?_assertEqual(<<"Nacional">>, soccer_text:clean_name(<<"Nacional (URU)">>))},
     {"Given a long parenthetical with a state, When cleaned, Then only the club name remains",
      ?_assertEqual(<<"Boavista Sport Club">>,
                    soccer_text:clean_name(<<"Boavista Sport Club (antigo Esporte Clube Barreira) - RJ">>))},
     {"Given a plain name, When cleaned, Then it is unchanged",
      ?_assertEqual(<<"Sao Paulo">>, soccer_text:clean_name(<<"Sao Paulo">>))}
    ].

split_state_test_() ->
    [
     {"Given Atletico-MG, When split, Then the state is MG",
      ?_assertEqual({<<"Atletico">>, <<"MG">>}, soccer_text:split_state(<<"Atletico-MG">>))},
     {"Given a name without state, When split, Then the state is empty",
      ?_assertEqual({<<"Flamengo">>, <<>>}, soccer_text:split_state(<<"Flamengo">>))}
    ].

norm_test_() ->
    [
     {"Given a name with state suffix and accents, When normalised, Then it equals the accent-free plain name",
      ?_assertEqual(soccer_text:norm(<<"Sao Paulo">>), soccer_text:norm(<<"São Paulo-SP"/utf8>>))},
     {"Given Grêmio with an accent, When normalised, Then accents are folded",
      ?_assertEqual(<<"gremio">>, soccer_text:norm(<<"Grêmio-RS"/utf8>>))},
     {"Given mixed case and punctuation, When normalised, Then they are folded to lower-case words",
      ?_assertEqual(<<"sport club corinthians paulista">>,
                    soccer_text:norm(<<"Sport Club Corinthians Paulista!">>))},
     {"Given the 'Athletico' spelling, When normalised, Then it matches 'Atletico'",
      ?_assertEqual(soccer_text:norm(<<"Atletico-PR">>), soccer_text:norm(<<"Athletico-PR">>))}
    ].

team_matches_test_() ->
    [
     {"Given a short name inside a full club name, When compared, Then it matches as a whole word",
      ?_assert(soccer_text:team_matches(<<"corinthians">>,
                                        soccer_text:norm(<<"Sport Club Corinthians Paulista">>)))},
     {"Given a fragment of a word, When compared, Then it does not match",
      ?_assertNot(soccer_text:team_matches(<<"cor">>,
                                           soccer_text:norm(<<"Sport Club Corinthians Paulista">>)))},
     {"Given an empty query, When compared, Then it never matches",
      ?_assertNot(soccer_text:team_matches(<<>>, <<"flamengo">>))}
    ].

%% --- dates and numbers ------------------------------------------------------

parse_date_test_() ->
    [
     {"Given an ISO date with a time, When parsed, Then the date part is returned",
      ?_assertEqual(<<"2012-05-19">>, soccer_text:parse_date(<<"2012-05-19 18:30:00">>))},
     {"Given a Brazilian DD/MM/YYYY date, When parsed, Then it is returned as ISO",
      ?_assertEqual(<<"2003-03-29">>, soccer_text:parse_date(<<"29/03/2003">>))},
     {"Given a malformed date, When parsed, Then it is rejected",
      ?_assertEqual(error, soccer_text:parse_date(<<"2023-13-AA">>))},
     {"Given free text, When parsed, Then it is rejected",
      ?_assertEqual(error, soccer_text:parse_date(<<"yesterday">>))}
    ].

to_int_test_() ->
    [
     {"Given an integer string, When parsed, Then it is an integer",
      ?_assertEqual(2, soccer_text:to_int(<<"2">>))},
     {"Given a float-formatted goal count, When parsed, Then it is truncated to an integer",
      ?_assertEqual(1, soccer_text:to_int(<<"1.0">>))},
     {"Given an empty field, When parsed, Then it is undefined",
      ?_assertEqual(undefined, soccer_text:to_int(<<>>))},
     {"Given text, When parsed, Then it is undefined",
      ?_assertEqual(undefined, soccer_text:to_int(<<"abc">>))}
    ].

%% --- competitions -----------------------------------------------------------

competition_label_test_() ->
    [
     {"Given the Brasileirão name in any spelling, When labelled, Then it is the Série A label",
      ?_assertEqual(<<"Brasileirão Série A"/utf8>>, soccer_data:competition_label(<<"Brasileirao">>))},
     {"Given the extended dataset's 'Serie A', When labelled, Then it is the Brasileirão label",
      ?_assertEqual(<<"Brasileirão Série A"/utf8>>, soccer_data:competition_label(<<"Serie A">>))},
     {"Given 'Copa do Brasil', When labelled, Then it is unchanged",
      ?_assertEqual(<<"Copa do Brasil">>, soccer_data:competition_label(<<"Copa do Brasil">>))},
     {"Given 'Copa Libertadores', When labelled, Then it is the Libertadores label",
      ?_assertEqual(<<"Copa Libertadores">>, soccer_data:competition_label(<<"Copa Libertadores">>))},
     {"Given 'Serie B', When labelled, Then it stays a separate competition",
      ?_assertEqual(<<"Serie B">>, soccer_data:competition_label(<<"Serie B">>))}
    ].
