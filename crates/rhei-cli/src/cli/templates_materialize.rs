    // Writing the output tree: the walk that copies a template directory
    // into a workspace, and what counts as text on the way through.
    // §FS-rhei-templates.6.1.2

    /// Where a materialization writes, and how a destination inside it may be
    /// named in an error. A `--dry-run` temp directory is removed before the
    /// user could look at it, so its paths must not appear. §FS-rhei-errors.4
    struct MaterializeTarget<'a> {
        root: &'a Path,
        /// True when `root` is scratch space the user neither chose nor keeps.
        scratch: bool,
        /// The template as the user named it, so a render diagnostic can say
        /// how to list the inputs it declares. §FS-rhei-templates.5.3
        template_ref: &'a str,
    }

    impl MaterializeTarget<'_> {
        /// A diagnostic for a filesystem failure at `dest`.
        fn io_report(&self, dest: &Path, action: &str, err: std::io::Error) -> Report {
            if !self.scratch {
                return file_io_report(dest, action, err);
            }
            // Name the file by its place in the template, which the user can
            // open, rather than by a temp path that no longer exists. The root
            // itself has no such place, so it is named for what it is.
            let relative = dest.strip_prefix(self.root).unwrap_or(dest);
            let named = if relative.as_os_str().is_empty() {
                "the scratch output directory".to_string()
            } else {
                format!("'{}'", relative.display())
            };
            miette!(
                help = "--dry-run renders into a temp directory. Check that $TMPDIR exists, \
                        is writable, and has free space.",
                "{action} {named} while rendering the template: {err}"
            )
        }
    }

    /// Carry effective sources into the common renderer. §FS-rhei-templates.5.3
    fn materialize_template(
        template_dir: &Path,
        template_ref: &str,
        layout: TemplateLayout,
        output_dir: &Path,
        values: &TemplateInputValues,
        scratch: bool,
    ) -> MietteResult<MaterializedTemplate> {
        let target = MaterializeTarget { root: output_dir, scratch, template_ref };
        fs::create_dir_all(output_dir)
            .map_err(|err| target.io_report(output_dir, "failed to create output directory", err))?;
        let root_permissions = fs::metadata(template_dir)
            .map_err(|err| file_io_report(template_dir, "failed to read template metadata", err))?
            .permissions();
        fs::set_permissions(output_dir, root_permissions).map_err(|err| {
            target.io_report(output_dir, "failed to preserve output directory permissions", err)
        })?;

        // The walk starts inside the template; no link may lead back in. §FS-rhei-templates.6.1.6
        let root = rhei_core::platform::canonical_path(template_dir).map_err(|err| {
            file_io_report(template_dir, "failed to resolve template directory", err)
        })?;
        let mut walking = vec![root];
        let (src, dest) = (template_dir, output_dir);
        materialize_template_dir(src, dest, template_dir, values, &target, &mut walking)?;

        Ok(MaterializedTemplate { layout, output_dir: output_dir.to_path_buf() })
    }

    /// Refuse unsafe input placements before their file is written. §FS-rhei-templates.5.3
    ///
    /// `walking` holds the resolved directories the walk is inside, the
    /// template's own first, so a linked directory that leads back into one of
    /// them is refused rather than laid without end. §FS-rhei-templates.6.1.6
    fn materialize_template_dir(
        src_dir: &Path,
        dest_dir: &Path,
        template_root: &Path,
        values: &TemplateInputValues,
        target: &MaterializeTarget<'_>,
        walking: &mut Vec<PathBuf>,
    ) -> MietteResult<()> {
        let mut entries = fs::read_dir(src_dir)
            .map_err(|err| file_io_report(src_dir, "failed to read template directory", err))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|err| miette!(
                help = "check that the template directory is readable.",
                "failed to read dir entry in '{}': {err}", src_dir.display()
            ))?;
        entries.sort_by_key(|entry| entry.file_name());

        for entry in entries {
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if name_str.starts_with('.') {
                continue;
            }

            let src_path = entry.path();
            if src_path == template_root.join("template.yaml") {
                continue;
            }

            // §FS-rhei-templates.6.1.2: root settings become project settings
            // in rhei's project-local home; non-root `settings.json` stays put.
            // Rhei writes the current home only. §FS-rhei-templates.1.1
            let at_template_root = src_dir == template_root;
            let dest_path = if at_template_root && name_str == TEMPLATE_SETTINGS_FILE {
                // The rule a refusal maps the rendering back by. §FS-rhei-errors.4.1
                let settings_path = rendered_template_settings(dest_dir);
                let settings_dir = settings_path.parent().unwrap_or(dest_dir).to_path_buf();
                fs::create_dir_all(&settings_dir).map_err(|err| {
                    target.io_report(
                        &settings_dir,
                        "failed to create the .agent-grounds/rhei directory",
                        err,
                    )
                })?;
                settings_path
            } else {
                dest_dir.join(&name)
            };
            // A link is laid as what it names, with its permissions. §FS-rhei-templates.6.1.6
            let metadata = linked_template_metadata(&src_path)?;

            if metadata.is_dir() {
                let resolved = refuse_link_into_walk(&src_path, walking)?;
                fs::create_dir_all(&dest_path).map_err(|err| {
                    target.io_report(&dest_path, "failed to create output directory", err)
                })?;
                fs::set_permissions(&dest_path, metadata.permissions()).map_err(|err| {
                    target.io_report(&dest_path, "failed to preserve directory permissions", err)
                })?;
                walking.push(resolved);
                let (src, dest) = (&src_path, &dest_path);
                materialize_template_dir(src, dest, template_root, values, target, walking)?;
                walking.pop();
                continue;
            }

            if is_text_template_file(&src_path)? {
                let raw = fs::read_to_string(&src_path).map_err(|err| {
                    file_io_report(&src_path, "failed to read template text file", err)
                })?;
                let placement_path = Path::new(target.template_ref)
                    .join(src_path.strip_prefix(template_root).unwrap_or(&src_path));
                let rendered = render_template_with_inputs(
                    &raw, values, &src_path, target.template_ref, &placement_path,
                )?;
                // Template-shipped settings.json must parse as JSON after
                // instantiation-variable substitution. Catching this here
                // surfaces malformed bundles before `rhei validate` runs.
                if at_template_root && name_str == "settings.json" {
                    serde_json::from_str::<serde_json::Value>(&rendered).map_err(|err| {
                        miette!(
                            help = "the template's settings.json is malformed once inputs are substituted. Fix the template file, then re-run.",
                            "template settings.json is not valid JSON after instantiation: {err}"
                        )
                    })?;
                }
                fs::write(&dest_path, rendered).map_err(|err| {
                    target.io_report(&dest_path, "failed to write output file", err)
                })?;
            } else {
                fs::copy(&src_path, &dest_path)
                    .map_err(|err| target.io_report(&dest_path, "failed to copy into", err))?;
            }

            fs::set_permissions(&dest_path, metadata.permissions()).map_err(|err| {
                target.io_report(&dest_path, "failed to preserve file permissions", err)
            })?;
        }

        Ok(())
    }

    /// The metadata of what a template entry names, following a link. A link
    /// that names nothing is refused as the link it is. §FS-rhei-templates.6.1.6
    fn linked_template_metadata(path: &Path) -> MietteResult<fs::Metadata> {
        fs::metadata(path).map_err(|err| match fs::read_link(path) {
            Ok(names) => miette!(
                help = "point the link at a file that exists, or remove it from the template.",
                "template entry '{}' is a symbolic link to '{}', which cannot be read: {err}",
                path.display(),
                names.display()
            ),
            Err(_) => file_io_report(path, "failed to read template metadata", err),
        })
    }

    /// The resolved directory `dir` names, refused when it is one the walk is
    /// already inside or one above such a directory. §FS-rhei-templates.6.1.6
    fn refuse_link_into_walk(dir: &Path, walking: &[PathBuf]) -> MietteResult<PathBuf> {
        let resolved = rhei_core::platform::canonical_path(dir)
            .map_err(|err| file_io_report(dir, "failed to resolve template directory", err))?;
        if walking.iter().any(|inside| inside.starts_with(&resolved)) {
            return Err(miette!(
                help = "point the link at a directory outside the template, or copy what it \
                        should hold into the template.",
                "template directory '{}' links to '{}', which holds the directory being laid, \
                 so laying it would never end",
                dir.display(),
                resolved.display()
            ));
        }
        Ok(resolved)
    }

    fn is_text_template_file(path: &Path) -> MietteResult<bool> {
        let bytes = fs::read(path)
            .map_err(|err| file_io_report(path, "failed to read template file", err))?;
        Ok(!bytes[..bytes.len().min(8192)].contains(&0))
    }
