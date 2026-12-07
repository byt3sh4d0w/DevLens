export type ConnectionMode = 'Smart' | 'Focus' | 'Full' | 'Clean';
export type Connection = { from: string; to: string };
export type DisplayConnection = Connection & {
    count: number;
    members: Connection[];
    kind: 'direct' | 'bundle';
};
export const connectionModes: ConnectionMode[];
export function connectionView(
    files: { path: string }[], edges: Connection[], detail: string,
    mode: ConnectionMode, selected?: string, impactPaths?: string[]
): DisplayConnection[];

export function connectionDetail(mode: ConnectionMode, currentDetail: string): string;
export function connectionWidth(count: number): number;
export function clusterPositions(files: { path: string }[]): Map<string, { x: number; y: number }>;
