// The corpus driver (SPEC.md §8): runs a hot path over a parsed input stream
// following the record-emission contract, and renders the result in the §9.2
// expected-output shape.
//
// This is the exact path every implementation follows over the golden corpus
// (ADR 4). The Rust counterpart is plausibility-spec::driver; the two agree
// byte-for-byte on the corpus.

package core

import "strings"

// RunDriver applies the §8 driver contract with the Go hot path:
//
//   - sample: o = Observe(s); then TakePending first, then the sample record
//     if o.Emit.
//   - tick(now): every returned record, in order.
//   - flush: every returned record, in order.
func RunDriver(table *ThresholdTable, events []InputEvent) []Record {
	f := NewFilter(table, DefaultMaxSeries)
	var records []Record
	for i := range events {
		ev := &events[i]
		switch ev.Kind {
		case InputSample:
			s := ev.Sample
			obs := f.Observe(&s)
			if r, ok := f.TakePending(); ok {
				records = append(records, r)
			}
			if obs.Emit {
				records = append(records, Record{
					Kind:     RecordSample,
					SeriesID: s.SeriesID,
					Verdict:  obs.Verdict,
					Payload: Payload{
						Kind:          RecordSample,
						Value:         s.Value,
						EventTimeNs:   s.EventTimeNs,
						ArrivalTimeNs: s.ArrivalTimeNs,
						HasSeq:        s.HasSeq,
						Seq:           s.Seq,
					},
				})
			}
		case InputTick:
			records = append(records, f.Tick(ev.NowNs)...)
		case InputFlush:
			records = append(records, f.Flush()...)
		}
	}
	// Safety net for streams not ending in a flush event (a second flush is a
	// no-op when the stream already ended with one).
	records = append(records, f.Flush()...)
	return records
}

// DriverJSONL renders records as expected.jsonl content (§9.2, canonical
// JSON Lines).
func DriverJSONL(records []Record) string {
	var sb strings.Builder
	for i := range records {
		sb.WriteString(RecordToJSON(records[i]))
		sb.WriteByte('\n')
	}
	return sb.String()
}
