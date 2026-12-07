import { test } from 'node:test';
import assert from 'node:assert/strict';
import { groupOf, groups, tree, groupedFindings } from './visual.mjs';
const files = [
    {
        path: 'crates/core/src/lib.rs',
        lines: 12
    },
    {
        path: 'crates/gui/src/lib.rs',
        lines: 5
    },
    {
        path: 'crates/core/src/mod.rs',
        lines: 3
    }
];
test('crate grouping preserves distinct identical basenames', () => {
    assert.equal(groupOf(files[0].path), 'crates/core');
    const g = groups(files, [
        {
            from: files[1].path,
            to: files[0].path
        },
        {
            from: files[1].path,
            to: files[2].path
        },
        {
            from: files[0].path,
            to: files[2].path
        }
    ]);
    assert.deepEqual(g.nodes.map(x => [x.id, x.files, x.lines]), [['crates/core', 2, 15], ['crates/gui', 1, 5]]);
    assert.deepEqual(g.links, [{
            from: 'crates/gui',
            to: 'crates/core',
            count: 2
        }]);
});
test('tree preserves complete relative paths', () => {
    const t = tree(files);
    assert.equal(t.children.get('crates').children.get('gui').children.get('src').children.get('lib.rs').path, files[1].path);
});
test('findings group by path and rule without losing line numbers', () => {
    const f = groupedFindings([
        {
            path: 'a',
            rule: 'x',
            line: 2
        },
        {
            path: 'a',
            rule: 'x',
            line: 3
        },
        {
            path: 'b',
            rule: 'x',
            line: 4
        }
    ]);
    assert.deepEqual(f.map(x => x.lines), [[2, 3], [4]]);
});
test('filtered groups exclude cross-boundary links', () => {
    assert.deepEqual(groups(files.slice(0, 1), [{
            from: files[1].path,
            to: files[0].path
        }]).links, []);
});
test('explorer and inspector toggles independently restore every panel state', async () => {
    const { togglePanel } = await import('./visual.mjs');
    for (const left of [false, true])
        for (const right of [false, true]) {
            const state = {
                left,
                right
            };
            for (const side of ['left', 'right']) {
                const next = togglePanel(state, side);
                assert.equal(next[side], !state[side]);
                assert.equal(next[side === 'left' ? 'right' : 'left'], state[side === 'left' ? 'right' : 'left']);
                assert.deepEqual(togglePanel(next, side), state);
            }
        }
});
test('graph color modes use real file attributes and distinct thresholds', async () => {
    const { graphColor } = await import('./visual.mjs');
    const f = {
        path: 'crates/core/src/lib.rs',
        language: 'Rust',
        branches: 5
    };
    const colors = new Map([['crates/core', '#123456']]);
    assert.equal(graphColor(f, 'group', colors), '#123456');
    assert.notEqual(graphColor(f, 'language', colors), graphColor({
        ...f,
        language: 'Python'
    }, 'language', colors));
    assert.equal(graphColor(f, 'branches', colors), '#60a5fa');
    assert.equal(graphColor({
        ...f,
        branches: 10
    }, 'branches', colors), '#e8b768');
    assert.equal(graphColor({
        ...f,
        branches: 50
    }, 'branches', colors), '#f28ca8');
});
