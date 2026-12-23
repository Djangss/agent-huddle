import { defineConfig, type Plugin } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

/** `pnpm dev` runs on sample sessions: dev/mock.ts answers instead of huddled. Never part of a build. */
const preview: Plugin = {
  name: "preview",
  apply: "serve",
  transformIndexHtml: (_, { path }) => (path === "/index.html" ? [{ tag: "script", attrs: { type: "module", src: "/dev/mock.ts" }, injectTo: "head-prepend" }] : []),
};

export default defineConfig({
  plugins: [svelte(), preview],
  clearScreen: false,
  server: { port: 1420, strictPort: true, fs: { allow: [".."] } }, // sparks.txt lives in huddle-core
});
