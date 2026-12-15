package processor

import (
	"time"

	"go.opentelemetry.io/collector/pdata/pcommon"
)

func pcommonTs(t time.Time) pcommon.Timestamp { return pcommon.NewTimestampFromTime(t) }
