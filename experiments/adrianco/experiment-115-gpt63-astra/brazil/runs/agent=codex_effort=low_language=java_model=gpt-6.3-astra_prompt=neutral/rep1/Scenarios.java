import com.google.gson.*;
import java.util.*;

public class Scenarios {
    static Soccer server;
    static int count;
    // Given a loaded server, exercise the same JSON-RPC boundary as an MCP host.
    static JsonObject when(String tool,String args){
        long start=System.nanoTime();
        String request="{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\""+tool+"\",\"arguments\":"+args.replace((char)39,'"')+"}}";
        var result=JsonParser.parseString(server.respond(request)).getAsJsonObject().getAsJsonObject("result");
        assert !result.get("isError").getAsBoolean():result;
        var output=JsonParser.parseString(result.getAsJsonArray("content").get(0).getAsJsonObject().get("text").getAsString()).getAsJsonObject();
        assert System.nanoTime()-start<(tool.equals("statistics")?5L:2L)*1000000000;
        count++;
        return output;
    }
    static JsonObject first(JsonObject page){return page.getAsJsonArray("rows").get(0).getAsJsonObject();}
    static int total(JsonObject page){return page.get("total").getAsInt();}
    public static void main(String[] args)throws Exception{
        if(!Scenarios.class.desiredAssertionStatus()) throw new IllegalStateException("Run with -ea");
        server=new Soccer();
        // Given both league legs, reconstruct Palmeiras' record from the scores.
        String pair="{'team':'Palmeiras','opponent':'Santos','competition':'Serie A','season':2019}";
        var games=when("matches",pair);
        assert total(games)==2;
        int wins=0, losses=0, scored=0, conceded=0;
        for(var item:games.getAsJsonArray("rows")){
            var game=item.getAsJsonObject();
            boolean home=game.get("home").getAsString().equals("palmeiras");
            int f=game.get(home?"homeGoals":"awayGoals").getAsInt();
            int a=game.get(home?"awayGoals":"homeGoals").getAsInt();
            scored+=f;
            conceded+=a;
            if(f>a) wins++;
            if(f<a) losses++;
        }
        var head=first(when("statistics",pair).getAsJsonObject("ranking")).getAsJsonObject("stats");
        assert head.get("wins").getAsInt()==wins && head.get("losses").getAsInt()==losses;
        assert head.get("draws").getAsInt()==2-wins-losses;
        assert head.get("goalsFor").getAsInt()==scored && head.get("goalsAgainst").getAsInt()==conceded;
        assert head.get("averageTotalGoals").getAsDouble()==(scored+conceded)/2.0;
        var second=when("statistics","{'season':2019,'competition':'Serie A','offset':1,'limit':1}");
        assert first(second.getAsJsonObject("ranking")).get("position").getAsInt()==2;
        assert server.respond("{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}")==null;
        for(String method:List.of("initialize","ping","tools/list"))
            assert server.respond("{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\""+method+"\"}").contains("\"result\"");
        assert server.respond("{").contains("-32700");
        assert server.respond("{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"missing\"}").contains("-32601");
        Map.of("history",6886,"league",4180,"cup",1337,"lib",1255,"extended",10296).forEach((k,v)->
            {assert total(when("matches","{'source':'"+k+"'}"))==v;});
        assert total(when("players","{}"))==18207;
        assert first(when("players","{'nationality':'Brazilian'}")).get("Name").getAsString().contains("Neymar");
        assert total(when("players","{'name':'Messi'}"))>0;
        assert total(when("players","{'club':'Gremio','position':'forward'}"))>0;
        var club=when("club","{'team':'Grêmio-RS','season':2019}");
        assert total(club.getAsJsonObject("fixtures"))>=38&&total(club.getAsJsonObject("fifaSnapshot"))>0;
        var derby=when("matches","{'team':'Flamengo-RJ','opponent':'Fluminense','derby':true}");
        assert total(derby)>20;
        for(var row:derby.getAsJsonArray("rows")){
            var m=row.getAsJsonObject();
            assert Set.of(m.get("home").getAsString(),m.get("away").getAsString()).equals(Set.of("flamengo","fluminense"));
            assert m.has("date")&&m.has("competition")&&m.has("homeGoals")&&m.has("awayGoals");
        }
        assert total(when("matches","{'from':'29/03/2003','to':'2003-03-29'}"))>0;
        assert total(when("matches","{'competition':'Copa do Brasil','stage':'final'}"))==24;
        assert total(when("matches","{'competition':'Libertadores','season':2018,'stage':'quarterfinals'}"))>0;
        assert total(when("matches","{'team':'São Paulo FC','venue':'away','season':2019,'competition':'Serie A'}"))==19;
        assert first(when("matches","{'sort':'margin'}")).has("homeGoals");
        for(int year=2012;year<=2022;year++){
            var stats=when("statistics","{'season':"+year+",'competition':'Brasileirão'}");
            assert stats.getAsJsonObject("homeSideTotals").get("played").getAsInt()==380;
            var ranking=stats.getAsJsonObject("ranking");
            assert total(ranking)==20;
            if(year==2019){
                assert first(ranking).get("teamAndGroup").getAsString().equals("flamengo");
                var record=first(ranking).getAsJsonObject("stats");
                assert record.get("points").getAsInt()==90&&record.get("wins").getAsInt()==28;
            }
        }
        assert when("statistics","{'team':'Sport Club Corinthians Paulista','venue':'home','season':2022,'competition':'Serie A'}").get("fixtures").getAsInt()==19;
        for(String group:List.of("venue","competition","season"))
            assert total(when("statistics","{'team':'Palmeiras','groupBy':'"+group+"'}").getAsJsonObject("ranking"))>=2;
        assert total(when("matches","{'team':'unknown xyz'}"))==0;
        System.out.println(count+" MCP query scenarios passed");
    }
}
