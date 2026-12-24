// Runs the agents: node run.mjs --model claude-haiku-5-5 --times 3 --max-usd 40
//   [--tasks a,b] [--arms js,js-tests,tenet] [--logs folder]
// Each request goes to a new agent in the same folder, outside this repository.
// Finished runs are skipped, so the same command continues after a stop.
import { spawn, execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { parseArgs } from "node:util";

const here = import.meta.dirname;
const repo = path.resolve(here, "../../..");
const { values: opt } = parseArgs({
  options: {
    model: { type: "string" },
    times: { type: "string", default: "3" },
    "max-usd": { type: "string" },
    tasks: { type: "string", default: fs.readdirSync(path.join(here, "tasks")).join(",") },
    arms: { type: "string", default: "js,js-tests,tenet" },
    logs: { type: "string", default: path.join(os.tmpdir(), "tenet-round6-logs") },
  },
});
if (!opt.model || !opt["max-usd"]) throw new Error("give --model and --max-usd");

const REQUESTS = [1, 2, 3];
const MINUTES = 15;
const TOGETHER = 2;
const HOW = {
  js: "The code is in index.js.",
  "js-tests": "The code is in index.js. `node --test` checks the policies.",
  tenet:
    "The rules are in rules/. The guide is below; writing-specs.md has the rest. `tenet check` in rules/ proves them and the policies in promises.ax. Do not edit promises.ax, except to follow a change of inputs. Run `tenet build` in rules/ when you finish.",
};

const read = (file) => fs.readFileSync(file, "utf8");
const output = (command, args) => execFileSync(command, args, { cwd: repo, encoding: "utf8" }).trim();
const base = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "agents-")));
const bin = path.join(base, "bin");
fs.mkdirSync(bin);
fs.copyFileSync(path.join(repo, "target/release/tenet"), path.join(bin, "tenet"));
const about = {
  model: opt.model,
  claude: output("claude", ["--version"]),
  tenet_commit: output("git", ["log", "-1", "--format=%H", "--", "crates", "Cargo.lock"]),
  tenet_sha256: createHash("sha256").update(fs.readFileSync(path.join(bin, "tenet"))).digest("hex"),
};

function prompt(task, arm, request) {
  const parts = {
    how: HOW[arm],
    commands: arm === "tenet" ? "`tenet`, `node`" : "`node`",
    request: read(path.join(here, "tasks", task, "requests", `${request}.md`)),
    policy: read(path.join(here, "tasks", task, "POLICY.md")),
    guide: arm === "tenet" ? read(path.join(repo, "docs/quick-guide.md")) : "",
  };
  return read(path.join(here, "prompt.md")).replace(/\{\{(\w+)\}\}/g, (_, name) => parts[name].trim()).trim();
}

/** Tool calls that worked and named a place in the user's home, or above the work folder. */
function lookedOutside(events, work) {
  const failed = new Set();
  const calls = [];
  for (const { message } of events) {
    for (const part of Array.isArray(message?.content) ? message.content : []) {
      if (part.type === "tool_result" && part.is_error) failed.add(part.tool_use_id);
      if (part.type === "tool_use") calls.push(part);
    }
  }
  const home = os.homedir();
  return calls
    .filter((call) => {
      const text = JSON.stringify(call.input).replaceAll(work, "");
      return !failed.has(call.id) && (text.includes(home) || /(^|[\s"'=(])(~|\$HOME)\//.test(text) || text.includes("../.."));
    })
    .map((call) => JSON.stringify(call.input).slice(0, 300));
}

function agent(text, work, log) {
  return new Promise((resolve) => {
    const args = [
      "-p", text, "--model", opt.model, "--safe-mode", "--strict-mcp-config",
      // --safe-mode keeps the output style of the person who runs this; the agents must not get it.
      "--settings", '{"outputStyle":"default"}',
      "--tools", "Bash,Read,Edit,Write",
      "--allowedTools", "Bash(node *)", "Bash(tenet *)", "Read", "Edit", "Write",
      "--permission-mode", "acceptEdits", "--no-session-persistence",
      "--max-budget-usd", "1", "--output-format", "stream-json", "--verbose",
    ];
    const env = { ...process.env, PATH: `${bin}:${process.env.PATH}` };
    const child = spawn("claude", args, { cwd: work, env, stdio: ["ignore", "pipe", "pipe"] });
    let out = "";
    let err = "";
    let late = false;
    child.stdout.on("data", (d) => (out += d));
    child.stderr.on("data", (d) => (err += d));
    const timer = setTimeout(() => {
      late = true;
      child.kill("SIGTERM");
    }, MINUTES * 60000);
    child.on("close", () => {
      clearTimeout(timer);
      fs.writeFileSync(log, out + (err && `\n${JSON.stringify({ type: "stderr", err })}\n`));
      const events = out.split("\n").flatMap((line) => {
        try {
          return [JSON.parse(line)];
        } catch {
          return [];
        }
      });
      const result = events.findLast((e) => e.type === "result");
      const tools = events.flatMap((e) => (e.type === "assistant" ? e.message.content.filter((c) => c.type === "tool_use") : []));
      const overBudget = result?.subtype === "error_max_budget_usd";
      const last = (result?.result ?? "").trim().split("\n").at(-1).replace(/[*`]/g, "").trim();
      const outside = lookedOutside(events, work);
      let invalid = null;
      if (!late && !overBudget) {
        if (!result || result.is_error || result.subtype !== "success") {
          invalid = `stopped: ${result?.subtype ?? "no result"} ${String(result?.result ?? err).slice(0, 200)}`;
        } else if (outside.length) invalid = `looked outside: ${outside[0]}`;
      }
      const counts = ["input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens", "output_tokens"];
      resolve({
        invalid,
        report: {
          gave_up: late ? "time" : overBudget ? "budget" : /^NOT DONE/i.test(last) ? "not done" : null,
          last_line: last,
          tool_calls: tools.length,
          tenet_runs: tools.filter((t) => /\btenet (check|build|run|diff)/.test(t.input.command ?? "")).length,
          duration_ms: result?.duration_ms ?? null,
          total_cost_usd: result?.total_cost_usd ?? 0,
          usage: Object.fromEntries(counts.map((k) => [k, result?.usage?.[k] ?? 0])),
          permission_denials: (result?.permission_denials ?? []).map((d) => d.tool_input?.command ?? d.tool_input?.file_path ?? d.tool_name),
        },
      });
    });
  });
}

let spent = 0;
async function once({ task, arm, time }) {
  const name = `${task}-${arm}-${time}`;
  const work = path.join(base, name);
  const kept = path.join(here, "runs", opt.model, task, arm, String(time));
  fs.rmSync(work, { recursive: true, force: true });
  fs.rmSync(kept, { recursive: true, force: true });
  fs.cpSync(path.join(here, "tasks", task, "start", arm), work, { recursive: true });
  fs.copyFileSync(path.join(here, "tasks", task, "POLICY.md"), path.join(work, "POLICY.md"));
  if (arm === "tenet") {
    for (const doc of ["quick-guide.md", "writing-specs.md"]) fs.copyFileSync(path.join(repo, "docs", doc), path.join(work, doc));
    execFileSync(path.join(bin, "tenet"), ["build"], { cwd: path.join(work, "rules"), stdio: "ignore" });
  }
  const meta = { ...about, task, arm, time, started: new Date().toISOString(), requests: {} };
  for (const request of REQUESTS) {
    const { invalid, report } = await agent(prompt(task, arm, request), work, path.join(opt.logs, `${name}-${request}.jsonl`));
    spent += report.total_cost_usd;
    if (invalid) return { name, invalid };
    meta.requests[request] = report;
    const skip = new Set(["dist", "node_modules", "quick-guide.md", "writing-specs.md", "POLICY.md", "package.json"]);
    fs.cpSync(work, path.join(kept, String(request)), { recursive: true, filter: (from) => !skip.has(path.basename(from)) });
    if (report.gave_up === "time" || report.gave_up === "budget") break;
  }
  fs.writeFileSync(path.join(kept, "meta.json"), JSON.stringify(meta, null, 1) + "\n");
  return { name, meta };
}

fs.mkdirSync(opt.logs, { recursive: true });
const jobs = [];
for (let time = 1; time <= Number(opt.times); time++) {
  const round = opt.tasks.split(",").flatMap((task) => opt.arms.split(",").map((arm) => ({ task, arm, time })));
  // A fixed shuffle: no arm gets one stretch of the day to itself.
  const key = (job) => createHash("sha256").update(JSON.stringify(job)).digest("hex");
  jobs.push(...round.sort((a, b) => (key(a) < key(b) ? -1 : 1)));
}
const left = jobs.filter((j) => !fs.existsSync(path.join(here, "runs", opt.model, j.task, j.arm, String(j.time), "meta.json")));
console.log(`${left.length} of ${jobs.length} runs left, up to $${opt["max-usd"]}; logs in ${opt.logs}`);

async function worker() {
  for (let job; (job = left.shift()); ) {
    for (let tries = 1; ; tries++) {
      if (spent >= Number(opt["max-usd"])) return console.log("the money is used up; no new run is started");
      const { name, invalid, meta } = await once(job);
      if (!invalid) {
        const all = Object.values(meta.requests);
        console.log(`${name}: ${all.map((r) => r.last_line.slice(0, 60)).join(" | ")}; ${all.map((r) => r.tool_calls)} calls; $${spent.toFixed(2)} so far`);
        break;
      }
      console.log(`${name}: INVALID ${invalid}`);
      fs.appendFileSync(path.join(here, "runs", opt.model, "invalid.txt"), `${new Date().toISOString()} ${name}: ${invalid.replaceAll("\n", " ").replaceAll(os.homedir(), "~")}\n`);
      if (tries === 3) {
        console.log(`${name}: given up after 3 invalid tries`);
        process.exitCode = 1;
        break;
      }
    }
  }
}
fs.mkdirSync(path.join(here, "runs", opt.model), { recursive: true });
await Promise.all(Array.from({ length: TOGETHER }, worker));
fs.rmSync(base, { recursive: true, force: true });
