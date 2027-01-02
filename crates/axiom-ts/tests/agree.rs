//! What the proof takes TypeScript to compute is what Node computes. The proof
//! trusts the translation, so this is where a mistake in it shows.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use axiom_ts::{Code, Ran, Value, Verdict};

const INPUTS: usize = 10_000;

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

/// The code without its types, as the Node on a test machine may not read them.
fn javascript(source: &str) -> String {
    [": number", ": boolean", ": void"]
        .iter()
        .fold(source.to_string(), |text, ty| text.replace(ty, ""))
        .replace(".ts\"", ".mjs\"")
        .replace(".js\"", ".mjs\"")
}

fn inputs() -> Vec<Vec<i64>> {
    let mut state = 0x2545_F491_4F6C_DD1D_u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let edges = [
        -101, -20, -1, 0, 1, 2, 3, 10, 11, 50, 51, 90, 91, 100, 400, 401,
    ];
    (0..INPUTS)
        .map(|_| {
            (0..2)
                .map(|_| match next() % 3 {
                    0 => edges[(next() % edges.len() as u64) as usize],
                    1 => (next() % 120) as i64,
                    _ => (next() % 1001) as i64 - 500,
                })
                .collect()
        })
        .collect()
}

#[test]
fn the_proof_and_node_agree() {
    let names: Vec<String> = (1..=22).map(|n| format!("f{n:02}")).collect();
    let inputs = inputs();
    let scratch = std::env::temp_dir().join(format!("axiom-ts-agree-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    for file in ["functions", "more", "half"] {
        let source = std::fs::read_to_string(folder().join(format!("{file}.ts"))).unwrap();
        std::fs::write(scratch.join(format!("{file}.mjs")), javascript(&source)).unwrap();
    }
    std::fs::write(
        scratch.join("run.mjs"),
        format!(
            "import * as all from './functions.mjs';\nconst inputs = {inputs:?};\nconst lines = [];\n\
             for (const name of {names:?}) for (const input of inputs) {{\n\
             let out; try {{ out = Number(all[name](...input)) + 0; }} catch {{ out = 'throws'; }}\n\
             lines.push(out); }}\nconsole.log(lines.join('\\n'));\n"
        ),
    )
    .unwrap();
    let out = Command::new("node")
        .arg(scratch.join("run.mjs"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let node = String::from_utf8(out.stdout).unwrap();
    let mut node = node.lines();

    let mut code = Code::new(|path| Ok(std::fs::read_to_string(path).ok()));
    let path = folder().join("functions.ts");
    let mut wrong = String::new();
    for name in &names {
        let proof = code.read_as(&path, name, &inputs).unwrap();
        for (input, proof) in inputs.iter().zip(proof) {
            let real = node.next().unwrap();
            let proof = proof.map_or("throws".to_string(), |value| value.to_string());
            let values: Vec<Value> = input.iter().map(|n| Value::Number(*n as f64)).collect();
            let ran = match code.run(&path, name, &values).unwrap() {
                Ran::Throws => "throws".to_string(),
                Ran::Answer(Value::Boolean(value)) => i64::from(value).to_string(),
                Ran::Answer(value) => value.to_string(),
            };
            if proof != real || ran != real {
                let _ = writeln!(
                    wrong,
                    "{name}{input:?}: node {real}, proof {proof}, run {ran}"
                );
            }
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    assert!(wrong.is_empty(), "{}", &wrong[..wrong.len().min(3000)]);
}

struct Random(u64);

impl Random {
    fn below(&mut self, end: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % end
    }

    fn one<'a>(&mut self, all: &[&'a str]) -> &'a str {
        all[self.below(all.len() as u64) as usize]
    }

    fn number(&mut self, depth: u32) -> String {
        if depth == 0 || self.below(5) == 0 {
            return self
                .one(&[
                    "a",
                    "b",
                    "0",
                    "1",
                    "3",
                    "7",
                    "100",
                    "94906266",
                    "4503599627370496",
                ])
                .into();
        }
        let (x, y) = (self.number(depth - 1), self.number(depth - 1));
        match self.below(9) {
            0 | 1 => format!("({x} + {y})"),
            2 | 3 => format!("({x} - {y})"),
            4 => format!("({x} * {y})"),
            5 => format!("Math.floor(Math.max({x}, 0) / Math.max({y}, 1))"),
            6 => format!("Math.min({x}, {y})"),
            7 => format!("({x} % Math.max({y}, 2))"),
            _ => format!("({} ? {x} : {y})", self.condition(depth - 1)),
        }
    }

    fn condition(&mut self, depth: u32) -> String {
        let order = self.one(&["<", "<=", ">", ">=", "===", "!=="]);
        let (x, y) = (self.number(depth), self.number(depth));
        match self.below(4) {
            0 if depth > 0 => format!("({} && {x} {order} {y})", self.condition(depth - 1)),
            1 if depth > 0 => format!("({} || {x} {order} {y})", self.condition(depth - 1)),
            _ => format!("{x} {order} {y}"),
        }
    }

    fn guard(&mut self) -> String {
        let limit = self.one(&["0", "-5", "40", "300", "94906265", "9007199254740990"]);
        match self.below(4) {
            0 => format!("if ({}) throw new Error();", self.condition(1)),
            1 => format!("if (a > {limit}) {{ if (b < 3) throw new Error(); }}"),
            _ => {
                let input = self.one(&["a", "b", "a + 1", "b - 2"]);
                let low = self.one(&["0", "-5", "-9007199254740990"]);
                format!("if ({input} < {low} || {input} > {limit}) throw new Error();")
            }
        }
    }
}

/// Random policies about random functions: one that is proven is never false
/// when the code is run, also for the largest numbers.
#[test]
fn nothing_proven_is_ever_false() {
    const POLICIES: u64 = 200;
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let mut source = String::new();
    for n in 0..POLICIES {
        let guards: String = (0..random.below(4))
            .map(|_| random.guard() + "\n")
            .collect();
        let (early, answer) = (random.condition(1), random.number(2));
        let other = random.number(1);
        let _ = writeln!(
            source,
            "function f{n}(a: number, b: number): number {{\n{guards}if ({early}) return {other};\nreturn {answer};\n}}"
        );
        let call = random.one(&["f(a, b)", "f(a + 1, b)", "f(b, a)", "(a > b ? f(a, b) : b)"]);
        let order = random.one(&["<=", ">=", "!==", "<"]);
        let claim = format!("{call} {order} {}", random.number(1)).replace("f(", &format!("f{n}("));
        let skip = random.condition(0);
        let _ = writeln!(
            source,
            "export function p{n}(a: number, b: number): boolean {{\nif ({skip}) return true;\nreturn {claim};\n}}"
        );
    }
    let path = Path::new("random.ts");
    let text = source.clone();
    let mut code = Code::new(move |_| Ok(Some(text.clone())));
    let policies = code.policies(path).unwrap();
    let reports = code.prove(&policies, 30).unwrap();

    let most = axiom_ts::LIMIT;
    let edges = [
        -most,
        -most + 1,
        -94_906_266,
        -6,
        -5,
        -1,
        0,
        1,
        2,
        3,
        7,
        40,
        41,
        100,
        299,
        300,
        301,
        94_906_265,
        94_906_266,
        1 << 52,
        most - 1,
        most,
    ];
    let mut proven = 0;
    for report in &reports {
        if report.verdict != Verdict::Holds {
            continue;
        }
        proven += 1;
        for n in 0..3000 {
            let mut input = || match random.below(3) {
                0 => random.below(400) as i64 - 50,
                _ => edges[random.below(edges.len() as u64) as usize],
            };
            let input = [input(), input()];
            let values = input.map(|n| Value::Number(n as f64));
            let ran = code.run(path, &report.policy.name, &values).unwrap();
            assert_ne!(
                ran,
                Ran::Answer(Value::Boolean(false)),
                "try {n}: {} {input:?}\n{source}",
                report.policy.name
            );
        }
    }
    eprintln!("{proven} of {POLICIES} proven");
    assert!(proven >= 10, "too few are proven to say much: {proven}");
}
