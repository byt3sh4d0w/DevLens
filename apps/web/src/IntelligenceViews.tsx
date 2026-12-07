import React, { useMemo, useState } from 'react';
import { groupOf, groups } from './visual.mjs';
import { architectureLayers, dependencyIndex, treemapLayout, type Relation } from './intelligence.mjs';

type FileMetric = { path: string; lines: number; branches: number };
type Finding = { path: string };
type Props = { files: FileMetric[]; edges: Relation[]; colors: Map<string, string>; explore: (id: string) => void; choose: (path: string) => void };
type ArchitectureArrow = { from: string; to: string; count?: number; x1: number; y1: number; x2: number; y2: number };
const fmt = (value: number) => value.toLocaleString();
const short = (path: string) => path.split('/').pop() ?? path;

function Evidence({ pairs, choose }: { pairs: Relation[]; choose: (path: string) => void }) {
    const [limit, setLimit] = useState(25);
    return <div className="intel-evidence">
        {pairs.slice(0, limit).map((pair, i) => <div className="intel-pair" key={i}>
            <button title={pair.from} onClick={() => choose(pair.from)}>{pair.from}</button>
            <span>→</span><button title={pair.to} onClick={() => choose(pair.to)}>{pair.to}</button>
        </div>)}
        {limit < pairs.length && <button onClick={() => setLimit(n => n + 25)}>Show more ({pairs.length - limit} remaining)</button>}
    </div>;
}

export function ArchitectureView({ files, edges, colors, explore, choose }: Props) {
    const { nodes, links } = useMemo(() => groups(files, edges), [files, edges]);
    const index = useMemo(() => dependencyIndex(files, edges), [files, edges]);
    const layers = useMemo(() => architectureLayers(nodes.map(n => n.id), links), [nodes, links]);
    const [selected, setSelected] = useState('');
    const [pair, setPair] = useState<Relation | null>(null);
    const active = nodes.find(n => n.id === selected);
    const relevant = links.filter(e => !active || e.from === selected || e.to === selected);
    const shownPair = pair && relevant.some(e => e.from === pair.from && e.to === pair.to) ? pair : null;
    const members = shownPair ? index.links.get(JSON.stringify([shownPair.from, shownPair.to])) ?? [] : [];
    const architectureDiagram = useMemo(() => {
        const layerHeight = 138;
        const cardWidth = 164;
        const cardHeight = 58;
        const gapX = 32;
        const paddingX = 28;
        const paddingY = 28;

        const rowWidths = layers.map(layer => Math.max(1, layer.modules.length) * cardWidth + Math.max(0, layer.modules.length - 1) * gapX);
        const maxWidth = Math.max(460, ...rowWidths) + paddingX * 2;
        const positions = new Map<string, { x: number; y: number; width: number; height: number }>();

        layers.forEach((layer, rowIndex) => {
            const rowWidth = rowWidths[rowIndex] || cardWidth;
            const startX = (maxWidth - rowWidth) / 2;
            layer.modules.forEach((module, columnIndex) => {
                positions.set(module.id, {
                    x: startX + columnIndex * (cardWidth + gapX),
                    y: paddingY + rowIndex * layerHeight,
                    width: cardWidth,
                    height: cardHeight
                });
            });
        });

        const arrows = links
            .map((link): ArchitectureArrow | null => {
                const from = positions.get(link.from);
                const to = positions.get(link.to);
                if (!from || !to) return null;

                return {
                    ...link,
                    x1: from.x + from.width / 2,
                    y1: from.y + from.height,
                    x2: to.x + to.width / 2,
                    y2: to.y
                };
            })
            .filter((arrow): arrow is ArchitectureArrow => arrow !== null);

        const height = paddingY * 2 + Math.max(1, layers.length) * layerHeight - (layerHeight - cardHeight);
        return { width: maxWidth, height, positions, arrows };
    }, [layers, links]);

    return <div className="scroll intel-page">
        <div className="intel-heading"><div><span className="intel-kicker">STRUCTURAL INTELLIGENCE</span><h1>Repository architecture</h1><p>Dependency-derived layers, from consumers to foundational modules. Not inferred runtime flow.</p></div><button onClick={() => { setSelected(''); setPair(null); }}>Clear selection</button></div>
        <div className="intel-metrics"><article><small>Modules</small><strong>{nodes.length}</strong></article><article><small>Inter-module links</small><strong>{links.length}</strong></article><article><small>Dependency layers</small><strong>{layers.length}</strong></article><article><small>Modules in dependency cycles</small><strong>{layers.flatMap(l => l.modules).filter(m => m.cyclic).length}</strong></article></div>
        <div className="intel-architecture">
            <div className="intel-layers"><h3>Dependency layers</h3><p>Select a module to reveal its incoming and outgoing relationships.</p>
                {layers.length > 0 && <div className="intel-archmap">
                    <div className="intel-archmap-head">
                        <b>Architecture arrow map</b>
                        <small>Arrows point from dependent module to dependency module.</small>
                    </div>
                    <svg viewBox={`0 0 ${architectureDiagram.width} ${architectureDiagram.height}`} role="img" aria-label="Architecture dependency arrows">
                        <defs>
                            <marker id="intelArrowHead" markerWidth="10" markerHeight="10" refX="8" refY="5" orient="auto">
                                <path d="M 0 0 L 10 5 L 0 10 z" fill="currentColor"/>
                            </marker>
                        </defs>
                        {layers.map((layer, index) => <g key={`label-${layer.rank}`} className="archmap-layer-label">
                            <text x={18} y={48 + index * 138}>Layer {index + 1}</text>
                        </g>)}
                        {architectureDiagram.arrows.map(arrow => {
                            const isActive = shownPair?.from === arrow.from && shownPair?.to === arrow.to;
                            const selectArrow = (e: React.MouseEvent | React.KeyboardEvent) => {
                                e.stopPropagation();
                                setPair({ from: arrow.from, to: arrow.to });
                                setSelected(arrow.from);
                            };
                            return <g
                                key={`arrow-${arrow.from}-${arrow.to}`}
                                className={`archmap-arrow ${isActive ? 'active' : ''}`}
                                role="button"
                                tabIndex={0}
                                aria-label={`${arrow.from} depends on ${arrow.to} (${arrow.count ?? 0} links)`}
                                onClick={selectArrow}
                                onKeyDown={e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); selectArrow(e); } }}
                            >
                                <path d={`M ${arrow.x1} ${arrow.y1} C ${arrow.x1} ${arrow.y1 + 36}, ${arrow.x2} ${arrow.y2 - 36}, ${arrow.x2} ${arrow.y2}`} markerEnd="url(#intelArrowHead)" />
                                <text x={(arrow.x1 + arrow.x2) / 2} y={(arrow.y1 + arrow.y2) / 2}>{arrow.count}</text>
                            </g>;
                        })}
                        {layers.flatMap(layer => layer.modules).map(module => {
                            const node = nodes.find(n => n.id === module.id)!;
                            const position = architectureDiagram.positions.get(module.id)!;
                            const isSelected = selected === module.id;
                            return <g key={`node-${module.id}`} className={`archmap-node ${isSelected ? 'active' : ''}`} onClick={() => { setSelected(module.id); setPair(null); }}>
                                <rect x={position.x} y={position.y} width={position.width} height={position.height} rx={14} ry={14} style={{ '--stroke-color': colors.get(module.id) ?? '#39cda3' } as React.CSSProperties} />
                                <text x={position.x + 14} y={position.y + 24} className="archmap-title">{module.id}</text>
                                <text x={position.x + 14} y={position.y + 42} className="archmap-subtitle">{node.files} files · {fmt(node.lines)} lines</text>
                            </g>;
                        })}
                    </svg>
                </div>}
                {layers.map((layer, i) => <section className="intel-layer" key={layer.rank}>
                    <div className="intel-layer-label"><b>Layer {i + 1}</b><small>{layer.rank === 0 ? 'No outgoing inter-module dependencies' : `Dependency depth ${layer.rank}`}</small></div>
                    <div className="intel-module-grid">{layer.modules.map(m => { const node = nodes.find(n => n.id === m.id)!; return <button key={m.id} className={`intel-module ${selected === m.id ? 'chosen' : ''}`} style={{borderLeftColor: colors.get(m.id)}} onClick={() => {setSelected(m.id); setPair(null);}}><b>{m.id}</b><span>{node.files} files · {fmt(node.lines)} lines</span>{m.cyclic && <small className="intel-warning">Module dependency cycle</small>}</button>; })}</div>
                </section>)}
                {!layers.length && <p>No analyzed modules in this view.</p>}
            </div>
            <div className="intel-relations"><h3>{active ? active.id : 'Module relationships'}</h3><p>{active ? `${active.files} files · ${fmt(active.lines)} lines` : 'Select an arrow row to inspect the exact file relationships.'}</p>{active && <>
                    <div className="intel-flow" aria-label="Selected module dependency diagram">
                        <div><small>Used by</small>{links.filter(e => e.to === active.id).map(e => <button key={e.from} onClick={() => setPair(e)}>{e.from} · {e.count}</button>)}{!links.some(e => e.to === active.id) && <span>None detected</span>}</div>
                        <span className="intel-flow-arrow" aria-hidden="true">→</span>
                        <div className="intel-flow-center"><small>Selected module</small><b>{active.id}</b></div>
                        <span className="intel-flow-arrow" aria-hidden="true">→</span>
                        <div><small>Depends on</small>{links.filter(e => e.from === active.id).map(e => <button key={e.to} onClick={() => setPair(e)}>{e.to} · {e.count}</button>)}{!links.some(e => e.from === active.id) && <span>None detected</span>}</div>
                    </div>
                    <button onClick={() => explore(active.id)}>Explore module graph →</button>
                </>}
                {relevant.map(e => <button key={JSON.stringify([e.from,e.to])} className={`intel-relation ${shownPair?.from === e.from && shownPair?.to === e.to ? 'chosen' : ''}`} onClick={() => setPair(e)}><span>{e.from}</span><span>→</span><span>{e.to}</span><b>{e.count}</b></button>)}
                {!relevant.length && <p>No resolved inter-module relationships.</p>}
                {shownPair && <><h3>{shownPair.from} → {shownPair.to}</h3><p>{members.length} resolved file relationships</p><Evidence key={JSON.stringify(shownPair)} pairs={members} choose={choose}/></>}
            </div>
        </div>
    </div>;
}

export function TreemapView({ files, edges, colors, explore, choose, findings }: Props & { findings: Finding[] }) {
    const [metric, setMetric] = useState('lines');
    const [selected, setSelected] = useState('');
    const [detail, setDetail] = useState(false);
    const items = useMemo(() => {
        const ids = new Set(files.map(f => f.path));
        const counts = new Map<string, number>();
        for (const e of edges) if (ids.has(e.from) && ids.has(e.to)) counts.set(e.from, (counts.get(e.from) ?? 0) + 1);
        const reviews = new Map<string, number>();
        for (const f of findings) reviews.set(f.path, (reviews.get(f.path) ?? 0) + 1);
        const values = new Map<string, number>();
        for (const f of files) {
            if (detail && groupOf(f.path) !== selected) continue;
            const id = detail ? f.path : groupOf(f.path);
            const value = metric === 'files' ? 1 : metric === 'branches' ? f.branches : metric === 'links' ? counts.get(f.path) ?? 0 : metric === 'reviews' ? reviews.get(f.path) ?? 0 : f.lines;
            values.set(id, (values.get(id) ?? 0) + value);
        }
        return [...values].map(([id,value]) => ({id,value})).sort((a,b) => b.value-a.value || a.id.localeCompare(b.id));
    }, [files, edges, findings, metric, detail, selected]);
    const total = items.reduce((sum, item) => sum + item.value, 0);
    const tiles = treemapLayout(items);
    const unit = ({lines:'source lines',files:'files',branches:'branch nodes',links:'outgoing links',reviews:'review matches'} as Record<string,string>)[metric];
    function select(id: string) { if (detail) choose(id); else setSelected(id); }
    return <div className="scroll intel-page"><div className="intel-heading"><div><span className="intel-kicker">CODE DISTRIBUTION</span><h1>Repository treemap</h1><p>Tile area represents share of the selected metric. Select a tile to explore.</p></div><label>Size by <select value={metric} onChange={e => setMetric(e.target.value)}><option value="lines">Source lines</option><option value="files">File count</option><option value="branches">Branch nodes (heuristic)</option><option value="links">Outgoing resolved links</option><option value="reviews">Security review matches</option></select></label></div>
        <div className="intel-summary"><b>{fmt(total)} {unit}</b><span>{items.length} {detail ? 'files' : 'modules'}{detail ? ` in ${selected}` : ''}</span>{detail ? <button onClick={() => setDetail(false)}>← All modules</button> : selected && items.some(item => item.id === selected) && <><button onClick={() => setDetail(true)}>Open {selected} tiles</button><button onClick={() => explore(selected)}>Explore graph →</button></>}</div>
        <div className="intel-treemap" aria-label="Proportional treemap">
            {tiles.map(t => <button key={t.id} title={`${t.id}: ${fmt(t.value)} ${unit} (${(100*t.value/total).toFixed(2)}%)`} aria-label={`${t.id}: ${t.value} ${unit}`} onClick={() => select(t.id)} className={`intel-tile ${!detail && selected === t.id ? 'tile-selected' : ''}`} style={{left:`${t.x/10}%`,top:`${t.y/5.6}%`,width:`${t.w/10}%`,height:`${t.h/5.6}%`, '--tile-color': colors.get(detail ? groupOf(t.id) : t.id) ?? '#39cda3'} as React.CSSProperties}>{t.w > 75 && t.h > 34 && <span><b>{detail ? short(t.id) : t.id}</b>{t.h > 65 && <small>{fmt(t.value)} · {(100*t.value/total).toFixed(1)}%</small>}</span>}</button>)}
            {!tiles.length && <div className="intel-no-tiles">No positive values for this metric. Zero-value items are listed below.</div>}
        </div><h3>Breakdown</h3><div className="intel-breakdown">{items.map(item => <button key={item.id} onClick={() => select(item.id)} className={!detail && selected === item.id ? 'chosen' : ''}><span>{item.id}</span><b>{fmt(item.value)}</b><small>{total ? (100*item.value/total).toFixed(1) : '0'}%</small></button>)}</div>
    </div>;
}

export function MatrixView({ files, edges, colors, choose }: Props) {
    const [level,setLevel] = useState('Modules');
    const [rowPage,setRowPage] = useState(0), [colPage,setColPage] = useState(0);
    const [selection,setSelection] = useState<Relation | null>(null);
    const [hover,setHover] = useState<Relation | null>(null);
    const index = useMemo(() => dependencyIndex(files, edges, level), [files,edges,level]);
    const size = 16, pages = Math.max(1,Math.ceil(index.nodes.length/size));
    const rp = Math.min(rowPage,pages-1), cp = Math.min(colPage,pages-1);
    const rows = index.nodes.slice(rp*size,(rp+1)*size), columns = index.nodes.slice(cp*size,(cp+1)*size);
    const count = (from:string,to:string) => index.links.get(JSON.stringify([from,to]))?.length ?? 0;
    const active = selection && index.nodes.includes(selection.from) && index.nodes.includes(selection.to) ? selection : null;
    const evidence = active ? index.links.get(JSON.stringify([active.from,active.to])) ?? [] : [];
    const max = Math.max(1,...rows.flatMap(from => columns.map(to => count(from,to))));
    const focus = hover ?? active;
    return <div className="scroll intel-page"><div className="intel-heading"><div><span className="intel-kicker">RELATIONSHIP INTELLIGENCE</span><h1>Dependency matrix</h1><p>Rows depend on columns. Numbers count resolved file relationships; empty cells have no detected link.</p></div><label>Detail <select value={level} onChange={e => {setLevel(e.target.value);setRowPage(0);setColPage(0);setSelection(null);setHover(null);}}><option>Modules</option><option>Files</option></select></label></div>
        <div className="intel-summary"><span>{index.nodes.length} {level.toLowerCase()} · {index.links.size} occupied cells across all blocks</span><label>Row block <select value={rp} onChange={e=>{setRowPage(Number(e.target.value));setHover(null);}}>{Array.from({length:pages},(_,i)=><option key={i} value={i}>{i+1} / {pages}</option>)}</select></label><label>Column block <select value={cp} onChange={e=>{setColPage(Number(e.target.value));setHover(null);}}>{Array.from({length:pages},(_,i)=><option key={i} value={i}>{i+1} / {pages}</option>)}</select></label><span className="intel-heat-legend">Weak ░ ▒ ▓ Strong</span></div>
        <div className="intel-matrix-wrap" onMouseLeave={()=>setHover(null)}><table className="intel-matrix"><thead><tr><th>From ↓ / To →</th>{columns.map(to=><th key={to} title={to} className={focus?.to===to?'axis-active':''}><span>{level==='Files'?short(to):to}</span></th>)}</tr></thead><tbody>{rows.map(from=><tr key={from}><th title={from} className={focus?.from===from?'axis-active':''}><i style={{background:colors.get(level==='Files'?groupOf(from):from)}}/>{level==='Files'?short(from):from}</th>{columns.map(to=>{const n=count(from,to), reverse=from!==to&&count(to,from)>0;return <td key={to} className={`${focus?.from===from||focus?.to===to?'axis-active':''} ${active?.from===from&&active?.to===to?'cell-selected':''}`}><button title={`${from} → ${to}: ${n} links${n&&reverse?' (mutual)':''}`} aria-label={`${from} depends on ${to}: ${n} links`} onMouseEnter={()=>setHover({from,to})} onFocus={()=>setHover({from,to})} onBlur={()=>setHover(null)} onClick={()=>setSelection({from,to})} style={n?{background:`rgba(var(--accent-rgb),${0.22+0.68*Math.sqrt(n/max)})`}:undefined}>{n||'·'}{n>0&&reverse&&<sup>↔</sup>}</button></td>;})}</tr>)}</tbody></table></div>
        <p>↔ Mutual resolved dependency between distinct {level.toLowerCase()}; module diagonal counts internal relationships. Cross-block links are accessible using independent selectors.</p>
        {active && <article><h3>{active.from} → {active.to}</h3><p>{evidence.length} resolved relationships{active.from!==active.to&&count(active.to,active.from)>0?' · reverse relationship also detected':''}</p><Evidence key={JSON.stringify(active)} pairs={evidence} choose={choose}/></article>}
    </div>;
}
