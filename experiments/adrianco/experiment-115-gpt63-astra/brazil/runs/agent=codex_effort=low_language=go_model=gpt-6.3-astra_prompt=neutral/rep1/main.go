package main

import (
	"bufio"
	"encoding/json"
	"flag"
	"fmt"
	"io"
	"os"
	"slices"
	"strings"
)

var descriptions = map[string]string{
	"matches":      "Find fixtures, results or bracket legs by stage, newest first. Use played for last result, sort margin for biggest wins. Pair team and opponent for either direction and head-to-head records. Null goals mean unknown.",
	"statistics":   "Match averages and team records. Use group season for trends, competition for participation, venue for splits. Sort rate for best win percentage or goals for most goals scored.",
	"standings":    "Calculated standings. Specify competition and season. Ranked by points (3/1/0), wins, goal difference and goals scored. Data can be incomplete. No deductions, official relegation decisions or individual scorers.",
	"players":      "Search FIFA snapshot by name substring, club substring or alias, nationality (Brazil), position (code or forward). Highest overall first. details includes all ratings. Some clubs absent.",
	"team_profile": "Join team results and records to FIFA roster by club name. FIFA is a separate snapshot independent of match season.",
}

func catalog() []Obj {
	list := []Obj{}
	for _, name := range []string{"matches", "statistics", "standings", "players", "team_profile"} {
		fields := "limit offset "
		if name == "players" {
			fields += "name club nationality position details"
		} else {
			fields += "team opponent home away venue season competition from to round stage source derby played sort group"
			if name == "team_profile" {
				fields += " details"
			}
		}
		props := Obj{}
		for _, k := range strings.Fields(fields) {
			p := Obj{"type": "string"}
			switch k {
			case "limit", "offset", "season":
				p["type"] = "integer"
				p["minimum"] = 0
				if k == "limit" {
					p["maximum"] = 500
					p["default"] = 25
				}
			case "derby", "details", "played":
				p["type"] = "boolean"
			case "venue":
				p["enum"] = []string{"home", "away"}
			case "group":
				p["enum"] = []string{"season", "competition", "venue"}
			case "sort":
				p["enum"] = []string{"newest", "oldest", "margin", "points", "rate", "goals"}
			case "from", "to":
				p["description"] = "Inclusive YYYY-MM-DD or DD/MM/YYYY"
			case "competition":
				p["description"] = "Serie A (Brasileirão), Serie B, Serie C, Copa do Brasil or Libertadores"
			case "source":
				p["enum"] = files[:5]
				p["description"] = "Single raw file. Omit for merged results."
			}
			props[k] = p
		}
		schema := Obj{"type": "object", "properties": props, "additionalProperties": false}
		if name == "team_profile" {
			schema["required"] = []string{"team"}
		}
		list = append(list, Obj{"name": name, "description": descriptions[name], "inputSchema": schema})
	}
	return list
}
func handle(g *Graph, line []byte) Obj {
	var req struct {
		JSONRPC, Method string
		ID, Params      json.RawMessage
	}
	res := Obj{"jsonrpc": "2.0", "id": nil}
	fail := func(code int, msg string) Obj { res["error"] = Obj{"code": code, "message": msg}; return res }
	if !json.Valid(line) {
		return fail(-32700, "Parse error")
	}
	if json.Unmarshal(line, &req) != nil || req.JSONRPC != "2.0" || req.Method == "" {
		return fail(-32600, "Invalid request")
	}
	if req.ID == nil {
		return nil
	}
	res["id"] = req.ID
	switch req.Method {
	case "initialize":
		var p struct{ ProtocolVersion string }
		json.Unmarshal(req.Params, &p)
		switch p.ProtocolVersion {
		case "2024-11-05", "2025-03-26", "2025-06-18", "2025-11-25":
		default:
			p.ProtocolVersion = "2025-06-18"
		}
		res["result"] = Obj{"protocolVersion": p.ProtocolVersion, "serverInfo": Obj{"name": "brazilian-soccer", "version": "1.0.0"}, "capabilities": Obj{"tools": Obj{}}}
	case "ping":
		res["result"] = Obj{}
	case "tools/list":
		res["result"] = Obj{"tools": catalog()}
	case "tools/call":
		var p struct {
			Name      string
			Arguments json.RawMessage
		}
		if json.Unmarshal(req.Params, &p) != nil || descriptions[p.Name] == "" {
			return fail(-32602, "Unknown tool or invalid parameters")
		}
		var q Query
		if p.Arguments != nil {
			var args Obj
			if json.Unmarshal(p.Arguments, &args) != nil || args == nil || json.Unmarshal(p.Arguments, &q) != nil {
				return fail(-32602, "Invalid tool arguments")
			}
			for _, tool := range catalog() {
				if tool["name"] != p.Name {
					continue
				}
				props := tool["inputSchema"].(Obj)["properties"].(Obj)
				for k, v := range args {
					prop, ok := props[k].(Obj)
					if !ok || v == nil {
						return fail(-32602, "Invalid argument "+k)
					}
					if choices, ok := prop["enum"].([]string); ok && !slices.Contains(choices, fmt.Sprint(v)) {
						return fail(-32602, "Invalid choice for "+k)
					}
				}
			}
		}
		out, e := q.run(g, p.Name)
		data, _ := json.Marshal(out)
		if e != nil {
			data = []byte(e.Error())
		}
		res["result"] = Obj{"content": []Obj{{"type": "text", "text": string(data)}}, "isError": e != nil}
	default:
		return fail(-32601, "Method not found")
	}
	return res
}
func serve(g *Graph, in io.Reader, out io.Writer) error {
	s := bufio.NewScanner(in)
	s.Buffer(make([]byte, 4096), 8<<20)
	enc := json.NewEncoder(out)
	for s.Scan() {
		if r := handle(g, s.Bytes()); r != nil {
			if e := enc.Encode(r); e != nil {
				return e
			}
		}
	}
	return s.Err()
}
func main() {
	dir := flag.String("data", "data/kaggle", "directory containing soccer CSV files")
	flag.Parse()
	g, e := load(*dir)
	if e == nil {
		e = serve(g, os.Stdin, os.Stdout)
	}
	if e != nil {
		fmt.Fprintln(os.Stderr, e)
		os.Exit(1)
	}
}
