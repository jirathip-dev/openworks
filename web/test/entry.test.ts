import assert from "node:assert/strict";
import { test } from "node:test";
import { entry, first } from "../src/entry.ts";

const page = (content: string | null) => {
  Object.assign(globalThis, {
    document: { querySelector: (q: string) => (q === 'meta[name="openworks-entry"]' && content !== null ? { content } : null) },
  });
};

test("an app's page opens at its entry when the address names no screen", () => {
  page("reports");
  assert.equal(first("", entry()), "#reports");
});

test("a screen the address names wins over the app's entry", () => {
  page("reports");
  assert.equal(first("#planner/month", entry()), "#planner/month");
});

test("the main web with no entry opens where it always did", () => {
  page(null);
  assert.equal(entry(), null);
  assert.equal(first("", entry()), "");
});
