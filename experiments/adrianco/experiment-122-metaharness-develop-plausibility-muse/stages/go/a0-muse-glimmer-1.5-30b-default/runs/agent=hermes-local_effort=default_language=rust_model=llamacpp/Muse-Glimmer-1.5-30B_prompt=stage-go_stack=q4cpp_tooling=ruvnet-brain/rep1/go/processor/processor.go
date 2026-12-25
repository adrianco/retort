package processor

import (
	"context"
	"fmt"
	"math"
	"strconv"
	"sync"
	"time"

	"plausibility.local/plausibility/core"

	"go.opentelemetry.io/collector/component"
	"go.opentelemetry.io/collector/consumer"
	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/plog"
	"go.opentelemetry.io/collector/pdata/pmetric"
)

type lastSeenMetric struct {
	kind   pmetric.MetricType
	attrs  pcommon.Map
	metric pmetric.Metric
	sm     pmetric.ScopeMetrics
}

type lastSeenLog struct {
	attrs pcommon.Map
	body  pcommon.Value
	sl    plog.ScopeLogs
}

type plausibilityProcessor struct {
	filter         *core.Filter
	mu             sync.Mutex
	seqs           map[uint64]uint64
	metricLastSeen map[uint64]*lastSeenMetric
	logLastSeen    map[uint64]*lastSeenLog
	nextMetrics    consumer.Metrics
	nextLogs       consumer.Logs
}

func (p *plausibilityProcessor) Start(ctx context.Context, host component.Host) error { return nil }
func (p *plausibilityProcessor) Shutdown(ctx context.Context) error                   { return nil }
func (p *plausibilityProcessor) Capabilities() consumer.Capabilities {
	return consumer.Capabilities{MutatesData: true}
}

func actionName(a uint8) string {
	switch a {
	case core.PASS:
		return "PASS"
	case core.ANNOTATE:
		return "ANNOTATE"
	case core.DEDUP:
		return "DEDUP"
	case core.SUMMARISE:
		return "SUMMARISE"
	case core.SAMPLE:
		return "SAMPLE"
	default:
		return fmt.Sprintf("UNKNOWN(%d)", a)
	}
}

func stampAttrs(attrs pcommon.Map, r core.Record) {
	removePlausibilityAttrs(attrs)
	v := r.Verdict
	attrs.PutInt("plausibility.confidence", int64(v.Confidence))
	attrs.PutInt("plausibility.flags", int64(v.Flags))
	attrs.PutStr("plausibility.action", actionName(v.Action))
	attrs.PutInt("plausibility.suppressed", int64(v.Suppressed))
	attrs.PutInt("plausibility.lag_ms", int64(v.LagMs))
	attrs.PutStr("plausibility.rung", strconv.Itoa(int(v.Rung)))
	attrs.PutInt("plausibility.threshold_version", int64(v.ThresholdVersion))
	attrs.PutStr("plausibility.record", string(r.Kind))
	attrs.PutStr("plausibility.series", strconv.FormatUint(r.Series, 10))
	if r.Kind == core.KindRun || r.Kind == core.KindSummary {
		attrs.PutInt("plausibility.count", int64(r.Count))
		if !math.IsNaN(r.Sum) && !math.IsInf(r.Sum, 0) {
			attrs.PutDouble("plausibility.sum", r.Sum)
		}
		if !math.IsNaN(r.Min) && !math.IsInf(r.Min, 0) {
			attrs.PutDouble("plausibility.min", r.Min)
		}
		if !math.IsNaN(r.Max) && !math.IsInf(r.Max, 0) {
			attrs.PutDouble("plausibility.max", r.Max)
		}
	}
}

func uncheckedRecord(series uint64, version uint16) core.Record {
	return core.Record{
		Series: series,
		Kind:   core.KindSample,
		Verdict: core.Verdict{
			Confidence:       223,
			Action:           core.ANNOTATE,
			Flags:            core.UNCHECKED,
			Suppressed:       0,
			LagMs:            0,
			FormatVersion:    core.FormatVersion,
			Rung:             0,
			ThresholdVersion: version,
		},
	}
}

func isCurrentRecord(r core.Record, s core.Sample) bool {
	return r.Kind == core.KindSample &&
		r.LastArrivalNs == s.ArrivalNs &&
		r.LastEventNs == s.EventNs &&
		r.LastSeq == s.Seq &&
		math.Float64bits(r.Value) == math.Float64bits(s.Value)
}

func (p *plausibilityProcessor) nextSeq(series uint64) uint64 {
	p.seqs[series]++
	return p.seqs[series]
}

func eventNs(ts pcommon.Timestamp, arrival int64) int64 {
	if ts == 0 {
		return arrival
	}
	return ts.AsTime().UnixNano()
}

func tsFromNs(ns int64) pcommon.Timestamp {
	return pcommon.NewTimestampFromTime(time.Unix(0, ns).UTC())
}

func cleanValue(v float64) float64 {
	if math.IsNaN(v) {
		return 0.0
	}
	return v
}

// ---------- Metrics ----------

func (p *plausibilityProcessor) ConsumeMetrics(ctx context.Context, md pmetric.Metrics) (err error) {
	p.mu.Lock()
	defer p.mu.Unlock()
	version := p.filter.TableVersion()
	defer func() {
		if r := recover(); r != nil {
			p.stampAllMetricsUnchecked(md, version)
			if p.nextMetrics != nil {
				_ = p.nextMetrics.ConsumeMetrics(ctx, md)
			}
			err = nil
		}
	}()
	p.consumeMetricsInner(md)
	return p.nextMetrics.ConsumeMetrics(ctx, md)
}

func (p *plausibilityProcessor) stampAllMetricsUnchecked(md pmetric.Metrics, version uint16) {
	for i := 0; i < md.ResourceMetrics().Len(); i++ {
		rm := md.ResourceMetrics().At(i)
		for j := 0; j < rm.ScopeMetrics().Len(); j++ {
			sm := rm.ScopeMetrics().At(j)
			for k := 0; k < sm.Metrics().Len(); k++ {
				m := sm.Metrics().At(k)
				switch m.Type() {
				case pmetric.MetricTypeGauge, pmetric.MetricTypeSum:
					for d := 0; d < m.Gauge().DataPoints().Len(); d++ {
						// Gauge and Sum share NumberDataPointSlice via respective accessors.
						var dp pmetric.NumberDataPoint
						if m.Type() == pmetric.MetricTypeGauge {
							dp = m.Gauge().DataPoints().At(d)
						} else {
							dp = m.Sum().DataPoints().At(d)
						}
						stampAttrs(dp.Attributes(), uncheckedRecord(0, version))
					}
				case pmetric.MetricTypeHistogram:
					for d := 0; d < m.Histogram().DataPoints().Len(); d++ {
						stampAttrs(m.Histogram().DataPoints().At(d).Attributes(), uncheckedRecord(0, version))
					}
				case pmetric.MetricTypeExponentialHistogram:
					for d := 0; d < m.ExponentialHistogram().DataPoints().Len(); d++ {
						stampAttrs(m.ExponentialHistogram().DataPoints().At(d).Attributes(), uncheckedRecord(0, version))
					}
				case pmetric.MetricTypeSummary:
					for d := 0; d < m.Summary().DataPoints().Len(); d++ {
						stampAttrs(m.Summary().DataPoints().At(d).Attributes(), uncheckedRecord(0, version))
					}
				}
			}
		}
	}
}

type synthGauge struct {
	attrs  pcommon.Map
	record core.Record
}

func (p *plausibilityProcessor) consumeMetricsInner(md pmetric.Metrics) {
	var lastSM pmetric.ScopeMetrics
	haveSM := false
	for ri := 0; ri < md.ResourceMetrics().Len(); ri++ {
		rm := md.ResourceMetrics().At(ri)
		for si := 0; si < rm.ScopeMetrics().Len(); si++ {
			sm := rm.ScopeMetrics().At(si)
			lastSM = sm
			haveSM = true
			var synths []synthGauge
			metricLen := sm.Metrics().Len()
			for mi := 0; mi < metricLen; mi++ {
				m := sm.Metrics().At(mi)
				switch m.Type() {
				case pmetric.MetricTypeGauge, pmetric.MetricTypeSum:
					p.processNumberMetric(m, sm, &synths)
				case pmetric.MetricTypeHistogram:
					p.processHistogramMetric(m, sm, &synths)
				case pmetric.MetricTypeExponentialHistogram:
					p.processExpHistogramMetric(m, sm, &synths)
				default:
					// Pass through untouched.
				}
			}
			for _, s := range synths {
				appendSyntheticGauge(sm, s.attrs, s.record, s.record.Value, s.record.LastArrivalNs)
			}
		}
	}
	nowNs := time.Now().UnixNano()
	p.filter.Tick(nowNs, func(r core.Record) {
		p.emitTickMetric(md, r, lastSM, haveSM)
	})
}

func (p *plausibilityProcessor) numberDataPoints(m pmetric.Metric) pmetric.NumberDataPointSlice {
	if m.Type() == pmetric.MetricTypeGauge {
		return m.Gauge().DataPoints()
	}
	return m.Sum().DataPoints()
}

type numberInfo struct {
	idx       int
	records   []core.Record
	isCurrent bool
	attrs     pcommon.Map
	isInt     bool
}

func (p *plausibilityProcessor) processNumberMetric(m pmetric.Metric, sm pmetric.ScopeMetrics, synths *[]synthGauge) {
	dps := p.numberDataPoints(m)
	var infos []numberInfo
	for i := 0; i < dps.Len(); i++ {
		dp := dps.At(i)
		attrsCopy := copyMap(dp.Attributes())
		series := metricSeriesID(m.Name(), dp.Attributes())
		seq := p.nextSeq(series)
		arrival := time.Now().UnixNano()
		sample := core.Sample{Series: series, Seq: seq, EventNs: eventNs(dp.Timestamp(), arrival), ArrivalNs: arrival, Value: numberPointValue(dp)}
		var recs []core.Record
		p.filter.Observe(sample, func(r core.Record) { recs = append(recs, r) })
		isCur := false
		for _, r := range recs {
			if isCurrentRecord(r, sample) {
				isCur = true
				break
			}
		}
		infos = append(infos, numberInfo{idx: i, records: recs, isCurrent: isCur, attrs: attrsCopy, isInt: dp.ValueType() == pmetric.NumberDataPointValueTypeInt})
		p.metricLastSeen[series] = &lastSeenMetric{kind: m.Type(), attrs: copyMap(dp.Attributes()), metric: m, sm: sm}
	}
	// Stamp kept points before removal. When isCurrent, exactly one
	// sample-kind record was emitted and it is the current sample.
	for _, info := range infos {
		if !info.isCurrent {
			continue
		}
		for idx := len(info.records) - 1; idx >= 0; idx-- {
			if info.records[idx].Kind == core.KindSample {
				stampAttrs(dps.At(info.idx).Attributes(), info.records[idx])
				break
			}
		}
	}
	// Remove suppressed points.
	removeSet := map[int]bool{}
	for _, info := range infos {
		if !info.isCurrent {
			removeSet[info.idx] = true
		}
	}
	if len(removeSet) > 0 {
		pos := 0
		dps.RemoveIf(func(pmetric.NumberDataPoint) bool {
			remove := removeSet[pos]
			pos++
			return remove
		})
	}
	// Emit aggregated records.
	for _, info := range infos {
		for _, r := range info.records {
			if info.isCurrent && r.Kind == core.KindSample && isLastSampleRecord(info.records, r) {
				continue
			}
			v := cleanValue(r.Value)
			ndp := dps.AppendEmpty()
			a := copyMap(info.attrs)
			stampAttrs(a, r)
			a.CopyTo(ndp.Attributes())
			ndp.SetTimestamp(tsFromNs(r.LastArrivalNs))
			if info.isInt {
				ndp.SetIntValue(int64(v))
			} else {
				ndp.SetDoubleValue(v)
			}
		}
	}
}

func (p *plausibilityProcessor) processHistogramMetric(m pmetric.Metric, sm pmetric.ScopeMetrics, synths *[]synthGauge) {
	dps := m.Histogram().DataPoints()
	type info struct {
		idx       int
		records   []core.Record
		isCurrent bool
		attrs     pcommon.Map
	}
	var infos []info
	for i := 0; i < dps.Len(); i++ {
		dp := dps.At(i)
		series := metricSeriesID(m.Name(), dp.Attributes())
		seq := p.nextSeq(series)
		arrival := time.Now().UnixNano()
		sample := core.Sample{Series: series, Seq: seq, EventNs: eventNs(dp.Timestamp(), arrival), ArrivalNs: arrival, Value: histogramPointValue(dp)}
		var recs []core.Record
		p.filter.Observe(sample, func(r core.Record) { recs = append(recs, r) })
		isCur := false
		for _, r := range recs {
			if isCurrentRecord(r, sample) {
				isCur = true
				break
			}
		}
		infos = append(infos, info{idx: i, records: recs, isCurrent: isCur, attrs: copyMap(dp.Attributes())})
		p.metricLastSeen[series] = &lastSeenMetric{kind: m.Type(), attrs: copyMap(dp.Attributes()), metric: m, sm: sm}
	}
	for _, in := range infos {
		if !in.isCurrent {
			continue
		}
		for idx := len(in.records) - 1; idx >= 0; idx-- {
			if in.records[idx].Kind == core.KindSample {
				stampAttrs(dps.At(in.idx).Attributes(), in.records[idx])
				break
			}
		}
	}
	removeSet := map[int]bool{}
	for _, in := range infos {
		if !in.isCurrent {
			removeSet[in.idx] = true
		}
	}
	if len(removeSet) > 0 {
		pos := 0
		dps.RemoveIf(func(pmetric.HistogramDataPoint) bool {
			remove := removeSet[pos]
			pos++
			return remove
		})
	}
	for _, in := range infos {
		for _, r := range in.records {
			if in.isCurrent && r.Kind == core.KindSample && isLastSampleRecord(in.records, r) {
				continue
			}
			*synths = append(*synths, synthGauge{attrs: copyMap(in.attrs), record: r})
		}
	}
}

func (p *plausibilityProcessor) processExpHistogramMetric(m pmetric.Metric, sm pmetric.ScopeMetrics, synths *[]synthGauge) {
	dps := m.ExponentialHistogram().DataPoints()
	type info struct {
		idx       int
		records   []core.Record
		isCurrent bool
		attrs     pcommon.Map
	}
	var infos []info
	for i := 0; i < dps.Len(); i++ {
		dp := dps.At(i)
		series := metricSeriesID(m.Name(), dp.Attributes())
		seq := p.nextSeq(series)
		arrival := time.Now().UnixNano()
		sample := core.Sample{Series: series, Seq: seq, EventNs: eventNs(dp.Timestamp(), arrival), ArrivalNs: arrival, Value: expHistogramPointValue(dp)}
		var recs []core.Record
		p.filter.Observe(sample, func(r core.Record) { recs = append(recs, r) })
		isCur := false
		for _, r := range recs {
			if isCurrentRecord(r, sample) {
				isCur = true
				break
			}
		}
		infos = append(infos, info{idx: i, records: recs, isCurrent: isCur, attrs: copyMap(dp.Attributes())})
		p.metricLastSeen[series] = &lastSeenMetric{kind: m.Type(), attrs: copyMap(dp.Attributes()), metric: m, sm: sm}
	}
	for _, in := range infos {
		if !in.isCurrent {
			continue
		}
		for idx := len(in.records) - 1; idx >= 0; idx-- {
			if in.records[idx].Kind == core.KindSample {
				stampAttrs(dps.At(in.idx).Attributes(), in.records[idx])
				break
			}
		}
	}
	removeSet := map[int]bool{}
	for _, in := range infos {
		if !in.isCurrent {
			removeSet[in.idx] = true
		}
	}
	if len(removeSet) > 0 {
		pos := 0
		dps.RemoveIf(func(pmetric.ExponentialHistogramDataPoint) bool {
			remove := removeSet[pos]
			pos++
			return remove
		})
	}
	for _, in := range infos {
		for _, r := range in.records {
			if in.isCurrent && r.Kind == core.KindSample && isLastSampleRecord(in.records, r) {
				continue
			}
			*synths = append(*synths, synthGauge{attrs: copyMap(in.attrs), record: r})
		}
	}
}

func isLastSampleRecord(recs []core.Record, r core.Record) bool {
	last := -1
	for i, rr := range recs {
		if rr.Kind == core.KindSample {
			last = i
		}
	}
	if last < 0 {
		return false
	}
	// Match by the fields that uniquely identify the last sample record here.
	// Use index-of-first-match fallback: if r equals the last element in all
	// compared fields, treat as the last sample record.
	return recs[last].Kind == r.Kind && recs[last].Series == r.Series &&
		recs[last].LastSeq == r.LastSeq && recs[last].LastArrivalNs == r.LastArrivalNs &&
		recs[last].Verdict.Flags == r.Verdict.Flags && recs[last].Verdict.Confidence == r.Verdict.Confidence
}

func appendSyntheticGauge(sm pmetric.ScopeMetrics, baseAttrs pcommon.Map, r core.Record, value float64, tsNs int64) {
	m := sm.Metrics().AppendEmpty()
	m.SetName("plausibility.record")
	dp := m.SetEmptyGauge().DataPoints().AppendEmpty()
	a := copyMap(baseAttrs)
	stampAttrs(a, r)
	a.CopyTo(dp.Attributes())
	dp.SetTimestamp(tsFromNs(tsNs))
	dp.SetDoubleValue(cleanValue(value))
}

func (p *plausibilityProcessor) emitTickMetric(md pmetric.Metrics, r core.Record, lastSM pmetric.ScopeMetrics, haveSM bool) {
	if r.Kind == core.KindMissing {
		var attrs pcommon.Map
		if ls, ok := p.metricLastSeen[r.Series]; ok {
			attrs = copyMap(ls.attrs)
			appendSyntheticGauge(ls.sm, attrs, r, 0.0, r.LastArrivalNs)
			return
		}
		if haveSM {
			appendSyntheticGauge(lastSM, pcommon.NewMap(), r, 0.0, r.LastArrivalNs)
			return
		}
		rm := md.ResourceMetrics().AppendEmpty()
		sm := rm.ScopeMetrics().AppendEmpty()
		appendSyntheticGauge(sm, pcommon.NewMap(), r, 0.0, r.LastArrivalNs)
		return
	}
	ls, ok := p.metricLastSeen[r.Series]
	if !ok {
		return
	}
	if ls.kind == pmetric.MetricTypeGauge || ls.kind == pmetric.MetricTypeSum {
		dps := p.numberDataPoints(ls.metric)
		ndp := dps.AppendEmpty()
		a := copyMap(ls.attrs)
		stampAttrs(a, r)
		a.CopyTo(ndp.Attributes())
		ndp.SetTimestamp(tsFromNs(r.LastArrivalNs))
		ndp.SetDoubleValue(cleanValue(r.Value))
		return
	}
	appendSyntheticGauge(ls.sm, ls.attrs, r, r.Value, r.LastArrivalNs)
}

// ---------- Logs ----------

func (p *plausibilityProcessor) ConsumeLogs(ctx context.Context, ld plog.Logs) (err error) {
	p.mu.Lock()
	defer p.mu.Unlock()
	version := p.filter.TableVersion()
	defer func() {
		if r := recover(); r != nil {
			p.stampAllLogsUnchecked(ld, version)
			if p.nextLogs != nil {
				_ = p.nextLogs.ConsumeLogs(ctx, ld)
			}
			err = nil
		}
	}()
	p.consumeLogsInner(ld)
	return p.nextLogs.ConsumeLogs(ctx, ld)
}

func (p *plausibilityProcessor) stampAllLogsUnchecked(ld plog.Logs, version uint16) {
	for i := 0; i < ld.ResourceLogs().Len(); i++ {
		rl := ld.ResourceLogs().At(i)
		for j := 0; j < rl.ScopeLogs().Len(); j++ {
			sl := rl.ScopeLogs().At(j)
			for k := 0; k < sl.LogRecords().Len(); k++ {
				stampAttrs(sl.LogRecords().At(k).Attributes(), uncheckedRecord(0, version))
			}
		}
	}
}

func (p *plausibilityProcessor) consumeLogsInner(ld plog.Logs) {
	var lastSL plog.ScopeLogs
	haveSL := false
	for ri := 0; ri < ld.ResourceLogs().Len(); ri++ {
		rl := ld.ResourceLogs().At(ri)
		for si := 0; si < rl.ScopeLogs().Len(); si++ {
			sl := rl.ScopeLogs().At(si)
			lastSL = sl
			haveSL = true
			p.processScopeLogs(sl, rl.Resource().Attributes())
		}
	}
	nowNs := time.Now().UnixNano()
	p.filter.Tick(nowNs, func(r core.Record) {
		p.emitTickLog(ld, r, lastSL, haveSL)
	})
}

type logInfo struct {
	idx       int
	records   []core.Record
	isCurrent bool
	attrs     pcommon.Map
	body      pcommon.Value
	severity  plog.SeverityNumber
	sevText   string
	prev      *lastSeenLog
}

func (p *plausibilityProcessor) processScopeLogs(sl plog.ScopeLogs, resourceAttrs pcommon.Map) {
	lrs := sl.LogRecords()
	var infos []logInfo
	for i := 0; i < lrs.Len(); i++ {
		lr := lrs.At(i)
		series := logSeriesID(sl.Scope().Name(), resourceAttrs, lr.Attributes())
		// prev snapshot before updating lastSeen
		var prev *lastSeenLog
		if old, ok := p.logLastSeen[series]; ok {
			cp := &lastSeenLog{attrs: copyMap(old.attrs), sl: old.sl}
			b := pcommon.NewValueEmpty()
			old.body.CopyTo(b)
			cp.body = b
			prev = cp
		}
		seq := p.nextSeq(series)
		arrival := time.Now().UnixNano()
		sample := core.Sample{Series: series, Seq: seq, EventNs: eventNs(lr.Timestamp(), arrival), ArrivalNs: arrival, Value: 1.0}
		var recs []core.Record
		p.filter.Observe(sample, func(r core.Record) { recs = append(recs, r) })
		isCur := false
		for _, r := range recs {
			if isCurrentRecord(r, sample) {
				isCur = true
				break
			}
		}
		bodyCopy := pcommon.NewValueEmpty()
		lr.Body().CopyTo(bodyCopy)
		infos = append(infos, logInfo{idx: i, records: recs, isCurrent: isCur, attrs: copyMap(lr.Attributes()), body: bodyCopy, severity: lr.SeverityNumber(), sevText: lr.SeverityText(), prev: prev})
		ls := &lastSeenLog{attrs: copyMap(lr.Attributes()), sl: sl}
		b := pcommon.NewValueEmpty()
		lr.Body().CopyTo(b)
		ls.body = b
		p.logLastSeen[series] = ls
	}
	for _, in := range infos {
		if !in.isCurrent {
			continue
		}
		for idx := len(in.records) - 1; idx >= 0; idx-- {
			if in.records[idx].Kind == core.KindSample {
				stampAttrs(lrs.At(in.idx).Attributes(), in.records[idx])
				break
			}
		}
	}
	removeSet := map[int]bool{}
	for _, in := range infos {
		if !in.isCurrent {
			removeSet[in.idx] = true
		}
	}
	if len(removeSet) > 0 {
		pos := 0
		lrs.RemoveIf(func(plog.LogRecord) bool {
			remove := removeSet[pos]
			pos++
			return remove
		})
	}
	for _, in := range infos {
		for _, r := range in.records {
			if in.isCurrent && r.Kind == core.KindSample && isLastSampleRecord(in.records, r) {
				continue
			}
			attrs := in.attrs
			body := in.body
			if in.prev != nil {
				attrs = in.prev.attrs
				body = in.prev.body
			}
			nlr := lrs.AppendEmpty()
			a := copyMap(attrs)
			stampAttrs(a, r)
			a.CopyTo(nlr.Attributes())
			body.CopyTo(nlr.Body())
			nlr.SetTimestamp(tsFromNs(r.LastArrivalNs))
			nlr.SetSeverityNumber(in.severity)
			nlr.SetSeverityText(in.sevText)
		}
	}
}

func (p *plausibilityProcessor) emitTickLog(ld plog.Logs, r core.Record, lastSL plog.ScopeLogs, haveSL bool) {
	if r.Kind == core.KindMissing {
		var target plog.ScopeLogs
		var attrs pcommon.Map
		var ok bool
		if ls, found := p.logLastSeen[r.Series]; found {
			target = ls.sl
			attrs = copyMap(ls.attrs)
			ok = true
		} else if haveSL {
			target = lastSL
			attrs = pcommon.NewMap()
			ok = true
		} else {
			rl := ld.ResourceLogs().AppendEmpty()
			target = rl.ScopeLogs().AppendEmpty()
			attrs = pcommon.NewMap()
			ok = true
		}
		if !ok {
			return
		}
		nlr := target.LogRecords().AppendEmpty()
		a := copyMap(attrs)
		stampAttrs(a, r)
		a.CopyTo(nlr.Attributes())
		nlr.Body().SetStr("plausibility missing series=" + strconv.FormatUint(r.Series, 10))
		nlr.SetTimestamp(tsFromNs(r.LastArrivalNs))
		return
	}
	ls, ok := p.logLastSeen[r.Series]
	if !ok {
		return
	}
	nlr := ls.sl.LogRecords().AppendEmpty()
	a := copyMap(ls.attrs)
	stampAttrs(a, r)
	a.CopyTo(nlr.Attributes())
	ls.body.CopyTo(nlr.Body())
	nlr.SetTimestamp(tsFromNs(r.LastArrivalNs))
}
