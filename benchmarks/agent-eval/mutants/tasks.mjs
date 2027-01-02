// The mutations: one small mistake at a time, the same one in the JS answer and in the .ax answer.
// Every place in the two answers where one of these fits, except input limits and labels such as `tier is 3`:
//   compare  `>` and `>=`, `<` and `<=` swapped
//   round    down to up, up to down
//   const    a number, one more and one less
//   drop     one side of a `min` or `max` left out
// Written before any of them was run.
import fs from "node:fs";
import path from "node:path";

const evals = path.resolve(import.meta.dirname, "..");
const read = (file) => fs.readFileSync(path.join(evals, file), "utf8");

/** Adds mutations of one function. `js` and `ax` are [from, to] or a list of them. */
function collector() {
  const list = [];
  const add = (fn, kind, what, js, ax) => list.push({ fn, kind, what, js: [js].flat(), ax: [ax].flat() });
  /** A number, one more and one less. `js` and `ax` turn a number into the text around it. */
  const number = (fn, n, js, ax, name = String(n), low = true) => {
    for (const to of low ? [n - 1, n + 1] : [n + 1]) {
      const pairs = (make) => [make].flat().map((f) => [f(n), f(to)]);
      add(fn, "const", `${name} -> ${to}`, pairs(js).map(pair), pairs(ax).map(pair));
    }
  };
  return { list, add, number };
}
const pair = ([from, to]) => ({ from, to });
const p = (from, to) => ({ from, to });

function payroll() {
  const { list, add, number } = collector();
  // overtime
  number("base_pay", 200, (n) => `h - ${n}`, [(n) => `hours > ${n}`, (n) => `hours - ${n}`]);
  number("base_pay", 2, (n) => `* w, ${n})`, (n) => `* wage / ${n}`, "half");
  add("base_pay", "round", "overtime up", p("div(Math.max", "up(Math.max"), p("(hours - 200) * wage / 2", "up((hours - 200) * wage / 2)"));
  // tax
  for (const [limit, cap, js, ax, percent] of [
    [10000000, 8800000, "div(g, 5)", "pay / 5", null],
    [5000000, 4750000, "div(g * 12, 100)", "pay * 12 / 100", 12],
    [2000000, 2000000, "div(g, 20)", "pay * 5 / 100", 5],
  ]) {
    add("tax", "compare", `> ${limit} -> >=`, p(`g > ${limit}`, `g >= ${limit}`), p(`pay <= ${limit} ->`, `pay < ${limit} ->`));
    number("tax", limit, (n) => `g > ${n}`, (n) => `pay <= ${n} ->`, `limit ${limit}`);
    number("tax", cap, (n) => `g - ${n}`, (n) => `pay - ${n}`, `cap ${cap}`);
    if (percent) {
      for (const n of [percent - 1, percent + 1]) add("tax", "const", `percent ${percent} -> ${n}`, p(js, `div(g * ${n}, 100)`), p(ax, `pay * ${n} / 100`));
      for (const n of [99, 101]) add("tax", "const", `${percent} / 100 -> / ${n}`, p(js, `div(g * ${percent}, ${n})`), p(ax, `pay * ${percent} / ${n}`));
    } else {
      for (const n of [4, 6]) add("tax", "const", `fifth -> ${n}`, p(js, `div(g, ${n})`), p(ax, `pay / ${n}`));
    }
    add("tax", "round", `${percent ?? 20}% up`, p(js, js.replace("div", "up")), p(ax, `up(${ax})`));
    add("tax", "drop", `cap of ${limit}`, p(`Math.min(${js}, g - ${cap})`, js), p(`min(${ax}, pay - ${cap})`, ax));
    add("tax", "drop", `rate of ${limit}`, p(`Math.min(${js}, g - ${cap})`, `g - ${cap}`), p(`min(${ax}, pay - ${cap})`, `pay - ${cap}`));
  }
  // what insurance and the union fee count
  for (const n of [1, 3]) add("insurance+union_fee", "const", `night half -> ${n}`, { ...p("div(n * w, 2)", `div(n * w, ${n})`), all: true }, { ...p("night * wage / 2", `night * wage / ${n}`), fn: "counted" });
  add("insurance+union_fee", "round", "night half up", { ...p("div(n * w, 2)", "up(n * w, 2)"), all: true }, { ...p("night * wage / 2", "up(night * wage / 2)"), fn: "counted" });
  // insurance
  const counted = "counted(hours, night, wage)";
  number("insurance", 9, (n) => `* ${n}, 100)`, (n) => `* ${n} / 100`);
  number("insurance", 100, (n) => `* 9, ${n})`, (n) => `* 9 / ${n}`);
  number("insurance", 30000, (n) => `? ${n} :`, (n) => `/ 100, ${n})`);
  add("insurance", "round", "share up", p("share = div(", "share = up("), p(`${counted} * 9 / 100`, `up(${counted} * 9 / 100)`));
  add("insurance", "round", "half up", p("div(g, 2)", "up(g, 2)"), p("half = gross(hours, night, wage) / 2", "half = up(gross(hours, night, wage) / 2)"));
  for (const n of [1, 3]) add("insurance", "const", `half -> ${n}`, p("div(g, 2)", `div(g, ${n})`), p("wage) / 2", `wage) / ${n}`));
  const roomI = "Math.max(div(g, 2) - f.tax(h, n, w), 0)";
  const floorI = "Math.max(share, V >= 2 && g ? 30000 : 0)";
  add("insurance", "drop", "least 30000", p(floorI, "share"), p(`max(${counted} * 9 / 100, 30000)`, `${counted} * 9 / 100`));
  add("insurance", "drop", "share", p(floorI, "(g ? 30000 : 0)"), p(`max(${counted} * 9 / 100, 30000)`, "30000"));
  add("insurance", "drop", "room under the half", p(`Math.min(${floorI}, ${roomI})`, floorI),
    [p("taken >= half -> 0", "half is 0 -> 0"), p(`min(max(${counted} * 9 / 100, 30000), half - taken)`, `max(${counted} * 9 / 100, 30000)`)]);
  add("insurance", "drop", "own amount", p(`Math.min(${floorI}, ${roomI})`, roomI),
    p(`min(max(${counted} * 9 / 100, 30000), half - taken)`, "half - taken"));
  // union fee
  number("union_fee", 100, (n) => `2), ${n})`, (n) => `wage) / ${n}, 15000`);
  number("union_fee", 15000, (n) => `? ${n} :`, (n) => `/ 100, ${n})`);
  add("union_fee", "round", "share up", p("share = div(", "share = up("), p(`${counted} / 100`, `up(${counted} / 100)`));
  add("union_fee", "round", "half up", p("div(g, 2)", "up(g, 2)"), p("half = gross(hours, night, wage) / 2", "half = up(gross(hours, night, wage) / 2)"));
  const floorU = "Math.max(share, V >= 3 && g ? 15000 : 0)";
  const roomU = "Math.max(div(g, 2) - f.tax(h, n, w) - f.insurance(h, n, w), 0)";
  add("union_fee", "const", "half -> 1", p("div(g, 2)", "div(g, 1)"), p("wage) / 2", "wage) / 1"));
  add("union_fee", "const", "half -> 3", p("div(g, 2)", "div(g, 3)"), p("wage) / 2", "wage) / 3"));
  add("union_fee", "drop", "least 15000", p(floorU, "share"), p(`max(${counted} / 100, 15000)`, `${counted} / 100`));
  add("union_fee", "drop", "share", p(floorU, "(g ? 15000 : 0)"), p(`max(${counted} / 100, 15000)`, "15000"));
  add("union_fee", "drop", "room under the half", p(`Math.min(${floorU}, ${roomU})`, floorU),
    [p("taken >= half -> 0", "half is 0 -> 0"), p(`min(max(${counted} / 100, 15000), half - taken)`, `max(${counted} / 100, 15000)`)]);
  add("union_fee", "drop", "own amount", p(`Math.min(${floorU}, ${roomU})`, roomU), p(`min(max(${counted} / 100, 15000), half - taken)`, "half - taken"));
  // advance
  const roomA = "Math.max(div(g, 2) - f.insurance(h, n, w) - f.tax(h, n, w) - f.union_fee(h, n, w), 0)";
  const most = "gross(hours, night, wage) * 50 / 100";
  const ownA = `min(min(advance, ${most}), half - taken)`;
  for (const n of [49, 51]) add("advance_off", "const", `percent 50 -> ${n}`, p(": div(g, 2);", `: div(g * ${n}, 100);`), p("* 50 / 100", `* ${n} / 100`));
  for (const n of [99, 101]) add("advance_off", "const", `50 / 100 -> / ${n}`, p(": div(g, 2);", `: div(g * 50, ${n});`), p("* 50 / 100", `* 50 / ${n}`));
  add("advance_off", "round", "50% up", p(": div(g, 2);", ": up(g, 2);"), p(most, `up(${most})`));
  add("advance_off", "round", "half up", p(`, ${roomA}`, `, ${roomA.replace("div", "up")}`), p("half = gross(hours, night, wage) / 2", "half = up(gross(hours, night, wage) / 2)"));
  add("advance_off", "const", "half -> 1", p(`, ${roomA}`, `, ${roomA.replace("2", "1")}`), p("wage) / 2", "wage) / 1"));
  add("advance_off", "const", "half -> 3", p(`, ${roomA}`, `, ${roomA.replace("2", "3")}`), p("wage) / 2", "wage) / 3"));
  add("advance_off", "drop", "advance", p("Math.min(a, most", "Math.min(most"), p(ownA, `min(${most}, half - taken)`));
  add("advance_off", "drop", "50%", p("Math.min(a, most,", "Math.min(a,"), p(ownA, "min(advance, half - taken)"));
  add("advance_off", "drop", "room under the half", p(`, ${roomA})`, ")"), [p("  taken >= half -> 0\n", ""), p(ownA, `min(advance, ${most})`)]);
  return list;
}

function shop() {
  const { list, add, number } = collector();
  const goods = "goods(price, qty)";
  const order = "price, qty, tier, coupon";
  const paid = `paid_goods(${order})`;
  for (const [tier, rate] of [[1, 3], [2, 5]]) number("member_rate", rate, (n) => `if (tier === ${tier}) return ${n};`, (n) => `tier is ${tier} -> ${n}\n`, `tier ${tier} rate ${rate}`);
  number("member_rate", 10, (n) => `return ${n};`, (n) => `else -> ${n}\n`, "tier 3 rate 10");
  number("member_rate", 0, (n) => `if (tier === 0) return ${n};`, (n) => `tier is 0 -> ${n}\n`, "tier 0 rate 0", false);
  // member_off
  number("member_off", 100, (n) => `/ ${n})`, (n) => `/ ${n}\n`);
  add("member_off", "round", "up", p("Math.floor", "Math.ceil"), p(`${goods} * member_rate(tier) / 100`, `up(${goods} * member_rate(tier) / 100)`));
  // coupon_off
  add("coupon_off", "compare", ">= 20000 -> >", p(">= 20000", "> 20000"), p(">= 20000", "> 20000"));
  number("coupon_off", 20000, (n) => `>= ${n}`, (n) => `>= ${n}`);
  number("coupon_off", 2000, (n) => `? ${n} :`, (n) => `min(${n}, left)`);
  number("coupon_off", 10, (n) => `amount / ${n})`, (n) => `amount / ${n},`, "tenth");
  number("coupon_off", 15000, (n) => `, ${n})`, (n) => `, ${n})`);
  number("coupon_off", 5000, (n) => `min(${n},`, (n) => `min(${n},`);
  add("coupon_off", "round", "tenth up", p("Math.floor(amount / 10)", "Math.ceil(amount / 10)"), p("amount / 10,", "up(amount / 10),"));
  add("coupon_off", "drop", "15000", p("Math.min(Math.floor(amount / 10), 15000)", "Math.floor(amount / 10)"), p("min(amount / 10, 15000)", "amount / 10"));
  add("coupon_off", "drop", "tenth", p("Math.min(Math.floor(amount / 10), 15000)", "15000"), p("min(min(amount / 10, 15000), left)", "15000"));
  add("coupon_off", "drop", "goods left", p("Math.min(5000, amount - member_off(price, qty, tier))", "5000"), p("min(5000, left)", "5000"));
  add("coupon_off", "drop", "5000", p("Math.min(5000, amount - member_off(price, qty, tier))", "amount - member_off(price, qty, tier)"), p("min(5000, left)", "left"));
  // paid_goods
  const two = `${goods} - member_off(price, qty, 2) - coupon_off(price, qty, 2, coupon)`;
  add("paid_goods", "const", "tier 2 -> 1", p("paid_goods(price, qty, 2, coupon)", "paid_goods(price, qty, 1, coupon)"), p(two, two.replaceAll("qty, 2", "qty, 1")));
  add("paid_goods", "drop", "tier 2 amount", p("Math.min(paid, paid_goods(price, qty, 2, coupon))", "paid"), p(`min(own, ${two})`, "own"));
  add("paid_goods", "drop", "own amount", p("Math.min(paid, paid_goods(price, qty, 2, coupon))", "paid_goods(price, qty, 2, coupon)"), p(`min(own, ${two})`, two));
  // shipping
  const base = (from, to) => ({ ...p(from, to), fn: "shipping_base" });
  add("shipping", "compare", ">= 50000 -> >", p(">= 50000", "> 50000"), base(">= 50000", "> 50000"));
  for (const n of [49999, 50001]) add("shipping", "const", `50000 -> ${n}`, p(">= 50000", `>= ${n}`), base(">= 50000", `>= ${n}`));
  for (const n of [2999, 3001]) add("shipping", "const", `3000 -> ${n}`, p(": 3000;", `: ${n};`), base("-> 3000", `-> ${n}`));
  number("shipping", 2500, (n) => `base + ${n}`, (n) => `base + ${n}`);
  // commission
  add("commission", "compare", ">= 1000000 -> >", p(">= 1000000", "> 1000000"), p(">= 1000000", "> 1000000"));
  number("commission", 1000000, (n) => `>= ${n}`, (n) => `>= ${n}`);
  number("commission", 12, (n) => `? ${n} :`, (n) => `* ${n} / 100`);
  number("commission", 10, (n) => `: ${n};`, (n) => `* ${n} / 100`);
  for (const n of [99, 101]) add("commission", "const", `100 -> ${n}`, p("/ 100)", `/ ${n})`), { ...p("/ 100\n", `/ ${n}\n`), all: true });
  add("commission", "round", "up", p("Math.floor", "Math.ceil"), [p(`${paid} * 12 / 100`, `up(${paid} * 12 / 100)`), p(`${paid} * 10 / 100`, `up(${paid} * 10 / 100)`)]);
  // points
  const earned = `${goods} * 2 / 100`;
  number("points", 2, (n) => `* ${n}) / 100`, (n) => `* ${n} / 100`);
  number("points", 100, (n) => `* 2) / ${n})`, (n) => `* 2 / ${n},`, "tier 3 100");
  number("points", 10000, (n) => `, ${n});`, (n) => `, ${n})`);
  number("points", 100, (n) => `coupon) / ${n})`, (n) => `coupon) / ${n},`);
  number("points", 5000, (n) => `, ${n});`, (n) => `, ${n})`);
  add("points", "round", "tier 3 up", p("Math.floor((goods", "Math.ceil((goods"), p(earned, `up(${earned})`));
  add("points", "round", "up", p("Math.floor(paid", "Math.ceil(paid"), p(`${paid} / 100`, `up(${paid} / 100)`));
  add("points", "drop", "10000", p("Math.min(Math.floor((goods(price, qty) * 2) / 100), 10000)", "Math.floor((goods(price, qty) * 2) / 100)"), p(`min(${earned}, 10000)`, earned));
  add("points", "drop", "tier 3 2%", p("Math.min(Math.floor((goods(price, qty) * 2) / 100), 10000)", "10000"), p(`min(${earned}, 10000)`, "10000"));
  add("points", "drop", "commission", p(`Math.min(earned, commission(${order}))`, "earned"), p(`min(min(${earned}, 10000), commission(${order}))`, `min(${earned}, 10000)`));
  add("points", "drop", "earned", p(`Math.min(earned, commission(${order}))`, `commission(${order})`), p(`min(min(${earned}, 10000), commission(${order}))`, `commission(${order})`));
  add("points", "drop", "5000", p(`Math.min(Math.floor(${paid} / 100), 5000)`, `Math.floor(${paid} / 100)`), p(`min(${paid} / 100, 5000)`, `${paid} / 100`));
  add("points", "drop", "1%", p(`Math.min(Math.floor(${paid} / 100), 5000)`, "5000"), p(`min(${paid} / 100, 5000)`, "5000"));
  // points_back and refund
  for (const fn of ["points_back", "refund"]) {
    for (const day of [7, 30]) {
      add(fn, "compare", `<= ${day} -> <`, p(`days <= ${day})`, `days < ${day})`), p(`days <= ${day} ->`, `days < ${day} ->`));
      number(fn, day, (n) => `days <= ${n})`, (n) => `days <= ${n} ->`);
    }
  }
  number("points_back", 2, (n) => `given / ${n})`, (n) => `coupon) / ${n}\n`, "half");
  add("points_back", "round", "half up", p("Math.floor", "Math.ceil"), p(`points(${order}) / 2`, `up(points(${order}) / 2)`));
  number("refund", 2, (n) => `qty) / ${n})`, (n) => `qty) / ${n},`, "half");
  add("refund", "round", "half up", p("Math.floor", "Math.ceil"), p(`${goods} / 2`, `up(${goods} / 2)`));
  add("refund", "drop", "paid", p("Math.min(Math.floor(goods(price, qty) / 2), paid)", "Math.floor(goods(price, qty) / 2)"), p(`min(${goods} / 2, ${paid})`, `${goods} / 2`));
  add("refund", "drop", "half", p("Math.min(Math.floor(goods(price, qty) / 2), paid)", "paid"), p(`min(${goods} / 2, ${paid})`, paid));
  // monthly
  number("monthly", 100, (n) => `(months * ${n})) * 100`, (n) => `(months * ${n})) * 100`, "divided by 100");
  number("monthly", 100, (n) => `(months * 100)) * ${n}`, (n) => `(months * 100)) * ${n}`, "times 100");
  number("monthly", 1, (n) => `months - ${n}`, (n) => `months - ${n}`, "months - 1");
  add("monthly", "round", "month down", p("Math.ceil", "Math.floor"), p("up(total / (months * 100))", "total / (months * 100)"));
  add("monthly", "round", "most up", p("Math.floor", "Math.ceil"), p("total / (months - 1)", "up(total / (months - 1))"));
  add("monthly", "drop", "most", p("Math.min(rounded, Math.floor(total / (months - 1)))", "rounded"), p("min(up(total / (months * 100)) * 100, total / (months - 1))", "up(total / (months * 100)) * 100"));
  add("monthly", "drop", "rounded", p("Math.min(rounded, Math.floor(total / (months - 1)))", "Math.floor(total / (months - 1))"), p("min(up(total / (months * 100)) * 100, total / (months - 1))", "total / (months - 1)"));
  number("first_month", 1, (n) => `months - ${n}`, (n) => `months - ${n}`, "months - 1");
  // late_fee
  const share = "total * min(days, 30) * 5 / 10000";
  const shareJs = "Math.floor((total * Math.min(days, 30) * 5) / 10000)";
  number("late_fee", 30, (n) => `(days, ${n})`, (n) => `(days, ${n})`);
  number("late_fee", 5, (n) => `* ${n}) / 10000`, (n) => `* ${n} / 10000`);
  number("late_fee", 10000, (n) => `/ ${n})`, (n) => `/ ${n},`);
  number("late_fee", 1000, (n) => `max(${n},`, (n) => `, ${n})`);
  number("late_fee", 10, (n) => `total / ${n})`, (n) => `total / ${n})`, "tenth");
  add("late_fee", "round", "share up", p(shareJs, shareJs.replace("floor", "ceil")), p(share, `up(${share})`));
  add("late_fee", "round", "tenth up", p("Math.floor(total / 10)", "Math.ceil(total / 10)"), p("total / 10)", "up(total / 10))"));
  add("late_fee", "drop", "30 days", p("Math.min(days, 30)", "days"), p("min(days, 30)", "days"));
  add("late_fee", "drop", "days", p("Math.min(days, 30)", "30"), p("min(days, 30)", "30"));
  add("late_fee", "drop", "least 1000", p(`Math.max(1000, ${shareJs})`, shareJs), p(`max(${share}, 1000)`, share));
  add("late_fee", "drop", "share", p(`Math.max(1000, ${shareJs})`, "1000"), p(`max(${share}, 1000)`, "1000"));
  add("late_fee", "drop", "tenth", p("Math.min(fee, Math.floor(total / 10))", "fee"), p(`min(max(${share}, 1000), total / 10)`, `max(${share}, 1000)`));
  add("late_fee", "drop", "own amount", p("Math.min(fee, Math.floor(total / 10))", "Math.floor(total / 10)"), p(`min(max(${share}, 1000), total / 10)`, "total / 10"));
  return list;
}

/** Replaces inside one function only, and only where the text is there exactly once. */
function swap(text, scope, { from, to, all }, where) {
  const [start, end] = scope;
  const body = text.slice(start, end);
  const count = body.split(from).length - 1;
  if (count < 1 || (count > 1 && !all)) throw new Error(`${where}: ${JSON.stringify(from)} is there ${count} times`);
  return text.slice(0, start) + body.replaceAll(from, () => to) + text.slice(end);
}
function scope(text, head, next, where) {
  const start = text.search(head);
  if (start < 0) throw new Error(`${where}: not found`);
  const line = text.indexOf("\n", start);
  const rest = text.slice(line).search(next);
  return [start, rest < 0 ? text.length : line + rest];
}

function build(name, list, js, ax, jsHead, jsNext) {
  return list.map((m, i) => {
    const id = `${name}-${String(i + 1).padStart(3, "0")}`;
    let j = js;
    let a = ax;
    for (const fn of m.fn.split("+")) for (const change of m.js) j = swap(j, scope(j, jsHead(fn), jsNext, `${id} js ${fn}`), change, `${id} js`);
    for (const change of m.ax) {
      const fn = change.fn ?? m.fn;
      a = swap(a, scope(a, new RegExp(`^${fn}\\(`, "m"), /^[a-z_]+\(/m, `${id} ax ${fn}`), change, `${id} ax`);
    }
    return { id, fn: m.fn, kind: m.kind, what: m.what, js: j, ax: a };
  });
}

// The .ax answer never lets a deduction go below 0. The JS answer doesn't need to say so, but without it a mistake in
// `insurance` makes `union_fee` negative in JS and 0 in .ax, which is not the same mistake. So the JS says it too.
const atLeastZero = (js) => ["f.tax(h, n, w))", "f.insurance(h, n, w))", "f.union_fee(h, n, w))"].reduce((text, end) => {
  const line = text.split("\n").find((l) => l.includes("return Math.min(") && l.includes("div(g, 2) - ") && l.endsWith(`${end};`));
  return text.replace(line, `${line.replace(/div\(g, 2\) - (.*)\);$/, "Math.max(div(g, 2) - $1, 0));")}`);
}, js);
const payJs = atLeastZero(read("round6/tasks/payroll/reference.js")).replace("const within", "const up = (a, b) => Math.ceil(a / b);\nconst within")
  + `\nexport const { base_pay, night_pay, gross, tax, insurance, union_fee, advance_off, deductions, net_pay, employer_cost } = at(3);\n`;
const payAx = read("round6/tasks/payroll/reference/3.ax");
const shopJs = read("round5/runs/js-named-1/4.js");
const shopAx = read("round5/reference.ax");

export const tasks = {
  payroll: {
    js: payJs, ax: payAx, module: "index.js",
    test: read("round6/tasks/payroll/start/js-tests/policy.test.js"),
    promises: read("round6/tasks/payroll/start/tenet/rules/promises.ax"),
    oracle: ["round6/tasks/payroll/oracle.py", "3"],
    // The only inputs of their kind: gross is 5000001. No payroll has a gross of 2000001 or 10000001.
    more: { tax: [[71, 70, 35461]] },
    mutants: build("payroll", payroll(), payJs, payAx, (fn) => new RegExp(`^    ${fn}[(:]`, "m"), /^    [a-z_]+[(:]/m),
  },
  shop: {
    js: shopJs, ax: shopAx, module: "shop.js",
    // Request 1 added coupon 3 and request 3 added tier 3, so the test has to try them too.
    test: read("round5/start/js/policy.test.js").replace("TIERS = 2", "TIERS = 3").replace("COUPONS = 2", "COUPONS = 3"),
    promises: read("round5/start/ax/promises.ax"),
    oracle: ["round5/oracle.py", "4"],
    more: { commission: [[90909, 11, 0, 0]] },
    mutants: build("shop", shop(), shopJs, shopAx, (fn) => new RegExp(`^export function ${fn}\\(`, "m"), /^export function/m),
  },
};
