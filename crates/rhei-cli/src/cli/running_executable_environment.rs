/// The executable identity and command-lookup prefix shared by one run's
/// autonomous agents and program states. §FS-rhei-executable-environment
struct RunningExecutableEnvironment {
    executable: PathBuf,
    lookup_directory: PathBuf,
    isolated_directory: Option<PathBuf>,
}

impl RunningExecutableEnvironment {
    /// Resolve the executable once and prepare the isolated PATH entry before
    /// either kind of worker can spawn. §FS-rhei-executable-environment
    fn prepare(runtime_dir: &Path, run_id: &str) -> MietteResult<Arc<Self>> {
        let executable = std::env::current_exe().map_err(|err| {
            miette!(
                help = "run Rhei from an executable path the operating system can resolve",
                "cannot identify the running Rhei executable before worker spawn: {err}"
            )
        })?;
        if !executable.is_absolute() {
            return Err(miette!(
                help = "run Rhei from an absolute executable path",
                "the operating system reported a non-absolute running Rhei executable: {}",
                executable.display()
            ));
        }
        let executable_directory = executable.parent().ok_or_else(|| {
            miette!(
                help = "run Rhei from an executable with a parent directory",
                "the running Rhei executable has no directory: {}",
                executable.display()
            )
        })?;

        let isolated_directory = runtime_dir.join(format!("rhei-executable-{run_id}"));
        let isolated_entry = isolated_directory.join(rhei_lookup_entry_name());
        let isolated = std::fs::create_dir_all(&isolated_directory)
            .and_then(|()| create_rhei_lookup_entry(&executable, &isolated_entry));

        let (lookup_directory, isolated_directory) = match isolated {
            Ok(()) => (isolated_directory.clone(), Some(isolated_directory)),
            Err(err) => {
                let _ = std::fs::remove_dir_all(&isolated_directory);
                eprintln!(
                    "warning: could not create isolated Rhei command entry '{}' for the running \
                     executable '{}': {err}; falling back to executable directory '{}', so \
                     sibling executables in that directory now precede the inherited PATH",
                    isolated_entry.display(),
                    executable.display(),
                    executable_directory.display(),
                );
                (executable_directory.to_path_buf(), None)
            }
        };

        Ok(Arc::new(Self { executable, lookup_directory, isolated_directory }))
    }

    /// Apply after every authored overlay so neither `PATH` nor the exported
    /// identity can substitute another Rhei. §FS-rhei-executable-environment
    fn apply_to(&self, command: &mut std::process::Command) -> MietteResult<()> {
        let effective_path = command
            .get_envs()
            .find(|(name, _)| path_environment_name(name))
            .map(|(_, value)| value.map(std::ffi::OsStr::to_os_string))
            .unwrap_or_else(|| std::env::var_os("PATH"));

        let mut entries = vec![self.lookup_directory.clone()];
        if let Some(path) = effective_path {
            entries.extend(std::env::split_paths(&path));
        }
        let path = std::env::join_paths(entries).map_err(|err| {
            miette!(
                help = "remove path-list separators from individual PATH entries",
                "cannot prepend the running Rhei command directory to the worker PATH: {err}"
            )
        })?;

        command
            .env("PATH", path)
            .env("RHEI_EXECUTABLE_PATH", &self.executable);
        Ok(())
    }
}

impl Drop for RunningExecutableEnvironment {
    fn drop(&mut self) {
        if let Some(directory) = self.isolated_directory.take() {
            let _ = std::fs::remove_dir_all(directory);
        }
    }
}

#[cfg(windows)]
fn path_environment_name(name: &std::ffi::OsStr) -> bool {
    name.to_string_lossy().eq_ignore_ascii_case("PATH")
}

#[cfg(not(windows))]
fn path_environment_name(name: &std::ffi::OsStr) -> bool {
    name == "PATH"
}

fn rhei_lookup_entry_name() -> &'static str {
    if std::env::consts::EXE_SUFFIX.is_empty() { "rhei" } else { "rhei.exe" }
}

#[cfg(unix)]
fn create_rhei_lookup_entry(executable: &Path, entry: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(executable, entry)
}

#[cfg(not(unix))]
fn create_rhei_lookup_entry(executable: &Path, entry: &Path) -> std::io::Result<()> {
    std::fs::hard_link(executable, entry)
}
