// Usage: node score.mjs <cases.json> <module.js> [--json out.json]
// Calls each exported function on every hidden case and compares with the oracle.
// A function that rejects Number inputs with a TypeError is retried with BigInt
// (Synthetix emits bigint signatures for rules `with big numbers`).
import { readFileSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { resolve } from "node:path";

const [casesPath, modPath, flag, outPath] = process.argv.slice(2);
const cases = JSON.parse(readFileSync(casesPath, "utf8"));
let mod = {};
try {
  mod = await import(pathToFileURL(resolve(modPath)).href);
} catch (e) {
  console.error("module failed to load:", e.message);
}

function invoke(fn, args) {
  let first;
  try {
    return { threw: false, value: fn(...args) };
  } catch (e) {
    first = e;
  }
  if (first instanceof TypeError) {
    try {
      return { threw: false, value: fn(...args.map(BigInt)) };
    } catch (e) {
      return { threw: true, error: e };
    }
  }
  return { threw: true, error: first };
}

const report = {};
for (const [name, list] of Object.entries(cases)) {
  const fn = mod[name];
  const r = { present: typeof fn === "function", valid: 0, validPass: 0, invalid: 0, invalidPass: 0, failures: [] };
  for (const c of list) {
    if (c.ok) r.valid++; else r.invalid++;
    if (!r.present) continue;
    const got = invoke(fn, c.args);
    let pass;
    if (c.ok) {
      const v = got.threw ? undefined : (typeof got.value === "bigint" ? Number(got.value) : got.value);
      pass = !got.threw && v === c.expect;
      if (pass) r.validPass++;
      else if (r.failures.length < 5) r.failures.push({ args: c.args, expect: c.expect, got: got.threw ? `throw: ${got.error?.message}` : got.value });
    } else {
      pass = got.threw;
      if (pass) r.invalidPass++;
      else if (r.failures.length < 5) r.failures.push({ args: c.args, expect: "throw", got: typeof got.value === "bigint" ? Number(got.value) : got.value });
    }
  }
  r.allValid = r.present && r.validPass === r.valid;
  r.allInvalid = r.present && r.invalidPass === r.invalid;
  report[name] = r;
}

const names = Object.keys(report);
const summary = {
  tasks: names.length,
  fullyCorrect: names.filter((n) => report[n].allValid && report[n].allInvalid).length,
  validCorrect: names.filter((n) => report[n].allValid).length,
  rejectsInvalid: names.filter((n) => report[n].allInvalid).length,
};
for (const n of names) {
  const r = report[n];
  const mark = r.allValid && r.allInvalid ? "PASS" : r.present ? "FAIL" : "MISSING";
  console.log(`${mark.padEnd(7)} ${n.padEnd(18)} valid ${r.validPass}/${r.valid}  invalid ${r.invalidPass}/${r.invalid}`);
  for (const f of r.failures.slice(0, 3)) console.log("        ", JSON.stringify(f));
}
console.log("SUMMARY", JSON.stringify(summary));
if (flag === "--json") writeFileSync(outPath, JSON.stringify({ summary, report }, null, 1));
