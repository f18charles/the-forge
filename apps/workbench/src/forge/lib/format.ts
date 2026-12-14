export function formatTokens(n: number): string {
  if (n < 1000) return String(n);
  const k = n / 1000;
  return k.toFixed(k >= 10 ? 0 : 1).replace(/\.0$/, "") + "k";
}
export function formatCost(n: number): string {
  return `$${n.toFixed(2)}`;
}
export function timeAgo(ts: number): string {
  const d = Date.now() - ts;
  if (d < 60_000) return `${Math.floor(d / 1000)}s ago`;
  if (d < 3_600_000) return `${Math.floor(d / 60_000)}m ago`;
  return `${Math.floor(d / 3_600_000)}h ago`;
}
export function fileName(path: string): string {
  const i = path.lastIndexOf("/");
  return i < 0 ? path : path.slice(i + 1);
}
export function dirName(path: string): string {
  const i = path.lastIndexOf("/");
  return i < 0 ? "" : path.slice(0, i);
}