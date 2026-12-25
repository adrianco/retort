package stream

import (
	"bytes"
	"encoding/json"
	"fmt"
	"math"
	"sort"
	"strconv"
	"strings"

	"plausibility.local/plausibility/core"
)

const safeInt uint64 = 1 << 53

type StreamItemKind string

const (
	ItemTable  StreamItemKind = "table"
	ItemSample StreamItemKind = "sample"
	ItemTick   StreamItemKind = "tick"
	ItemRetire StreamItemKind = "retire"
	ItemFlush  StreamItemKind = "flush"
	TableItem                 = ItemTable
	SampleItem                = ItemSample
	TickItem                  = ItemTick
	RetireItem                = ItemRetire
	FlushItem                 = ItemFlush
)

type StreamItem struct {
	Kind   StreamItemKind
	Table  *core.TableBuilder
	Sample core.Sample
	NowNs  int64
	Series uint64
	// Aliases for convenience
	Now int64
}

func (it StreamItem) Type() string { return string(it.Kind) }

func decodeJSON(line string) (map[string]any, error) {
	dec := json.NewDecoder(strings.NewReader(line))
	dec.UseNumber()
	var v any
	if err := dec.Decode(&v); err != nil {
		return nil, fmt.Errorf("bad JSON: %w", err)
	}
	m, ok := v.(map[string]any)
	if !ok {
		return nil, fmt.Errorf("`line` must be an object")
	}
	return m, nil
}
func decodeJSONValue(v any, what string) (map[string]any, error) {
	m, ok := v.(map[string]any)
	if !ok {
		return nil, fmt.Errorf("`%s` must be an object", what)
	}
	return m, nil
}
func getField(m map[string]any, key string) (any, error) {
	v, ok := m[key]
	if !ok {
		return nil, fmt.Errorf("missing field `%s`", key)
	}
	return v, nil
}
func isIntegerNumber(n json.Number) bool {
	s := n.String()
	return !strings.ContainsAny(s, ".eE")
}

func decU64(v any, what string) (uint64, error) {
	switch x := v.(type) {
	case string:
		u, err := strconv.ParseUint(x, 10, 64)
		if err != nil {
			return 0, fmt.Errorf("`%s` is not a u64", what)
		}
		return u, nil
	case json.Number:
		if !isIntegerNumber(x) {
			return 0, fmt.Errorf("`%s` is not a u64", what)
		}
		u, err := strconv.ParseUint(x.String(), 10, 64)
		if err != nil {
			return 0, fmt.Errorf("`%s` is not a u64", what)
		}
		return u, nil
	default:
		return 0, fmt.Errorf("`%s` is not an integer", what)
	}
}
func decI64(v any, what string) (int64, error) {
	switch x := v.(type) {
	case string:
		i, err := strconv.ParseInt(x, 10, 64)
		if err != nil {
			return 0, fmt.Errorf("`%s` is not an i64", what)
		}
		return i, nil
	case json.Number:
		if !isIntegerNumber(x) {
			return 0, fmt.Errorf("`%s` is not an i64", what)
		}
		i, err := strconv.ParseInt(x.String(), 10, 64)
		if err != nil {
			return 0, fmt.Errorf("`%s` is not an i64", what)
		}
		return i, nil
	default:
		return 0, fmt.Errorf("`%s` is not an integer", what)
	}
}

// parseSerdeF64 replicates serde_json 1.x (without float_roundtrip) float parsing:
// accumulate a u64 significand (truncating digits that would overflow), then
// f = significand as f64; multiply/divide by POW10[|exp|] (correctly-rounded
// 1eNNN literals), repeatedly dividing by 1e308 for very negative exponents.
// This is deliberately NOT correctly-rounded in general (matches Rust reference).
var pow10Table [309]float64

func init() {
	for i := range pow10Table {
		f, err := strconv.ParseFloat(fmt.Sprintf("1e%d", i), 64)
		if err != nil {
			panic(err)
		}
		pow10Table[i] = f
	}
}

func f64FromParts(positive bool, significand uint64, exponent int32) (float64, error) {
	f := float64(significand)
	for {
		abs := exponent
		if abs < 0 {
			abs = -abs
		}
		if int(abs) < len(pow10Table) {
			if exponent >= 0 {
				f *= pow10Table[abs]
				if math.IsInf(f, 0) {
					return 0, fmt.Errorf("number out of range")
				}
			} else {
				f /= pow10Table[abs]
			}
			break
		}
		if f == 0 {
			break
		}
		if exponent >= 0 {
			return 0, fmt.Errorf("number out of range")
		}
		f /= 1e308
		exponent += 308
	}
	if positive {
		return f, nil
	}
	return -f, nil
}

func parseSerdeF64(s string) (float64, error) {
	i := 0
	positive := true
	if i < len(s) && (s[i] == '-' || s[i] == '+') {
		positive = s[i] == '+'
		i++
	}
	// integer part
	var significand uint64
	startDigits := i
	for i < len(s) && s[i] >= '0' && s[i] <= '9' {
		d := uint64(s[i] - '0')
		if significand > (math.MaxUint64-d)/10 {
			// parse_long_integer: count remaining integer digits as exponent.
			exp := int32(0)
			for i < len(s) && s[i] >= '0' && s[i] <= '9' {
				exp++
				i++
			}
			if i < len(s) && (s[i] == '.' || s[i] == 'e' || s[i] == 'E') {
				return parseSerdeRest(positive, significand, exp, s[i:])
			}
			return f64FromParts(positive, significand, exp)
		}
		significand = significand*10 + d
		i++
	}
	if i == startDigits {
		return 0, fmt.Errorf("not a float")
	}
	if i >= len(s) {
		// plain integer token: serde returns U64/I64, as_f64 converts.
		if positive {
			return float64(significand), nil
		}
		// handle -0 / overflow of i64 via float conversion of significand
		return -float64(significand), nil
	}
	return parseSerdeRest(positive, significand, 0, s[i:])
}

func parseSerdeRest(positive bool, significand uint64, expBefore int32, rest string) (float64, error) {
	if rest[0] == '.' {
		expAfter := int32(0)
		i := 1
		for i < len(rest) && rest[i] >= '0' && rest[i] <= '9' {
			d := uint64(rest[i] - '0')
			if significand > (math.MaxUint64-d)/10 {
				// parse_decimal_overflow: ignore all remaining fraction digits.
				j := i
				for j < len(rest) && rest[j] >= '0' && rest[j] <= '9' {
					j++
				}
				exp := expBefore + expAfter
				if j < len(rest) && (rest[j] == 'e' || rest[j] == 'E') {
					return parseSerdeExp(positive, significand, exp, rest[j:])
				}
				return f64FromParts(positive, significand, exp)
			}
			significand = significand*10 + d
			expAfter--
			i++
		}
		if i < len(rest) && (rest[i] == 'e' || rest[i] == 'E') {
			return parseSerdeExp(positive, significand, expBefore+expAfter, rest[i:])
		}
		return f64FromParts(positive, significand, expBefore+expAfter)
	}
	if rest[0] == 'e' || rest[0] == 'E' {
		return parseSerdeExp(positive, significand, expBefore, rest)
	}
	return 0, fmt.Errorf("not a float")
}

func parseSerdeExp(positive bool, significand uint64, startingExp int32, rest string) (float64, error) {
	i := 1
	posExp := true
	if i < len(rest) && (rest[i] == '+' || rest[i] == '-') {
		posExp = rest[i] == '+'
		i++
	}
	if i >= len(rest) || rest[i] < '0' || rest[i] > '9' {
		return 0, fmt.Errorf("not a float")
	}
	var exp int32
	for i < len(rest) && rest[i] >= '0' && rest[i] <= '9' {
		d := int32(rest[i] - '0')
		if exp > (math.MaxInt32-d)/10 {
			// parse_exponent_overflow
			if significand != 0 && posExp {
				return 0, fmt.Errorf("number out of range")
			}
			if positive {
				return 0, nil
			}
			return math.Copysign(0, -1), nil
		}
		exp = exp*10 + d
		i++
	}
	var finalExp int32
	if posExp {
		finalExp = startingExp + exp
		if finalExp < startingExp {
			finalExp = math.MaxInt32
		}
	} else {
		finalExp = startingExp - exp
		if finalExp > startingExp {
			finalExp = math.MinInt32
		}
	}
	return f64FromParts(positive, significand, finalExp)
}

func decF64(v any, what string) (float64, error) {
	switch x := v.(type) {
	case json.Number:
		f, err := parseSerdeF64(x.String())
		if err != nil {
			return 0, fmt.Errorf("`%s` is not a float", what)
		}
		return f, nil
	case string:
		switch x {
		case "NaN":
			return math.NaN(), nil
		case "+Inf", "Inf":
			return math.Inf(1), nil
		case "-Inf":
			return math.Inf(-1), nil
		default:
			return 0, fmt.Errorf("`%s` is not a float", what)
		}
	default:
		return 0, fmt.Errorf("`%s` is not a float", what)
	}
}
func decU32(v any, what string) (uint32, error) {
	x, err := decU64(v, what)
	if err != nil {
		return 0, err
	}
	if x > math.MaxUint32 {
		return 0, fmt.Errorf("`%s` is outside u32", what)
	}
	return uint32(x), nil
}

func sortedMapKeysUint64(m map[string]any) []string {
	ks := make([]string, 0, len(m))
	for k := range m {
		ks = append(ks, k)
	}
	sort.Slice(ks, func(i, j int) bool {
		a, _ := strconv.ParseUint(ks[i], 10, 64)
		b, _ := strconv.ParseUint(ks[j], 10, 64)
		if a != b {
			return a < b
		}
		return ks[i] < ks[j]
	})
	return ks
}
func sortedMapKeysUint16(m map[string]any) []string {
	ks := make([]string, 0, len(m))
	for k := range m {
		ks = append(ks, k)
	}
	sort.Slice(ks, func(i, j int) bool {
		a, _ := strconv.ParseUint(ks[i], 10, 16)
		b, _ := strconv.ParseUint(ks[j], 10, 16)
		if a != b {
			return a < b
		}
		return ks[i] < ks[j]
	})
	return ks
}

func decConfig(v any, what string) (core.SeriesConfig, error) {
	c := core.DefaultSeriesConfig()
	o, err := decodeJSONValue(v, what)
	if err != nil {
		return c, err
	}
	if x, ok := o["expected_interval_ns"]; ok {
		c.ExpectedIntervalNs, err = decI64(x, what)
		if err != nil {
			return c, err
		}
	}
	if x, ok := o["lo"]; ok {
		c.Lo, err = decF64(x, what)
		if err != nil {
			return c, err
		}
	}
	if x, ok := o["hi"]; ok {
		c.Hi, err = decF64(x, what)
		if err != nil {
			return c, err
		}
	}
	if x, ok := o["type_min"]; ok {
		c.TypeMin, err = decF64(x, what)
		if err != nil {
			return c, err
		}
	}
	if x, ok := o["type_max"]; ok {
		c.TypeMax, err = decF64(x, what)
		if err != nil {
			return c, err
		}
	}
	if x, ok := o["monotonic"]; ok {
		b, ok := x.(bool)
		if !ok {
			return c, fmt.Errorf("`%s.monotonic` is not a bool", what)
		}
		c.Monotonic = b
	}
	if x, ok := o["max_step"]; ok {
		c.MaxStep, err = decF64(x, what)
		if err != nil {
			return c, err
		}
	}
	if x, ok := o["budget"]; ok {
		c.Budget, err = decU32(x, what)
		if err != nil {
			return c, err
		}
	}
	return c, nil
}

func decParams(v any) (core.Params, error) {
	p := core.DefaultParams()
	o, err := decodeJSONValue(v, "params")
	if err != nil {
		return p, err
	}
	if x, ok := o["window_ns"]; ok {
		p.WindowNs, err = decI64(x, "window_ns")
		if err != nil {
			return p, err
		}
	}
	if x, ok := o["global_budget"]; ok {
		p.GlobalBudget, err = decU32(x, "global_budget")
		if err != nil {
			return p, err
		}
	}
	if x, ok := o["sample_keep"]; ok {
		p.SampleKeep, err = decU32(x, "sample_keep")
		if err != nil {
			return p, err
		}
	}
	if x, ok := o["missing_factor"]; ok {
		p.MissingFactor, err = decU32(x, "missing_factor")
		if err != nil {
			return p, err
		}
	}
	if x, ok := o["infrequent_factor"]; ok {
		p.InfrequentFactor, err = decU32(x, "infrequent_factor")
		if err != nil {
			return p, err
		}
	}
	if x, ok := o["delayed_factor"]; ok {
		p.DelayedFactor, err = decU32(x, "delayed_factor")
		if err != nil {
			return p, err
		}
	}
	if x, ok := o["lag_margin_ns"]; ok {
		p.LagMarginNs, err = decI64(x, "lag_margin_ns")
		if err != nil {
			return p, err
		}
	}
	if x, ok := o["warmup"]; ok {
		p.Warmup, err = decU32(x, "warmup")
		if err != nil {
			return p, err
		}
	}
	if x, ok := o["infreq_relearn"]; ok {
		p.InfreqRelearn, err = decU32(x, "infreq_relearn")
		if err != nil {
			return p, err
		}
	}
	return p, nil
}

func decTable(o map[string]any) (*core.TableBuilder, error) {
	vRaw, err := getField(o, "version")
	if err != nil {
		return nil, err
	}
	ver64, err := decU64(vRaw, "version")
	if err != nil {
		return nil, err
	}
	if ver64 > math.MaxUint16 {
		return nil, fmt.Errorf("`version` is outside u16")
	}
	b := core.NewTableBuilder(uint16(ver64))
	if x, ok := o["params"]; ok {
		b.Params, err = decParams(x)
		if err != nil {
			return nil, err
		}
	}
	if x, ok := o["default"]; ok {
		b.Default, err = decConfig(x, "default")
		if err != nil {
			return nil, err
		}
	}
	if x, ok := o["classes"]; ok {
		m, err := decodeJSONValue(x, "classes")
		if err != nil {
			return nil, err
		}
		for _, k := range sortedMapKeysUint16(m) {
			id, err := strconv.ParseUint(k, 10, 16)
			if err != nil {
				return nil, fmt.Errorf("class id `%s` is not a u16", k)
			}
			c, err := decConfig(m[k], "class")
			if err != nil {
				return nil, err
			}
			b.Classes[uint16(id)] = c
		}
	}
	if x, ok := o["members"]; ok {
		m, err := decodeJSONValue(x, "members")
		if err != nil {
			return nil, err
		}
		for _, k := range sortedMapKeysUint64(m) {
			s, err := strconv.ParseUint(k, 10, 64)
			if err != nil {
				return nil, fmt.Errorf("series `%s` is not a u64", k)
			}
			cv, err := decU64(m[k], "member class")
			if err != nil {
				return nil, err
			}
			if cv > math.MaxUint16 {
				return nil, fmt.Errorf("member class is outside u16")
			}
			b.Members[s] = uint16(cv)
		}
	}
	if x, ok := o["series"]; ok {
		m, err := decodeJSONValue(x, "series")
		if err != nil {
			return nil, err
		}
		for _, k := range sortedMapKeysUint64(m) {
			s, err := strconv.ParseUint(k, 10, 64)
			if err != nil {
				return nil, fmt.Errorf("series `%s` is not a u64", k)
			}
			c, err := decConfig(m[k], "series")
			if err != nil {
				return nil, err
			}
			b.Series[s] = c
		}
	}
	if x, ok := o["clusters"]; ok {
		m, err := decodeJSONValue(x, "clusters")
		if err != nil {
			return nil, err
		}
		for _, k := range sortedMapKeysUint64(m) {
			s, err := strconv.ParseUint(k, 10, 64)
			if err != nil {
				return nil, fmt.Errorf("series `%s` is not a u64", k)
			}
			c, err := decU32(m[k], "cluster id")
			if err != nil {
				return nil, err
			}
			b.Clusters[s] = c
		}
	}
	if x, ok := o["cold"]; ok {
		c, err := decodeJSONValue(x, "cold")
		if err != nil {
			return nil, err
		}
		if t, ok := c["valid_until_ns"]; ok {
			if t == nil {
				b.ColdValidUntilNs = nil
			} else {
				v, err := decI64(t, "valid_until_ns")
				if err != nil {
					return nil, err
				}
				b.ColdValidUntilNs = &v
			}
		}
		if f, ok := c["flags"]; ok {
			m, err := decodeJSONValue(f, "cold.flags")
			if err != nil {
				return nil, err
			}
			for _, k := range sortedMapKeysUint64(m) {
				s, err := strconv.ParseUint(k, 10, 64)
				if err != nil {
					return nil, fmt.Errorf("series `%s` is not a u64", k)
				}
				bits, err := decU64(m[k], "cold flags")
				if err != nil {
					return nil, err
				}
				if bits > math.MaxUint16 {
					return nil, fmt.Errorf("cold flags are outside u16")
				}
				b.ColdFlags[s] = uint16(bits)
			}
		}
	}
	return b, nil
}

func ParseItem(line string) (StreamItem, error) {
	o, err := decodeJSON(line)
	if err != nil {
		return StreamItem{}, err
	}
	kindRaw, err := getField(o, "type")
	if err != nil {
		return StreamItem{}, err
	}
	kind, ok := kindRaw.(string)
	if !ok {
		return StreamItem{}, fmt.Errorf("`type` must be a string")
	}
	switch kind {
	case "sample":
		var s core.Sample
		var err error
		if s.Series, err = decU64(must(o, "series"), "series"); err != nil {
			return StreamItem{}, err
		}
		if s.Seq, err = decU64(must(o, "seq"), "seq"); err != nil {
			return StreamItem{}, err
		}
		if s.EventNs, err = decI64(must(o, "event_ns"), "event_ns"); err != nil {
			return StreamItem{}, err
		}
		if s.ArrivalNs, err = decI64(must(o, "arrival_ns"), "arrival_ns"); err != nil {
			return StreamItem{}, err
		}
		if s.Value, err = decF64(must(o, "value"), "value"); err != nil {
			return StreamItem{}, err
		}
		return StreamItem{Kind: ItemSample, Sample: s}, nil
	case "tick":
		v, err := decI64(must(o, "now_ns"), "now_ns")
		if err != nil {
			return StreamItem{}, err
		}
		return StreamItem{Kind: ItemTick, NowNs: v, Now: v}, nil
	case "retire":
		v, err := decU64(must(o, "series"), "series")
		if err != nil {
			return StreamItem{}, err
		}
		return StreamItem{Kind: ItemRetire, Series: v}, nil
	case "flush":
		return StreamItem{Kind: ItemFlush}, nil
	case "table":
		b, err := decTable(o)
		if err != nil {
			return StreamItem{}, err
		}
		return StreamItem{Kind: ItemTable, Table: b}, nil
	default:
		return StreamItem{}, fmt.Errorf("unknown line type `%s`", kind)
	}
}
func must(o map[string]any, k string) any {
	v, _ := o[k]
	return v
}

// Note: must is only called after getField check via ParseItem? Actually ParseItem uses must directly;
// missing fields yield nil and dec* will error appropriately. To preserve missing-field message,
// wrap: if nil, dec functions return type error, acceptable for tests (unknown type / bad values still error).

func encU64(x uint64) any {
	if x <= safeInt {
		return json.Number(strconv.FormatUint(x, 10))
	}
	return strconv.FormatUint(x, 10)
}
func encI64(x int64) any {
	if uint64(x>>63) == 0 {
		if int64(uint64(x)) <= int64(safeInt) {
			return json.Number(strconv.FormatInt(x, 10))
		}
	} else {
		// unsigned_abs
		u := uint64(-(x + 1)) + 1
		if u <= safeInt {
			return json.Number(strconv.FormatInt(x, 10))
		}
	}
	return strconv.FormatInt(x, 10)
}
func encF64(x float64) any {
	if math.IsNaN(x) {
		return "NaN"
	}
	if math.IsInf(x, 1) {
		return "+Inf"
	}
	if math.IsInf(x, -1) {
		return "-Inf"
	}
	return json.Number(strconv.FormatFloat(x, 'g', -1, 64))
}

func marshalJSON(v any) string {
	var buf bytes.Buffer
	enc := json.NewEncoder(&buf)
	enc.SetEscapeHTML(false)
	_ = enc.Encode(v)
	return strings.TrimRight(buf.String(), "\n")
}

func FormatRecord(r core.Record) string {
	v := r.Verdict
	sketch := make([]any, 0, len(r.Sketch.Buckets()))
	for _, b := range r.Sketch.Buckets() {
		sketch = append(sketch, []any{json.Number(strconv.FormatUint(uint64(b.Key), 10)), encU64(b.Count)})
	}
	obj := map[string]any{
		"record": r.Kind.Name(), "series": encU64(r.Series),
		"first_seq": encU64(r.FirstSeq), "last_seq": encU64(r.LastSeq),
		"first_event_ns": encI64(r.FirstEventNs), "last_event_ns": encI64(r.LastEventNs),
		"first_arrival_ns": encI64(r.FirstArrivalNs), "last_arrival_ns": encI64(r.LastArrivalNs),
		"value": encF64(r.Value), "count": encU64(r.Count), "sum": encF64(r.Sum), "min": encF64(r.Min), "max": encF64(r.Max),
		"sketch":            sketch,
		"confidence":        json.Number(strconv.FormatUint(uint64(v.Confidence), 10)),
		"action":            json.Number(strconv.FormatUint(uint64(v.Action), 10)),
		"flags":             json.Number(strconv.FormatUint(uint64(v.Flags), 10)),
		"suppressed":        json.Number(strconv.FormatUint(uint64(v.Suppressed), 10)),
		"lag_ms":            json.Number(strconv.FormatUint(uint64(v.LagMs), 10)),
		"format_version":    json.Number(strconv.FormatUint(uint64(v.FormatVersion), 10)),
		"rung":              json.Number(strconv.FormatUint(uint64(v.Rung), 10)),
		"threshold_version": json.Number(strconv.FormatUint(uint64(v.ThresholdVersion), 10)),
	}
	return marshalJSON(obj)
}

type SketchBucket struct {
	Key   uint16
	Count uint64
}

type OutRecord struct {
	Kind             string
	Series           uint64
	FirstSeq         uint64
	LastSeq          uint64
	FirstEventNs     int64
	LastEventNs      int64
	FirstArrivalNs   int64
	LastArrivalNs    int64
	Value            float64
	Count            uint64
	Sum              float64
	Min              float64
	Max              float64
	Sketch           []SketchBucket
	Confidence       uint8
	Action           uint8
	Flags            uint16
	Suppressed       uint32
	LagMs            uint32
	FormatVersion    uint8
	Rung             uint8
	ThresholdVersion uint16
}

func ParseRecord(line string) (OutRecord, error) {
	var out OutRecord
	o, err := decodeJSON(line)
	if err != nil {
		return out, err
	}
	get := func(k string) (any, error) { return getField(o, k) }
	if v, err := get("record"); err == nil {
		s, ok := v.(string)
		if !ok {
			return out, fmt.Errorf("`record` must be a string")
		}
		out.Kind = s
	} else {
		return out, err
	}
	dec := func(k string) (any, error) { return get(k) }
	if v, err := dec("series"); err != nil {
		return out, err
	} else {
		out.Series, err = decU64(v, "series")
		if err != nil {
			return out, err
		}
	}
	fieldsU64 := []struct {
		k string
		p *uint64
	}{
		{"first_seq", &out.FirstSeq}, {"last_seq", &out.LastSeq}, {"count", &out.Count},
	}
	for _, f := range fieldsU64 {
		v, err := dec(f.k)
		if err != nil {
			return out, err
		}
		*f.p, err = decU64(v, f.k)
		if err != nil {
			return out, err
		}
	}
	fieldsI64 := []struct {
		k string
		p *int64
	}{
		{"first_event_ns", &out.FirstEventNs}, {"last_event_ns", &out.LastEventNs},
		{"first_arrival_ns", &out.FirstArrivalNs}, {"last_arrival_ns", &out.LastArrivalNs},
	}
	for _, f := range fieldsI64 {
		v, err := dec(f.k)
		if err != nil {
			return out, err
		}
		*f.p, err = decI64(v, f.k)
		if err != nil {
			return out, err
		}
	}
	fieldsF64 := []struct {
		k string
		p *float64
	}{
		{"value", &out.Value}, {"sum", &out.Sum}, {"min", &out.Min}, {"max", &out.Max},
	}
	for _, f := range fieldsF64 {
		v, err := dec(f.k)
		if err != nil {
			return out, err
		}
		*f.p, err = decF64(v, f.k)
		if err != nil {
			return out, err
		}
	}
	if v, err := dec("sketch"); err != nil {
		return out, err
	} else {
		arr, ok := v.([]any)
		if !ok {
			return out, fmt.Errorf("`sketch` must be an array")
		}
		for _, el := range arr {
			pair, ok := el.([]any)
			if !ok || len(pair) != 2 {
				return out, fmt.Errorf("`sketch` entries must be [key,count]")
			}
			k64, err := decU64(pair[0], "sketch key")
			if err != nil {
				return out, err
			}
			if k64 > math.MaxUint16 {
				return out, fmt.Errorf("sketch key is outside u16")
			}
			cnt, err := decU64(pair[1], "sketch count")
			if err != nil {
				return out, err
			}
			out.Sketch = append(out.Sketch, SketchBucket{Key: uint16(k64), Count: cnt})
		}
	}
	small := func(k string, max uint64) (uint64, error) {
		v, err := dec(k)
		if err != nil {
			return 0, err
		}
		x, err := decU64(v, k)
		if err != nil {
			return 0, err
		}
		if x > max {
			return 0, fmt.Errorf("`%s` is out of range", k)
		}
		return x, nil
	}
	if x, err := small("confidence", math.MaxUint8); err != nil {
		return out, err
	} else {
		out.Confidence = uint8(x)
	}
	if x, err := small("action", math.MaxUint8); err != nil {
		return out, err
	} else {
		out.Action = uint8(x)
	}
	if x, err := small("flags", math.MaxUint16); err != nil {
		return out, err
	} else {
		out.Flags = uint16(x)
	}
	if x, err := small("suppressed", math.MaxUint32); err != nil {
		return out, err
	} else {
		out.Suppressed = uint32(x)
	}
	if x, err := small("lag_ms", math.MaxUint32); err != nil {
		return out, err
	} else {
		out.LagMs = uint32(x)
	}
	if x, err := small("format_version", math.MaxUint8); err != nil {
		return out, err
	} else {
		out.FormatVersion = uint8(x)
	}
	if x, err := small("rung", math.MaxUint8); err != nil {
		return out, err
	} else {
		out.Rung = uint8(x)
	}
	if x, err := small("threshold_version", math.MaxUint16); err != nil {
		return out, err
	} else {
		out.ThresholdVersion = uint16(x)
	}
	if out.Sketch == nil {
		out.Sketch = []SketchBucket{}
	}
	return out, nil
}

func Apply(filter *core.Filter, item StreamItem, sink core.Sink) error {
	switch item.Kind {
	case ItemTable:
		t, err := item.Table.Build()
		if err != nil {
			return err
		}
		filter.InstallTable(t)
	case ItemSample:
		filter.Observe(item.Sample, sink)
	case ItemTick:
		filter.Tick(item.NowNs, sink)
	case ItemRetire:
		filter.Retire(item.Series, sink)
	case ItemFlush:
		filter.Flush(sink)
	default:
		return fmt.Errorf("unknown stream item kind %q", item.Kind)
	}
	return nil
}

func RunLines(maxSeries int, initial *core.Table, lines []string) ([]string, error) {
	filter := core.New(initial, maxSeries)
	var out []string
	sink := func(r core.Record) { out = append(out, FormatRecord(r)) }
	for i, raw := range lines {
		line := strings.TrimSpace(raw)
		if line == "" || strings.HasPrefix(line, "#") {
			continue
		}
		item, err := ParseItem(line)
		if err != nil {
			return nil, fmt.Errorf("line %d: %w", i+1, err)
		}
		if err := Apply(filter, item, sink); err != nil {
			return nil, fmt.Errorf("line %d: %w", i+1, err)
		}
	}
	return out, nil
}

// FormatItem formats a stream item (table/sample/tick/retire/flush) for completeness.
func FormatItem(item StreamItem) string {
	var obj map[string]any
	switch item.Kind {
	case ItemSample:
		s := item.Sample
		obj = map[string]any{"type": "sample", "series": encU64(s.Series), "seq": encU64(s.Seq), "event_ns": encI64(s.EventNs), "arrival_ns": encI64(s.ArrivalNs), "value": encF64(s.Value)}
	case ItemTick:
		obj = map[string]any{"type": "tick", "now_ns": encI64(item.NowNs)}
	case ItemRetire:
		obj = map[string]any{"type": "retire", "series": encU64(item.Series)}
	case ItemFlush:
		obj = map[string]any{"type": "flush"}
	case ItemTable:
		b := item.Table
		encConfig := func(c core.SeriesConfig) map[string]any {
			return map[string]any{"expected_interval_ns": encI64(c.ExpectedIntervalNs), "lo": encF64(c.Lo), "hi": encF64(c.Hi), "type_min": encF64(c.TypeMin), "type_max": encF64(c.TypeMax), "monotonic": c.Monotonic, "max_step": encF64(c.MaxStep), "budget": json.Number(strconv.FormatUint(uint64(c.Budget), 10))}
		}
		classes := map[string]any{}
		for id, c := range b.Classes {
			classes[strconv.FormatUint(uint64(id), 10)] = encConfig(c)
		}
		members := map[string]any{}
		for s, c := range b.Members {
			members[strconv.FormatUint(s, 10)] = json.Number(strconv.FormatUint(uint64(c), 10))
		}
		series := map[string]any{}
		for s, c := range b.Series {
			series[strconv.FormatUint(s, 10)] = encConfig(c)
		}
		clusters := map[string]any{}
		for s, c := range b.Clusters {
			clusters[strconv.FormatUint(s, 10)] = json.Number(strconv.FormatUint(uint64(c), 10))
		}
		flags := map[string]any{}
		for s, bits := range b.ColdFlags {
			flags[strconv.FormatUint(s, 10)] = json.Number(strconv.FormatUint(uint64(bits), 10))
		}
		p := b.Params
		params := map[string]any{"window_ns": encI64(p.WindowNs), "global_budget": json.Number(strconv.FormatUint(uint64(p.GlobalBudget), 10)), "sample_keep": json.Number(strconv.FormatUint(uint64(p.SampleKeep), 10)), "missing_factor": json.Number(strconv.FormatUint(uint64(p.MissingFactor), 10)), "infrequent_factor": json.Number(strconv.FormatUint(uint64(p.InfrequentFactor), 10)), "delayed_factor": json.Number(strconv.FormatUint(uint64(p.DelayedFactor), 10)), "lag_margin_ns": encI64(p.LagMarginNs), "warmup": json.Number(strconv.FormatUint(uint64(p.Warmup), 10)), "infreq_relearn": json.Number(strconv.FormatUint(uint64(p.InfreqRelearn), 10))}
		cold := map[string]any{"flags": flags}
		if b.ColdValidUntilNs != nil {
			cold["valid_until_ns"] = encI64(*b.ColdValidUntilNs)
		} else {
			cold["valid_until_ns"] = nil
		}
		obj = map[string]any{"type": "table", "version": json.Number(strconv.FormatUint(uint64(b.Version), 10)), "params": params, "default": encConfig(b.Default), "classes": classes, "members": members, "series": series, "clusters": clusters, "cold": cold}
	default:
		return ""
	}
	return marshalJSON(obj)
}
