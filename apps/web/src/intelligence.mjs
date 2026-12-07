import { groupOf } from './visual.mjs';

// Index directed relationships once; retain the actual file pairs as evidence.
export function dependencyIndex(files, edges, level = 'Modules') {
    const ids = new Set(files.map(file => file.path));
    const keyOf = level === 'Modules' ? groupOf : path => path;
    const nodes = [...new Set(files.map(file => keyOf(file.path)))].sort();
    const links = new Map();
    for (const edge of edges) {
        if (!ids.has(edge.from) || !ids.has(edge.to)) continue;
        const key = JSON.stringify([keyOf(edge.from), keyOf(edge.to)]);
        if (!links.has(key)) links.set(key, []);
        links.get(key).push(edge);
    }
    return { nodes, links };
}

// Rank the condensation graph: mutually reachable modules share a layer.
// These are dependency-derived ranks, not inferred business responsibilities.
export function architectureLayers(nodes, links) {
    const adjacency = new Map(nodes.map(id => [id, []]));
    for (const { from, to } of links) {
        if (from !== to && adjacency.has(from) && adjacency.has(to)) adjacency.get(from).push(to);
    }
    const index = new Map(), low = new Map(), stack = [], active = new Set(), components = [];
    let next = 0;
    function visit(id) {
        index.set(id, next); low.set(id, next++); stack.push(id); active.add(id);
        for (const target of adjacency.get(id)) {
            if (!index.has(target)) { visit(target); low.set(id, Math.min(low.get(id), low.get(target))); }
            else if (active.has(target)) low.set(id, Math.min(low.get(id), index.get(target)));
        }
        if (low.get(id) === index.get(id)) {
            const component = [];
            let item;
            do { item = stack.pop(); active.delete(item); component.push(item); } while (item !== id);
            components.push(component.sort());
        }
    }
    nodes.forEach(id => { if (!index.has(id)) visit(id); });
    const owner = new Map();
    components.forEach((component, i) => component.forEach(id => owner.set(id, i)));
    const outgoing = components.map(() => new Set());
    for (const [from, targets] of adjacency) for (const to of targets) {
        if (owner.get(from) !== owner.get(to)) outgoing[owner.get(from)].add(owner.get(to));
    }
    const ranks = new Map();
    function rank(i) {
        if (!ranks.has(i)) ranks.set(i, Math.max(0, ...[...outgoing[i]].map(j => rank(j) + 1)));
        return ranks.get(i);
    }
    const layers = new Map();
    components.forEach((component, i) => {
        const depth = rank(i);
        if (!layers.has(depth)) layers.set(depth, []);
        layers.get(depth).push(...component.map(id => ({ id, cyclic: component.length > 1 })));
    });
    return [...layers].sort(([a], [b]) => b - a).map(([rank, modules]) => ({ rank, modules: modules.sort((a,b) => a.id.localeCompare(b.id)) }));
}

// Binary partition treemap: the area of every positive tile is exactly proportional.
export function treemapLayout(items, width = 1000, height = 560) {
    const positive = items.filter(item => item.value > 0).sort((a,b) => b.value - a.value || a.id.localeCompare(b.id));
    const result = [];
    function split(list, x, y, w, h) {
        if (!list.length) return;
        if (list.length === 1) { result.push({ ...list[0], x, y, w, h }); return; }
        const total = list.reduce((sum, item) => sum + item.value, 0);
        let cut = 1, partial = list[0].value;
        while (cut < list.length - 1 && Math.abs(total / 2 - partial - list[cut].value) < Math.abs(total / 2 - partial)) partial += list[cut++].value;
        const ratio = partial / total;
        if (w >= h) { split(list.slice(0, cut), x, y, w * ratio, h); split(list.slice(cut), x + w * ratio, y, w * (1-ratio), h); }
        else { split(list.slice(0, cut), x, y, w, h * ratio); split(list.slice(cut), x, y + h * ratio, w, h * (1-ratio)); }
    }
    split(positive, 0, 0, width, height);
    return result;
}
