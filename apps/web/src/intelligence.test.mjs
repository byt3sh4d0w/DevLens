import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { dependencyIndex, architectureLayers, treemapLayout } from './intelligence.mjs';
const files = ['gui/a.py','gui/b.py','core/a.py','db/a.py'].map(path=>({path}));
const edges = [{from:'gui/a.py',to:'core/a.py'},{from:'gui/b.py',to:'core/a.py'},{from:'core/a.py',to:'db/a.py'},{from:'gui/a.py',to:'gui/b.py'}];
test('module matrix preserves direction, internal links and file evidence',()=>{
 const i=dependencyIndex(files,edges);assert.equal(i.links.get('["gui","core"]').length,2);assert.equal(i.links.get('["gui","gui"]').length,1);assert.equal(i.links.has('["core","gui"]'),false);
});
test('file matrix includes connections across independent blocks',()=>{
 const f=Array.from({length:35},(_,i)=>({path:`file${String(i).padStart(2,'0')}.rs`}));const e={from:f[0].path,to:f[33].path};const i=dependencyIndex(f,[e],'Files');assert.deepEqual(i.links.get(JSON.stringify([i.nodes[0],i.nodes[33]])),[e]);
});
test('filtered endpoints are omitted without modifying source',()=>{
 const original=JSON.stringify(edges);assert.equal(dependencyIndex(files.slice(0,2),edges).links.size,1);assert.equal(JSON.stringify(edges),original);
});
test('architecture ranks consumers above dependencies',()=>{
 const l=architectureLayers(['gui','core','db'],[{from:'gui',to:'core'},{from:'core',to:'db'}]);assert.deepEqual(l.map(x=>x.modules.map(m=>m.id)),[['gui'],['core'],['db']]);
});
test('cycles share a layer and isolated modules are represented',()=>{
 const l=architectureLayers(['a','b','c','d'],[{from:'a',to:'b'},{from:'b',to:'a'},{from:'b',to:'c'}]);assert.deepEqual(l[0].modules,[{id:'a',cyclic:true},{id:'b',cyclic:true}]);assert.deepEqual(l[1].modules.map(m=>m.id),['c','d']);
});
test('treemap area matches metric shares and tiles never overlap',()=>{
 const tiles=treemapLayout([{id:'a',value:60},{id:'b',value:30},{id:'c',value:10},{id:'zero',value:0}]);assert.equal(tiles.length,3);for(const a of tiles){assert.ok(Math.abs(a.w*a.h/(1000*560)-a.value/100)<1e-10);for(const b of tiles){if(a===b)continue;assert.ok(Math.min(a.x+a.w,b.x+b.w)-Math.max(a.x,b.x)<=1e-8||Math.min(a.y+a.h,b.y+b.h)-Math.max(a.y,b.y)<=1e-8);}}
});
test('empty and zero-only inputs return empty visualizations',()=>{assert.deepEqual(treemapLayout([{id:'zero',value:0}]),[]);assert.deepEqual(architectureLayers([],[]),[]);assert.equal(dependencyIndex([],[]).links.size,0);});
test('architecture arrow group handles both path and count label clicks accessibly', () => {
    const tsx = fs.readFileSync(new URL('./IntelligenceViews.tsx', import.meta.url), 'utf8');
    const css = fs.readFileSync(new URL('./style.css', import.meta.url), 'utf8');
    const arrowGroupMatch = tsx.match(/<g[\s\S]*?className=\{`archmap-arrow[\s\S]*?<\/g>/);
    assert.ok(arrowGroupMatch, 'archmap-arrow group should exist');
    const groupMarkup = arrowGroupMatch[0];
    assert.match(groupMarkup, /onClick=\{selectArrow\}/);
    assert.match(groupMarkup, /role="button"/);
    assert.match(groupMarkup, /tabIndex=\{0\}/);
    assert.match(groupMarkup, /<path[\s\S]*?<text[\s\S]*?\{arrow\.count\}/);
    assert.match(css, /\.archmap-arrow text[\s\S]*?pointer-events:\s*all;/);
});
