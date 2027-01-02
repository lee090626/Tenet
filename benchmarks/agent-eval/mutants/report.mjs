// Counts results.json: node benchmarks/agent-eval/mutants/report.mjs
import fs from "node:fs";
import path from "node:path";
import { policies } from "./policies.mjs";
import { tasks } from "./tasks.mjs";

const all = JSON.parse(fs.readFileSync(path.join(import.meta.dirname, process.argv[2] ?? "results.json"), "utf8"));

// Found by hand: the proof stops without an answer and no test breaks it, but the policy is broken.
// Gross 5000001 is taxed 250000 and gross 5000002 is taxed 250002.
const byHand = { "payroll-018": ["policy_2", [141, 0, 35461, 244, 0, 18797]] };
for (const [id, [policy, args]] of Object.entries(byHand)) {
  const js = tasks.payroll.mutants.find((m) => m.id === id).js;
  const module = await import(`data:text/javascript,${encodeURIComponent(js)}`);
  if (policies.payroll[policy](module, ...args)) throw new Error(`${id} keeps ${policy}`);
}
const rows = [];
const lists = {};
for (const task of ["payroll", "shop", null]) {
  const made = all.filter((r) => r.kind && (!task || r.task === task));
  const changed = made.filter((r) => r.changed);
  const test = (r) => r.test[0];
  const edges = (r) => r.edges[0];
  const promise = (r) => r.proof.broken.length > 0 || r.proof.bare?.broken.length > 0;
  // `is not proven`: refused, but no input is shown.
  const unproven = (r) => !promise(r) && r.proof.errors.some((e) => e.includes("is not proven"));
  const refused = (r) => !r.proof.passed && !promise(r);
  // The policies are broken when a proof or any of the test runs shows it.
  const broken = changed.filter((r) => byHand[r.id] || promise(r) || r.test.some(Boolean) || r.edges.some(Boolean));
  const onlyProof = broken.filter((r) => promise(r) && !test(r));
  const row = {
    "made": made.length,
    "answers change": changed.length,
    "break a policy": broken.length,
    "test catches": broken.filter(test).length,
    "edge test catches": broken.filter(edges).length,
    "promise proof catches": broken.filter(promise).length,
    "test misses, proof catches": onlyProof.length,
    "share %": (100 * onlyProof.length / broken.length).toFixed(1),
    "test misses, proof stops without an input": broken.filter((r) => unproven(r) && !test(r)).length,
    "edge test misses, proof catches": broken.filter((r) => promise(r) && !edges(r)).length,
    "missed by all 20 test runs": onlyProof.filter((r) => !r.test.some(Boolean)).length,
    "test catches, proof does not": broken.filter((r) => test(r) && !promise(r)).length,
    "no policy broken, refused anyway": changed.filter((r) => refused(r) && !broken.includes(r)).length,
    "nothing catches": changed.filter((r) => r.proof.passed && !test(r) && !edges(r)).length,
  };
  rows.push([task ?? "both", row]);
  if (!task) lists.onlyProof = onlyProof;
  if (!task) lists.refused = changed.filter(refused);
  if (!task) lists.odd = broken.filter((r) => !promise(r));
}
console.table(Object.fromEntries(Object.keys(rows[0][1]).map((k) => [k, Object.fromEntries(rows.map(([t, r]) => [t, r[k]]))])));
const line = (r) => `  ${r.id} ${r.fn} ${r.what}: test ${r.test.filter(Boolean).length}/${r.test.length}, edges ${r.edges.filter(Boolean).length}/${r.edges.length}, ${[...r.proof.broken, ...(r.proof.bare?.broken ?? [])].map((b) => `${b.policy} (${b.at})`).join("; ") || r.proof.errors[0]}`;
for (const [name, list] of Object.entries(lists)) console.log(`${name}:\n${list.map(line).join("\n")}`);
const fault = (title, list) => console.log(`${title}: ${list.length}${list.length ? ` ${list.map((r) => r.id).join(" ")}` : ""}`);
fault("counterexample does not break the JS", all.filter((r) => [...r.proof.broken, ...(r.proof.bare?.broken ?? [])].some((b) => !b.brokenInJs)));
fault(".ax mutant answers differently from the JS mutant", all.filter((r) => r.axDiffersFromJs && r.axDiffersFromJs !== "not built"));
fault(".ax mutant not built, so not compared", all.filter((r) => r.axDiffersFromJs === "not built"));
fault("no changed answer on the hidden inputs, diff finds one", all.filter((r) => !r.changed && r.diff?.some((l) => l.startsWith("changed"))));
fault("no changed answer, diff can't prove it (payroll-008 and 030: no payroll has that gross)", all.filter((r) => !r.changed && r.diff?.some((l) => l.startsWith("not compared"))));
