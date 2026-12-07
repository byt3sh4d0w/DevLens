import { test } from 'node:test';
import assert from 'node:assert/strict';
import { connectionView, connectionModes, connectionDetail, connectionWidth, clusterPositions } from './connections.mjs';

const files = ['ui/a.ts', 'ui/b.ts', 'core/a.rs', 'core/b.rs', 'root.rs'].map(path => ({ path }));
const edges = [
    { from: 'ui/a.ts', to: 'core/a.rs' },
    { from: 'ui/b.ts', to: 'core/b.rs' },
    { from: 'core/a.rs', to: 'ui/a.ts' },
    { from: 'ui/a.ts', to: 'ui/b.ts' },
    { from: 'core/a.rs', to: 'core/b.rs' },
    { from: 'root.rs', to: 'core/a.rs' },
];
const view = (detail, mode, selected = '', impact = []) => connectionView(files, edges, detail, mode, selected, impact);

test('Smart module view aggregates direction and retains evidence', () => {
    const result = view('Modules', 'Smart');
    assert.equal(result.length, 3);
    const bundle = result.find(e => e.from === 'ui' && e.to === 'core');
    assert.equal(bundle.count, 2);
    assert.deepEqual(bundle.members, edges.slice(0, 2));
    assert.ok(result.some(e => e.from === 'core' && e.to === 'ui'));
});

test('Smart file view hides internal clutter and reveals selected links without double counting', () => {
    const result = view('Files', 'Smart', 'ui/a.ts');
    assert.equal(result.filter(e => e.kind === 'direct').length, 3);
    assert.equal(result.find(e => e.from === 'group:ui' && e.to === 'group:core').count, 1);
    assert.equal(new Set(result.flatMap(e => e.members)).size, result.reduce((n,e) => n + e.count, 0));
});

test('Focus displays only selected incoming and outgoing edges', () => {
    assert.deepEqual(view('Files', 'Focus'), []);
    const result = view('Files', 'Focus', 'ui/a.ts');
    assert.equal(result.length, 3);
    assert.ok(result.every(e => e.from === 'ui/a.ts' || e.to === 'ui/a.ts'));
    assert.equal(view('Modules', 'Focus', 'root').length, 1);
});

test('Only four supported modes remain', () => {
    assert.deepEqual(connectionModes, ['Smart', 'Focus', 'Full', 'Clean']);
});

test('Focus switches to files on the first click and remains there', () => {
    assert.equal(connectionDetail('Focus', 'Modules'), 'Files');
    assert.equal(connectionDetail('Focus', 'Files'), 'Files');
    assert.equal(connectionDetail('Smart', 'Files'), 'Modules');
    assert.equal(connectionDetail('Full', 'Modules'), 'Files');
    assert.equal(connectionDetail('Clean', 'Files'), 'Files');
});

test('Aggregated edges stay thin regardless of dependency count', () => {
    assert.equal(connectionWidth(1), 1);
    assert.ok(connectionWidth(10000) <= 1.6);
});

test('Cluster placement is deterministic with unique file positions', () => {
    const positions = clusterPositions(files);
    assert.equal(positions.size, files.length);
    assert.equal(new Set([...positions.values()].map(p => JSON.stringify(p))).size, files.length);
    assert.deepEqual(positions, clusterPositions([...files].reverse()));
});

test('Full retains all file edges and Clean hides all edges', () => {
    assert.deepEqual(view('Files', 'Full').flatMap(e => e.members), edges);
    assert.deepEqual(view('Files', 'Clean'), []);
    assert.deepEqual(view('Modules', 'Clean'), []);
});

test('Filtered views never emit dangling endpoints or mutate the report', () => {
    const original = JSON.stringify(edges);
    const result = connectionView(files.slice(0, 2), edges, 'Files', 'Full');
    assert.deepEqual(result.flatMap(e => e.members), [edges[3]]);
    assert.equal(JSON.stringify(edges), original);
});

test('Impact focus preserves links among selected and affected files', () => {
    const result = view('Files', 'Focus', 'core/b.rs', ['core/a.rs', 'ui/a.ts']);
    assert.ok(result.some(e => e.from === 'ui/a.ts' && e.to === 'core/a.rs'));
});
