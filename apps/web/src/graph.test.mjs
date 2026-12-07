import { test } from 'node:test';
import assert from 'node:assert/strict';
import { affected, markdown } from './graph.mjs';
test('reverse traversal follows transitive dependents and terminates cycles', () => {
    assert.deepEqual(affected([
        {
            from: 'a',
            to: 'b'
        },
        {
            from: 'b',
            to: 'c'
        },
        {
            from: 'c',
            to: 'b'
        },
        {
            from: 'd',
            to: 'a'
        }
    ], 'c'), ['a', 'b', 'd']);
});
test('isolated node', () => assert.deepEqual(affected([], 'a'), []));
test('markdown report contains real metrics and strips markup delimiters', () => {
    const out = markdown({
        files: [{
                path: '<x>\nfoo',
                language: 'Rust',
                lines: 4,
                branches: 1
            }],
        edges: [],
        unresolved_imports: 0,
        findings: [],
        warnings: []
    });
    assert.match(out, /Files: 1/);
    assert.match(out, /x foo/);
    assert.doesNotMatch(out, /<x>/);
});
test('markdown report includes import_summary breakdown when present', () => {
    const out = markdown({
        files: [],
        edges: [],
        unresolved_imports: 1,
        import_summary: {
            resolved_internal: 4,
            resolved_workspace: 2,
            declared_external: 5,
            standard_library: 3,
            non_code_asset: 1,
            dynamic_or_unsupported: 1,
            ambiguous: 0
        },
        findings: [],
        warnings: []
    });
    assert.match(out, /Resolved internal: 4/);
    assert.match(out, /Workspace dependencies: 2/);
    assert.match(out, /Declared external: 5/);
    assert.match(out, /Standard library: 3/);
});
