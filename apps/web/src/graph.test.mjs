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
