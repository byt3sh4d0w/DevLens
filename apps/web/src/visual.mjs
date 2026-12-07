export const palette = ['#39cda3', '#a78bfa', '#60a5fa', '#e8b768', '#f28ca8', '#67cbd8', '#9acb76'];
export function groupOf(path) {
    const p = path.split('/');
    return p[0] === 'crates' && p.length > 2 ? p.slice(0, 2).join('/') : p.length > 1 ? p[0] : 'root';
}
export function groups(files, edges) {
    const m = new Map();
    for (const f of files) {
        const id = groupOf(f.path);
        if (!m.has(id))
            m.set(id, {
                id,
                files: 0,
                lines: 0
            });
        const g = m.get(id);
        g.files++;
        g.lines += f.lines;
    }
    const links = new Map();
    const ids = new Set(files.map(f => f.path));
    for (const e of edges) {
        if (!ids.has(e.from) || !ids.has(e.to))
            continue;
        const from = groupOf(e.from), to = groupOf(e.to);
        if (from === to)
            continue;
        const key = JSON.stringify([from, to]);
        links.set(key, {
            from,
            to,
            count: (links.get(key)?.count ?? 0) + 1
        });
    }
    return {
        nodes: [...m.values()].sort((a, b) => a.id.localeCompare(b.id)),
        links: [...links.values()]
    };
}
export function tree(files) {
    const root = {
        name: 'Repository',
        path: '',
        children: new Map(),
        file: false
    };
    for (const f of files) {
        let node = root;
        const parts = f.path.split('/');
        for (let i = 0; i < parts.length; i++) {
            const name = parts[i];
            if (!node.children.has(name))
                node.children.set(name, {
                    name,
                    path: parts.slice(0, i + 1).join('/'),
                    children: new Map(),
                    file: i === parts.length - 1
                });
            node = node.children.get(name);
        }
    }
    return root;
}
export function groupedFindings(findings) {
    const m = new Map();
    for (const f of findings) {
        const key = JSON.stringify([f.path, f.rule]);
        if (!m.has(key))
            m.set(key, {
                ...f,
                lines: []
            });
        m.get(key).lines.push(f.line);
    }
    return [...m.values()];
}
export const themeNames = {
    aurora: 'Aurora / emerald',
    nebula: 'Nebula / violet',
    ocean: 'Ocean / cyan',
    ember: 'Ember / amber',
    mono: 'Obsidian / neutral'
};
export function togglePanel(state, side) {
    return {
        ...state,
        [side]: !state[side]
    };
}
const languageColors = {
    Rust: '#e8b768',
    Python: '#60a5fa',
    JavaScript: '#f5d76e',
    TypeScript: '#67cbd8'
};
export function graphColor(file, mode, colors) {
    if (mode === 'language')
        return languageColors[file.language] ?? '#9dacc0';
    if (mode === 'branches')
        return file.branches >= 50 ? '#f28ca8' : file.branches >= 10 ? '#e8b768' : '#60a5fa';
    return colors.get(groupOf(file.path)) ?? '#39cda3';
}
