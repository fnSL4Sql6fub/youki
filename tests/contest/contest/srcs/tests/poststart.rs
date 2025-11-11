
use std::fs;
use std::path::Path;

use anyhow::Result;
use oci_spec::runtime::{HookBuilder, HooksBuilder, ProcessBuilder, Spec, SpecBuilder};
use test_framework::{Test, TestGroup, TestResult};

use crate::utils::test_utils::check_container_created;
use crate::utils::{create_container as create, delete_container, generate_uuid, prepare_bundle, set_config};

const HOOK_FILE: &str = "poststart_hook_file";

fn get_spec(hook_file: &Path) -> Result<Spec> {
    let hook_file = fs::canonicalize(hook_file)?;
    let hook_file = hook_file.to_str().unwrap();

    let spec = SpecBuilder::default()
        .process(
            ProcessBuilder::default()
                .args(vec!["true".to_string()])
                .build()?,
        )
        .hooks(
            HooksBuilder::default()
                .poststart(vec![HookBuilder::default()
                    .path("/bin/sh")
                    .args(vec![
                        "sh".to_string(),
                        "-c".to_string(),
                        format!("touch {}", hook_file),
                    ])
                    .build()?])
                .build()?,
        )
        .build()?;
    Ok(spec)
}

fn create_container(spec: &Spec) -> Result<String> {
    let id = generate_uuid();
    let id_str = id.to_string();
    let bundle = prepare_bundle()?;
    set_config(&bundle, spec)?;
    create(&id_str, &bundle, &Default::default())?
        .wait()?;
    check_container_created(&id_str, &bundle)?;
    Ok(id_str)
}

fn get_test(test_name: &'static str) -> Test {
    Test::new(
        test_name,
        Box::new(move || {
            let hook_file = Path::new(HOOK_FILE);
            if hook_file.exists() {
                fs::remove_file(hook_file).unwrap();
            }

            let spec = get_spec(hook_file).unwrap();
            let id = create_container(&spec).unwrap();

            let bundle = prepare_bundle().unwrap();
            let result = crate::utils::test_utils::start_container(&id, &bundle);
            let result = result.and_then(|mut p| p.wait().map_err(Into::into));

            let passed = result.is_ok() && hook_file.exists();
            if hook_file.exists() {
                fs::remove_file(hook_file).unwrap();
            }

            delete_container(&id, &bundle).unwrap().wait().unwrap();
            if passed {
                TestResult::Passed
            } else {
                TestResult::Failed(result.err().unwrap())
            }
        }),
    )
}

pub fn get_poststart_tests() -> TestGroup {
    let mut tg = TestGroup::new("poststart");
    tg.add(vec![Box::new(get_test("poststart"))]);
    tg
}
