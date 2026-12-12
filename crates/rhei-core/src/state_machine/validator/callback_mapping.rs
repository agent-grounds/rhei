// A transition's `on_leave` and `on_enter`, the top-level `callbacks:` mapping that
// resolves a logical name, and what validation refuses about either.
// §FS-rhei-transitions.4.7.1 §FS-rhei-transitions.4.8

/// The top-level `callbacks:` mapping: each logical callback name's implementation
/// per platform, kept as authored. Rhei runs the `cli` entries alone; the others
/// are read so a machine shared with another host loads, and shown, never run.
/// Another platform key is refused at load. §FS-rhei-transitions.4.8
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, expecting = "a mapping of platforms to callback entries")]
pub struct CallbackMappings {
    /// Logical name to the command a `cli:` callback carries after its prefix.
    #[serde(default, deserialize_with = "callback_entries", skip_serializing_if = "IndexMap::is_empty")]
    pub cli: IndexMap<String, String>,
    /// Logical name to a JavaScript implementation; not run by rhei.
    #[serde(default, deserialize_with = "callback_entries", skip_serializing_if = "IndexMap::is_empty")]
    pub nodejs: IndexMap<String, String>,
    /// Logical name to a Python implementation; not run by rhei.
    #[serde(default, deserialize_with = "callback_entries", skip_serializing_if = "IndexMap::is_empty")]
    pub python: IndexMap<String, String>,
    /// Logical name to a Java implementation; not run by rhei.
    #[serde(default, deserialize_with = "callback_entries", skip_serializing_if = "IndexMap::is_empty")]
    pub java: IndexMap<String, String>,
}

impl CallbackMappings {
    /// Each platform with its entries, in the order the spec lists them, and
    /// whether rhei runs it. §FS-rhei-transitions.4.8
    pub fn platforms(&self) -> [(&'static str, &IndexMap<String, String>, bool); 4] {
        [
            ("cli", &self.cli, true),
            ("nodejs", &self.nodejs, false),
            ("python", &self.python, false),
            ("java", &self.java, false),
        ]
    }
}

/// One platform's entries, each a string and nothing else: a plain `String` would
/// take a null as `""` and a number as its text. §FS-rhei-transitions.4.8
fn callback_entries<'de, D>(deserializer: D) -> Result<IndexMap<String, String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let entries = IndexMap::<String, StrictString>::deserialize(deserializer)?;
    Ok(entries.into_iter().map(|(name, StrictString(entry))| (name, entry)).collect())
}

/// The platform prefixes a callback value may carry; any other value is a logical
/// name. §FS-rhei-transitions.4.7
const CALLBACK_PREFIXES: [&str; 4] = ["cli:", "js:", "py:", "java:"];

/// The prefix `value` starts with, if any. §FS-rhei-transitions.4.7
fn callback_prefix(value: &str) -> Option<&'static str> {
    CALLBACK_PREFIXES.into_iter().find(|prefix| value.starts_with(prefix))
}

impl StateMachine {
    /// The callback rhei runs for `declared`: a logical name becomes the `cli:` value
    /// its `callbacks.cli` entry gives, and a prefixed value is itself, even where the
    /// mapping has an entry of the same text. Validation refused every logical name
    /// without an entry at load, so none reaches here unresolved.
    // §FS-rhei-transitions.4.7.1
    pub fn resolve_callback(&self, declared: &CallbackRef) -> CallbackRef {
        if callback_prefix(&declared.0).is_some() {
            return declared.clone();
        }
        match self.callbacks.as_ref().and_then(|mappings| mappings.cli.get(&declared.0)) {
            Some(command) => CallbackRef(format!("cli:{command}")),
            None => declared.clone(),
        }
    }

    /// Refuse, naming where, every callback rhei could not run and every `cli` entry
    /// that is not a command, so neither waits for the first transition to fail.
    // §FS-rhei-validate.4 §FS-rhei-transitions.4.7.1 §FS-rhei-transitions.4.8
    fn validate_callbacks(&self) -> Result<(), StateMachineLoadError> {
        let cli = self.callbacks.as_ref().map(|mappings| &mappings.cli);
        for (name, entry) in cli.into_iter().flatten() {
            check_cli_entry(name, entry)?;
        }
        for rule in &self.transitions {
            for (field, callback) in [("on_leave", &rule.on_leave), ("on_enter", &rule.on_enter)] {
                let Some(CallbackRef(value)) = callback else { continue };
                let place = format!("the edge '{} -> {}' has {field} '{value}'", rule.from.0, rule.to.0);
                match callback_prefix(value) {
                    Some("cli:") => {}
                    Some(prefix) => {
                        return Err(StateMachineLoadError::Invalid(format!(
                            "{place}, but rhei runs only 'cli:' callbacks and ships no host for \
                             '{prefix}'; write it as 'cli:<command>' (§FS-rhei-transitions.4.7.1)"
                        )));
                    }
                    None if cli.is_some_and(|cli| cli.contains_key(value)) => {}
                    None => {
                        return Err(StateMachineLoadError::Invalid(format!(
                            "{place}, a logical callback name that 'callbacks.cli' does not map; \
                             give it the command to run under 'callbacks.cli.{value}', or write \
                             the callback as 'cli:<command>' (§FS-rhei-transitions.4.7.1)"
                        )));
                    }
                }
            }
        }
        Ok(())
    }
}

/// One `callbacks.cli` entry, refused unless it is a command: empty, a prefixed
/// value, or another platform's one-word reference. §FS-rhei-transitions.4.8
fn check_cli_entry(name: &str, entry: &str) -> Result<(), StateMachineLoadError> {
    let (fault, fix) = if entry.trim().is_empty() {
        ("an empty command", "write the command it runs")
    } else if callback_prefix(entry).is_some() {
        ("a prefixed callback value", "drop the prefix, since the 'cli' section already names the platform")
    } else if is_reference_shape(entry) {
        ("a '<file>:<function>' reference", "write the shell command that runs it")
    } else {
        return Ok(());
    };
    Err(StateMachineLoadError::Invalid(format!(
        "'callbacks.cli.{name}' is '{entry}', {fault}, but a 'cli' entry is the command a 'cli:' \
         callback runs; {fix} (§FS-rhei-transitions.4.8)"
    )))
}

/// Whether `entry` is one word in the `<file>:<function>` or `<class>::<method>`
/// shape the other platforms use. What precedes the name is at least two
/// characters, so a Windows drive letter never reads as one. §FS-rhei-transitions.4.8
fn is_reference_shape(entry: &str) -> bool {
    let Some((head, name)) = entry.rsplit_once(':') else { return false };
    let head = head.strip_suffix(':').unwrap_or(head);
    let mut name_chars = name.chars();
    let identifier = name_chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && name_chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
    identifier
        && head.chars().count() >= 2
        && !head.contains(':')
        && !entry.contains(char::is_whitespace)
}
