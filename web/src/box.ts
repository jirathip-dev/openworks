import type { Block } from "@jirathip-dev/blocks";

/// A screen path read as a URL, its hash taken as the path.
export const address = (path: string) => new URL(path.replace(/^#/, "/"), "o:/");

type Tree = { [k: string]: unknown };

const tree = (v: unknown): v is Tree => typeof v === "object" && v !== null;

const nodes = (v: unknown): Tree[] => {
  if (Array.isArray(v)) return v.flatMap(nodes);
  return tree(v) ? [v, ...Object.values(v).flatMap(nodes)] : [];
};

const sheet = (tap: unknown) => (tree(tap) && typeof tap["sheet"] === "string" ? tap["sheet"] : null);

const block = (v: unknown): v is Block => tree(v) && typeof v["type"] === "string";

/// The drawn screen with each box a sheet tap opens lifted out and served at the path with `box=<id>`, or that box when the path names one.
export const boxed = (drawn: Block, path: string): Block => {
  const url = address(path);
  const want = url.searchParams.get("box");
  const all = nodes(drawn);
  const taps = new Set(all.map((n) => sheet(n["tap"])));
  const shut = (v: unknown): v is Tree => tree(v) && v["type"] === "modal" && taps.has(String(v["id"]));
  const ids = new Set(all.filter(shut).map((n) => String(n["id"])));
  const at = (box: string) => (url.searchParams.set("box", box), `${url.pathname}${url.search}`);
  const lift = (v: unknown): unknown => {
    if (Array.isArray(v)) return v.filter((x) => !shut(x)).map(lift);
    if (!tree(v)) return v;
    const [tap, box] = [v["tap"], sheet(v["tap"])];
    return { ...Object.fromEntries(Object.entries(v).map(([k, x]) => [k, lift(x)])), ...(tree(tap) && box !== null && ids.has(box) ? { tap: { ...tap, sheet: at(box) } } : {}) };
  };
  const out = lift(want === null ? drawn : (all.find((n) => shut(n) && n["id"] === want) ?? { type: "screen", blocks: [] }));
  return block(out) ? out : drawn;
};
