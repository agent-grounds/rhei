    /// The proven line breaks and forbidden noncharacter, with Unicode names only
    /// where assigned. Their presence alone is never a refusal. §FS-rhei-templates.5.3
    fn yaml_placement_character(character: char) -> Option<&'static str> {
        match character {
            '\n' => Some("LINE FEED"),
            '\u{85}' => Some("NEXT LINE"),
            '\u{2028}' => Some("LINE SEPARATOR"),
            '\u{2029}' => Some("PARAGRAPH SEPARATOR"),
            '\u{fffe}' => Some(""),
            _ => None,
        }
    }

    /// Ask the same YAML reader used for authored values, accepting streams while
    /// checking syntax without imposing a state-machine schema. §FS-rhei-templates.5.3
    fn template_yaml_is_valid(text: &str) -> bool {
        serde_yaml::Deserializer::from_str(text)
            .all(|document| serde::de::IgnoredAny::deserialize(document).is_ok())
    }

    /// Refuse only a carried character whose actual block-scalar placement breaks
    /// YAML. A successful rendering exits immediately and keeps every byte. For an
    /// invalid one, neutralize only emitted input characters in memory, then restore
    /// candidates in output order to identify the character that makes a previously
    /// valid block-scalar placement invalid, rather than blaming the template.
    /// The neutral form is never written and never changes template control flow.
    /// §FS-rhei-templates.5.3 §FS-rhei-errors.4.1
    fn refuse_unsafe_yaml_placements(
        rendered: &str,
        placements: &[InputTextPlacement],
        origins: &BTreeMap<usize, InputTextOrigin>,
        path: &Path,
    ) -> MietteResult<()> {
        if !path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("yaml") || ext.eq_ignore_ascii_case("yml"))
        {
            return Ok(());
        }
        let candidates: Vec<_> = placements
            .iter()
            .flat_map(|placement| {
                rendered[placement.range.clone()].char_indices().filter_map(
                    move |(offset, character)| {
                        yaml_placement_character(character).map(|name| {
                            (placement.range.start + offset, character, name, placement)
                        })
                    },
                )
            })
            .collect();
        if candidates.is_empty() || template_yaml_is_valid(rendered) {
            return Ok(());
        }
        // Discover the intended bodies before carried breaks can terminate them.
        // Nonblank replacements preserve first-content indentation. §FS-rhei-templates.5.3
        let mut discovery = rendered.to_string();
        for &(offset, character, _, _) in &candidates {
            discovery.replace_range(
                offset..offset + character.len_utf8(),
                &"x".repeat(character.len_utf8()),
            );
        }
        let mut blocks = template_yaml_block_ranges(&discovery);
        blocks.extend(template_yaml_block_ranges(rendered));
        let candidates: Vec<_> = candidates.into_iter().filter(|(_, _, _, placement)| {
            // Do not neutralize another input that legitimately supplies YAML
            // structure outside a block scalar (including its line breaks).
            blocks.iter().any(|block| {
                block.start < placement.range.end && placement.range.start < block.end
            })
        }).collect();

        let mut neutral = rendered.to_string();
        for &(offset, character, _, _) in &candidates {
            // Equal byte widths keep all emission coordinates stable.
            neutral.replace_range(
                offset..offset + character.len_utf8(),
                &"x".repeat(character.len_utf8()),
            );
        }
        if !template_yaml_is_valid(&neutral) {
            // An independent template error still gets the existing diagnosis.
            return Ok(());
        }
        let mut proposed = neutral;
        for (offset, character, name, placement) in candidates {
            let blocks = template_yaml_block_ranges(&proposed);
            proposed.replace_range(offset..offset + character.len_utf8(), &character.to_string());
            if template_yaml_is_valid(&proposed) {
                continue;
            }
            if !blocks.iter().any(|block| block.contains(&offset)) {
                // This failure is outside the block-scalar contract.
                return Ok(());
            }
            let origin = &origins[&placement.origin];
            let item = origin.item.map(|index| format!(" item {index}")).unwrap_or_default();
            let character = format!(
                "U+{:04X}{}{}",
                character as u32,
                if name.is_empty() { "" } else { " " },
                name
            );
            let line = rendered[..offset]
                .chars()
                .filter(|character| matches!(character, '\n' | '\u{85}' | '\u{2028}' | '\u{2029}'))
                .count()
                + 1;
            return Err(miette!(
                help = format!(
                    "Correct input '{}'{} from {} for this YAML block scalar placement, \
                     then retry the same rhei instantiate command.",
                    origin.input, item, origin.source
                ),
                "input '{}'{} from {} contains {}, which makes its YAML block scalar \
                 placement in template '{}' invalid (rendered line {})",
                origin.input,
                item,
                origin.source,
                character,
                path.display(),
                line
            ));
        }
        Ok(())
    }
