export const entry = (): string | null => document.querySelector<HTMLMetaElement>('meta[name="openworks-entry"]')?.content ?? null;

export const first = (hash: string, entry: string | null): string => hash || (entry ? `#${entry}` : "");
