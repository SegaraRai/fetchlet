import { afterEach, describe, expect, test, vi } from "vite-plus/test";

import { devServer, VITE_BINDING } from "./dev-runner.ts";

// The adapter installs the Web API profile, which only an engine needs.
vi.mock("../../runtime/adapter.ts", () => import("../../runtime/handler.ts"));

type Global = typeof globalThis & { fetchlet?: unknown };

afterEach(() => {
  delete (globalThis as Global).fetchlet;
});

const ENTRY = `
__vite_ssr_exportName__("default", () => entry);
const entry = {
  async fetch(request) {
    const page = __vite_ssr_dynamic_import__("/page.js");
    if (request.url.endsWith("/leave")) {
      return new Response("left");
    }
    return new Response((await page).text);
  },
};`;

const PAGE = `__vite_ssr_exportName__("text", () => "page");`;

/** Installs a Vite dev server that serves `modules`; undefined never answers. */
function serve(modules: (url: string, request: number) => string | undefined): void {
  const requests = new Map<string, number>();
  const answer = async (path: string, body: string): Promise<unknown> => {
    if (path === "/@fetchlet/updates") {
      return { version: 1, invalidated: [], reset: false };
    }
    const { name, data } = JSON.parse(body).data as { name: string; data: unknown[] };
    if (name === "getBuiltins") {
      return { result: [] };
    }
    const url = String(data[0]);
    const request = (requests.get(url) ?? 0) + 1;
    requests.set(url, request);
    if ((data[2] as { cached?: boolean } | undefined)?.cached) {
      return { result: { cache: true } };
    }
    const code = modules(url, request);
    return code === undefined
      ? new Promise(() => {})
      : { result: { code, file: url, id: url, url, invalidate: false } };
  };
  (globalThis as Global).fetchlet = {
    env: {
      [VITE_BINDING]: {
        fetch: async (input: string, init: RequestInit) =>
          Response.json(await answer(new URL(input).pathname, init.body as string)),
      },
    },
    waitUntil() {},
  };
}

describe("a request that ends while it imports a module", () => {
  const get = async (dev: ReturnType<typeof devServer>, path: string) => {
    const wire = { url: `https://app.test${path}`, method: "GET", headers: [], body: null };
    const response = await dev.handle(wire, undefined);
    return new TextDecoder().decode(new Uint8Array(response.body as number[]));
  };

  test("leaves later requests a module whose request never settled", async () => {
    serve((url, request) => (url !== "/page.js" ? ENTRY : request === 1 ? undefined : PAGE));
    const dev = devServer("/entry.js");
    expect(await get(dev, "/leave")).toBe("left");
    expect(await get(dev, "/")).toBe("page");
  });

  test("leaves later requests a module whose evaluation never settled", async () => {
    serve((url, request) =>
      url !== "/page.js" ? ENTRY : request === 1 ? `await new Promise(() => {});` : PAGE,
    );
    const dev = devServer("/entry.js");
    expect(await get(dev, "/leave")).toBe("left");
    // Vite answers the import, so the module is evaluating.
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(await get(dev, "/")).toBe("page");
  });
});

test("keeps evaluated modules between requests", async () => {
  let evaluations = 0;
  Object.assign(globalThis, { countEvaluation: () => (evaluations += 1) });
  serve((url) => (url === "/page.js" ? `countEvaluation();${PAGE}` : ENTRY));
  const dev = devServer("/entry.js");
  const wire = { url: "https://app.test/", method: "GET", headers: [], body: null };
  await dev.handle(wire, undefined);
  await dev.handle(wire, undefined);
  expect(evaluations).toBe(1);
  Reflect.deleteProperty(globalThis, "countEvaluation");
});
