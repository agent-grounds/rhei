    // Laying one rhei from a template: rendered, staged beside its destination
    // when it joins a project, validated in the terms it will run in, and
    // published once. Every caller that lays a rhei takes this one path — the
    // default `--output`, `--into <project>` with a plan template, and each
    // `includes:` entry of a project template — so they cannot drift apart.

    // §FS-rhei-templates.6.2 §FS-rhei-library.2.2 §FS-rhei-templates.6.4

    /// One rhei to lay: the template, the values it renders with, and where it
    /// goes.
    struct MemberLay<'a> {
        template_dir: &'a Path,
        /// The template as the caller named it, which is how a render
        /// diagnostic says to list its inputs. §FS-rhei-templates.5.3
        template_ref: &'a str,
        manifest: &'a TemplateManifest,
        layout: TemplateLayout,
        /// Effective sources survive placement into projects. §FS-rhei-templates.5.3
        values: &'a TemplateInputValues,
        output_dir: &'a Path,
        dry_run: bool,
        keep_on_error: bool,
        /// Whether the template is built into rhei, and the input files the
        /// lay read, for the `laid` fence. §FS-rhei-templates.6.1.5
        builtin: bool,
        input_files: &'a [PathBuf],
    }

    /// A rhei that was laid — or, under `--dry-run`, that would be — and what
    /// laying it did to the project it joined.
    struct LaidRhei {
        materialized: MaterializedTemplate,
        placement: ProjectPlacement,
        settings: Option<PreparedProjectSettings>,
        /// Computed after validation, emitted only when the whole instantiation
        /// succeeds, including a project's later members. §FS-rhei-library.7.2.3
        shared_inputs: Vec<String>,
        /// The instantiation summary's `Source:` line. §FS-rhei-templates.6.1.3
        source_line: String,
        /// The `--dry-run` render, kept until the summary has read it.
        _scratch: Option<tempfile::TempDir>,
    }

    /// Lay one rhei at `lay.output_dir`, which must not exist yet.
    ///
    /// A Directory Workspace that joins a project is rendered into a hidden
    /// sibling, validated as the project member it will be, and published by
    /// one no-replace rename; anything else is rendered in place. Nothing is
    /// published unless it validates. §FS-rhei-templates.6.1.2 §FS-rhei-templates.6.2
    fn lay_member_rhei(lay: &MemberLay<'_>) -> MietteResult<LaidRhei> {
        if !lay.dry_run {
            return lay_member_rhei_at(lay, None);
        }
        let scratch = tempfile::tempdir().map_err(|err| miette!(
            help = "--dry-run renders into a temp directory. Check that $TMPDIR exists and is writable.",
            "failed to create temporary output directory: {err}"
        ))?;
        // A `--dry-run` failure names the rhei asked for, as the real run's does,
        // never the scratch it was rendered in — by its path or by the id a
        // directory's name gives it. §FS-rhei-errors.4
        let name = lay.output_dir.file_name().unwrap_or(std::ffi::OsStr::new("instantiate-output"));
        let target = scratch.path().join(name);
        let respellings = copy_respellings(&target, lay.output_dir);
        let mut laid = lay_member_rhei_at(lay, Some(&target))
            .map_err(|report| respell_report(report, &respellings))?;
        laid._scratch = Some(scratch);
        Ok(laid)
    }

    /// [`lay_member_rhei`] rendering into `scratch` under `--dry-run`, with the
    /// destination's project validation and settings in both modes.
    /// §FS-rhei-templates.6.1.2 §FS-rhei-templates.6.2
    fn lay_member_rhei_at(lay: &MemberLay<'_>, scratch: Option<&Path>) -> MietteResult<LaidRhei> {
        let prospective_member = !lay.dry_run
            && lay.layout == TemplateLayout::Workspace
            && owning_project_of(lay.output_dir).is_some();
        let target_dir = if let Some(scratch) = scratch {
            scratch.to_path_buf()
        } else if prospective_member {
            hidden_staging_path(lay.output_dir)?
        } else {
            lay.output_dir.to_path_buf()
        };
        let discard = |target: &Path| {
            if !lay.dry_run {
                let _ = remove_path(target, false);
            }
        };

        // §FS-rhei-errors.4: a --dry-run target is scratch space the user never
        // chose and never sees, so failures there name template-relative paths.
        let mut materialized = materialize_template(
            lay.template_dir,
            lay.template_ref,
            lay.layout,
            &target_dir,
            lay.values,
            lay.dry_run,
        )
        .inspect_err(|_| discard(&target_dir))?;

        // From here a refusal located in what was rendered names the template file
        // it came from, and what the failing phase does with the rendering: until
        // validation `discard` keeps nothing, published or not. §FS-rhei-errors.4.1
        let discarded = if lay.dry_run || prospective_member {
            RenderingFate::Proposed
        } else {
            RenderingFate::Removed
        };
        let rendering = RenderingAttribution::new(
            &target_dir,
            lay.template_dir,
            lay.template_ref,
            lay.builtin,
            discarded,
        )
        .including(!lay.manifest.includes.is_empty());
        let before_validation = enter_rendering(rendering.clone());

        // A budget identity belongs to a run and never to a template, whether
        // the template is placed or laid standalone. §FS-rhei-library.5
        refuse_rendered_identity(&lay.manifest.name, &target_dir)
            .and_then(|()| {
                apply_includes(lay.template_dir, lay.manifest, lay.values, &target_dir, lay.layout)
            })
            .inspect_err(|_| discard(&target_dir))?;

        // One `laid` fence on the machine the lay wrote, after any inclusion
        // fences: recorded, never refused. §FS-rhei-library.7.1 §FS-rhei-templates.6.1.5
        let source = SourceIdentity::of(lay.template_dir, lay.builtin, lay.input_files);
        template_digest(lay.template_dir)
            .and_then(|digest| {
                let fence = laid_fence(lay.manifest, &digest, &source, lay.values);
                append_laid_fence(&target_dir.join("states.yaml"), &fence)
            })
            .inspect_err(|_| discard(&target_dir))?;
        drop(before_validation);

        // `fail` below keeps exactly when a real run passed --keep-on-error. §FS-rhei-errors.4.1
        let retained = lay.keep_on_error && !lay.dry_run;
        let fate = if retained { RenderingFate::Kept } else { discarded };
        let _rendering = enter_rendering(rendering.with_fate(fate));

        // Dry runs always discard scratch; real failures obey retention. §FS-rhei-templates.6.1.2
        let fail = |settings: Option<&PreparedProjectSettings>, err: Report| -> Report {
            if lay.dry_run {
                let _ = remove_path(&target_dir, false);
            } else if lay.keep_on_error && prospective_member {
                if let Err(published) =
                    publish_staged_member(&target_dir, lay.output_dir, settings, true)
                {
                    return published;
                }
            } else if !lay.keep_on_error {
                let _ = remove_path(&target_dir, false);
            }
            err
        };

        // Place relative to the owning project before validating. The
        // template's machine needs no reconciling: a member rhei's own
        // machine overrides the project default. §FS-rhei-templates.6.2
        let placement = plan_project_placement(lay.output_dir, &materialized.output_dir)
            .map_err(|err| fail(None, err))?;

        // Reconcile only the staged copy in either mode. §FS-rhei-templates.6.2
        let settings = match placement.project() {
            Some(project) => prepare_workspace_settings_for_project(&materialized.output_dir, project)
                .map_err(|err| fail(None, err))?,
            None => None,
        };

        // Kept, what was laid stays where it was asked for, and a help validates it
        // there; otherwise nothing stays to name. §FS-rhei-errors.1.2.1
        let kept = retained.then(|| lay.layout.entrypoint(lay.output_dir));
        let help_target = kept.as_deref().map(|laid| enter_help_target(HelpTarget::naming(laid)));
        // Both modes validate the intended member in its project, including siblings.
        // §FS-rhei-templates.6.1.2 §FS-rhei-library.7.5
        let validation = match placement.project() {
            Some(project) => validate_staged_project_member(
                project,
                lay.output_dir,
                &materialized.output_dir,
                settings.is_some(),
                lay.dry_run || !lay.keep_on_error,
            ),
            _ => run_validation_once(
                &materialized.entrypoint(),
                materialized.state_machine_path().as_deref(),
            ),
        };
        if let Err(err) = validation {
            return Err(fail(settings.as_ref(), err));
        }
        drop(help_target);

        // Every include has joined; diagnose this member's own machine once.
        // Inherited defaults are diagnosed by the project lay. §FS-rhei-library.7.2.3
        let shared_inputs = shared_input_warnings_in_file(&target_dir.join("states.yaml"))
            .map_err(|err| fail(settings.as_ref(), err))?;

        if prospective_member {
            // No-replace rename is the only publication point. §FS-rhei-templates.6.1.2
            publish_staged_member(&target_dir, lay.output_dir, settings.as_ref(), lay.keep_on_error)?;
            materialized.output_dir = lay.output_dir.to_path_buf();
        }
        let source_line = source.source_line();
        Ok(LaidRhei { materialized, placement, settings, shared_inputs, source_line, _scratch: None })
    }

    /// `rhei instantiate <plan-template> --into <project>`: the member the
    /// default `--output` inside the project lays, at `<project>/<template-name>`,
    /// through the same path and with the same refusals. §FS-rhei-library.2.2
    /// Preserve effective input sources for rendering refusals. §FS-rhei-templates.5.3
    #[allow(clippy::too_many_arguments)]
    fn lay_member_into_project(
        template_dir: &Path,
        template: &str,
        manifest: &TemplateManifest,
        layout: TemplateLayout,
        values: &TemplateInputValues,
        input_args: &[String],
        project: &Path,
        dry_run: bool,
        source: (bool, &[PathBuf]),
    ) -> MietteResult<()> {
        let output_dir = project.join(&manifest.name);
        // The same refusal as the default `--output`, dry run included. §FS-rhei-library.2.2
        refuse_existing_output(&output_dir, template, input_args, false)?;
        // The hoist rewrites the project's settings, so the write is serialized
        // on the project as every other `--into` is. §FS-rhei-library.2
        let _lock = if dry_run { None } else { Some(lock_new_create(project)?) };
        let laid = lay_member_rhei(&MemberLay {
            template_dir,
            template_ref: template,
            manifest,
            layout,
            values,
            output_dir: &output_dir,
            dry_run,
            keep_on_error: false,
            builtin: source.0,
            input_files: source.1,
        })?;
        report_laid_rhei(&laid, &output_dir, &manifest.name, dry_run)
    }
