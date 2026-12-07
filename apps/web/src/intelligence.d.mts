export type Relation = { from: string; to: string };
export function dependencyIndex(files: {path: string}[], edges: Relation[], level?: string): {nodes: string[]; links: Map<string, Relation[]>};
export function architectureLayers(nodes: string[], links: Relation[]): {rank: number; modules: {id: string; cyclic: boolean}[]}[];
export function treemapLayout<T extends {id: string; value: number}>(items: T[], width?: number, height?: number): (T & {x: number; y: number; w: number; h: number})[];
