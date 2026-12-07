/** Reverse dependency traversal. Edge direction is importer -> imported. */
export function affected(edges, target) {
    const reverse = new Map();
    for (const { from, to } of edges) {
        if (!reverse.has(to))
            reverse.set(to, []);
        reverse.get(to).push(from);
    }
    const seen = new Set([target]), queue = [target];
    for (let i = 0; i < queue.length; i++)
        for (const dependent of reverse.get(queue[i]) ?? [])
            if (!seen.has(dependent)) {
                seen.add(dependent);
                queue.push(dependent);
            }
    seen.delete(target);
    return [...seen].sort();
}
export function markdown(report) {
    const safe = s => String(s).replace(/[\r\n]/g, ' ').replace(/[<>`|]/g, '');
    return [
        '# DevLens static analysis',
        '',
        `Files: ${report.files.length}`,
        `Resolved edges: ${report.edges.length}`,
        `Unresolved import statements: ${report.unresolved_imports}`,
        ...(report.import_summary ? [
            `Resolved internal: ${report.import_summary.resolved_internal}`,
            `Workspace dependencies: ${report.import_summary.resolved_workspace}`,
            `Declared external: ${report.import_summary.declared_external}`,
            `Standard library: ${report.import_summary.standard_library}`,
            `Non-code / asset: ${report.import_summary.non_code_asset}`,
            `Dynamic / unsupported: ${report.import_summary.dynamic_or_unsupported}`,
            `Ambiguous: ${report.import_summary.ambiguous}`
        ] : []),
        '',
        '## Files',
        ...report.files.map(f => `- ${safe(f.path)} — ${safe(f.language)}, ${f.lines} lines, ${f.branches} branch nodes`),
        '',
        '## Review findings',
        ...report.findings.map(f => `- ${safe(f.path)}:${f.line} — ${safe(f.message)}`),
        '',
        '## Warnings',
        ...report.warnings.map(w => `- ${safe(w)}`),
        '',
        'Static estimates only; not a security certification.'
    ].join('\n');
}
