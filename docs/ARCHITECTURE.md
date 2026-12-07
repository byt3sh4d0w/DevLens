# Architecture

The Axum adapter accepts requests on loopback (`127.0.0.1:7878`) and delegates CPU-bound work to a blocking worker with a one-analysis semaphore. Public GitHub ingestion clones without a checkout under a `ManagedProcessGroup` (Windows Job Object / Unix process group) and extracts tracked regular blobs via a persistent `git cat-file --batch` stream (2 Git extraction subprocesses total, bounded by per-file and aggregate size limits). Local ingestion requires a configured canonical `DEVLENS_ROOT`. The analysis library (`devlens-core`) has no dependency on HTTP or frontend frameworks. Tree-sitter adapters parse source; manifest-backed resolvers and an 8-category classifier produce `ImportSummary`, `ImportEvidence`, and directed edges (`importer -> imported`). Petgraph computes strongly connected components. A reverse adjacency map and BFS estimate transitive dependents in `O(V+E)` traversal time. `Report.timings` records `devlens-core` stage timings alongside backend clone/extraction diagnostics. React displays report data, never fabricated health scores.

## API

POST /api/analyze: JSON `{ "kind": "github", "source": "https://github.com/owner/repo" }` or kind `local` and a path under DEVLENS_ROOT. Header `X-DevLens-Client: local` required. Returns files, edges, cycles, findings, warnings, languages and unresolved_imports. Errors return status and an error field where handled by the application. GET /api/health returns process version and status only. POST /api/impact accepts a report and target; the browser uses local traversal instead to avoid retransmitting large reports.

## Roadmap

1. Compile and resolve dependencies on a real Rust environment; establish locked builds and formatting.
2. Add adversarial ingestion tests, disk quotas, process isolation and cancellation before expanding remote support.
3. Improve language-specific module resolution with manifest awareness and precision fixtures.
4. Add SQLite migrations and analysis history; keep core independent of storage.
5. Integrate isolated optional security tools and verified coverage import.
6. Add Tauri IPC, private repository credential handling, Git history and architecture inference.
7. Add opt-in AI with source citations and prompt-injection defenses; CLI and MCP share the core.
8. Benchmark memory, latency and accuracy; complete cross-platform packaging and release review.
