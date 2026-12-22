/// <reference types="fetchlet/nitro/types" />

export default defineNuxtConfig({
  compatibilityDate: "2026-11-01",
  srcDir: "web",
  serverDir: "web/server",
  dir: {
    public: "web/public",
  },
  devtools: {
    enabled: false,
  },
  telemetry: false,
  // Nuxt 4.7 inlines the page's styles; a stylesheet file lets the example check that
  // fetchlet serves CSS assets.
  features: {
    inlineStyles: false,
  },
  // NUXT_MESSAGE from the Rust host bindings overrides this value.
  runtimeConfig: {
    message: "",
  },
  nitro: {
    preset: "fetchlet/nitro",
    // defineWebSocketHandler routes; Rust holds their connections.
    experimental: {
      websocket: true,
    },
    fetchlet: {
      backend: (process.env.FETCHLET_BACKEND ?? "quickjs") as "quickjs" | "boa" | "v8",
      assets: true,
    },
  },
});
