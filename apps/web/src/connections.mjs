import { groupOf } from './visual.mjs';

export const connectionModes = ['Smart', 'Focus', 'Full', 'Clean'];

// Build a view of resolved relationships without modifying the original report.
// Bundles retain the direction and every constituent file-to-file relationship.
export function connectionView(files, edges, detail, mode, selected = '', impactPaths = []) {
    const ids = new Set(files.map(file => file.path));
    const valid = edges.filter(edge => ids.has(edge.from) && ids.has(edge.to));
    const modules = detail === 'Modules';
    const buckets = new Map();
    const result = [];
    const included = new Set([selected, ...impactPaths]);

    if (mode === 'Clean') return result;

    for (const edge of valid) {
        const fromGroup = groupOf(edge.from);
        const toGroup = groupOf(edge.to);
        const related = modules
            ? fromGroup === selected || toGroup === selected
            : edge.from === selected || edge.to === selected ||
              (impactPaths.length > 0 && included.has(edge.from) && included.has(edge.to));

        if (mode === 'Focus' && (!selected || !related)) continue;
        if (!modules && mode === 'Smart' && related) {
            result.push({ ...edge, count: 1, members: [edge], kind: 'direct' });
            continue;
        }

        const aggregate = modules || (mode === 'Smart' && fromGroup !== toGroup);
        if (aggregate) {
            if (fromGroup === toGroup) continue;
            const from = modules ? fromGroup : `group:${fromGroup}`;
            const to = modules ? toGroup : `group:${toGroup}`;
            const key = JSON.stringify([from, to]);
            if (!buckets.has(key)) {
                buckets.set(key, { from, to, count: 0, members: [], kind: 'bundle' });
            }
            const bundle = buckets.get(key);
            bundle.count++;
            bundle.members.push(edge);
        } else if (mode !== 'Smart') {
            result.push({ ...edge, count: 1, members: [edge], kind: 'direct' });
        }
    }
    return [...buckets.values(), ...result];
}

// Switching connection modes never depends on a previously selected module.
export function connectionDetail(mode, currentDetail) {
    if (mode === 'Smart') return 'Modules';
    if (mode === 'Focus' || mode === 'Full') return 'Files';
    return currentDetail;
}

// Bound arrow width; counts remain visible in labels and inspector evidence.
export function connectionWidth(count) {
    return Math.min(1.6, 1 + Math.log2(Math.max(1, count)) * 0.12);
}

// Pack each module into its own non-overlapping rectangular region.
// Use a fixed cell size so switching edge visibility cannot scatter files.
export function clusterPositions(files) {
    const groups = new Map();
    for (const file of files) {
        const key = groupOf(file.path);
        if (!groups.has(key)) groups.set(key, []);
        groups.get(key).push(file.path);
    }
    const boxes = [...groups].sort(([a], [b]) => a.localeCompare(b)).map(([key, paths]) => {
        paths.sort();
        const cols = Math.ceil(Math.sqrt(paths.length));
        return { key, paths, cols, width: cols * 160 + 100, height: Math.ceil(paths.length / cols) * 115 + 110 };
    });
    const target = Math.max(650, Math.sqrt(boxes.reduce((n, b) => n + b.width * b.height, 0)) * 1.45);
    const positions = new Map();
    let x = 0, y = 0, rowHeight = 0;
    for (const box of boxes) {
        if (x && x + box.width > target) { x = 0; y += rowHeight; rowHeight = 0; }
        box.paths.forEach((path, i) => positions.set(path, {
            x: x + 80 + (i % box.cols) * 160,
            y: y + 70 + Math.floor(i / box.cols) * 115
        }));
        x += box.width;
        rowHeight = Math.max(rowHeight, box.height);
    }
    return positions;
}
