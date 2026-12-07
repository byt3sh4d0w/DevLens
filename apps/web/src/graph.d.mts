export function affected(edges: {
    from: string;
    to: string;
}[], target: string): string[];
export function markdown(report: {
    files: {
        path: string;
        language: string;
        lines: number;
        branches: number;
    }[];
    edges: unknown[];
    unresolved_imports: number;
    findings: {
        path: string;
        line: number;
        message: string;
    }[];
    warnings: string[];
}): string;
