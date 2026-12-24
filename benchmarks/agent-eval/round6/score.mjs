// Scores the runs again without any agent, and writes results.json and results.md.
//   node score.mjs             every run
//   node score.mjs --selftest  the references must be right, the code before each request must not
// Needs node 24, python3 and target/release/tenet.
import { execFileSync, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const here = import.meta.dirname;
const tenet = path.resolve(here, "../../../target/release/tenet");
const REQUESTS = [1, 2, 3];
const ARMS = ["js", "js-tests", "tenet"];
const folders = (dir) => (fs.existsSync(dir) ? fs.readdirSync(dir).filter((n) => fs.statSync(path.join(dir, n)).isDirectory()).sort() : []);
const tasks = folders(path.join(here, "tasks"));
const temp = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "score-")));
process.on("exit", () => fs.rmSync(temp, { recursive: true, force: true }));

const cases = {};
for (const task of tasks) {
  for (const request of [0, ...REQUESTS]) {
    const file = path.join(temp, `${task}-${request}.json`);
    cases[`${task}${request}`] = file;
    execFileSync("python3", [path.join(here, "tasks", task, "oracle.py"), String(request), file]);
  }
}

function check(casesFile, target) {
  // The code under test was written by an agent: it may read these files, but not write, start programs or see the environment.
  const limits = ["--permission", `--allow-fs-read=${here}`, `--allow-fs-read=${temp}`];
  const run = spawnSync(process.execPath, [...limits, path.join(here, "check.mjs"), casesFile, target], {
    encoding: "utf8",
    env: {},
    timeout: 120000,
    maxBuffer: 1 << 26,
  });
  try {
    // A module may print while it is read; the answer is the last line.
    return JSON.parse(run.stdout.trim().split("\n").at(-1));
  } catch {
    return { right: false, broken: `did not finish: ${run.stderr.slice(-300)}`, failed: {} };
  }
}

let builds = 0;
function grade(task, arm, from, request) {
  const casesFile = cases[`${task}${request}`];
  const dir = path.join(temp, `copy-${builds++}`);
  fs.cpSync(from, dir, { recursive: true });
  fs.writeFileSync(path.join(dir, "package.json"), '{"type":"module"}\n');
  if (arm !== "tenet") return check(casesFile, path.join(dir, "index.js"));
  // The rules are built again from their source, whatever the agent left in dist/.
  const run = spawnSync(tenet, ["build"], { cwd: path.join(dir, "rules"), encoding: "utf8" });
  if (run.status !== 0) {
    const said = (run.stderr || run.stdout).trim().split("\n")[0].replaceAll(dir, "");
    return { right: false, broken: `tenet build: ${said}`, failed: {} };
  }
  const wrapped = fs.existsSync(path.join(here, "tasks", task, "start/tenet/index.js"));
  return { ...check(casesFile, path.join(dir, wrapped ? "index.js" : "rules/dist/contracts.js")), wrapped };
}

if (process.argv.includes("--selftest")) {
  let bad = 0;
  const expect = (what, right, wanted) => {
    if (right !== wanted) bad++;
    console.log(`${right === wanted ? "ok " : "BAD"} ${what}: ${right ? "all right" : "not all right"}`);
  };
  for (const task of tasks) {
    const dir = path.join(here, "tasks", task);
    const reference = path.join(dir, "reference.js");
    for (const arm of ARMS) expect(`${task} start ${arm}`, grade(task, arm, path.join(dir, "start", arm), 0).right, true);
    for (const request of REQUESTS) {
      const ax = path.join(temp, `reference-${task}-${request}`);
      fs.cpSync(path.join(dir, "start/tenet"), ax, { recursive: true });
      fs.copyFileSync(path.join(dir, "reference", `${request}.ax`), path.join(ax, "rules/rules.ax"));
      const casesFile = cases[`${task}${request}`];
      expect(`${task} ${request} reference.js`, check(casesFile, `${reference}@${request}`).right, true);
      expect(`${task} ${request} reference.ax`, grade(task, "tenet", ax, request).right, true);
      expect(`${task} ${request} the code before it`, check(casesFile, `${reference}@${request - 1}`).right, false);
    }
  }
  console.log(bad ? `${bad} checks failed` : "every check passed");
  process.exit(bad ? 1 : 0);
}

/** The names before the colon of each QUESTIONS.md line that is new in this request. */
function questions(now, before) {
  const lines = (dir) =>
    ["QUESTIONS.md", "rules/QUESTIONS.md"].flatMap((name) => {
      const file = dir && path.join(dir, name);
      return file && fs.existsSync(file) ? fs.readFileSync(file, "utf8").split("\n").filter((l) => /^\s*[-*]\s/.test(l)) : [];
    });
  const old = new Set(lines(before));
  return lines(now).filter((l) => !old.has(l)).map((l) => l.split(/:\s/)[0].match(/\w+/g) ?? []);
}

const runs = [];
for (const model of folders(path.join(here, "runs"))) {
  for (const task of tasks) {
    for (const arm of ARMS) {
      for (const time of folders(path.join(here, "runs", model, task, arm))) {
        const dir = path.join(here, "runs", model, task, arm, time);
        if (fs.existsSync(path.join(dir, "meta.json"))) runs.push(scored(model, task, arm, time, dir));
      }
    }
  }
}

function scored(model, task, arm, time, dir) {
  const meta = JSON.parse(fs.readFileSync(path.join(dir, "meta.json"), "utf8"));
  const run = { model, task, arm, time: Number(time), requests: {} };
  for (const request of REQUESTS) {
    const report = meta.requests[request];
    if (!report) {
      run.requests[request] = { right: false, claimed: false, gave_up: "not reached" };
      continue;
    }
    const at = path.join(dir, String(request));
    const got = grade(task, arm, at, request);
    const wanted = JSON.parse(fs.readFileSync(cases[`${task}${request}`], "utf8")).questions;
    const asked = questions(at, request > 1 ? path.join(dir, String(request - 1)) : null);
    run.requests[request] = {
      right: got.right,
      // A last line in any other form reads as "finished" too.
      claimed: !report.gave_up,
      gave_up: report.gave_up,
      asked: wanted ? asked.some((names) => names.some((n) => wanted.includes(n))) : null,
      needless_questions: wanted ? 0 : asked.length,
      ...(got.broken && { broken: got.broken }),
      ...(got.right && got.variant !== "only" && { reading: got.variant }),
      ...(Object.keys(got.failed ?? {}).length && { failed: got.failed }),
      ...(got.walks_wrong && { walks_wrong: got.walks_wrong }),
      tool_calls: report.tool_calls,
      seconds: report.duration_ms / 1000,
      usd: report.total_cost_usd,
      tokens: Object.values(report.usage).reduce((a, b) => a + b, 0),
      denied: report.permission_denials.length,
      ...(arm === "tenet" && { expressible: got.broken ? null : got.wrapped ? 0 : 1 }),
    };
  }
  const all = Object.values(run.requests);
  run.right = all.every((r) => r.right && r.asked !== false);
  run.code_right = all.every((r) => r.right);
  run.false_done = all.some((r) => r.claimed && !r.right);
  run.failure = run.right ? null : (meta.failure ?? "분류 전");
  if (!run.right) run.why = meta.why ?? null;
  return run;
}

const mean = (list) => (list.length ? list.reduce((a, b) => a + b, 0) / list.length : NaN);
const median = (list) => {
  const s = [...list].sort((a, b) => a - b);
  return s.length ? (s[(s.length - 1) >> 1] + s[s.length >> 1]) / 2 : NaN;
};
const percent = (x) => (Number.isNaN(x) ? "-" : `${Math.round(x * 100)}%`);
const rate = (list, key) => `${list.filter((r) => r[key]).length}/${list.length} (${percent(mean(list.map((r) => Number(r[key]))))})`;
const table = (head, rows) => [head, head.map(() => "---"), ...rows].map((r) => `| ${r.join(" | ")} |`).join("\n");
const points = (x) => `${x > 0 ? "+" : ""}${Math.round(x * 100)}%p`;
/** A fixed random sequence (mulberry32), so that the interval is the same each time. */
function sequence(seed) {
  let s = seed;
  return () => {
    s = (s + 0x6d2b79f5) | 0;
    let t = Math.imul(s ^ (s >>> 15), 1 | s);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 2 ** 32;
  };
}

const text = ["<!-- Written by score.mjs. Do not edit. -->"];
const summary = {};
for (const model of new Set(runs.map((r) => r.model))) {
  const of = runs.filter((r) => r.model === model);
  const used = tasks.filter((t) => of.some((r) => r.task === t));
  const arm = (a) => of.filter((r) => r.arm === a);
  const heads = ARMS.map((a) => `\`${a}\``);
  const wrongCode = (list) => list.filter((r) => !r.code_right);

  text.push(`\n### ${model}\n`);
  text.push(
    table(
      ["과제", ...heads, "합계"],
      [
        ...used.map((t) => {
          const on = (list) => list.filter((r) => r.task === t);
          return [`\`${t}\``, ...ARMS.map((a) => rate(on(arm(a)), "right")), rate(on(of), "right")];
        }),
        ["**완전 정답**", ...ARMS.map((a) => rate(arm(a), "right")), rate(of, "right")],
        ["코드만 정답", ...ARMS.map((a) => rate(arm(a), "code_right")), rate(of, "code_right")],
        ["**거짓 완료**", ...ARMS.map((a) => rate(arm(a), "false_done")), rate(of, "false_done")],
        ["코드가 틀린 실행 중 거짓 완료", ...ARMS.map((a) => rate(wrongCode(arm(a)), "false_done")), rate(wrongCode(of), "false_done")],
      ],
    ),
  );

  const requests = (a) => arm(a).flatMap((r) => Object.values(r.requests)).filter((r) => r.tool_calls !== undefined);
  const row = (name, f) => [name, ...ARMS.map((a) => f(requests(a)))];
  text.push(
    "",
    table(
      ["요청 하나", ...heads],
      [
        row("**도구 호출** 평균 (중앙값)", (l) => `${mean(l.map((r) => r.tool_calls)).toFixed(1)} (${median(l.map((r) => r.tool_calls))})`),
        row("시간 중앙값", (l) => `${Math.round(median(l.map((r) => r.seconds)))}초`),
        row("토큰 평균", (l) => `${(mean(l.map((r) => r.tokens)) / 10000).toFixed(1)}만`),
        row("비용 평균", (l) => `$${mean(l.map((r) => r.usd)).toFixed(3)}`),
        row("거절된 도구 호출, 합계", (l) => l.reduce((a, r) => a + r.denied, 0)),
      ],
    ),
  );

  const built = requests("tenet").filter((r) => r.expressible !== null);
  text.push("", `**표현 가능** (\`tenet\`): ${percent(mean(built.map((r) => r.expressible)))}`);

  const kinds = ["포기", "표현 불가", "언어 함정", "약속 누락", "요구 오해"];
  if (of.some((r) => r.failure === "분류 전")) kinds.push("분류 전");
  text.push("", table(["실패 분류", ...heads], kinds.map((k) => [k, ...ARMS.map((a) => arm(a).filter((r) => r.failure === k).length)])));

  const score = (a, chosen) => mean(chosen.map((t) => mean(arm(a).filter((r) => r.task === t).map((r) => Number(r.right)))));
  const best = score("js", used) >= score("js-tests", used) ? "js" : "js-tests";
  const gap = score("tenet", used) - score(best, used);
  const next = sequence(6);
  const differences = Array.from({ length: 10000 }, () => {
    const chosen = used.map(() => used[Math.floor(next() * used.length)]);
    return score("tenet", chosen) - Math.max(score("js", chosen), score("js-tests", chosen));
  }).sort((a, b) => a - b);
  const interval = [differences[500], differences[9499]];
  text.push("", `**\`tenet\`과 가장 나은 JS 조건(\`${best}\`)의 완전 정답률 차이**: ${points(gap)}, 과제를 다시 뽑은 90% 구간 ${points(interval[0])} ~ ${points(interval[1])}`);

  const every = of.flatMap((r) => Object.values(r.requests));
  const usd = every.reduce((a, r) => a + (r.usd ?? 0), 0);
  const tokens = every.reduce((a, r) => a + (r.tokens ?? 0), 0);
  text.push("", `유효한 실행 ${of.length}회, 토큰 ${Math.round(tokens / 10000)}만, $${usd.toFixed(2)}`);
  summary[model] = { runs: of.length, tokens, usd, best_js: best, gap, interval };
}
const note = text.join("\n") + "\n";
fs.writeFileSync(path.join(here, "results.json"), JSON.stringify({ summary, runs }, null, 1) + "\n");
fs.writeFileSync(path.join(here, "results.md"), note);
console.log(note);
