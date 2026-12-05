// Precise-edit retries use the parsed invocation and the same target context as
// other help, including discovery and detached console paths.
// §FS-rhei-errors.1.2 §FS-rhei-errors.1.2.1

impl HelpTarget {
    /// Retain supplied arguments in their order, discover only a command's own
    /// omitted target, and restore launcher flags stripped from a detached child.
    /// §FS-rhei-errors.1.2.1
    fn retry_command(&self) -> Option<String> {
        if let Some(retry) = &self.retry {
            return Some(retry.clone());
        }
        if self.invoked.levels.is_empty() {
            return None;
        }
        let root = cli_command();
        let mut command = &root;
        let mut words = vec!["rhei".to_owned()];
        for argument in &self.invoked.before {
            words.extend(self.retry_argument(argument, None));
        }
        for level in &self.invoked.levels {
            command = command.find_subcommand(&level.name)?;
            words.push(level.name.clone());
            let slot = self.takes_target.then(|| command.get_arguments().find(|arg| {
                matches!(arg.get_id().as_str(), "input" | "plan" | "project" | "dir")
            })).flatten();
            let given = slot.and_then(|slot| level.given.iter().find(|arg| arg.id == slot.get_id().as_str()));
            if self.detached && level.name == "run" {
                for flag in LAUNCHER_ONLY_FLAGS {
                    let supplied = level.given.iter().any(|arg| arg.long.as_deref() == flag.strip_prefix("--"));
                    if !supplied && headless_launcher_flag_was_supplied(flag) {
                        words.push(flag.to_owned());
                    }
                }
            }
            // A terminator protects option-like operands after all options. §FS-rhei-errors.2
            let terminated = level.given.iter().any(|arg| arg.positional.as_ref().is_some_and(|value| value.starts_with('-')));
            let mut separator = false;
            let arguments = level.given.iter().filter(|arg| !terminated || arg.positional.is_none())
                .chain(level.given.iter().filter(|arg| terminated && arg.positional.is_some()));
            for argument in arguments {
                if terminated && argument.positional.is_some() && !separator {
                    words.push("--".to_owned());
                    separator = true;
                }
                let target = slot.filter(|slot| slot.get_id().as_str() == argument.id);
                words.extend(self.retry_argument(argument, target));
            }
            if let Some(slot) = slot.filter(|_| given.is_none()) {
                if let Some(target) = self.target(None) {
                    if let Some(long) = slot.get_long() {
                        words.push(format!("--{long}"));
                    }
                    words.push(self.spelled(&target));
                }
            }
        }
        Some(words.join(" "))
    }

    /// Values stay shell words; only plan and machine slots change spelling in
    /// detached guidance. Ticket shorthand retains its selector when a discovered
    /// plan makes the retry explicit. §FS-rhei-errors.1.2.1
    fn retry_argument(&self, argument: &GivenArgument, target: Option<&clap::Arg>) -> Vec<String> {
        if target.is_some() && self.typed.is_none() && self.ticket.is_some()
            && argument.positional.is_some() {
            if let Some(plan) = self.target(None) {
                return vec![self.spelled(&plan), "--task".into(), argument.words[0].clone()];
            }
        }
        if self.detached && (target.is_some() || argument.id == "state_machine") {
            if let Some(value) = &argument.value {
                let value = self.spelled(Path::new(value));
                return match &argument.long {
                    Some(long) if argument.words.len() == 1 => vec![format!("--{long}={value}")],
                    Some(long) => vec![format!("--{long}"), value],
                    None => vec![value],
                };
            }
        }
        argument.words.clone()
    }
}
