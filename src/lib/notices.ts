export function messageWithPath(label: string, filePath: string | null | undefined): string {
  return filePath ? `${label} — ${filePath}` : label;
}
