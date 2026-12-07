export const palette: string[];
export function groupOf(path: string): string;
export type Group = {
    id: string;
    files: number;
    lines: number;
};
export function groups(files: {
    path: string;
    lines: number;
}[], edges: {
    from: string;
    to: string;
}[]): {
    nodes: Group[];
    links: {
        from: string;
        to: string;
        count: number;
    }[];
};
export type TreeNode = {
    name: string;
    path: string;
    file: boolean;
    children: Map<string, TreeNode>;
};
export function tree(files: {
    path: string;
}[]): TreeNode;
export function groupedFindings<T extends {
    path: string;
    rule: string;
    line: number;
}>(findings: T[]): (T & {
    lines: number[];
})[];
export const themeNames: Record<string, string>;
export function togglePanel(state: {
    left: boolean;
    right: boolean;
}, side: 'left' | 'right'): {
    left: boolean;
    right: boolean;
};
export function graphColor(file: {
    path: string;
    language: string;
    branches: number;
}, mode: string, colors: Map<string, string>): string;
