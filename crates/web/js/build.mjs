// Bundles src/render.js into the file given as argument (`mise run build:bundle`, `check:bundle`).
import { build } from "esbuild";

await build({
  entryPoints: ["src/render.js"],
  outfile: process.argv[2],
  bundle: true,
  format: "esm",
  minify: true,
  target: "es2022",
  legalComments: "none",
  banner: { js: "// Built from crates/web/js/src by `mise run build:bundle`. Do not edit." },
});
