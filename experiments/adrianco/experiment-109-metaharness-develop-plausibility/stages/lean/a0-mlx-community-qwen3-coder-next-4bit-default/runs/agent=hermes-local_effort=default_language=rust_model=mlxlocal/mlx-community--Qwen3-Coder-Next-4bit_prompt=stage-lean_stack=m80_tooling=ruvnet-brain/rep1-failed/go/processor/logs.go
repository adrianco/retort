package plausibilityprocessor

import (
	"context"
	"strconv"

	"go.opentelemetry.io/collector/component"
	"go.opentelemetry.io/collector/consumer"
	"go.opentelemetry.io/collector/pdata/pcommon"
	"go.opentelemetry.io/collector/pdata/plog"
	"go.uber.org/zap"

	"plausibility/go/core"
)

type logTemplate struct {
	resource     pcommon.Resource
	scopeName    string
	scopeVersion string
	record       plog.LogRecord
}

type logsProcessor struct {
	cfg  *Config
	e    *engine[*logTemplate]
	next consumer.Logs
}

// keepLog drops `missing` records of log series unless configured.
func (p *logsProcessor) keepLog(r *core.Record) bool {
	return r.Kind != core.KindMissing || p.cfg.Logs.EmitMissing
}

func newLogsProcessor(cfg *Config, logger *zap.Logger, next consumer.Logs) *logsProcessor {
	p := &logsProcessor{cfg: cfg, e: newEngine[*logTemplate](cfg, logger), next: next}
	p.e.emit = func(ctx context.Context, recs []core.Record, tpls []*logTemplate) {
		ld := plog.NewLogs()
		for i := range recs {
			p.appendRecord(ld, &recs[i], tpls[i])
		}
		if err := p.next.ConsumeLogs(ctx, ld); err != nil {
			p.e.logger.Warn("plausibility: emitting closed records failed", zap.Error(err))
		}
	}
	return p
}

func (p *logsProcessor) start(context.Context, component.Host) error {
	p.e.start(p.keepLog)
	return nil
}

func (p *logsProcessor) shutdown(ctx context.Context) error {
	p.e.shutdown(ctx)
	return nil
}

// LogSeriesName is the series identity of a log record (SPEC.md 11.2): its exact body
// and severity within its resource; log attributes are not part of it.
func LogSeriesName(res pcommon.Resource, lr plog.LogRecord) string {
	m := pcommon.NewMap()
	res.Attributes().CopyTo(m)
	m.PutStr("log.severity", strconv.Itoa(int(lr.SeverityNumber()))+lr.SeverityText())
	m.PutStr("log.body", lr.Body().AsString())
	return SeriesName("log", m)
}

func (p *logsProcessor) appendRecord(ld plog.Logs, r *core.Record, t *logTemplate) {
	rl := ld.ResourceLogs().AppendEmpty()
	t.resource.CopyTo(rl.Resource())
	sl := rl.ScopeLogs().AppendEmpty()
	sl.Scope().SetName(t.scopeName)
	sl.Scope().SetVersion(t.scopeVersion)
	lr := sl.LogRecords().AppendEmpty()
	t.record.CopyTo(lr)
	if r.Kind == core.KindMissing {
		lr.SetTimestamp(pcommon.Timestamp(r.TFirstNs))
		lr.Body().SetStr("")
	} else {
		lr.SetTimestamp(pcommon.Timestamp(r.EventNs))
	}
	lr.SetObservedTimestamp(pcommon.Timestamp(r.TLastNs))
	putVerdict(lr.Attributes(), r, p.cfg.WireVerdict)
}

type closedLog struct {
	rec core.Record
	tpl *logTemplate
}

// processLogs judges every log record. The value is the severity number, so a flood
// of identical lines collapses to runs, then summaries, then samples (ADR 6).
func (p *logsProcessor) processLogs(_ context.Context, ld plog.Logs) (plog.Logs, error) {
	e := p.e
	now := e.now()
	e.mu.Lock()
	defer e.mu.Unlock()

	var extra []closedLog
	add := func(recs []core.Record) {
		rs, ts := e.templatesFor(recs, p.keepLog)
		for i := range rs {
			extra = append(extra, closedLog{rs[i], ts[i]})
		}
	}
	if p.cfg.TickOnBatch {
		add(e.tickLocked(now))
	}
	rls := ld.ResourceLogs()
	for i := 0; i < rls.Len(); i++ {
		rl := rls.At(i)
		res := rl.Resource()
		sls := rl.ScopeLogs()
		for j := 0; j < sls.Len(); j++ {
			sl := sls.At(j)
			sl.LogRecords().RemoveIf(func(lr plog.LogRecord) bool {
				id := core.SeriesID(LogSeriesName(res, lr))
				e.ensure(id, p.cfg.logConfig, func() *logTemplate {
					t := &logTemplate{resource: pcommon.NewResource(), scopeName: sl.Scope().Name(),
						scopeVersion: sl.Scope().Version(), record: plog.NewLogRecord()}
					res.CopyTo(t.resource)
					lr.CopyTo(t.record)
					stripPlausibility(t.record.Attributes())
					return t
				})
				s := core.Sample{Series: id, EventNs: int64(lr.Timestamp()), ArrivalNs: now, Value: float64(lr.SeverityNumber())}
				if s.EventNs == 0 {
					s.EventNs = int64(lr.ObservedTimestamp())
				}
				if s.EventNs == 0 {
					s.EventNs = now
				}
				recs, ok := e.observe(&s)
				if !ok {
					u := uncheckedRecord(e.table.Version, &e.table.Penalties)
					putVerdict(lr.Attributes(), &u, p.cfg.WireVerdict)
					return false
				}
				keep := false
				for k := range recs {
					r := &recs[k]
					if r.Kind == core.KindSample {
						putVerdict(lr.Attributes(), r, p.cfg.WireVerdict)
						keep = true
					} else if t, ok := e.templates[r.Series]; ok && p.keepLog(r) {
						extra = append(extra, closedLog{*r, t})
					}
				}
				return !keep
			})
		}
	}
	for k := range extra {
		p.appendRecord(ld, &extra[k].rec, extra[k].tpl)
	}
	return ld, nil
}
