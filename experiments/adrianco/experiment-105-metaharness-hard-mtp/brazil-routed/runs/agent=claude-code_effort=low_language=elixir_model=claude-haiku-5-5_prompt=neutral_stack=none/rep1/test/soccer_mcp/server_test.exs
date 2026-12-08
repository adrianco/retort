# Context: BDD-style tests for the JSON-RPC/MCP protocol layer. Uses a fixture
# data map passed to Server.handle/2 directly, so no GenServer is needed.
defmodule SoccerMcp.ServerTest do
  use ExUnit.Case, async: true
  alias SoccerMcp.{Server, Store, Fixtures}

  test "Given initialize, Then the server advertises tool support" do
    resp = Server.handle(%{"jsonrpc" => "2.0", "id" => 1, "method" => "initialize"}, nil)
    assert resp.id == 1
    assert resp.result.capabilities.tools == %{}
    assert resp.result.serverInfo.name == "brazilian-soccer-mcp"
  end

  test "Given a notification, Then no response is sent" do
    assert Server.handle(%{"jsonrpc" => "2.0", "method" => "notifications/initialized"}, nil) == nil
  end

  test "Given tools/list, Then all tools are returned" do
    %{result: %{tools: tools}} = Server.handle(%{"id" => 2, "method" => "tools/list"}, nil)
    assert length(tools) == 6
  end

  test "Given an unknown method with an id, Then JSON-RPC method-not-found is returned" do
    assert %{error: %{code: -32601}} = Server.handle(%{"id" => 3, "method" => "bogus"}, nil)
  end

  test "Given a tools/call with a query, Then the text answer is wrapped as MCP content" do
    # Given a running store holding fixture data
    store = start_store(Fixtures.data())

    # When a tool call arrives
    line =
      ~s({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"standings","arguments":{"season":2023}}})

    decoded = Jason.decode!(Server.process(line, store))

    # Then
    assert decoded["id"] == 4
    assert [%{"type" => "text", "text" => text}] = decoded["result"]["content"]
    assert text =~ "Flamengo"
    assert decoded["result"]["isError"] == false
  end

  test "Given a tool error, Then the result is flagged isError" do
    store = start_store(Fixtures.data())
    line = ~s({"id":5,"method":"tools/call","params":{"name":"team_record","arguments":{}}})
    decoded = Jason.decode!(Server.process(line, store))
    assert decoded["result"]["isError"] == true
  end

  test "Given a notification line, Then process/2 returns nil so nothing is written" do
    assert Server.process(~s({"jsonrpc":"2.0","method":"notifications/initialized"}), nil) == nil
  end

  test "Given malformed JSON, Then a parse error is returned" do
    assert Jason.decode!(Server.process("{nope", nil))["error"]["code"] == -32700
  end

  defp start_store(data) do
    name = :"store_#{System.unique_integer([:positive])}"
    {:ok, _} = Store.start_link(data: data, name: name)
    name
  end
end
