# Architecture

The Axum adapter accepts requests on loopback and delegates CPU-bound work to a blocking worker with a one-analysis semaphore. Public GitHub ingestion clones without a checkout and reads regular tracked blobs. Local ingestion requires a configured canonical root. The analysis library has no dependency on HTTP or frontend frameworks. Tree-sitter adapters parse source; file-level import heuristics produce directed edges (importer → imported). Petgraph computes strongly connected components. A reverse adjacency map and BFS estimate transitive dependents in O(V+E) traversal time, with ordered maps adding lookup overhead. The browser renders a bounded graph and independently computes the same impact relation; a parity test is a future requirement. React displays report data, never fabricated health scores.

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
