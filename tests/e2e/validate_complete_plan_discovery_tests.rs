//! Explicit complete plans do not depend on unrelated workspace task discovery.
//! §FS-rhei-validate.1.2.1

use super::*;

struct DeniedDirectory {
    path: PathBuf,
    original: fs::Permissions,
}

impl DeniedDirectory {
    fn new(path: &Path) -> Option<Self> {
        #[cfg(unix)]
        {
            use std::io::ErrorKind;
            use std::os::unix::fs::PermissionsExt;

            let guard = Self {
                path: path.to_path_buf(),
                original: fs::metadata(path).expect("directory permissions").permissions(),
            };
            fs::set_permissions(path, fs::Permissions::from_mode(0o000))
                .expect("deny directory access");
            match fs::read_dir(path) {
                Err(error) if error.kind() == ErrorKind::PermissionDenied => Some(guard),
                Ok(_) => {
                    eprintln!(
                        "SKIP denied-access regression: this user/filesystem can still read \
                         mode-000 directories; complete-plan coverage was not exercised"
                    );
                    None
                }
                Err(error) => panic!("expected PermissionDenied for {}: {error}", path.display()),
            }
        }
        #[cfg(not(unix))]
        {
            let _ = path;
            eprintln!(
                "SKIP denied-access regression: Unix directory permissions unavailable; \
                 complete-plan coverage was not exercised"
            );
            None
        }
    }
}

impl Drop for DeniedDirectory {
    fn drop(&mut self) {
        if let Err(error) = fs::set_permissions(&self.path, self.original.clone()) {
            eprintln!("failed to restore permissions for {}: {error}", self.path.display());
        }
    }
}

fn validate(root: &Path, workspace: &Path, target: &Path) -> CliRun {
    let output = rhei_command(root.join("home"))
        .current_dir(workspace)
        .arg("validate")
        .arg(target)
        .output()
        .expect("validate executes");
    let result = CliRun::from(&output);
    println!(
        "$ rhei validate {}\n{}{}[exit {:?}]",
        target.display(),
        result.stdout,
        result.stderr,
        result.status.code()
    );
    result
}

/// Both discovered and hidden complete plans retain their explicit-plan role
/// across equivalent path spellings, while workspace discovery stays strict.
/// §FS-rhei-validate.1.2.1
#[test]
fn validate_complete_plan_ignores_unreadable_task_sibling() {
    for project_member in [false, true] {
        let root = unique_temp_dir("rhei-782-complete-plan-discovery");
        let workspace = root.join("workspace");
        let private = workspace.join("tasks/private");
        fs::create_dir_all(&private).unwrap();
        fs::create_dir_all(workspace.join("tasks/.hidden")).unwrap();
        fs::write(workspace.join("index.rhei.md"), "# Rhei: Workspace\n").unwrap();
        if project_member {
            fs::write(root.join("index.panta.md"), "# Panta: Project\n").unwrap();
        }
        let text = concat!(
            "\u{feff}# Rhei: Direct plan\n\n---\nmetadata:\n  note: |\n",
            "    ```\n    not a fence\n---\n\n## Tasks\n\n",
            "### Task a: Work\n\n**State:** pending\n"
        );
        let paths = ["tasks/plan.rhei.md", "tasks/.hidden/hidden.rhei.md"];
        for path in paths {
            fs::write(workspace.join(path), text).unwrap();
        }
        fs::write(
            workspace.join("tasks/member.md"),
            "### Task member: Member\n\n**State:** pending\n",
        )
        .unwrap();
        let targets: Vec<PathBuf> = paths
            .iter()
            .flat_map(|path| {
                [PathBuf::from(path), PathBuf::from(format!("./{path}")), workspace.join(path)]
            })
            .collect();

        // Establish that every spelling addresses a valid complete plan before
        // changing only the unrelated directory's permissions.
        for target in &targets {
            let result = validate(&root, &workspace, target);
            assert_success(&result);
            assert!(result.stdout.contains("Validation succeeded"));
        }
        let Some(denied) = DeniedDirectory::new(&private) else {
            return;
        };
        for target in &targets {
            let result = validate(&root, &workspace, target);
            assert_success(&result);
            assert!(result.stdout.contains("Validation succeeded"));
        }
        // A real workspace load and a task-file membership probe must still
        // report discovery failures instead of suppressing them.
        for target in ["index.rhei.md", "tasks/member.md"] {
            let result = validate(&root, &workspace, Path::new(target));
            assert_eq!(result.status.code(), Some(1), "{}", result.stderr);
            assert!(result.stderr.contains("failed to read"), "{}", result.stderr);
            assert!(result.stderr.contains("private"), "{}", result.stderr);
            assert!(result.stderr.contains("Permission denied"), "{}", result.stderr);
        }
        for path in paths {
            assert_eq!(fs::read(workspace.join(path)).unwrap(), text.as_bytes(), "{path}");
        }
        drop(denied);
        fs::read_dir(&private).expect("directory access is restored");
        println!(
            "exercised denied-access regression: project_member={project_member}, \
             2 complete plans, 3 spellings each; bytes unchanged and permissions restored"
        );
    }
}
