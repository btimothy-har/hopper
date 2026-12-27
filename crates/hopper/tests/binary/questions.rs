//! Two engines in one server, each answering a question.

use hopper_engine::{Engine, EngineError, Models, Once};
use hopper_rig::Apart;
use serde_json::json;
use std::time::Duration;

/// Both keep their question in a folder below the same one, for as long as it takes to answer.
#[test]
fn two_engines_answer_at_the_same_time() {
    let folder = std::env::temp_dir().join(format!("hopper-questions-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let program = folder.join("engine");
    // Written by another process: Linux runs no file that is open for writing, and a program that another test starts
    // at that moment would hold it open.
    let script = r#"printf '#!/bin/sh\nsleep 0.5\nexit 9\n' >"$0" && chmod 755 "$0""#;
    let written = Apart::new(&[&folder], &folder.join("hopper"), &[])
        .command("/bin/sh")
        .args(["-c", script])
        .arg(&program)
        .output();
    assert!(written.expect("a shell").status.success());
    let program = program.display().to_string();
    let env = vec![("PATH".to_owned(), "/usr/bin:/bin".to_owned())];
    let first = hopper_omp::Recipe::new(program.clone(), env.clone());
    let second = hopper_claude_code::Recipe::new(program, env);
    let ask = |engine: &dyn Engine| {
        let once = Once {
            prompt: "Does it work?".to_owned(),
            schema: json!({"type": "object"}),
            cwd: None,
            limit: Duration::from_secs(20),
            models: Models::default(),
        };
        match engine.run_once(&once).answer {
            Err(EngineError::Failed(why)) => why,
            other => panic!("the program fails, and this says {other:?}"),
        }
    };
    let said = std::thread::scope(|scope| {
        let first = scope.spawn(|| ask(&first));
        let second = scope.spawn(|| ask(&second));
        [first, second].map(|asked| asked.join().expect("an answer"))
    });
    std::fs::remove_dir_all(&folder).expect("the folder");
    for why in said {
        assert!(why.ends_with("exit code 9"), "{why}");
    }
}
