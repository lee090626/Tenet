// One folder with a mutated JS answer, in a process of its own so that a loop can't stop the run.
// node probe.mjs compare <original.js> <mutant.js> <cases.json>: inputs whose answer changed
// node probe.mjs edges <task> <mutant.js>: the first policy the stronger test breaks (Math.random from seeded.mjs)
// node probe.mjs confirm <task> <mutant.js> <policy> <json inputs>: does the policy hold there?
import fs from "node:fs";
import { pathToFileURL } from "node:url";
import { edgeInputs, policies } from "./policies.mjs";

const [what, ...rest] = process.argv.slice(2);
const load = (file) => import(pathToFileURL(file).href);
const call = (f, args) => { try { const v = f(...args); return typeof v === "bigint" ? Number(v) : v; } catch { return "throws"; } };
let out = {};
if (what === "compare") {
  const [a, b] = [await load(rest[0]), await load(rest[1])];
  const file = JSON.parse(fs.readFileSync(rest[2], "utf8"));
  out = { tried: 0, changed: 0, first: null };
  for (const [name, list] of Object.entries(file.variants?.only ?? file)) {
    for (const { args } of list) {
      out.tried++;
      const [x, y] = [call(a[name], args), call(b[name], args)];
      if (Object.is(x, y) || x === y) continue;
      out.changed++;
      out.first ??= { name, args, before: x, after: y };
    }
  }
} else if (what === "edges") {
  const m = await load(rest[1]);
  out = { broken: null };
  search: for (let i = 0; i < 100000; i++) {
    for (const [policy, args] of Object.entries(edgeInputs[rest[0]]())) {
      let holds = false;
      try { holds = policies[rest[0]][policy](m, ...args); } catch {}
      if (!holds) { out.broken = { policy, args, at: i }; break search; }
    }
  }
} else {
  const m = await load(rest[1]);
  let holds = false;
  try { holds = policies[rest[0]][rest[2]](m, ...JSON.parse(rest[3])); } catch {}
  out = { holds };
}
console.log(JSON.stringify(out));
