# 3. Rust reference implementation with a native Go port

Status: accepted · 10 December 2026

## Context

The first deployment target is the OpenTelemetry Collector, written in Go. The cold path depends on ruVector, which is Rust. DESIGN.md compares four routes to Go: C ABI through cgo, WebAssembly in a Go runtime, a native port, and a sidecar.

## Decision

- `plausibility-core` (Rust, no dependencies) is the reference hot path.
- `go/core` is a native Go port, wrapped as the `plausibility` Collector processor in `go/processor`.
- `plausibility-ffi` provides a C ABI with batch calls for other languages; it is not used by the Go processor.
- The cold path stays in Rust as a service (ADR 8), so ruVector never needs porting.

## Consequences

Best hot-path latency in the Collector and no cgo. The cost is two implementations to keep identical, addressed by ADR 4 and ADR 9.
