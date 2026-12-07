import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

// Source-level guards for UI wiring; these do not replace browser interaction tests.
const source = readFileSync(new URL('./main.tsx', import.meta.url), 'utf8');
test('expanded graph has aligned and repeatable random layout controls', () => {
    assert.match(source, /setLayout\('aligned'\)\}>Aligned/);
    assert.match(source, /setLayout\('random'\); setShuffle\(n => n \+ 1\)/);
    assert.match(source, /layout: layout === 'aligned'/);
    assert.match(source, /randomize: true/);
    assert.match(source, /view, mode, layout, colorMode, shuffle\]/);
});
test('graph node selection stays expanded and full details restores inspector', () => {
    const choose = source.split('const choose = (p: string) => {')[1].split('    };')[0];
    assert.match(choose, /if \(!expandedRef.current\) setRight\(true\)/);
    assert.doesNotMatch(choose, /setExpanded\(false\)/);
    const details = source.split('function openFullDetails() {')[1].split('\n    }')[0];
    assert.match(details, /setRight\(true\)/);
    assert.match(details, /setExpanded\(false\)/);
    assert.doesNotMatch(details, /setSelected/);
});
test('expanded preview supports file, module and edge selections', () => {
    assert.match(source, /expanded && \(selectedConnection \|\| selectedModule \|\| current\)/);
    assert.match(source, /onClick=\{openFullDetails\}>More details/);
    assert.match(source, /onClick=\{clearGraphSelection\}/);
    assert.ok(source.indexOf("selector: '.edge-active'") > source.indexOf("selector: '.related'"));
});
