package processor

import (
	"encoding/binary"
	"fmt"
	"hash/fnv"
	"math"
	"sort"
	"strconv"

	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/pmetric"
)

func hashField(h hashWriter, s string) {
	var b [8]byte
	binary.LittleEndian.PutUint64(b[:], uint64(len(s)))
	h.Write(b[:])
	h.Write([]byte(s))
}

type hashWriter interface{ Write([]byte) (int, error) }

func sortedKeys(m pcommon.Map) []string {
	keys := make([]string, 0, m.Len())
	m.Range(func(k string, _ pcommon.Value) bool {
		keys = append(keys, k)
		return true
	})
	sort.Strings(keys)
	return keys
}

func valueString(v pcommon.Value) string {
	switch v.Type() {
	case pcommon.ValueTypeStr:
		return "s:" + v.Str()
	case pcommon.ValueTypeInt:
		return "i:" + strconv.FormatInt(v.Int(), 10)
	case pcommon.ValueTypeDouble:
		return "d:" + strconv.FormatFloat(v.Double(), 'g', -1, 64)
	case pcommon.ValueTypeBool:
		if v.Bool() {
			return "b:true"
		}
		return "b:false"
	case pcommon.ValueTypeEmpty:
		return "e:"
	default:
		// Map/Slice/Bytes: AsRaw gives deterministic fmt output (maps sorted by fmt).
		return fmt.Sprintf("raw:%#v", v.AsRaw())
	}
}

func hashAttrs(h hashWriter, m pcommon.Map, skipPlausibility bool) {
	for _, k := range sortedKeys(m) {
		if skipPlausibility && len(k) >= len("plausibility.") && k[:len("plausibility.")] == "plausibility." {
			continue
		}
		v, ok := m.Get(k)
		if !ok {
			continue
		}
		hashField(h, k)
		hashField(h, valueString(v))
	}
}

func metricSeriesID(name string, attrs pcommon.Map) uint64 {
	h := fnv.New64a()
	hashField(h, name)
	hashAttrs(h, attrs, false)
	return h.Sum64()
}

func logSeriesID(scopeName string, resourceAttrs, logAttrs pcommon.Map) uint64 {
	h := fnv.New64a()
	hashField(h, "log")
	hashAttrs(h, resourceAttrs, false)
	hashField(h, scopeName)
	hashAttrs(h, logAttrs, true)
	return h.Sum64()
}

func numberPointValue(dp pmetric.NumberDataPoint) float64 {
	if dp.ValueType() == pmetric.NumberDataPointValueTypeInt {
		return float64(dp.IntValue())
	}
	return dp.DoubleValue()
}

func histogramPointValue(dp pmetric.HistogramDataPoint) float64 {
	if dp.HasSum() && !math.IsNaN(dp.Sum()) {
		return dp.Sum()
	}
	return float64(dp.Count())
}

func expHistogramPointValue(dp pmetric.ExponentialHistogramDataPoint) float64 {
	if dp.HasSum() && !math.IsNaN(dp.Sum()) {
		return dp.Sum()
	}
	return float64(dp.Count())
}

func copyMap(src pcommon.Map) pcommon.Map {
	dst := pcommon.NewMap()
	src.CopyTo(dst)
	return dst
}

func removePlausibilityAttrs(m pcommon.Map) {
	m.RemoveIf(func(k string, _ pcommon.Value) bool {
		return len(k) >= len("plausibility.") && k[:len("plausibility.")] == "plausibility."
	})
}
