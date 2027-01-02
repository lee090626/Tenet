//! Every integration test of the command, as one test program. A program each
//! meant linking Z3 some 35 times, which took CI longer than most tests.
//!
//! To add a test file, put it in this folder and name it here.

mod support;

mod any_length;
mod application_boundary;
mod big_numbers;
mod compositional_proofs;
mod crate_boundaries;
mod diff;
mod error_pattern;
mod example_boundaries;
mod examples;
mod for_agents;
mod go_emit;
mod group_settle;
mod init_project;
mod input_limits;
mod js_emit;
mod lean_export;
mod list_calls;
mod module_imports;
mod new_project;
mod page_run;
mod path_containment;
mod policy_change;
mod product_differential;
mod project_identity;
mod promises;
mod prove;
mod py_emit;
mod readme_facts;
mod records;
mod recursion;
mod repeat;
mod result_analysis;
mod rust_emit;
mod settle_property;
mod simple_differential;
mod simple_page;
mod text_choice;
mod types;

#[test]
fn every_test_file_is_named_here() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let here = std::fs::read_to_string(dir.join("all.rs")).unwrap();
    for entry in std::fs::read_dir(dir).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        if let Some(name) = name.strip_suffix(".rs").filter(|name| *name != "all") {
            let line = format!("mod {name};");
            assert!(
                here.lines().any(|l| l == line),
                "tests/all.rs needs `{line}`"
            );
        }
    }
}
