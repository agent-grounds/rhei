    /// Effective input text and its supplying source travel together through every
    /// materialization path. Dereferencing exposes only values to provenance digests.
    /// §FS-rhei-templates.5.3
    #[derive(Debug, Default)]
    struct TemplateInputValues {
        values: BTreeMap<String, serde_json::Value>,
        sources: BTreeMap<String, String>,
    }

    /// Existing consumers of resolved values do not include source labels in their
    /// serialized input records or digests. §FS-rhei-templates.5.3
    impl std::ops::Deref for TemplateInputValues {
        type Target = BTreeMap<String, serde_json::Value>;

        fn deref(&self) -> &Self::Target {
            &self.values
        }
    }

    /// The original input, including its one-based list position, survives aliases
    /// such as a loop variable. §FS-rhei-templates.5.3
    #[derive(Debug, Clone)]
    struct InputTextOrigin {
        input: String,
        item: Option<usize>,
        source: String,
    }

    /// One emitted string's byte range after the sentinel round trip, not its
    /// position in the unrendered template. §FS-rhei-templates.5.3
    #[derive(Clone)]
    struct InputTextPlacement {
        range: std::ops::Range<usize>,
        origin: usize,
    }

    /// Keep derived strings alive while indexing their per-operand byte ranges.
    /// Equal text never supplies identity. §FS-rhei-templates.5.3
    #[derive(Default)]
    struct TemplateTextTracking {
        origins: BTreeMap<usize, InputTextOrigin>,
        strings: BTreeMap<usize, (minijinja::Value, Vec<InputTextPlacement>)>,
    }

    /// Use native MiniJinja values throughout: conditions, indexing, iteration and
    /// filters retain their usual semantics. Arc-backed strings keep allocation
    /// identity through clones; derived strings carry operand ranges separately.
    /// No comparison of text can mistake another input for the one emitted.
    /// §FS-rhei-templates.5.3
    fn tracked_template_value(
        value: &serde_json::Value,
        origin: &InputTextOrigin,
        tracking: &mut TemplateTextTracking,
    ) -> minijinja::Value {
        use minijinja::Value;
        match value {
            serde_json::Value::String(text) => {
                let text: std::sync::Arc<str> = text.as_str().into();
                let key = text.as_ptr() as usize;
                let length = text.len();
                let value = Value::from(text);
                tracking.origins.insert(key, origin.clone());
                tracking.strings.insert(key, (value.clone(), vec![InputTextPlacement {
                    range: 0..length, origin: key,
                }]));
                value
            }
            serde_json::Value::Array(items) => items
                .iter()
                .enumerate()
                .map(|(index, item)| {
                    let mut origin = origin.clone();
                    origin.item.get_or_insert(index + 1);
                    tracked_template_value(item, &origin, tracking)
                })
                .collect(),
            serde_json::Value::Object(fields) => fields
                .iter()
                .map(|(key, value)| (key.clone(), tracked_template_value(value, origin, tracking)))
                .collect(),
            _ => Value::from_serialize(value),
        }
    }

    /// Mark only actual emissions, after all input overrides and control flow.
    /// Markers reuse the reserved escape, whose occurrences in input text are
    /// already escaped; they cannot collide with authored text or input bytes.
    /// §FS-rhei-templates.5.3 §FS-rhei-templates.5.4
    fn format_tracked_template_value(
        out: &mut minijinja::Output,
        state: &minijinja::State,
        value: &minijinja::Value,
        tracking: &TemplateTextTracking,
    ) -> Result<(), minijinja::Error> {
        let tracked = value
            .as_str()
            .and_then(|text| tracking.strings.get(&(text.as_ptr() as usize)));
        if let Some((_, placements)) = tracked {
            let text = value.as_str().expect("tracked strings are strings");
            let mut copied = 0;
            for placement in placements {
                out.write_str(&escape_value_sentinels(&text[copied..placement.range.start]))?;
                out.write_str(&format!("{VALUE_SENTINEL_ESCAPE}[{}]", placement.origin))?;
                out.write_str(&escape_value_sentinels(&text[placement.range.clone()]))?;
                out.write_str(&format!("{VALUE_SENTINEL_ESCAPE}]"))?;
                copied = placement.range.end;
            }
            out.write_str(&escape_value_sentinels(&text[copied..]))?;
        } else {
            format_escaped_value(out, state, value)?;
        }
        Ok(())
    }

    /// Restore the existing escapes and remove placement markers in the same pass,
    /// so ranges refer to the exact bytes that would be written. §FS-rhei-templates.5.3
    fn restore_tracked_openers(text: &str) -> (String, Vec<InputTextPlacement>) {
        let mut out = String::with_capacity(text.len());
        let mut placements = Vec::new();
        let mut starts = Vec::new();
        let mut chars = text.chars();
        while let Some(next) = chars.next() {
            match next {
                VALUE_SENTINEL_ESCAPE => match chars.next() {
                    Some('[') => {
                        let key: String = chars.by_ref().take_while(|next| *next != ']').collect();
                        let origin = key.parse().expect("formatter writes numeric origin keys");
                        starts.push((out.len(), origin));
                    }
                    Some(']') => {
                        let (start, origin) =
                            starts.pop().expect("formatter pairs placement markers");
                        placements.push(InputTextPlacement { range: start..out.len(), origin });
                    }
                    Some(carried) => out.push(carried),
                    None => {}
                },
                COMMENT_OPENER_SENTINEL => out.push_str("{#"),
                ESCAPED_INTERPOLATION_SENTINEL => out.push_str("{{"),
                other => out.push(other),
            }
        }
        (out, placements)
    }
