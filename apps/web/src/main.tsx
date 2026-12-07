import React, { useState, useEffect, useRef, useMemo } from 'react';
import { createRoot } from 'react-dom/client';
import cytoscape from 'cytoscape';
import { affected, markdown } from './graph.mjs';
import { palette, groupOf, groups, tree, groupedFindings, graphColor, themeNames, togglePanel } from './visual.mjs';
import { connectionModes, connectionView, connectionDetail, connectionWidth, clusterPositions, type ConnectionMode, type DisplayConnection } from './connections.mjs';
import { ArchitectureView, TreemapView, MatrixView } from './IntelligenceViews';
import './style.css';
type FileInfo = {
    path: string;
    language: string;
    lines: number;
    branches: number;
    syntax_errors: boolean;
    symbols: {
        name: string;
        kind: string;
        line: number;
    }[];
};
type Edge = {
    from: string;
    to: string;
};
type ImportSummary = {
    total_statements: number;
    expanded_targets: number;
    resolved_internal: number;
    resolved_workspace: number;
    declared_external: number;
    standard_library: number;
    non_code_asset: number;
    dynamic_or_unsupported: number;
    ambiguous: number;
    unresolved: number;
    unique_edges: number;
};
type ImportEvidence = {
    source_file: string;
    line: number;
    raw_expression: string;
    language: string;
    classification: string;
    resolved_target?: string;
    candidate_targets?: string[];
    reason: string;
    confidence: string;
};
type Report = {
    files: FileInfo[];
    edges: Edge[];
    cycles: string[][];
    findings: {
        path: string;
        line: number;
        rule: string;
        severity: string;
        message: string;
        context?: string;
        confidence?: string;
    }[];
    warnings: string[];
    languages: Record<string, number>;
    unresolved_imports: number;
    external_or_builtin_imports?: number;
    non_file_imports?: number;
    import_summary?: ImportSummary;
    import_evidence?: ImportEvidence[];
};
type TreeNode = {
    name: string;
    path: string;
    file: boolean;
    children: Map<string, TreeNode>;
};
const num = (n: number) => n.toLocaleString();
// Render the expandable repository tree using full relative paths.
function Tree({ node, selected, choose, search }: {
    node: TreeNode;
    selected: string;
    choose: (p: string) => void;
    search: boolean;
}) {
    if (node.file)
        return <button title={node.path} className={'treefile ' + (selected === node.path ? 'chosen' : '')} onClick={() => choose(node.path)}>
            <span className="fileicon">◇</span>
            {node.name}
        </button>;
    return <details open={search || node.path === '' ? true : undefined}>
            <summary>
                {node.name}
            </summary>
            <div className="treechildren">
                {[...node.children.values()].sort((a, b) => Number(a.file) - Number(b.file) || a.name.localeCompare(b.name)).map(n => <Tree key={n.path} node={n} selected={selected} choose={choose} search={search}/>)}
            </div>
        </details>;
}
// Application state, analysis requests and workspace rendering.
function App() {
    const [source, setSource] = useState('');
    const [kind, setKind] = useState('github');
    const [report, setReport] = useState<Report | null>(null);
    const [busy, setBusy] = useState(false);
    const [elapsed, setElapsed] = useState(0);
    // Show elapsed time, not an invented download percentage.
    useEffect(() => {
        if (!busy) return;
        const started = Date.now();
        const timer = window.setInterval(() => {
            setElapsed(Math.floor((Date.now() - started) / 1000));
        }, 1000);
        return () => window.clearInterval(timer);
    }, [busy]);
    const [error, setError] = useState('');
    const [selected, setSelected] = useState('');
    const [filter, setFilter] = useState('');
    const [moduleFilter, setModuleFilter] = useState('');
    const [view, setView] = useState('Overview');
    const [mode, setMode] = useState('Modules');
    const [layout, setLayout] = useState('cose');
    const [shuffle, setShuffle] = useState(0);
    const [isolated, setIsolated] = useState(false);
    const [connectionMode, setConnectionMode] = useState<ConnectionMode>('Smart');
    const [impactFocus, setImpactFocus] = useState(false);
    const [selectedGroup, setSelectedGroup] = useState('');
    const [selectedConnection, setSelectedConnection] = useState<DisplayConnection | null>(null);
    const [selectedEdgeKey, setSelectedEdgeKey] = useState('');
    const [left, setLeft] = useState(() => !window.matchMedia('(max-width: 850px)').matches);
    const [right, setRight] = useState(() => !window.matchMedia('(max-width: 850px)').matches);
    const [sort, setSort] = useState<'branches' | 'lines'>('branches');
    const [hover, setHover] = useState('');
    const [theme, setTheme] = useState('aurora');
    const [colorMode, setColorMode] = useState('group');
    const savedPanels = useRef<{
        left: boolean;
        right: boolean;
    } | null>(null);
    const [expanded, setExpanded] = useState(false);
    const expandedRef = useRef(false);
    expandedRef.current = expanded;
    // Keep both panel toggles independent; narrow screens show one panel at a time.
    function toggleSide(side: 'left' | 'right') {
        const next = togglePanel({
            left,
            right
        }, side);
        const narrow = window.matchMedia('(max-width: 850px)').matches;
        setLeft(narrow && side === 'right' && next.right ? false : next.left);
        setRight(narrow && side === 'left' && next.left ? false : next.right);
        setExpanded(false);
        savedPanels.current = null;
    }
    // Save panel visibility before entering the expanded workspace.
    function expandWorkspace() {
        if (expanded && savedPanels.current) {
            setLeft(savedPanels.current.left);
            setRight(savedPanels.current.right);
            savedPanels.current = null;
            setExpanded(false);
        }
        else {
            savedPanels.current = {
                left,
                right
            };
            setLeft(false);
            setRight(false);
            setExpanded(true);
        }
    }
    useEffect(() => {
        document.documentElement.dataset.theme = theme;
    }, [theme]);
    useEffect(() => {
        const onKey = (e: KeyboardEvent) => {
            if (e.key === 'Escape' && expanded) {
                expandWorkspace();
            }
        };
        window.addEventListener('keydown', onKey);
        return () => window.removeEventListener('keydown', onKey);
    }, [expanded, left, right]);
    const host = useRef<HTMLDivElement>(null), cy = useRef<cytoscape.Core | null>(null);
    const files = useMemo(() => report?.files.filter(f => (!moduleFilter || groupOf(f.path) === moduleFilter) && f.path.toLowerCase().includes(filter.toLowerCase())) ?? [], [report, filter, moduleFilter]);
    const current = report?.files.find(f => f.path === selected);
    const currentEvidence = useMemo(() => report?.import_evidence?.filter(ev => ev.source_file === selected) ?? [], [report, selected]);
    const impacts = useMemo(() => report && selected ? affected(report.edges, selected) : [], [report, selected]);
    const grouped = useMemo(() => groups(files, report?.edges ?? []), [files, report]);
    const colors = useMemo(() => new Map<string, string>(groups(report?.files ?? [], []).nodes.map((g, i) => [g.id, palette[i % palette.length]])), [report]);
    const explorer = useMemo(() => tree(files) as TreeNode, [files]);
    const connected = useMemo(() => new Set(report?.edges.flatMap(e => [e.from, e.to]) ?? []), [report]);
    const visible = useMemo(() => files.filter(f => isolated || connected.has(f.path)).slice(0, 600), [files, isolated, connected]);
    const moduleDetail = mode === 'Modules';
    const displayedConnections = useMemo(() => connectionView(
        moduleDetail ? files : visible, report?.edges ?? [],
        moduleDetail ? 'Modules' : 'Files', connectionMode,
        moduleDetail ? (selectedGroup || (selected ? groupOf(selected) : '')) : selected, impactFocus ? impacts : []
    ), [moduleDetail, files, visible, report, connectionMode, selectedGroup, selected, impactFocus, impacts]);
    // Graph selections stay inside expanded mode; only More details restores panels.
    function clearGraphSelection() {
        setSelected('');
        setSelectedGroup('');
        setSelectedConnection(null);
        setSelectedEdgeKey('');
        setImpactFocus(false);
    }
    function openFullDetails() {
        setLeft(savedPanels.current?.left ?? left);
        setRight(true);
        setExpanded(false);
        savedPanels.current = null;
    }
    const selectedModule = grouped.nodes.find(g => g.id === selectedGroup);
    const choose = (p: string) => {
        setSelectedConnection(null);
        setSelectedEdgeKey('');
        setSelectedGroup('');
        setImpactFocus(false);
        setSelected(p);
        if (!expandedRef.current) setRight(true);
    };
    useEffect(() => {
        setSelectedConnection(null);
        setSelectedEdgeKey('');
    }, [filter, moduleFilter, report, view, mode, isolated, connectionMode]);
    useEffect(() => {
        if (!host.current || !report || view !== 'Graph')
            return;
        const modules = mode === 'Modules';
        const counts = new Map<string, number>();
        for (const e of report.edges) {
            counts.set(e.from, (counts.get(e.from) ?? 0) + 1);
            counts.set(e.to, (counts.get(e.to) ?? 0) + 1);
        }
        const positions = clusterPositions(visible);
        const elements: cytoscape.ElementDefinition[] = modules ? [
            ...grouped.nodes.map((g, i) => ({
                position: { x: (i % Math.ceil(Math.sqrt(grouped.nodes.length))) * 220, y: Math.floor(i / Math.ceil(Math.sqrt(grouped.nodes.length))) * 180 },
                data: {
                    id: g.id,
                    label: g.id + '\n' + g.files + ' files',
                    color: colors.get(g.id),
                    size: Math.min(125, 65 + Math.sqrt(g.files) * 6)
                },
                classes: 'module'
            })),
        ] : [
            ...grouped.nodes.filter(g => visible.some(f => groupOf(f.path) === g.id)).map(g => ({
                data: {
                    id: 'group:' + g.id,
                    label: g.id,
                    color: colors.get(g.id),
                    size: 35
                },
                classes: 'group'
            })),
            ...visible.map(f => ({ data: {
                    id: f.path,
                    parent: 'group:' + groupOf(f.path),
                    label: f.path.split('/').pop(),
                    color: graphColor(f, colorMode, colors),
                    size: Math.min(64, 30 + Math.sqrt(counts.get(f.path) ?? 0) * 6)
                }, position: positions.get(f.path), classes: 'file' })),
        ];
        // Use aggregated topology for module layout and actual file topology for file layout.
        // Presentation edges are replaced after layout; changing modes does not move nodes.
        const layoutEdges = connectionView(modules ? files : visible, report.edges,
            modules ? 'Modules' : 'Files', 'Full');
        elements.push(...layoutEdges.map((edge, index) => ({ data: {
            id: `layout-edge:${index}`, source: edge.from, target: edge.to, weight: 1
        } })));
        // Base styles apply to groups and modules; the file selector restores circular file nodes.
        const graph = cytoscape({
            container: host.current,
            elements,
            style: [
                {
                    selector: 'node',
                    style: {
                        'background-color': 'data(color)',
                        'background-opacity': .46,
                        'border-color': 'data(color)',
                        'border-width': 2,
                        label: 'data(label)',
                        color: '#e2eaf3',
                        'font-size': 14,
                        'text-wrap': 'wrap',
                        'text-max-width': '135px',
                        'text-valign': 'bottom',
                        'text-margin-y': 8,
                        width: 'data(size)',
                        height: 'data(size)',
                        'text-outline-color': '#0b1017',
                        'text-outline-width': 2,
                        shape: 'round-rectangle'
                    }
                },
                {
                    selector: 'node.file',
                    style: {
                        // Circular file nodes (folder boundaries stay rectangular).
                        shape: 'ellipse',
                        'border-width': 1.5,
                        'background-opacity': 0.85,
                        // File label position and readability.
                        'font-size': 11,
                        'text-valign': 'bottom',
                        'text-halign': 'center',
                        'text-margin-y': 7,
                        'text-outline-width': 2,
                        'text-max-width': '125px',
                        'text-wrap': 'ellipsis'
                    }
                },
                {
                    selector: '.group',
                    style: {
                        'background-opacity': .085,
                        'border-style': 'dashed',
                        'border-width': 1,
                        'text-valign': 'top',
                        'text-halign': 'center',
                        'font-size': 16,
                        padding: '30px'
                    }
                },
                {
                    selector: 'edge',
                    style: {
                        width: 'data(weight)',
                        'line-color': '#71859d',
                        'target-arrow-color': '#91a7bc',
                        'target-arrow-shape': 'triangle',
                        'curve-style': 'bezier',
                        opacity: .78
                    }
                },
                {
                    selector: 'edge[label]',
                    style: {
                        label: 'data(label)',
                        'font-size': 11,
                        color: '#b8c9dc',
                        'text-background-color': '#101722',
                        'text-background-opacity': .9,
                        'text-background-padding': '3px'
                    }
                },
                {
                    selector: 'edge.bundle',
                    style: { 'line-color': '#46c9b4', 'target-arrow-color': '#46c9b4', opacity: .85 }
                },
                {
                    selector: 'edge.incoming',
                    style: { 'line-color': '#e8b768', 'target-arrow-color': '#e8b768', opacity: 1, width: 1.5 }
                },
                {
                    selector: '.active',
                    style: {
                        'border-color': '#ffe0a0',
                        'border-width': 4
                    }
                },
                {
                    selector: '.impact',
                    style: {
                        'border-color': '#f58b75',
                        'border-width': 3
                    }
                },
                {
                    selector: '.related',
                    style: {
                        'line-color': '#4ce0b5',
                        'target-arrow-color': '#4ce0b5',
                        opacity: 1,
                        width: 1.5
                    }
                },
                {
                    selector: '.edge-active',
                    style: {
                        'line-color': '#82ebcd',
                        'target-arrow-color': '#82ebcd',
                        opacity: 1,
                        width: 3.2,
                        'z-index': 9999
                    }
                },
                {
                    selector: '.dim',
                    style: { opacity: .12 }
                }
            ],
            layout: layout === 'aligned' || (!modules && layout === 'cose') ? {
                name: 'preset',
                fit: true,
                padding: 45
            } : layout === 'circle' ? {
                name: 'circle',
                padding: 45,
                animate: false
            } : layout === 'breadthfirst' ? {
                name: 'breadthfirst',
                directed: true,
                padding: 40,
                spacingFactor: 1.5,
                animate: false
            } : {
                name: 'cose',
                animate: false,
                randomize: true,
                padding: 42,
                nodeRepulsion: () => 14000,
                idealEdgeLength: () => 160,
                componentSpacing: 140
            },
            minZoom: .08,
            maxZoom: 5
        });
        cy.current = graph;
        graph.on('tap', 'node', e => {
            const id = e.target.id();
            if (modules || id.startsWith('group:')) {
                setSelectedGroup(modules ? id : id.slice(6));
                setSelected('');
                setSelectedConnection(null);
                setSelectedEdgeKey('');
                setImpactFocus(false);
                if (!expandedRef.current) setRight(true);
            } else {
                choose(id);
            }
        });
        graph.on('tap', 'edge', e => {
            const connection = e.target.data('connection') as DisplayConnection | undefined;
            const edgeKey = e.target.data('edgeKey') as string | undefined;
            if (connection) {
                setSelectedConnection(connection);
                setSelectedEdgeKey(edgeKey ?? '');
                if (!expandedRef.current) setRight(true);
            }
        });
        graph.on('tap', e => {
            if (e.target === graph) {
                setSelected('');
                setSelectedGroup('');
                setSelectedConnection(null);
                setSelectedEdgeKey('');
                setImpactFocus(false);
            }
        });
        graph.on('mouseover', 'node', e => setHover(e.target.id().replace(/^group:/, '')));
        graph.on('mouseout', 'node', () => setHover(''));
        const observer = new ResizeObserver(() => graph.resize());
        observer.observe(host.current);
        return () => {
            observer.disconnect();
            graph.destroy();
            cy.current = null;
        };
    }, [report, visible, grouped, colors, view, mode, layout, colorMode, shuffle]);
    useEffect(() => {
        const frame = requestAnimationFrame(() => {
            const g = cy.current;
            if (g) {
                g.resize();
                g.fit(undefined, 40);
            }
        });
        return () => cancelAnimationFrame(frame);
    }, [left, right, expanded]);
    useEffect(() => {
        const g = cy.current;
        if (!g)
            return;
        // Switch only presentation edges. Node positions and the viewport remain intact.
        g.batch(() => {
            g.edges().remove();
            g.nodes().removeClass('active impact related dim');
            g.add(displayedConnections.map((edge, index) => ({
                group: 'edges' as const,
                data: {
                    id: `connection:${index}`,
                    source: edge.from,
                    target: edge.to,
                    weight: edge.kind === 'bundle' ? connectionWidth(edge.count) : 1,
                    ...(edge.kind === 'bundle' ? { label: String(edge.count) } : {}),
                    connection: edge,
                    edgeKey: `${edge.kind}|${edge.from}|${edge.to}|${edge.count}`
                },
                classes: edge.kind === 'bundle' ? 'bundle' : ''
            })));
            const activeId = moduleDetail ? (selectedGroup || (selected ? groupOf(selected) : '')) : (selectedGroup ? `group:${selectedGroup}` : selected);
            if (selectedEdgeKey) {
                const selectedEdge = g.edges().filter(edge => edge.data('edgeKey') === selectedEdgeKey);
                selectedEdge.addClass('edge-active');
                selectedEdge.connectedNodes().removeClass('dim').addClass('active');
                selectedEdge.connectedNodes().ancestors().removeClass('dim');
            }
            if (!activeId) return;
            const active = g.getElementById(activeId);
            if (active.empty()) return;
            if (connectionMode === 'Focus') g.nodes().addClass('dim');
            active.removeClass('dim').addClass('active');
            active.ancestors().removeClass('dim');
            active.neighborhood('node').removeClass('dim');
            active.neighborhood('node').ancestors().removeClass('dim');
            active.outgoers('edge').addClass('related');
            active.incomers('edge').addClass('incoming');
            if (!moduleDetail) {
                for (const path of impacts) {
                    const node = g.getElementById(path);
                    node.addClass('impact');
                    if (impactFocus) {
                        node.removeClass('dim');
                        node.ancestors().removeClass('dim');
                    }
                }
            }
        });
    }, [displayedConnections, selected, selectedGroup, selectedEdgeKey, impacts, impactFocus, connectionMode,
        moduleDetail, view, visible, grouped, colors, mode, layout, colorMode, shuffle]);
    // Send the analysis request to the local Rust API.
    async function run(e: React.FormEvent) {
        e.preventDefault();
        setElapsed(0);
        setBusy(true);
        setError('');
        try {
            const res = await fetch('/api/analyze', {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json',
                    'X-DevLens-Client': 'local'
                },
                body: JSON.stringify({
                    source: source.trim(),
                    kind
                })
            });
            if (!res.ok) {
                const body = await res.json().catch(() => ({}));
                throw Error(body.error ?? `Request failed (${res.status})`);
            }
            setReport(await res.json());
            setSelected('');
            setSelectedGroup('');
            setSelectedConnection(null);
            setSelectedEdgeKey('');
            setImpactFocus(false);
            setConnectionMode('Smart');
            setMode('Modules');
            setFilter('');
            setModuleFilter('');
            setView('Overview');
        }
        catch (e) {
            setError(e instanceof Error ? e.message : 'Analysis failed');
        }
        finally {
            setBusy(false);
        }
    }
    // Export the current report without a server round trip.
    function save(format: 'json' | 'md') {
        if (!report)
            return;
        const url = URL.createObjectURL(new Blob([format === 'json' ? JSON.stringify(report, null, 2) : markdown(report)], { type: format === 'json' ? 'application/json' : 'text/markdown' }));
        const a = document.createElement('a');
        a.href = url;
        a.download = `devlens-report.${format}`;
        a.click();
        setTimeout(() => URL.revokeObjectURL(url), 1000);
    }
    const stats = report ? [['Source files', report.files.length], ['Resolved links', report.edges.length], ['Source lines', report.files.reduce((a, f) => a + f.lines, 0)], ['Review matches', report.findings.length]] : [];
    const exploreModule = (id: string) => {
        setModuleFilter(id);
        setFilter('');
        setView('Graph');
        setMode('Files');
        setConnectionMode('Smart');
        setSelectedGroup('');
        setSelected('');
        setIsolated(true);
    };
    const intelligenceProps = { files, edges: report?.edges ?? [], colors, explore: exploreModule, choose };
    return <>
            {!expanded && <header>
                <div className="brand"><b>◈</b> DevLens <small>REPOSITORY INTELLIGENCE</small></div>
                <form onSubmit={run}>
                    <select aria-label="Source type" value={kind} onChange={e => setKind(e.target.value)}>
                        <option value="github">GitHub</option>
                        <option value="local">Local folder</option>
                    </select>
                    <input aria-label="Repository" required value={source} onChange={e => setSource(e.target.value)} placeholder={kind === 'github' ? 'https://github.com/owner/repository' : 'Path within DEVLENS_ROOT'}/>
                    <button className="primary" disabled={busy}>
                        {busy ? 'Analyzing…' : 'Analyze repository'}
                    </button>
                </form>
                <label className="theme-control">
                    <span>Theme</span>
                    <select aria-label="Color theme" value={theme} onChange={e => setTheme(e.target.value)}>
                        {Object.entries(themeNames).map(([key, name]) => <option key={key} value={key}>
                            {name}
                        </option>)}
                    </select>
                </label>
                <span className="local">● LOCAL</span>
            </header>}
            {busy && <div role="status" className="progress">Fetching and analyzing source files… {Math.floor(elapsed / 60)}m {elapsed % 60}s elapsed. Large repositories may take several minutes.</div>}
            {error && <div role="alert" className="error">
                {error}
            </div>}
            <main className={`${left ? 'show-left' : ''} ${right ? 'show-right' : ''} ${expanded ? 'workspace-expanded' : ''}`}>
                {!expanded && <nav className="workspace-nav" aria-label="Workspace navigation">
                    <button className="panel-toggle" aria-label="Toggle explorer" aria-controls="repository-explorer" aria-expanded={left} title={left ? 'Hide explorer' : 'Show explorer'} onClick={() => toggleSide('left')}>☰ <span>Explorer</span></button>
                    <div className="tabs">
                        {['Overview', 'Graph', 'Matrix', 'Quality', 'Security', 'Architecture', 'Treemap'].map((v, i) => <button key={v} aria-current={view === v ? 'page' : undefined} className={view === v ? 'chosen' : ''} onClick={() => setView(v)}>
                            <span className="tab-icon" aria-hidden="true">
                                {['▦', '⌘', '▤', '◈', '◇', '▧', '▥'][i]}
                            </span>
                            {v}
                        </button>)}
                    </div>
                    <div className="exports">
                        {report && <>
                            <button title="Export JSON report" onClick={() => save('json')}>JSON</button>
                            <button title="Export Markdown report" onClick={() => save('md')}>MD</button>
                        </>}
                        <button aria-label={expanded ? 'Restore panels' : 'Expand workspace'} title={expanded ? 'Restore panels (Esc)' : 'Expand workspace'} aria-pressed={expanded} onClick={expandWorkspace}>
                            {expanded ? '↙' : '⛶'}
                            <span>
                                {expanded ? 'Restore' : 'Expand'}
                            </span>
                        </button>
                        <button className="panel-toggle" aria-label="Toggle inspector" aria-controls="file-inspector" aria-expanded={right} title={right ? 'Hide inspector' : 'Show inspector'} onClick={() => toggleSide('right')}>▥ <span>Inspector</span></button>
                    </div>
                </nav>}
                <aside id="repository-explorer" className="left" hidden={!left}>
                    <div className="panel-heading">
                        <h2>Explorer</h2>
                        <button aria-label="Hide explorer" title="Hide explorer" onClick={() => toggleSide('left')}>×</button>
                    </div>
                    {report && <>
                        <div className="stats">
                            {stats.slice(0, 2).map(([label, n]) => <div key={label}>
                                <strong>
                                    {num(Number(n))}
                                </strong>
                                {label}
                            </div>)}
                        </div>
                        <h3>Languages</h3>
                        {Object.entries(report.languages).map(([lang, count], i) => <div className="lang" key={lang}>
                            <span>
                                <i style={{ background: graphColor({
                                path: '',
                                language: lang,
                                branches: 0
                                }, 'language', colors) }}/>
                                {lang}
                            </span>
                            <b>
                                {count}
                            </b>
                        </div>)}
                        <h3>Files <small>
                                {files.length}
                            </small></h3>
                        <input aria-label="Filter files" placeholder="Search files or folders" value={filter} onChange={e => setFilter(e.target.value)}/>
                        {(filter || moduleFilter) && <button onClick={() => { setFilter(''); setModuleFilter(''); }}>Clear filter</button>}
                        <div className="filelist">
                            <Tree node={explorer} selected={selected} choose={choose} search={!!filter}/>
                        </div>
                    </>}
                </aside>
                <section className="workspace">
                    {expanded && (view !== 'Graph' || !report) && <div className="intel-restore"><button onClick={expandWorkspace}>↙ Restore workspace (Esc)</button></div>}
                    {!report ? <div className="empty">
                        <div className="heroicon">◈</div>
                        <h1>Understand your codebase.</h1>
                        <p>Explore repository structure, dependencies and review findings without executing repository code.</p>
                        <p>Rust · Python · JavaScript · TypeScript</p>
                    </div> : <>
                        {!expanded && report.warnings.length > 0 && <details className="warnings">
                            <summary>{report.warnings.length} analysis warnings</summary>
                            {report.warnings.map((w, i) => <p key={i}>
                                {w}
                            </p>)}
                        </details>}
                        {view === 'Graph' ? <>
                            {expanded && <div className="graph-overlay-controls">
                                <button className="chosen" onClick={expandWorkspace}>↙ Restore</button>
                                <span className="layout-caption">Layout</span>
                                <button aria-pressed={layout === 'aligned' || layout === 'cose' && !moduleDetail} className={layout === 'aligned' || layout === 'cose' && !moduleDetail ? 'chosen' : ''} onClick={() => setLayout('aligned')}>Aligned</button>
                                <button aria-pressed={layout === 'random'} className={layout === 'random' ? 'chosen' : ''} title="Randomize graph layout (click again to reshuffle)" onClick={() => { setLayout('random'); setShuffle(n => n + 1); }}>Random</button>
                                <button aria-label="Zoom in" onClick={() => { const g = cy.current; if (g) g.zoom({ level: Math.min(g.maxZoom(), g.zoom() * 1.25), renderedPosition: { x: g.width() / 2, y: g.height() / 2 } }); }}>+</button>
                                <button aria-label="Zoom out" onClick={() => { const g = cy.current; if (g) g.zoom({ level: Math.max(g.minZoom(), g.zoom() / 1.25), renderedPosition: { x: g.width() / 2, y: g.height() / 2 } }); }}>−</button>
                                <button onClick={() => cy.current?.fit(undefined, 55)}>Fit</button>
                            </div>}
                            {!expanded && <div className="graphbar">
                                <div>
                                    <b>
                                        Repository X-Ray
                                    </b>
                                    <small>{mode === 'Modules' ? `${grouped.nodes.length} groups · ${grouped.links.length} inter-group links` : `${visible.length} / ${files.length} files shown`} · arrows point to dependencies{!moduleDetail && files.length > 600 ? ' · 600-file display limit' : ''}</small>
                                </div>
                                <div className="controls">
                                    {(filter || moduleFilter) && <button title="Clear file filter" onClick={() => { setFilter(''); setModuleFilter(''); }}>Clear filter ×</button>}
                                    {view === 'Graph' && <>
                                        <select aria-label="Graph detail" value={mode} onChange={e => {
                                            setMode(e.target.value);
                                            setSelectedConnection(null);
                                        }}>
                                            <option>Modules</option>
                                            <option>Files</option>
                                        </select>
                                        <label><input type="checkbox" checked={isolated} onChange={e => setIsolated(e.target.checked)}/>Isolated</label>

                                    </>}
                                    <select aria-label="Layout" value={layout} onChange={e => setLayout(e.target.value)}>
                                        <option value="cose">Cluster</option>
                                    <option value="aligned">Aligned</option>
                                    <option value="random">Random</option>
                                        <option value="breadthfirst">Flow</option>
                                        <option value="circle">Radial</option>
                                    </select>
                                    {view === 'Graph' && mode === 'Files' && <select aria-label="Node color" value={colorMode} onChange={e => setColorMode(e.target.value)}>
                                        <option value="group">Color: module</option>
                                        <option value="language">Color: language</option>
                                        <option value="branches">Color: branch count</option>
                                    </select>}
                                    <button aria-label="Zoom in" onClick={() => {
                                    const g = cy.current;
                                    if (g)
                                    g.zoom({
                                    level: Math.min(g.maxZoom(), g.zoom() * 1.25),
                                    renderedPosition: {
                                    x: g.width() / 2,
                                    y: g.height() / 2
                                    }
                                    });
                                    }}>+</button>
                                    <button aria-label="Zoom out" onClick={() => {
                                    const g = cy.current;
                                    if (g)
                                    g.zoom({
                                    level: Math.max(g.minZoom(), g.zoom() / 1.25),
                                    renderedPosition: {
                                    x: g.width() / 2,
                                    y: g.height() / 2
                                    }
                                    });
                                    }}>−</button>
                                    <button onClick={() => cy.current?.fit(undefined, 55)}>Fit</button>
                                </div>
                            </div>}
                            {!expanded && <div className="connection-toolbar">
                                <span className="connection-caption">Connections</span>
                                <div className="connection-modes" role="group" aria-label="Connection visibility">
                                    {connectionModes.map(option => <button key={option}
                                        className={connectionMode === option ? 'chosen' : ''}
                                        aria-pressed={connectionMode === option}
                                        onClick={() => {
                                            setConnectionMode(option);
                                            setSelectedConnection(null);
                                            setSelectedEdgeKey('');
                                            setImpactFocus(false);
                                            const nextDetail = connectionDetail(option, moduleDetail ? 'Modules' : 'Files');
                                            setMode(nextDetail);
                                            if (option === 'Focus' || option === 'Full') {
                                                setView('Graph');
                                                setSelectedGroup('');
                                                // A module selection is not a file selection.
                                                // Keep an existing file selection; otherwise wait for a file click.
                                            }
                                            if (option === 'Smart') {
                                                setModuleFilter('');
                                            }
                                        }}>{option}</button>)}
                                </div>
                                <small>{displayedConnections.length} visible arrows {moduleFilter && `· ${moduleFilter} `}· {connectionMode === 'Focus' && !(moduleDetail ? (selectedGroup || selected) : selected) ? (moduleDetail ? 'Select a module to reveal its links' : 'Select a file to reveal its links') : connectionMode === 'Clean' ? 'All arrows hidden' : connectionMode === 'Smart' ? 'Aggregated overview · select an arrow for details' : connectionMode === 'Focus' ? 'Selected relationships only' : 'All resolved links in this view'}</small>
                            </div>}
                            <div ref={host} className={`graph ${expanded ? 'graph-expanded' : ''}`}/>
                            {expanded && (selectedConnection || selectedModule || current) && <aside className="graph-overlay-card" aria-label="Selection preview">
                                <div className="graph-overlay-head">
                                    <h3>{selectedConnection ? 'Dependency link' : selectedModule ? 'Module details' : 'File details'}</h3>
                                    <button aria-label="Close selection preview" onClick={clearGraphSelection}>×</button>
                                </div>
                                {selectedConnection ? <>
                                    <p className="path">{selectedConnection.from.replace(/^group:/, '')} → {selectedConnection.to.replace(/^group:/, '')}</p>
                                    <p>{selectedConnection.count} resolved file relationship(s)</p>
                                </> : selectedModule ? <>
                                    <p className="path">{selectedModule.id}</p>
                                    <p>{num(selectedModule.files)} files · {num(selectedModule.lines)} source lines</p>
                                    <p>{grouped.links.filter(e => e.to === selectedModule.id).length} incoming · {grouped.links.filter(e => e.from === selectedModule.id).length} outgoing module links</p>
                                </> : current && <>
                                    <p className="path">{current.path}</p>
                                    <p>{current.language} · {num(current.lines)} lines · {current.symbols.length} symbols</p>
                                    <p>{report.edges.filter(e => e.to === current.path).length} incoming · {report.edges.filter(e => e.from === current.path).length} outgoing · {impacts.length} potential dependents</p>
                                </>}
                                <div className="graph-overlay-actions">
                                    <button className="primary" onClick={openFullDetails}>More details →</button>
                                </div>
                            </aside>}
                            {!expanded && <div className="legend">
                                <div className="legend-items">
                                    {(mode === 'Modules' || colorMode === 'group' ? grouped.nodes.map(g => [g.id, colors.get(g.id)!]) : colorMode === 'language' ? [...new Set(visible.map(f => f.language))].map(l => [l, graphColor({
                                    language: l,
                                    branches: 0,
                                    path: ''
                                    }, 'language', colors)]) : [['0–9 branches', '#60a5fa'], ['10–49 branches', '#e8b768'], ['50+ branches', '#f28ca8']]).map(([label, color]) => <span key={label}>
                                        <i style={{ background: color }}/>
                                        {label}
                                    </span>)}
                                </div>
                                <small>
                                    {hover || 'Arrows point to dependencies · Larger nodes represent more connections (files) or more files (modules) · Gold: selected · Coral: potential dependents'}
                                </small>
                            </div>}
                        </> : view === 'Overview' ? <div className="scroll">
                            <h1>Repository overview</h1>
                            <p>Static analysis summary · no AI required</p>
                            <div className="cards">
                                {stats.map(([label, n], i) => <article className={`metric-card metric-${i}`} key={label}>
                                    <small>
                                        {label}
                                    </small>
                                    <strong>
                                        {num(Number(n))}
                                    </strong>
                                </article>)}
                            </div>
                            <div className="twocol">
                                <article>
                                    <h3>Language distribution</h3>
                                    {Object.entries(report.languages).map(([l, n], i) => <div className="metric" key={l}>
                                        <span>
                                            {l}
                                            <b>
                                                {n}
                                            </b>
                                        </span>
                                        <div className="track">
                                            <div style={{
                                            width: `${100 * n / Math.max(1, report.files.length)}%`,
                                            background: graphColor({
                                            path: '',
                                            language: l,
                                            branches: 0
                                            }, 'language', colors)
                                            }}/>
                                        </div>
                                    </div>)}
                                </article>
                                <article>
                                    <h3>Analysis coverage</h3>
                                    {report.import_summary ? <>
                                        <p>{num(report.import_summary.resolved_internal)} resolved internal dependencies <small>(within repository/crate)</small></p>
                                        <p>{num(report.import_summary.resolved_workspace)} workspace dependencies <small>(cross-crate / path dependencies)</small></p>
                                        <p>{num(report.import_summary.declared_external)} declared external packages <small>(Cargo.toml / package.json / Python metadata)</small></p>
                                        <p>{num(report.import_summary.standard_library)} standard-library imports <small>(std, core, alloc, Node built-ins, Python stdlib)</small></p>
                                        <p>{num(report.import_summary.non_code_asset)} non-code / asset imports <small>(CSS, JSON, images, inline modules)</small></p>
                                        <p>{num(report.import_summary.dynamic_or_unsupported)} dynamic or unsupported imports <small>(non-literal import() expressions)</small></p>
                                        <p>{num(report.import_summary.ambiguous)} ambiguous imports <small>(multiple candidate targets)</small></p>
                                        <p>{num(report.import_summary.unresolved)} genuinely unresolved imports <small>(missing files or undeclared packages)</small></p>
                                        <small>{num(report.import_summary.total_statements)} statements → {num(report.import_summary.expanded_targets)} targets → {num(report.import_summary.unique_edges)} unique graph edges</small>
                                    </> : <>
                                        <p>{num(report.unresolved_imports)} unresolved import statements</p>
                                        <p>{num(report.external_or_builtin_imports ?? 0)} recognized standard-library statements</p>
                                        <p>{num(report.non_file_imports ?? 0)} non-file declarations</p>
                                    </>}
                                    <p>{report.files.filter(f => f.syntax_errors).length} files with parse warnings</p>
                                    <p>{report.cycles.length} cycles among resolved links</p>
                                    <small>Results are static estimates, not compiler resolution or a health grade.</small>
                                </article>
                            </div>
                            <article>
                                <h3>Largest modules</h3>
                                {[...grouped.nodes].sort((a, b) => b.lines - a.lines).slice(0, 10).map(g => <button className="result" key={g.id} onClick={() => {
                                setModuleFilter(g.id);
                                setFilter('');
                                setView('Graph');
                                setMode('Files');
                                }}>
                                    {g.id}
                                    <span>{num(g.lines)} lines · {g.files} files</span>
                                </button>)}
                            </article>
                        </div> : view === 'Architecture' ? <ArchitectureView {...intelligenceProps}/> : view === 'Matrix' ? <MatrixView {...intelligenceProps}/> : view === 'Quality' ? <div className="scroll">
                            <h1>Code quality</h1>
                            <p>Branch counts are a heuristic, not cyclomatic complexity.</p>
                            <div className="controls">
                                <label>Sort by <select value={sort} onChange={e => setSort(e.target.value as 'branches' | 'lines')}>
                                        <option value="branches">Branches</option>
                                        <option value="lines">Source lines</option>
                                    </select></label>
                            </div>
                            <table className="data">
                                <thead>
                                    <tr>
                                        <th>File</th>
                                        <th>Lines</th>
                                        <th>Branches</th>
                                        <th>Parse</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    {[...files].sort((a, b) => b[sort] - a[sort]).map(f => <tr key={f.path}>
                                        <td>
                                            <button onClick={() => choose(f.path)}>
                                                {f.path}
                                            </button>
                                        </td>
                                        <td>
                                            {num(f.lines)}
                                        </td>
                                        <td>
                                            {f.branches}
                                        </td>
                                        <td>
                                            {f.syntax_errors ? 'Warning' : 'OK'}
                                        </td>
                                    </tr>)}
                                </tbody>
                            </table>
                        </div> : view === 'Security' ? <div className="scroll">
                            <h1>Security review</h1>
                            <p>Pattern matches only. No CVE or external scanner coverage. These are not confirmed vulnerabilities.</p>
                            {groupedFindings(report.findings.filter(f => files.some(x => x.path === f.path))).map(g => <article key={g.path + g.rule}>
                                <div className="finding">
                                    <span className="review">REVIEW</span>
                                    <b>
                                        {g.rule.replaceAll('-', ' ')}
                                    </b>
                                    <span>{g.lines.length} matches</span>
                                </div>
                                <button className="result" onClick={() => choose(g.path)}>
                                    {g.path}
                                </button>
                                <p>
                                    {g.message}
                                </p>
                                <small>Lines: {g.lines.join(', ')}</small>
                            </article>)}
                            {!report.findings.length && <p>No patterns matched; this does not establish safety.</p>}
                       </div> : <TreemapView {...intelligenceProps} findings={report.findings}/> }
                    </>}
                </section>
                <aside id="file-inspector" className="inspector" hidden={!right}>
                    <div className="panel-heading">
                        <h2>File inspector</h2>
                        <button aria-label="Hide inspector" title="Hide inspector" onClick={() => toggleSide('right')}>×</button>
                    </div>
                    {selectedConnection ? <>
                        <h3>Dependency connections</h3>
                        <p className="path">{selectedConnection.from} → {selectedConnection.to}</p>
                        <p>{selectedConnection.count} resolved file relationship(s)</p>
                        <button onClick={() => { setSelectedConnection(null); setSelectedEdgeKey(''); }}>Back to inspector</button>
                        {selectedConnection.members.map((edge, index) => <article key={index}>
                            <button className="result" onClick={() => choose(edge.from)}>{edge.from}</button>
                            <small>depends on</small>
                            <button className="result" onClick={() => choose(edge.to)}>{edge.to}</button>
                        </article>)}
                    </> : selectedGroup ? <>
                        <h3>{selectedGroup}</h3>
                        <p>{files.filter(file => groupOf(file.path) === selectedGroup).length} files in this view</p>
                        <button onClick={() => {
                            setModuleFilter(selectedGroup);
                            setFilter('');
                            setMode('Files');
                            setView('Graph');
                            setConnectionMode('Smart');
                            setSelectedGroup('');
                            setIsolated(true);
                        }}>Explore module →</button>
                        {files.filter(file => groupOf(file.path) === selectedGroup).map(file =>
                            <button key={file.path} className="result" onClick={() => choose(file.path)}>{file.path}</button>)}
                    </> : current ? <>
                        <h3>
                            {current.path.split('/').pop()}
                        </h3>
                        <p className="path">
                            {current.path}
                        </p>
                        <div className="stats">
                            <div><strong>
                                    {num(current.lines)}
                                </strong>Lines</div>
                            <div><strong>
                                    {current.branches}
                                </strong>Branches</div>
                        </div>
                        <article>
                            <h3>Change impact</h3>
                            <strong className="impactnum">
                                {impacts.length}
                            </strong>
                            <p>Potential transitive dependents among resolved edges</p>
                            <button onClick={() => {
                            setView('Graph');
                            setMode('Files');
                            setFilter('');
                            setModuleFilter('');
                            setIsolated(true);
                            setConnectionMode('Focus');
                            setImpactFocus(true);
                            }}>Visualize impact</button>
                        </article>
                        {[['Affected files', impacts], ['Incoming dependencies', report!.edges.filter(e => e.to === selected).map(e => e.from)], ['Outgoing dependencies', report!.edges.filter(e => e.from === selected).map(e => e.to)]].map(([label, items]) => <details key={String(label)} open={label === 'Incoming dependencies'}>
                            <summary>{String(label)} ({(items as string[]).length})</summary>
                            {(items as string[]).map(p => <button className="result" key={p} onClick={() => choose(p)}>
                                {p}
                            </button>)}
                        </details>)}
                        <details open>
                            <summary>Symbols ({current.symbols.length})</summary>
                            {current.symbols.map((s, i) => <div className="result" key={i}>
                                {s.name}
                                <span>{s.kind} · L{s.line}</span>
                            </div>)}
                        </details>
                        {currentEvidence.length > 0 && <details>
                            <summary>Import evidence ({currentEvidence.length})</summary>
                            {currentEvidence.map((ev, i) => <div className="result" key={i} title={ev.raw_expression}>
                                {ev.resolved_target ?? ev.raw_expression}
                                <span>L{ev.line} · {ev.classification.replaceAll('_', ' ')} · {ev.confidence} · {ev.reason}</span>
                            </div>)}
                        </details>}
                    </> : <div className="inspector-empty">
                        <div>◎</div>
                        <h3>Explore a file</h3>
                        <p>Select a file in the explorer or graph to inspect its metrics, symbols and dependencies.</p>
                    </div>}
                </aside>
            </main>
            {!expanded && <footer>DevLens v0.2.12 · Static analysis preview <span>{report ? `${num(report.unresolved_imports)} unresolved import statements` : 'Ready'} · Local session</span></footer>}
        </>;
}
createRoot(document.getElementById('root')!).render(<App />);
