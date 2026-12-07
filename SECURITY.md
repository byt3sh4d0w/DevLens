# Security policy (development preview)

Do not expose this application to the network. Only analyze repositories you are authorized to inspect.

## Trust Boundary & Local API Controls
- **Loopback-only binding:** The API binds strictly to `127.0.0.1:7878`.
- **Browser-origin protection (not user authentication):** Analysis endpoints validate `Host` (`127.0.0.1:7878` or `localhost:7878`), `Origin` (when present, `http://127.0.0.1:7878` or `http://localhost:7878`), `Sec-Fetch-Site` (when present, `same-origin` or `none`), and `X-DevLens-Client: local`. This protects against cross-origin browser requests and DNS rebinding, but **does not authenticate against arbitrary local processes** running under the same OS user.
- **No repository execution:** No repository build, `build.rs`, `npm install`, or Python script is invoked.
- **Git subprocess isolation:** Remote GitHub URLs are strictly validated and canonicalized (`https://github.com/<owner>/<repo>.git`, rejecting embedded credentials, queries, fragments, ports, traversal, and option injection). Clones use `--no-checkout`, `protocol.allow=never` (HTTPS only), `http.followRedirects=false`, an isolated empty `core.hooksPath`, and `ManagedProcessGroup` (Windows Job Objects with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` / Unix process groups) so helper processes such as `git-remote-https.exe` cannot survive timeouts or cancellations.
- **Filesystem & extraction limits:** Local traversal skips symlinks and checks canonical `DEVLENS_ROOT` boundaries; remote extraction uses persistent `git cat-file --batch` with per-file (`1 MiB`), aggregate (`64 MiB`), and file-count (`5,000`) limits enforced before memory allocation.
- **Secret redaction & dependency hygiene:** Pattern findings redact matching credential values (`Cargo.lock` scanned with `cargo-deny`; `serde_json` updated to `>=1.0.157` for `RUSTSEC-2026-0649` / `RUSTSEC-2026-0650`).

Report security defects privately to the repository maintainer.
