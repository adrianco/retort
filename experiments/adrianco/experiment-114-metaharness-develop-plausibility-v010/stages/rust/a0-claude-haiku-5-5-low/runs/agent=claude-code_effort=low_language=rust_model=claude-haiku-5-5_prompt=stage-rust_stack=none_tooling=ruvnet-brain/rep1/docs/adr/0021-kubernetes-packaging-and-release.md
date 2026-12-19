# 21. Kubernetes packaging and release

Status: accepted · 16 December 2026

## Context

The processor and the cold-path service exist as code, an `ocb` builder configuration and a local smoke test, but nobody can install them on an OpenTelemetry-based system without building from source. Most such systems run on Kubernetes and already manage collectors with the OpenTelemetry Helm chart or Operator.

## Decision

- **Topology: a gateway.** Plausibility runs as a Collector gateway Deployment that agents and SDKs send OTLP to, not as a DaemonSet agent. The hot path keeps state per series, so every point of a series must reach the same instance. A gateway gives that with one replica; for more than one, agents route with the contrib `loadbalancing` exporter (`routing_key: streamID`). The cold path is one replica shared by all gateways.
- **Two images.** `plausibility-collector` is the `ocb` distribution, with the OTLP and OTLP/HTTP exporters, `memory_limiter` and `health_check`, on distroless static (cross-compiled, amd64 and arm64). `plausibility-cold` is the cold-path gRPC server (ADR 8) on distroless cc, for amd64 and arm64 in one manifest list. Both run as non-root with a read-only root filesystem.
- **Manifests as kustomize, plus Helm values.** A kustomize base (collector and cold path), an overlay for the cold path alone, and a `values.yaml` for the upstream OpenTelemetry Collector chart, rather than a chart of our own. Default image tag `main`; a release pins the tag.
- **Releases are drafts.** A `v*` tag builds the images (`X.Y.Z` and `latest`), binaries for running without Kubernetes, `install.yaml` and `install-cold.yaml` rendered with pinned tags, the Helm values and the manifests directory, and attaches them to a draft release for the owner to publish. Pushes to `main` that change the images' inputs rebuild the `main` images.
- **Tested end to end in CI.** A script builds both images, deploys them to kind (kustomize and Helm variants), plays simulator traffic over OTLP, and checks that the five verdict labels reach Prometheus and that the cold path received batches.

## Consequences

Install is one `kubectl apply`. The in-cluster default `expected_interval` is 60 s (the SDK's export interval), not the simulator's per-metric rules, so sites must set it to their interval for `MISSING` and `INFREQUENT` to be meaningful. The cold path's topology checks (hazards 2, 4, 9) need a declared topology file; without one only the data-alone checks run.
