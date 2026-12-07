import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

// Check the source configuration without requiring a browser or Cytoscape install.
const source = readFileSync(new URL('./main.tsx', import.meta.url), 'utf8');

test('file nodes have the requested circular style without changing group shape', () => {
    assert.match(source, /classes: 'file'/);
    assert.match(source, /classes: 'group'/);
    assert.match(source, /shape: 'round-rectangle'/);
    const style = source.match(/selector: 'node\.file',\s*style: \{([\s\S]*?)\}/)?.[1];
    assert.ok(style);
    for (const property of [
        "shape: 'ellipse'",
        "'border-width': 1.5",
        "'background-opacity': 0.85",
        "'font-size': 11",
        "'text-valign': 'bottom'",
        "'text-halign': 'center'",
        "'text-margin-y': 7",
        "'text-outline-width': 2",
    ]) {
        assert.ok(style.includes(property), property);
    }
});
