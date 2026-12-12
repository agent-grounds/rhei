//! `rhei instantiate` lays a linked template file as what it names
//! (`agent-grounds/rhei#861`).
//!
//! Before the fix a linked file came out at the link's own mode, `777`, and a
//! linked directory failed the whole instantiation as `Is a directory`. The
//! regular files beside them are the control: they always kept their modes.

// §FS-rhei-templates.6.1.6 §FS-rhei-templates.6.1.2

use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};

use super::templates_tests::run_raw;
use super::*;

const MANIFEST: &str = "name: demo\nversion: 1.0.0\ndescription: demo\ninputs:\n  \
                        - {name: ticket, description: the ticket, required: true}\n";
const PLAN: &str = "# Rhei: {{ ticket }}\n\n## Tasks\n\n### Task t1: Do {{ ticket }}\n\
                    **State:** pending\n\nRun scripts/claim.sh.\n";

/// A scratch directory holding `shared/`, which templates link into, and the
/// template `tpl/demo` with its manifest and plan.
struct Fixture {
    _dir: TestDir,
    root: PathBuf,
}

impl Fixture {
    fn new(prefix: &str) -> Self {
        let dir = unique_temp_dir(prefix);
        let root = dir.to_path_buf();
        fs::create_dir_all(root.join("shared")).expect("create shared");
        fs::create_dir_all(root.join("tpl/demo/scripts")).expect("create the template");
        write_fixture_file(&root.join("tpl/demo"), "template.yaml", MANIFEST);
        write_fixture_file(&root.join("tpl/demo"), "plan.rhei.md", PLAN);
        Fixture { _dir: dir, root }
    }

    fn template(&self) -> PathBuf {
        self.root.join("tpl/demo")
    }

    /// Write `contents` at `path` under the root with `mode`.
    fn file(&self, path: &str, contents: &[u8], mode: u32) {
        let path = self.root.join(path);
        fs::create_dir_all(path.parent().expect("parent")).expect("create the parent");
        fs::write(&path, contents).expect("write the file");
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).expect("set the mode");
    }

    /// Make `link` in the template a symbolic link to `names`, as written.
    fn link(&self, link: &str, names: &str) {
        symlink(names, self.template().join(link)).expect("make the link");
    }

    fn instantiate(&self) -> CliRun {
        let template = self.template();
        let args = ["instantiate", template.to_str().unwrap(), "--set", "ticket=demo-1"];
        let args: Vec<&str> = args.into_iter().chain(["--output", "out"]).collect();
        run_raw(&args, &self.root)
    }

    fn laid(&self, path: &str) -> PathBuf {
        self.root.join("out").join(path)
    }
}

fn mode_of(path: &Path) -> u32 {
    fs::metadata(path).expect("laid metadata").permissions().mode() & 0o7777
}

/// A laid entry is a copy, never the link itself, and has the mode it should.
fn assert_laid(path: &Path, mode: u32) {
    let kind = fs::symlink_metadata(path).expect("the entry is laid").file_type();
    assert!(!kind.is_symlink(), "{} must be laid as a copy, not a link", path.display());
    assert_eq!(mode_of(path), mode, "{} must be laid at {mode:o}", path.display());
}

/// A linked file takes the mode of the file it names on both branches: a text
/// file rendered, and a binary file (it holds a NUL byte) copied.
#[test]
fn issue_861_a_linked_file_is_laid_with_the_mode_of_the_file_it_names() {
    let fixture = Fixture::new("instantiate-linked-file");
    fixture.file("tpl/demo/scripts/own.sh", b"#!/bin/sh\necho own\n", 0o755);
    fixture.file("tpl/demo/own.md", b"own notes\n", 0o644);
    fixture.file("shared/claim.sh", b"#!/bin/sh\necho claimed\n", 0o755);
    fixture.file("shared/notes.md", b"shared notes\n", 0o644);
    fixture.file("shared/blob.bin", b"bin\0ary\n", 0o640);
    fixture.link("scripts/claim.sh", "../../../shared/claim.sh");
    fixture.link("notes.md", "../../shared/notes.md");
    fixture.link("blob.bin", "../../shared/blob.bin");

    let run = fixture.instantiate();
    assert_success(&run);

    assert_laid(&fixture.laid("scripts/own.sh"), 0o755);
    assert_laid(&fixture.laid("own.md"), 0o644);
    assert_laid(&fixture.laid("scripts/claim.sh"), 0o755);
    assert_laid(&fixture.laid("notes.md"), 0o644);
    assert_laid(&fixture.laid("blob.bin"), 0o640);
    let claim = fs::read_to_string(fixture.laid("scripts/claim.sh")).expect("read the script");
    assert_eq!(claim, "#!/bin/sh\necho claimed\n");
    assert_eq!(fs::read(fixture.laid("blob.bin")).expect("read the blob"), b"bin\0ary\n");
}

/// A linked directory is laid as a directory, at the mode of the directory it
/// names, with its entries laid like the template's own.
#[test]
fn issue_861_a_linked_directory_is_laid_as_a_directory() {
    let fixture = Fixture::new("instantiate-linked-dir");
    fixture.file("shared/lib/a.txt", b"a\n", 0o640);
    fixture.file("shared/lib/bin/run.sh", b"#!/bin/sh\n", 0o755);
    let lib = fixture.root.join("shared/lib");
    fs::set_permissions(&lib, fs::Permissions::from_mode(0o750)).expect("set the mode");
    fixture.link("lib", "../../shared/lib");

    let run = fixture.instantiate();
    assert_success(&run);

    assert_laid(&fixture.laid("lib"), 0o750);
    assert!(fixture.laid("lib").is_dir(), "the linked directory is laid as a directory");
    assert_laid(&fixture.laid("lib/a.txt"), 0o640);
    assert_laid(&fixture.laid("lib/bin/run.sh"), 0o755);
    assert_eq!(fs::read_to_string(fixture.laid("lib/a.txt")).expect("read a.txt"), "a\n");
}

/// A linked directory that leads back into the walk would be laid without end,
/// so it is refused, naming the link and where it leads.
#[test]
fn issue_861_a_link_back_into_the_template_is_refused_naming_it() {
    for names in ["..", ".", "../demo"] {
        let fixture = Fixture::new("instantiate-linked-cycle");
        fixture.link("lib", names);

        let run = fixture.instantiate();

        assert_eq!(run.status.code(), Some(1), "a link back in must refuse:\n{}", run.stderr);
        assert!(
            run.stderr.contains("tpl/demo/lib' links to") && run.stderr.contains("never end"),
            "the refusal names the link `lib -> {names}`:\n{}",
            run.stderr
        );
        assert!(!run.stderr.contains("Is a directory"), "not a file error:\n{}", run.stderr);
        assert!(!fixture.laid("").exists(), "a refused instantiation lays nothing");
    }
}

/// A link that names nothing is refused as the link it is, naming its target,
/// not as a file missing from the template.
#[test]
fn issue_861_a_link_that_names_nothing_is_refused_naming_it() {
    let fixture = Fixture::new("instantiate-linked-dangling");
    fixture.link("ghost.md", "../../shared/missing.md");

    let run = fixture.instantiate();

    assert_eq!(run.status.code(), Some(1), "a dangling link must refuse:\n{}", run.stderr);
    assert!(
        run.stderr.contains("tpl/demo/ghost.md' is a symbolic link to '../../shared/missing.md'"),
        "the refusal names the link and its target:\n{}",
        run.stderr
    );
}
