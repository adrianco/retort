import com.google.gson.*;
import java.io.*;
import java.nio.file.*;
import java.time.*;
import java.time.format.*;
import java.text.Normalizer;
import java.util.*;
import java.util.function.*;
import java.util.stream.*;
import static java.nio.charset.StandardCharsets.UTF_8;

public class Soccer {
    static final Gson json=new GsonBuilder().serializeNulls().create();
    static String fold(String s){
        return Normalizer.normalize(s.strip(),Normalizer.Form.NFD).replaceAll("\\p{M}","").toLowerCase(Locale.ROOT);
    }
    static String team(String s){
        String n=fold(s).replaceAll("\\s*-\\s*"," ").replaceAll("\\s+"," ");
        if(n.matches("(atletico|america|botafogo|operario|guarani|brasil) [a-z]{2}")){
            if(n.equals("botafogo rj")) return "botafogo";
            if(n.equals("atletico pr")) return "athletico";
            return n;
        }
        n=n.replaceFirst(" (ac|al|ap|am|ba|ce|df|es|go|ma|mt|ms|mg|pa|pb|pr|pe|pi|rj|rn|rs|ro|rr|sc|sp|se|to|bra|\\(bra\\))$","")
           .replaceFirst(" (fc|futebol clube)$","").replaceFirst("^(ec|cr|se|sc|clube de regatas do|sociedade esportiva) ","");
        return switch(n){
            case "sport club corinthians paulista","corinthians paulista" -> "corinthians";
            case "atletico mineiro","clube atletico mineiro" -> "atletico mg";
            case "atletico goianiense" -> "atletico go";
            case "athletico paranaense","atletico paranaense","athletico pr" -> "athletico";
            case "vasco da gama" -> "vasco";
            case "sport recife","sport club do recife" -> "sport";
            case "red bull bragantino","rb bragantino" -> "bragantino";
            case "fortaleza esporte clube" -> "fortaleza";
            case "gremio fbpa","gremio foot ball porto alegrense" -> "gremio";
            default -> n;
        };
    }
    static String competition(String s){
        return switch(fold(s)){
            case "brasileirao","brasileirao serie a","campeonato brasileiro","serie a" -> "Serie A";
            case "copa libertadores","libertadores" -> "Libertadores";
            default -> s;
        };
    }
    static String date(String s){
        if(s.equals("NA"))return "";
        return (s.contains("/")?LocalDate.parse(s,DateTimeFormatter.ofPattern("dd/MM/uuuu")):LocalDate.parse(s.substring(0,10))).toString();
    }
    static List<String> csv(String line){
        var fields=new ArrayList<String>();
        var value=new StringBuilder();
        boolean quoted=false;
        for(int i=0;i<line.length();i++){
            char c=line.charAt(i);
            if(c=='"'){
                if(quoted && i+1<line.length() && line.charAt(i+1)=='"'){value.append(c);i++;}
                else quoted=!quoted;
            }else if(c==','&&!quoted){fields.add(value.toString());value.setLength(0);}
            else value.append(c);
        }
        fields.add(value.toString());
        return fields;
    }
    record Match(String source,String date,String competition,String season,String stage,String home,String away,
                 Integer homeGoals,Integer awayGoals,Map<String,String> details){
        boolean played(){return homeGoals!=null && awayGoals!=null;}
        boolean has(String t){return t.isEmpty()||home.equals(t)||away.equals(t);}
    }
    record Player(String name,String nation,String club,Map<String,String> attributes){}
    final List<Player> players=new ArrayList<>();
    final List<Match> raw=new ArrayList<>(), matches=new ArrayList<>();
    static Integer score(String s){return s.matches("[0-9]+(\\.0)?")?(int)Double.parseDouble(s):null;}
    final Map<String,List<Match>> fixtures=new HashMap<>();
    Soccer() throws IOException {
        load("league","Brasileirao_Matches",0,1,3,5,6,7,8);
        load("history","novo_campeonato_brasileiro",1,4,5,6,7,2,3);
        load("cup","Brazilian_Cup_Matches",1,2,3,4,5,6,0);
        load("lib","Libertadores_Matches",0,1,2,3,4,5,6);
        load("extended","BR-Football-Dataset",12,1,4,2,3,-1,-1);
        load("fifa","fifa_data");
        // Prefer local fixture dates and rounds. Fill missing results from extended data.
        Map<String,Integer> league=new HashMap<>();
        Map<String,Integer> cup=new HashMap<>();
        for(Match m:raw){
            String pair=m.home+"|"+m.away;
            if(m.competition.equals("Serie A")){
                if(m.source.equals("extended") && Integer.parseInt(m.season)<2023 && !league.containsKey(pair+m.season))continue;
                Integer i=league.putIfAbsent(pair+m.season,matches.size());
                if(i!=null){
                    Match old=matches.get(i);
                    if(!old.played()&&m.played())matches.set(i,new Match(m.source,old.date,old.competition,old.season,old.stage,old.home,old.away,m.homeGoals,m.awayGoals,m.details));
                    continue;
                }
            }
            if(m.source.equals("cup")){
                for(int d=-1;d<=1;d++)cup.put(pair+LocalDate.parse(m.date).plusDays(d),matches.size());
            }
            if(m.source.equals("extended")&&m.competition.equals("Copa do Brasil")){
                Integer i=cup.get(pair+m.date);
                if(i!=null){
                    if(!matches.get(i).played())matches.set(i,m);
                    continue;
                }
            }
            matches.add(m);
        }
        // Later cup seasons have no round column. Infer a final only for
        // reciprocal closing legs after the last labeled round.
        Map<String,List<Integer>> legs=new HashMap<>();
        for(int i=0;i<matches.size();i++){
            Match m=matches.get(i);
            if(m.competition.equals("Copa do Brasil")&&m.season.compareTo("2021")>=0)
                legs.computeIfAbsent(m.season,k->new ArrayList<>()).add(i);
        }
        for(var ids:legs.values()){
            ids.sort(Comparator.comparing(i->matches.get(i).date,Comparator.reverseOrder()));
            if(ids.size()<2)continue;
            Match x=matches.get(ids.get(0)),y=matches.get(ids.get(1));
            if(x.home.equals(y.away)&&x.away.equals(y.home)){
                for(int i:ids.subList(0,2)){
                    Match m=matches.get(i);
                    m.details.put("stageBasis","inferred from closing legs");
                    matches.set(i,new Match(m.source,m.date,m.competition,m.season,"final",m.home,m.away,m.homeGoals,m.awayGoals,m.details));
                }
            }
        }
        for(Match m:matches){
            fixtures.computeIfAbsent(m.home,k->new ArrayList<>()).add(m);
            fixtures.computeIfAbsent(m.away,k->new ArrayList<>()).add(m);
        }
    }
    void load(String source,String file,int... ix)throws IOException{
        try(var in=Files.newBufferedReader(Path.of("data/kaggle/"+file+".csv"))){
            var keys=csv(in.readLine());
            String line;
            while((line=in.readLine())!=null){
                var row=csv(line);
                Map<String,String> data=new LinkedHashMap<>();
                for(int i=0;i<row.size();i++)if(!row.get(i).isBlank()&&(!source.equals("fifa")||i>0&&!row.get(i).startsWith("http")))data.put(keys.get(i),row.get(i));
                if(source.equals("fifa")){
                    players.add(new Player(fold(row.get(2)),fold(row.get(5)),team(row.get(9)),data));
                    continue;
                }
                String day=date(row.get(ix[0]));
                String comp=switch(source){case "cup"->"Copa do Brasil";case "lib"->"Libertadores";case "extended"->row.get(0);default->"Serie A";};
                String season=ix[5]<0?day.substring(0,4):row.get(ix[5]);
                if(ix[5]<0&&day.startsWith("2021-0")&&day.compareTo("2021-03-08")<=0)season="2020";
                String stage=ix[6]<0?"":row.get(ix[6]);
                if(source.equals("cup")&&stage.equals(switch(season){case "2012"->"6";case "2016"->"7";default->"8";}))stage="final";
                raw.add(new Match(source,day,comp,season,stage,team(row.get(ix[1])),team(row.get(ix[2])),score(row.get(ix[3])),score(row.get(ix[4])),data));
            }
        }
    }
    static class Stats {
        int played,wins,draws,losses,goalsFor,goalsAgainst,points,goalDifference;
        double winRatePercent,averageTotalGoals;
        void add(int f,int a){
            played++;
            if(f>a)wins++;else if(f==a)draws++;else losses++;
            goalsFor+=f;goalsAgainst+=a;
            points=3*wins+draws;
            goalDifference=goalsFor-goalsAgainst;
            winRatePercent=100.0*wins/played;
            averageTotalGoals=(double)(goalsFor+goalsAgainst)/played;
        }
    }
    static final List<Set<String>> rivals=Stream.of("flamengo fluminense botafogo vasco","palmeiras santos corinthians sao_paulo",
        "gremio internacional","atletico_mg cruzeiro","bahia vitoria","fortaleza ceara","athletico coritiba","sport nautico santa_cruz")
        .map(s->Arrays.stream(s.split(" ")).map(t->t.replace('_',' ')).collect(Collectors.toSet())).toList();
    static String get(JsonObject a,String k){return a.has(k)?a.get(k).getAsString().strip():"";}
    static boolean eq(String filter,String value){return filter.isEmpty()||filter.equalsIgnoreCase(value);}
    static Object page(List<?> rows,JsonObject a){
        int offset=a.has("offset")?a.get("offset").getAsInt():0;
        int limit=a.has("limit")?a.get("limit").getAsInt():20;
        if(limit<1||limit>100||offset<0)throw new IllegalArgumentException("limit 1-100, offset >=0");
        return Map.of("total",rows.size(),"rows",rows.stream().skip(offset).limit(limit).toList());
    }
    Object players(JsonObject a){
        String name=fold(get(a,"name")),club=team(get(a,"club")),nation=fold(get(a,"nationality")),pos=get(a,"position").toUpperCase(Locale.ROOT);
        var rows=players.stream().filter(p->p.name.contains(name)&&p.club.contains(club)&&eq(nation.equals("brazilian")?"brazil":nation,p.nation))
            .map(Player::attributes).filter(p->{
                String v=p.getOrDefault("Position","");
                return pos.equals("FORWARD")?v.matches("ST|[LR]?F|CF|LW|RW|LS|RS"):eq(pos,v);
            }).sorted(Comparator.comparingInt(p->-Integer.parseInt(p.get("Overall")))).toList();
        return page(rows,a);
    }
    Object query(String tool,JsonObject a){
        if(tool.equals("players"))return players(a);
        if(tool.equals("club")){
            if(get(a,"team").isEmpty())throw new IllegalArgumentException("Provide a team");
            JsonObject filters=a.deepCopy();
            filters.addProperty("club",get(a,"team"));
            return Map.of("fifaSnapshot",players(filters),"results",query("statistics",a),"fixtures",query("matches",a));
        }
        String t=team(get(a,"team")),opp=team(get(a,"opponent")),venue=get(a,"venue"),comp=competition(get(a,"competition"));
        String source=get(a,"source"),year=get(a,"season"),stage=get(a,"stage"),order=get(a,"sort");
        String start=get(a,"from"),end=get(a,"to");
        if(!start.isEmpty())start=date(start);
        if(!end.isEmpty())end=date(end);
        if(!end.isEmpty()&&start.compareTo(end)>0)throw new IllegalArgumentException("Invalid date range");
        if(!opp.isEmpty()&&(t.isEmpty()||opp.equals(t)))throw new IllegalArgumentException("Specify two different teams");
        List<Match> found=new ArrayList<>();
        Map<String,Stats> table=new TreeMap<>();
        Stats home=new Stats();
        List<Match> candidates=source.isEmpty()?(t.isEmpty()?matches:fixtures.getOrDefault(t,List.of())):raw;
        for(Match m:candidates){
            if(!eq(source,m.source)||!eq(comp,m.competition)||!eq(year,m.season)||!eq(stage,m.stage)
                ||!m.has(t)||!m.has(opp)||m.date.compareTo(start)<0||(!end.isEmpty()&&(m.date.isEmpty()||m.date.compareTo(end)>0)))continue;
            if(!t.isEmpty()&&(venue.equals("home")&&!t.equals(m.home)||venue.equals("away")&&!t.equals(m.away)))continue;
            if(a.has("derby")&&a.get("derby").getAsBoolean()&&rivals.stream().noneMatch(r->r.contains(m.home)&&r.contains(m.away)))continue;
            if(order.equals("margin")&&!m.played())continue;
            found.add(m);
            if(!m.played())continue;
            home.add(m.homeGoals,m.awayGoals);
            for(boolean first:new boolean[]{true,false}){
                String club=first?m.home:m.away;
                if(!eq(t,club)||!eq(venue,first?"home":"away"))continue;
                String group=switch(get(a,"groupBy")){
                    case "season"->m.season;
                    case "competition"->m.competition;
                    case "venue"->first?"home":"away";
                    default->"";
                };
                Stats stats=table.computeIfAbsent((club+" "+group).strip(),k->new Stats());
                stats.add(first?m.homeGoals:m.awayGoals,first?m.awayGoals:m.homeGoals);
            }
        }
        if(tool.equals("matches")){
            Comparator<Match> byDate=Comparator.comparing(Match::date).reversed();
            found.sort(switch(order){
                case "oldest"->byDate.reversed();
                case "margin"->Comparator.comparingInt((Match m)->-Math.abs(m.homeGoals-m.awayGoals)).thenComparing(byDate);
                default->byDate;
            });
            return page(found,a);
        }
        Comparator<Stats> ranking=switch(order){
            case "goals"->Comparator.comparingInt(s->s.goalsFor);
            case "winRate"->Comparator.comparingDouble(s->s.winRatePercent);
            default->Comparator.comparingInt((Stats s)->s.points).thenComparingInt(s->s.wins)
                .thenComparingInt(s->s.goalDifference).thenComparingInt(s->s.goalsFor);
        };
        int min=a.has("minPlayed")?a.get("minPlayed").getAsInt():1;
        var rows=table.entrySet().stream().filter(e->e.getValue().played>=min)
            .sorted(Map.Entry.comparingByValue(ranking.reversed())).toList();
        var ranked=IntStream.range(0,rows.size()).mapToObj(i->Map.of(
            "position",i+1,"teamAndGroup",rows.get(i).getKey(),"stats",rows.get(i).getValue())).toList();
        return Map.of("fixtures",found.size(),"homeSideTotals",home,"ranking",page(ranked,a),
            "basis","Recorded scores only. 3 points per win, no disciplinary adjustments. Check played counts before inferring titles or relegation.");
    }
    static final Map<String,String> descriptions=Map.of(
        "club","Provide team to combine match history and record with FIFA club search. Season filters matches only.",
        "matches","Fixtures and scores, newest first. Use team and opponent for head-to-head. Derby covers selected major regional rivalries. Source selects original records instead of merged fixtures.",
        "statistics","Team records and standings. For standings specify season and competition without team. Home side totals summarize all filtered games. For trends group a team by season. No individual scorer data.",
        "players","FIFA snapshot by partial name, club substring, nationality and position, highest overall first. Use a match team as club to find related players. Coverage is incomplete.");
    static Map<String,Object> schema(String tool){
        Map<String,Object> fields=new LinkedHashMap<>();
        String names=tool.equals("players")?"name nationality club position":"team opponent competition stage from to source venue";
        for(String k:names.split(" "))fields.put(k,Map.of("type","string","description",switch(k){
            case "competition"->"Serie A (Brasileirão), Serie B, Serie C, Copa do Brasil or Libertadores";
            case "from","to"->"Inclusive YYYY-MM-DD";
            case "position"->"FIFA code or forward";
            case "stage"->"Round number or stage such as final, semifinals, quarterfinals, round of 16, group stage";
            default->k;
        }));
        if(!tool.equals("players")){
            fields.put("season",Map.of("type","integer"));
            fields.put("derby",Map.of("type","boolean"));
            fields.put("source",options("league","history","cup","lib","extended"));
            fields.put("venue",options("home","away"));
            if(tool.equals("statistics")){
                fields.put("sort",options("points","winRate","goals"));
                fields.put("groupBy",options("season","competition","venue"));
                fields.put("minPlayed",Map.of("type","integer","minimum",1));
            }else fields.put("sort",options("newest","oldest","margin"));
        }
        fields.put("limit",Map.of("type","integer","minimum",1,"maximum",100));
        fields.put("offset",Map.of("type","integer","minimum",0));
        return fields;
    }
    static Object options(String... values){return Map.of("type","string","enum",values);}
    Object call(JsonObject params){
        String tool=get(params,"name");
        try{
            if(!descriptions.containsKey(tool))throw new IllegalArgumentException("Unknown tool");
            JsonObject args=params.has("arguments")?params.getAsJsonObject("arguments"):new JsonObject();
            var fields=schema(tool);
            for(String key:args.keySet()){
                JsonObject def=json.toJsonTree(fields.get(key)).getAsJsonObject();
                JsonPrimitive v=args.get(key).getAsJsonPrimitive();
                boolean valid=switch(get(def,"type")){
                    case "integer"->v.isNumber()&&v.getAsString().matches("[0-9]{1,9}")&&(!def.has("minimum")||v.getAsInt()>=def.get("minimum").getAsInt());
                    case "boolean"->v.isBoolean();
                    default->v.isString()&&(!def.has("enum")||def.getAsJsonArray("enum").contains(v));
                };
                if(!valid)throw new IllegalArgumentException("Invalid "+key);
            }
            return content(json.toJson(query(tool,args)),false);
        }catch(RuntimeException e){return content("Invalid arguments. "+e.getMessage(),true);}
    }
    static Object content(String text,boolean error){return Map.of("content",List.of(Map.of("type","text","text",text)),"isError",error);}
    String respond(String line){
        JsonObject out=new JsonObject();
        out.addProperty("jsonrpc","2.0");
        out.add("id",JsonNull.INSTANCE);
        int code=-32700;
        try{
            JsonElement input=JsonParser.parseString(line);
            code=-32600;
            JsonObject req=input.getAsJsonObject();
            if(!get(req,"jsonrpc").equals("2.0")||!req.has("method"))throw new IllegalArgumentException();
            if(!req.has("id"))return null;
            out.add("id",req.get("id"));
            code=-32602;
            var params=req.has("params")?req.getAsJsonObject("params"):new JsonObject();
            Object result=switch(get(req,"method")){
                case "initialize"->{
                    String version=get(params,"protocolVersion");
                    yield Map.of("protocolVersion",List.of("2024-11-05","2025-03-26","2025-06-18","2025-11-25").contains(version)?version:"2025-06-18",
                        "capabilities",Map.of("tools",Map.of()),"serverInfo",Map.of("name","brazil-soccer","version","1.0"));
                }
                case "ping"->Map.of();
                case "tools/list"->Map.of("tools",descriptions.entrySet().stream().map(e->Map.of("name",e.getKey(),"description",e.getValue(),
                    "inputSchema",Map.of("type","object","properties",schema(e.getKey()),"additionalProperties",false))).toList());
                case "tools/call"->call(params);
                default->{code=-32601;throw new IllegalArgumentException();}
            };
            out.add("result",json.toJsonTree(result));
        }catch(RuntimeException e){out.add("error",json.toJsonTree(Map.of("code",code,"message",switch(code){
            case -32700->"Parse error";case -32601->"Method not found";case -32602->"Invalid params";default->"Invalid request";})));}
        return json.toJson(out);
    }
    public static void main(String[] args)throws IOException{
        Soccer soccer=new Soccer();
        var reader=new BufferedReader(new InputStreamReader(System.in,UTF_8));
        var writer=new PrintWriter(System.out,true,UTF_8);
        String line;
        while((line=reader.readLine())!=null){
            String response=soccer.respond(line);
            if(response!=null)writer.println(response);
        }
    }
}
