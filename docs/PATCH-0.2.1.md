# DevLens 0.2.1 corrective source release

- Fixed E0282 in `devlens-core`: explicitly declare `BTreeMap<String, PathBuf>` for the Cargo package map. Its lookup occurs before the insertion from which the compiler could otherwise infer the value type.
- Pin Vite 8.4.1, the upgrade proposed by the user's npm audit. Vite 8 uses Rolldown/Oxc instead of the old direct esbuild dependency. This is a major upgrade and must be tested; zero vulnerabilities are not asserted.
- Configure a dedicated Cytoscape chunk via Vite's function-form manualChunks compatibility option. This may reduce the main chunk, but the graph chunk itself may remain large. No size warning is suppressed.
- Bind frontend development and preview servers to loopback. Add a CI audit gate.
- Preserve the existing workspace retry behavior and all analysis/UI functionality.

## Verification
Seven existing Node tests passed, and the Vite configuration passed `node --check`. No Rust compiler or Cargo was available in the packaging environment. npm registry lookup failed with EAI_AGAIN; no new dependency lockfile, audit or production build could be generated. Windows runtime and chunk sizes remain unverified.

References: https://github.com/advisories/GHSA-67mh-4wv8-2f99 and https://vite.dev/guide/migration.html.
