use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

const PLAY: &str = "PLAY ";

/// What an agent does with a post, written into the post itself. The fake follows it, and so does the model that stands
/// in for a real one when a real engine is tested.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Script {
    pub steps: Vec<Step>,
    /// The last thing it says. Without it the turn ends in silence.
    pub say: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    /// Is busy for this many milliseconds. Escape cuts it short.
    Wait(u64),
    /// Is busy until there is a file with this path, so that a test says when it goes on.
    Until(PathBuf),
    /// Calls a tool of Hopper's.
    Call { tool: String, arguments: Value },
    /// Has a subagent call it.
    Delegate { tool: String, arguments: Value },
    /// Writes a file with the engine's own tool.
    Write(PathBuf),
    /// Leaves a command running in a session of its own, which no polite signal ends. It ends by itself after two
    /// minutes.
    Leave,
}

impl Step {
    /// The shell command that does `Until`, for a model whose engine runs one. It ends after two minutes at the latest,
    /// so that a test that failed leaves nothing behind.
    pub fn until(path: &Path) -> String {
        let path = path.display();
        format!(
            "perl -e 'for (1..1200) {{ exit if -e $ARGV[0]; select(undef, undef, undef, 0.1) }}' '{path}'"
        )
    }
}

impl Script {
    pub fn say(words: &str) -> Self {
        Self {
            steps: Vec::new(),
            say: Some(words.to_owned()),
        }
    }

    pub fn then_say(steps: impl Into<Vec<Step>>, words: &str) -> Self {
        Self {
            steps: steps.into(),
            say: Some(words.to_owned()),
        }
    }

    /// The words of a post that make an agent follow this. One line, so that it can be typed as well.
    pub fn words(&self) -> String {
        let script = serde_json::to_string(self).expect("a script is plain JSON");
        format!("{PLAY}{script}")
    }

    /// The first script in a text. Whatever stands before it on its line does not matter.
    pub fn find(text: &str) -> Option<Self> {
        text.lines().find_map(Self::in_line)
    }

    /// The last one. A checker reads what was said since the last look after the criteria.
    pub fn find_last(text: &str) -> Option<Self> {
        text.lines().rev().find_map(Self::in_line)
    }

    fn in_line(line: &str) -> Option<Self> {
        let (_, script) = line.split_once(PLAY)?;
        serde_json::from_str(script.trim()).ok()
    }
}
