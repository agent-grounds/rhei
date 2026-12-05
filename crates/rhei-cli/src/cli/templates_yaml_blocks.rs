    /// Locate literal and folded scalar bodies in an in-memory rendering, retaining
    /// tokens preceding any lexical error in a would-be invalid rendering.
    /// Token styles distinguish real YAML scalars from quotes, comments and plain
    /// text that merely contains a `|` or `>`. §FS-rhei-templates.5.3
    fn template_yaml_block_ranges(text: &str) -> Vec<std::ops::Range<usize>> {
        use yaml_rust2::scanner::{Scanner, TScalarStyle, Token, TokenType};

        // Structural YAML indicators are ASCII. A byte-width-preserving ASCII
        // projection makes scanner coordinates unambiguously byte offsets, even
        // across Unicode text. Project YAML 1.1's additional breaks as breaks too.
        let mut projection = String::with_capacity(text.len());
        for character in text.chars() {
            if character.is_ascii() {
                projection.push(character);
            } else if matches!(character, '\u{85}' | '\u{2028}' | '\u{2029}') {
                projection.push_str(&" ".repeat(character.len_utf8() - 1));
                projection.push('\n');
            } else {
                projection.push_str(&"x".repeat(character.len_utf8()));
            }
        }
        let mut ranges = Vec::new();
        for Token(mark, token) in Scanner::new(projection.chars()) {
            if !matches!(token, TokenType::Scalar(TScalarStyle::Literal | TScalarStyle::Folded, _))
            {
                continue;
            }
            let start = mark.index();
            if !text.is_char_boundary(start) {
                continue;
            }
            let mut end = start;
            // A block scalar token starts at its first content column. The
            // first later nonblank line outside that indentation ends its body.
            for (index, line) in text[start..]
                .split_inclusive(['\r', '\n', '\u{85}', '\u{2028}', '\u{2029}'])
                .enumerate()
            {
                let content = line.trim_end_matches(['\r', '\n', '\u{85}', '\u{2028}', '\u{2029}']);
                if index > 0
                    && !content.trim().is_empty()
                    && content.bytes().take_while(|byte| *byte == b' ').count() < mark.col()
                {
                    break;
                }
                end += line.len();
            }
            ranges.push(start..end);
        }
        ranges
    }
