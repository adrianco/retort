# Context: BDD-style tests for SoccerMcp.CSV.
defmodule SoccerMcp.CSVTest do
  use ExUnit.Case, async: true
  alias SoccerMcp.CSV

  describe "parse/1" do
    test "Given quoted fields with commas and escaped quotes, Then they are preserved" do
      # Given
      text = ~s(a,"b, c","say ""hi""",d\n)
      # When / Then
      assert CSV.parse(text) == [["a", "b, c", ~s(say "hi"), "d"]]
    end

    test "Given CRLF endings, a BOM and a blank line, Then rows are clean" do
      text = "﻿x,y\r\n1,2\r\n\r\n3,4\r\n"
      assert CSV.parse(text) == [["x", "y"], ["1", "2"], ["3", "4"]]
    end

    test "Given UTF-8 accents, Then they survive intact" do
      assert CSV.parse("\"São Paulo\",Grêmio\n") == [["São Paulo", "Grêmio"]]
    end
  end

  describe "parse_maps/1" do
    test "Given a header row, Then rows become maps and short rows are padded" do
      assert CSV.parse_maps("a,b,c\n1,2\n") == [%{"a" => "1", "b" => "2", "c" => ""}]
    end
  end
end
