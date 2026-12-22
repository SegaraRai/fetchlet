import { homedir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

import { expect, test } from "vite-plus/test";

import { root, withoutLocalPaths } from "./paths.ts";

const file = join(root, "tools", "example.ts");

test("paths in the repository become relative to its root", () => {
  expect(withoutLocalPaths(file.replaceAll("\\", "/"))).toBe("tools/example.ts");
  expect(withoutLocalPaths(`at ${pathToFileURL(file).href}:1:2`)).toBe("at tools/example.ts:1:2");
  expect(withoutLocalPaths(JSON.stringify(file))).not.toContain("fetchlet");
  expect(withoutLocalPaths(`in ${root}`)).toBe("in .");
});

test("the home directory becomes ~", () => {
  const cached = join(homedir(), ".cargo", "registry").replaceAll("\\", "/");
  expect(withoutLocalPaths(cached)).toBe("~/.cargo/registry");
});

test("other paths and URLs stay", () => {
  for (const text of ["https://example.com/a", "node_modules/a/index.js", `${root}-other`]) {
    expect(withoutLocalPaths(text)).toBe(text);
  }
});
