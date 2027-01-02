// Which mistakes do tests miss and proofs catch? No AI calls. Writes results.json.
// Usage: node benchmarks/agent-eval/mutants/run.mjs [--only payroll-001,shop-002]
//   (needs python3, node and target/release/tenet; about 15 minutes on 4 cores)
import { execFile, execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { tasks } from "./tasks.mjs";

const here = import.meta.dirname;
const tenet = path.resolve(here, "../../../target/release/tenet");
const SEEDS = 20;
const only = process.argv[2] === "--only" ? new Set(process.argv[3].split(",")) : null;
const temp = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "mutants-")));
process.on("exit", () => fs.rmSync(temp, { recursive: true, force: true }));

const sh = (cmd, args, options = {}) => new Promise((resolve) => {
  execFile(cmd, args, { encoding: "utf8", timeout: 300000, maxBuffer: 1 << 26, ...options }, (error, stdout, stderr) => resolve({ ok: !error, out: stdout + stderr }));
});
const seeded = (seed, args, cwd) => sh(process.execPath, ["--import", path.join(here, "seeded.mjs"), ...args], { cwd, env: { ...process.env, SEED: String(seed) } });
const probe = async (...args) => {
  const r = await sh(process.execPath, [path.join(here, "probe.mjs"), ...args]);
  if (!r.ok) throw new Error(r.out);
  return JSON.parse(r.out);
};

function folder(name, task, js, ax) {
  const dir = path.join(temp, name);
  fs.mkdirSync(path.join(dir, "rules"), { recursive: true });
  fs.writeFileSync(path.join(dir, "package.json"), '{"type":"module"}');
  fs.writeFileSync(path.join(dir, task.module), js);
  fs.writeFileSync(path.join(dir, "policy.test.js"), task.test);
  fs.writeFileSync(path.join(dir, "rules/rules.ax"), ax);
  fs.writeFileSync(path.join(dir, "rules/tenet.toml"), '[project]\nentry = "rules.ax"\nemit = "js"\n');
  return dir;
}

async function proof(dir, task, ax) {
  const started = Date.now();
  const rules = path.join(dir, "rules");
  fs.writeFileSync(path.join(rules, "promises.ax"), task.promises);
  // `build` proves the same as `check` and also writes the JS.
  const check = await sh(tenet, ["build"], { cwd: rules });
  const seconds = (Date.now() - started) / 1000;
  const found = (out) => [...out.matchAll(/promise (\w+) is broken\n\s+for (.*)/g)].map(([, policy, at]) => ({ policy, at }));
  const broken = found(check.out);
  const errors = check.out.split("\n").filter((l) => l.startsWith("error:") && !/promise \w+ is broken/.test(l)).map((l) => l.replaceAll(rules, "").slice(0, 400));
  // When only a promise is broken, the .ax mutant still builds without the promises.
  let built = check.ok;
  if (!built) {
    fs.rmSync(path.join(rules, "promises.ax"));
    built = (await sh(tenet, ["build"], { cwd: rules })).ok;
  }
  // Something else refused the rules first, so the promises were not looked at. Look again without the examples,
  // then also without the limits that the rules promise about themselves.
  let bare = null;
  if (!check.ok && !broken.length) {
    for (const [left, lines] of [["example", /^ +example .*\n/gm], ["example and promise answer", /^ +(example|promise answer) .*\n/gm]]) {
      fs.writeFileSync(path.join(rules, "rules.ax"), ax.replace(lines, ""));
      fs.writeFileSync(path.join(rules, "promises.ax"), task.promises);
      const again = await sh(tenet, ["build"], { cwd: rules });
      bare = { left, passed: again.ok, broken: found(again.out) };
      fs.rmSync(path.join(rules, "promises.ax"));
      if (!again.ok) built = (await sh(tenet, ["build"], { cwd: rules })).ok;
      else built = true;
      if (bare.passed || bare.broken.length) break;
    }
  }
  return { passed: check.ok, seconds, broken, errors, bare, built };
}

async function measure(id, task, name, js, ax, cases, original) {
  const dir = folder(id, task, js, ax);
  const module = path.join(dir, task.module);
  const changed = await probe("compare", original ?? module, module, cases);
  const proved = await proof(dir, task, ax);
  // A proven policy can't fail in a test, so there a few seeds are enough to confirm that.
  const seeds = proved.passed || proved.bare?.passed ? 2 : SEEDS;
  const tests = [];
  for (let seed = 1; seed <= seeds; seed++) tests.push(!(await seeded(seed, ["policy.test.js"], dir)).ok);
  const edges = [];
  for (let seed = 1; seed <= seeds; seed++) edges.push(JSON.parse((await seeded(seed, [path.join(here, "probe.mjs"), "edges", name, module], dir)).out).broken);
  for (const b of [...proved.broken, ...(proved.bare?.broken ?? [])]) b.brokenInJs = !(await probe("confirm", name, module, b.policy, JSON.stringify([...b.at.matchAll(/=(-?\d+)/g)].map((m) => Number(m[1]))))).holds;
  const same = proved.built ? (await probe("compare", path.join(dir, "rules/dist/contracts.js"), module, cases)).first : "not built";
  let diff = null;
  if (original && !changed.changed) {
    fs.writeFileSync(path.join(dir, "old.ax"), task.ax);
    const r = await sh(tenet, ["diff", path.join(dir, "old.ax"), path.join(dir, "rules/rules.ax")]);
    diff = r.out.split("\n").filter((l) => /^(changed|not compared|same)/.test(l));
  }
  return { changed: changed.changed, firstChange: changed.first, diff, test: tests, edges: edges.map((e) => !!e), edgeExample: edges.find(Boolean) ?? null, proof: proved, axDiffersFromJs: same };
}

const jobs = [];
for (const [name, task] of Object.entries(tasks)) {
  const cases = path.join(temp, `${name}.json`);
  execFileSync("python3", [path.resolve(here, "..", task.oracle[0]), task.oracle[1], cases], { stdio: "ignore" });
  const file = JSON.parse(fs.readFileSync(cases, "utf8"));
  for (const [fn, rows] of Object.entries(task.more)) (file.variants?.only ?? file)[fn].push(...rows.map((args) => ({ args })));
  fs.writeFileSync(cases, JSON.stringify(file));
  const original = path.join(folder(`${name}-original`, task, task.js, task.ax), task.module);
  if (!only) jobs.push(async () => ({ id: `${name}-000`, task: name, what: "the right answer", ...(await measure(`${name}-000`, task, name, task.js, task.ax, cases, null)) }));
  for (const m of task.mutants) {
    if (only && !only.has(m.id)) continue;
    jobs.push(async () => ({ id: m.id, task: name, fn: m.fn, kind: m.kind, what: m.what, ...(await measure(m.id, task, name, m.js, m.ax, cases, original)) }));
  }
}
const results = [];
let next = 0;
await Promise.all(Array.from({ length: Math.max(1, os.availableParallelism()) }, async () => {
  while (next < jobs.length) {
    const r = await jobs[next++]();
    results.push(r);
    console.error(`${results.length}/${jobs.length} ${r.id} ${r.what}: changed ${r.changed}, test ${r.test.filter(Boolean).length}/${r.test.length}, edges ${r.edges.filter(Boolean).length}/${r.edges.length}, proof ${r.proof.passed ? "passes" : [...r.proof.broken.map((b) => b.policy), ...r.proof.errors].join("; ")}`);
  }
}));
results.sort((a, b) => a.id.localeCompare(b.id));
fs.writeFileSync(only ? path.join(os.tmpdir(), "mutants-some.json") : path.join(here, "results.json"), `[\n${results.map((r) => JSON.stringify(r)).join(",\n")}\n]\n`);
