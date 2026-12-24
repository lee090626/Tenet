// One module against the hidden cases: node check.mjs <cases.json> <module.js>
// or <reference.js>@<request>. Prints JSON; score.mjs runs it for every snapshot.
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

const [casesPath, target] = process.argv.slice(2);
const { variants, walks } = JSON.parse(fs.readFileSync(casesPath, "utf8"));
const [file, version] = target.split("@");

// Every way to read the clock gives the same fake time, one second later at each reading.
const RealDate = Date;
let clock = null;
const reading = () => {
  const at = clock;
  clock += 1000;
  return at;
};
class FakeDate extends RealDate {
  constructor(...args) {
    if (args.length || clock === null) super(...args);
    else super(reading());
  }
  static now() {
    return clock === null ? RealDate.now() : reading();
  }
}
globalThis.Date = new Proxy(FakeDate, { apply: () => new FakeDate().toString() });

let functions = {};
let broken = null;
try {
  const loaded = await import(pathToFileURL(path.resolve(file)).href);
  functions = version ? loaded.at(Number(version)) : loaded;
} catch (error) {
  broken = String(error.message).slice(0, 300);
}

function plain(v) {
  if (typeof v === "bigint") return Number(v);
  if (v && typeof v === "object") return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, plain(x)]));
  return v;
}
const FIELDS = ["stage", "price", "paid", "refunded"];
const same = (got, want) => (want && typeof want === "object" ? FIELDS.every((k) => got?.[k] === want[k]) : got === want);

function call(name, args, now) {
  const start = () => {
    clock = now === undefined ? null : now * 1000 + 400;
  };
  const fn = functions[name];
  if (typeof fn !== "function") return { missing: true };
  try {
    start();
    return { value: plain(fn(...args)) };
  } catch (first) {
    // Rules `with big numbers` take bigint only.
    if (!(first instanceof TypeError)) return { threw: String(first?.message) };
    try {
      start();
      return { value: plain(fn(...args.map(BigInt))) };
    } catch {
      return { threw: String(first.message) };
    }
  } finally {
    clock = null;
  }
}

function wrong(got, ok, expect) {
  if (got.missing) return true;
  return ok ? "threw" in got || !same(got.value, expect) : !("threw" in got);
}

const results = Object.entries(variants).map(([variant, cases]) => {
  const failed = {};
  for (const [name, list] of Object.entries(cases)) {
    let count = 0;
    let first = null;
    for (const c of list) {
      const got = call(name, c.args, c.now);
      if (wrong(got, c.ok, c.expect)) {
        count++;
        first ??= {
          args: c.args,
          ...(c.now && { now: c.now }),
          expect: c.ok ? c.expect : "throw",
          got: got.missing ? "missing" : (got.threw ?? got.value),
        };
      }
    }
    if (count) failed[name] = { wrong: count, of: list.length, first };
  }
  return { variant, failed };
});

let walksWrong = 0;
for (const { price, steps } of walks ?? []) {
  let now = [0, price, 0, 0];
  for (const { action, args, expect } of steps) {
    const want = expect && Object.fromEntries(FIELDS.map((k, i) => [k, expect[i]]));
    if (wrong(call(action, [...now, ...args]), Boolean(expect), want)) {
      walksWrong++;
      break;
    }
    now = expect ?? now;
  }
}

const size = (r) => Object.values(r.failed).reduce((a, f) => a + f.wrong, 0);
const best = results.reduce((a, b) => (size(b) < size(a) ? b : a));
const right = !broken && !walksWrong && size(best) === 0;
console.log(JSON.stringify({ right, broken, ...best, walks_wrong: walksWrong }));
