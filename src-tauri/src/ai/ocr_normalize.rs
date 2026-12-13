//! Safe, deterministic syntactic normalization for OCR transcripts (v10.2).
//!
//! Invariants:
//! - NEVER modifies mathematical meaning, numbers, signs, exponents, fractions,
//!   inequality directions, `\cancel{...}`, or intentional author arithmetic mistakes.
//! - NEVER guesses or fills in illegible symbols or alters `Block::Illegible` /
//!   `uncertainties`.
//! - NEVER mutates the raw model transcript (`OcrDraft::render_latex()` always
//!   preserves the exact raw model output).
//! - Applies only deterministic LaTeX/KaTeX syntactic normalizations and records
//!   every rule that triggered so the user can inspect both raw and normalized views.

use super::ocr::{Block, Transcript};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedOcr {
    pub latex: String,
    pub applied_rules: Vec<String>,
}

/// Produces KaTeX-compatible LaTeX via strictly syntactic normalization while
/// leaving the caller's raw `Transcript` completely untouched.
pub fn normalize_transcript(transcript: &Transcript) -> NormalizedOcr {
    let mut notes = Vec::<String>::new();
    let mut normalized_blocks = Vec::<Block>::with_capacity(transcript.blocks.len());

    for block in &transcript.blocks {
        match block {
            Block::Text(text) => {
                let cleaned = text.replace("\r\n", "\n");
                let promoted = promote_tabular_in_text(&cleaned, &mut notes);
                normalized_blocks.extend(promoted);
            }
            Block::Math(math) => {
                let cleaned = math.replace("\r\n", "\n");
                let normalized = normalize_math_block(&cleaned, &mut notes);
                normalized_blocks.push(Block::Math(normalized));
            }
            Block::Illegible(note) => {
                normalized_blocks.push(Block::Illegible(note.clone()));
            }
        }
    }

    let normalized = Transcript {
        blocks: normalized_blocks,
        uncertainties: transcript.uncertainties.clone(),
    };
    let latex = super::ocr::render_transcript_latex(&normalized);
    NormalizedOcr {
        latex,
        applied_rules: notes,
    }
}

fn push_rule(notes: &mut Vec<String>, rule: &str) {
    if !notes.iter().any(|existing| existing == rule) {
        notes.push(rule.to_owned());
    }
}

fn normalize_math_block(raw: &str, notes: &mut Vec<String>) -> String {
    let mut s = raw.trim().to_owned();

    // 1. Strip redundant outer math delimiters on a `math` block.
    if let Some(inner) = strip_outer_math_delimiters(&s) {
        s = inner.trim().to_owned();
        push_rule(
            notes,
            "Usunięto nadmiarowe zewnętrzne znaczniki trybu matematycznego w bloku math.",
        );
    }

    // 2. Convert simple `\begin{tabular}` (or `\begin{table}...\begin{tabular}...`) to KaTeX `\begin{array}`.
    if let Some(converted) = try_convert_tabular_to_array(&s) {
        s = converted;
        push_rule(
            notes,
            "Przekonwertowano tabelę \\begin{tabular} na obsługiwane przez KaTeX środowisko \\begin{array}.",
        );
    }

    // 3. Replace `\mbox{...}` with KaTeX-supported `\text{...}`.
    let (after_mbox, mbox_changed) = replace_command_word(&s, "\\mbox", "\\text");
    if mbox_changed {
        s = after_mbox;
        push_rule(
            notes,
            "Zamieniono \\mbox{...} na obsługiwane przez KaTeX \\text{...}.",
        );
    }

    // 4. Strip stray nested unescaped `$` / `$$` inside math blocks (outside `\text{...}`).
    let (after_dollars, dollars_changed) = strip_nested_math_dollars(&s);
    if dollars_changed {
        s = after_dollars;
        push_rule(
            notes,
            "Usunięto zagnieżdżone znaczniki $ / $$ wewnątrz trybu matematycznego.",
        );
    }

    // 5. Normalize unambiguous Unicode math operators (outside `\text{...}`) to LaTeX commands.
    let (after_unicode, unicode_changed) = normalize_unicode_math_ops(&s);
    if unicode_changed {
        s = after_unicode;
        push_rule(
            notes,
            "Znormalizowano symbole matematyczne Unicode (np. −, ≤, ≥, ≠, ∞) do poleceń LaTeX.",
        );
    }

    // 6. Wrap bare Polish words (containing Polish diacritics) in math mode with `\text{...}`
    //    so KaTeX strict mode never rejects `unicodeTextInMathMode`.
    let (after_pl, pl_changed) = wrap_bare_polish_words_in_math(&s);
    if pl_changed {
        s = after_pl;
        push_rule(
            notes,
            "Otoczono polskie słowa w trybie matematycznym poleceniem \\text{...} dla zgodności z KaTeX.",
        );
    }

    s
}

/// Detects standalone `\begin{tabular}...\end{tabular}` (or `\begin{table}...\end{table}`
/// wrapping a single `tabular`) emitted inside a `text` block and promotes it into a
/// normalized KaTeX `\begin{array}` math block while keeping surrounding Polish prose intact.
fn promote_tabular_in_text(text: &str, notes: &mut Vec<String>) -> Vec<Block> {
    let mut out = Vec::new();
    let mut rest = text;

    while let Some((start, end, converted)) = find_convertible_tabular_span(rest) {
        let before = rest[..start].trim();
        if !before.is_empty() {
            out.push(Block::Text(before.to_owned()));
        }
        push_rule(
            notes,
            "Przekonwertowano tabelę \\begin{tabular} na obsługiwane przez KaTeX środowisko \\begin{array}.",
        );
        let math = normalize_math_block(&converted, notes);
        out.push(Block::Math(math));
        rest = &rest[end..];
    }

    let tail = rest.trim();
    if !tail.is_empty() || out.is_empty() {
        out.push(Block::Text(if out.is_empty() {
            text.to_owned()
        } else {
            tail.to_owned()
        }));
    }
    out
}

fn strip_outer_math_delimiters(input: &str) -> Option<&str> {
    let s = input.trim();
    for (open, close) in [("\\[", "\\]"), ("$$", "$$"), ("\\(", "\\)"), ("$", "$")] {
        if let Some(rest) = s.strip_prefix(open)
            && let Some(inner) = rest.strip_suffix(close)
            && !inner.trim().is_empty()
        {
            // Only strip if the matching closer doesn't appear earlier (e.g. `$a$ + $b$`).
            if open == "$" && (inner.starts_with('$') || contains_unescaped(inner, "$")) {
                continue;
            }
            if open == "$$" && contains_unescaped(inner, "$$") {
                continue;
            }
            if open == "\\[" && inner.contains("\\]") {
                continue;
            }
            if open == "\\(" && inner.contains("\\)") {
                continue;
            }
            return Some(inner);
        }
    }
    None
}

fn contains_unescaped(s: &str, needle: &str) -> bool {
    let bytes = s.as_bytes();
    let mut idx = 0;
    while let Some(rel) = s[idx..].find(needle) {
        let pos = idx + rel;
        if !is_escaped(bytes, pos) {
            return true;
        }
        idx = pos + needle.len();
    }
    false
}

fn is_escaped(bytes: &[u8], idx: usize) -> bool {
    let mut slashes = 0usize;
    let mut p = idx;
    while p > 0 && bytes[p - 1] == b'\\' {
        slashes += 1;
        p -= 1;
    }
    slashes % 2 == 1
}

/// Finds the first convertible `\begin{table}...\end{table}` or `\begin{tabular}...\end{tabular}`
/// span in `input` and returns `(start_byte, end_byte, array_latex)`.
fn find_convertible_tabular_span(input: &str) -> Option<(usize, usize, String)> {
    // Check `\begin{table}` first if it precedes `\begin{tabular}`.
    let table_pos = input.find("\\begin{table}");
    let tabular_pos = input.find("\\begin{tabular}");
    if let Some(tp) = table_pos
        && tabular_pos.is_none_or(|tab_p| tp < tab_p)
        && let Some(end_rel) = input[tp..].find("\\end{table}")
    {
        let end = tp + end_rel + "\\end{table}".len();
        if let Some(converted) = try_convert_tabular_to_array(&input[tp..end]) {
            return Some((tp, end, converted));
        }
    }
    if let Some(tab_p) = tabular_pos
        && let Some(end_rel) = input[tab_p..].find("\\end{tabular}")
    {
        let end = tab_p + end_rel + "\\end{tabular}".len();
        if let Some(converted) = try_convert_tabular_to_array(&input[tab_p..end]) {
            return Some((tab_p, end, converted));
        }
    }
    None
}

/// Converts a standalone `\begin{tabular}{spec}...\end{tabular}` (optionally wrapped in
/// `\begin{table}[...]` / `\centering`) into `\begin{array}{spec}...\end{array}` when
/// the column specification and contents are safely representable in KaTeX `array`.
fn try_convert_tabular_to_array(input: &str) -> Option<String> {
    let mut s = input.trim();
    // Unwrap optional `\begin{table}[htbp] ... \end{table}` when it contains only a single tabular.
    if let Some(rest) = s.strip_prefix("\\begin{table}") {
        let rest = rest.trim_start();
        let rest = if let Some(after_bracket) = rest.strip_prefix('[') {
            let close = after_bracket.find(']')?;
            after_bracket[close + 1..].trim_start()
        } else {
            rest
        };
        let rest = rest.strip_suffix("\\end{table}")?.trim();
        let rest = rest
            .strip_prefix("\\centering")
            .map(str::trim)
            .unwrap_or(rest);
        // Do not silently drop `\caption{...}` or extra non-tabular content.
        if rest.contains("\\caption") {
            return None;
        }
        s = rest;
    }

    let rest = s.strip_prefix("\\begin{tabular}")?;
    let body_with_spec = rest.strip_suffix("\\end{tabular}")?;
    let body_with_spec = body_with_spec.trim_start();
    // Extract `{colspec}`
    let after_brace = body_with_spec.strip_prefix('{')?;
    let spec_end = after_brace.find('}')?;
    let colspec = after_brace[..spec_end].trim();
    if colspec.is_empty()
        || !colspec
            .chars()
            .all(|c| matches!(c, 'l' | 'c' | 'r' | '|' | ' '))
    {
        return None;
    }
    let body = &after_brace[spec_end + 1..];
    // Refuse conversion if column/row spanning macros are used — leave untouched for validator.
    if body.contains("\\multicolumn")
        || body.contains("\\multirow")
        || body.contains("\\cline")
        || body.contains("\\diagbox")
        || body.contains("\\begin{tabular")
    {
        return None;
    }

    // Replace booktabs horizontal rules with KaTeX-supported `\hline`.
    let body = replace_command_word(body, "\\toprule", "\\hline").0;
    let body = replace_command_word(&body, "\\midrule", "\\hline").0;
    let body = replace_command_word(&body, "\\bottomrule", "\\hline").0;

    let converted_body = convert_tabular_body_cells(&body);
    Some(format!(
        "\\begin{{array}}{{{colspec}}}{converted_body}\\end{{array}}"
    ))
}

/// Converts text-mode `tabular` cells into math-mode `array` cells:
/// - Strips `$...$` and `$$...$$` cell wrappers without altering inner math.
/// - Wraps plain text runs (e.g. Polish headers like `Przedział`, `Znak`, `maleje`) in `\text{...}`.
fn convert_tabular_body_cells(body: &str) -> String {
    let rows = split_unescaped_rows(body);
    let mut out = String::with_capacity(body.len() + 64);

    for (row_idx, (row_content, row_sep)) in rows.into_iter().enumerate() {
        let cells = split_unescaped_cells(row_content);
        for (cell_idx, cell) in cells.into_iter().enumerate() {
            if cell_idx > 0 {
                out.push('&');
            }
            out.push_str(&convert_single_tabular_cell(cell));
        }
        out.push_str(row_sep);
        let _ = row_idx;
    }
    out
}

fn split_unescaped_rows(body: &str) -> Vec<(&str, &str)> {
    let mut rows = Vec::new();
    let bytes = body.as_bytes();
    let mut start = 0;
    let mut i = 0;
    let mut depth = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'{' && !is_escaped(bytes, i) {
            depth += 1;
        } else if bytes[i] == b'}' && !is_escaped(bytes, i) {
            depth = depth.saturating_sub(1);
        } else if depth == 0 && i + 1 < bytes.len() && bytes[i] == b'\\' && bytes[i + 1] == b'\\' {
            rows.push((&body[start..i], "\\\\"));
            i += 2;
            start = i;
            continue;
        }
        i += 1;
    }
    if start <= body.len() {
        rows.push((&body[start..], ""));
    }
    rows
}

fn split_unescaped_cells(row: &str) -> Vec<&str> {
    let mut cells = Vec::new();
    let bytes = row.as_bytes();
    let mut start = 0;
    let mut depth = 0usize;
    for i in 0..bytes.len() {
        if bytes[i] == b'{' && !is_escaped(bytes, i) {
            depth += 1;
        } else if bytes[i] == b'}' && !is_escaped(bytes, i) {
            depth = depth.saturating_sub(1);
        } else if depth == 0 && bytes[i] == b'&' && !is_escaped(bytes, i) {
            cells.push(&row[start..i]);
            start = i + 1;
        }
    }
    cells.push(&row[start..]);
    cells
}

fn convert_single_tabular_cell(cell: &str) -> String {
    // Preserve leading/trailing whitespace and leading/trailing `\hline` commands cleanly.
    let leading_ws_len = cell.len() - cell.trim_start().len();
    let trailing_ws_len = cell.len() - cell.trim_end().len();
    let leading_ws = &cell[..leading_ws_len];
    let mut core = cell.trim();
    if core.is_empty() {
        return cell.to_owned();
    }

    let mut prefix = String::from(leading_ws);
    while let Some(after) = core.strip_prefix("\\hline") {
        if after.starts_with(|c: char| c.is_ascii_alphabetic()) {
            break;
        }
        prefix.push_str("\\hline");
        let after_ws_len = after.len() - after.trim_start().len();
        prefix.push_str(&after[..after_ws_len]);
        core = after.trim_start();
    }
    let mut suffix = String::new();
    while let Some(before) = core.strip_suffix("\\hline") {
        let before_trimmed = before.trim_end();
        let gap = &before[before_trimmed.len()..];
        suffix = format!("{gap}\\hline{suffix}");
        core = before_trimmed;
    }
    if trailing_ws_len > 0 && leading_ws_len < cell.len() {
        suffix.push_str(&cell[cell.len() - trailing_ws_len..]);
    }

    if core.is_empty() {
        return format!("{prefix}{suffix}");
    }

    let converted_core = if contains_unescaped(core, "$") {
        convert_mixed_dollar_cell(core)
    } else if looks_like_plain_text_cell(core) {
        format!("\\text{{{core}}}")
    } else {
        core.to_owned()
    };

    format!("{prefix}{converted_core}{suffix}")
}

fn convert_mixed_dollar_cell(core: &str) -> String {
    let bytes = core.as_bytes();
    let mut out = String::with_capacity(core.len() + 16);
    let mut i = 0;
    let mut text_start = 0;

    while i < bytes.len() {
        if bytes[i] == b'$' && !is_escaped(bytes, i) {
            let delim_len = if i + 1 < bytes.len() && bytes[i + 1] == b'$' {
                2
            } else {
                1
            };
            let needle = if delim_len == 2 { "$$" } else { "$" };
            let math_start = i + delim_len;
            // Find matching closing delimiter.
            let mut search = math_start;
            let mut close_pos = None;
            while let Some(rel) = core[search..].find(needle) {
                let candidate = search + rel;
                if !is_escaped(bytes, candidate) {
                    close_pos = Some(candidate);
                    break;
                }
                search = candidate + delim_len;
            }
            if let Some(close) = close_pos {
                let before_text = &core[text_start..i];
                append_tabular_text_segment(&mut out, before_text);
                let math_inner = core[math_start..close].trim();
                out.push_str(math_inner);
                i = close + delim_len;
                text_start = i;
                continue;
            }
        }
        i += 1;
    }

    let tail = &core[text_start..];
    append_tabular_text_segment(&mut out, tail);
    out
}

fn append_tabular_text_segment(out: &mut String, segment: &str) {
    if segment.is_empty() {
        return;
    }
    if segment.trim().is_empty() {
        out.push(' ');
        return;
    }
    if segment.trim().starts_with("\\text{") {
        out.push_str(segment);
        return;
    }
    out.push_str("\\text{");
    out.push_str(segment);
    out.push('}');
}

fn looks_like_plain_text_cell(core: &str) -> bool {
    if core.contains('\\')
        || core.contains('^')
        || core.contains('_')
        || core.contains('{')
        || core.contains('}')
        || core.contains('=')
        || core.contains('<')
        || core.contains('>')
        || core.contains('+')
        || core.contains('*')
        || core.contains('/')
        || core.contains('≤')
        || core.contains('≥')
        || core.contains('≠')
        || core.contains('∈')
        || core.contains('∞')
    {
        return false;
    }
    // Single minus/plus or pure number/variable stays math mode.
    let alpha_count = core.chars().filter(|c| c.is_alphabetic()).count();
    let has_polish = core.chars().any(is_polish_diacritic);
    has_polish || alpha_count >= 2
}

fn replace_command_word(input: &str, from: &str, to: &str) -> (String, bool) {
    let mut out = String::with_capacity(input.len());
    let mut changed = false;
    let mut rest = input;
    while let Some(pos) = rest.find(from) {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + from.len()..];
        let is_word_end = after
            .chars()
            .next()
            .is_none_or(|c| !c.is_ascii_alphabetic());
        if is_word_end {
            out.push_str(to);
            changed = true;
        } else {
            out.push_str(from);
        }
        rest = after;
    }
    out.push_str(rest);
    (out, changed)
}

/// Identifies text-mode macro arguments (e.g. `\text{...}`, `\textbf{...}`, `\mathrm{...}`)
/// so math-only transformations do not touch text content inside them.
fn text_command_arg_end(input: &str, cmd_start: usize) -> Option<usize> {
    const TEXT_CMDS: &[&str] = &[
        "\\text{",
        "\\textbf{",
        "\\textit{",
        "\\textrm{",
        "\\textsf{",
        "\\texttt{",
        "\\mathrm{",
        "\\operatorname{",
    ];
    let slice = &input[cmd_start..];
    for prefix in TEXT_CMDS {
        if let Some(after_open) = slice.strip_prefix(prefix) {
            let mut depth = 1usize;
            let bytes = after_open.as_bytes();
            let mut i = 0;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'{' {
                    depth += 1;
                } else if bytes[i] == b'}' {
                    depth -= 1;
                    if depth == 0 {
                        return Some(cmd_start + prefix.len() + i + 1);
                    }
                }
                i += 1;
            }
            return None;
        }
    }
    None
}

fn strip_nested_math_dollars(input: &str) -> (String, bool) {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut changed = false;
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'\\' && !is_escaped(bytes, i) {
            if let Some(end) = text_command_arg_end(input, i) {
                out.push_str(&input[i..end]);
                i = end;
                continue;
            }
            if i + 1 < bytes.len() {
                // Preserve escaped `\$`, `\\`, etc.
                let next_len = input[i + 1..].chars().next().map_or(1, char::len_utf8);
                out.push_str(&input[i..i + 1 + next_len]);
                i += 1 + next_len;
                continue;
            }
        }
        if bytes[i] == b'$' {
            changed = true;
            if i + 1 < bytes.len() && bytes[i + 1] == b'$' {
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    (out, changed)
}

fn normalize_unicode_math_ops(input: &str) -> (String, bool) {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut changed = false;
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'\\'
            && !is_escaped(bytes, i)
            && let Some(end) = text_command_arg_end(input, i)
        {
            out.push_str(&input[i..end]);
            i = end;
            continue;
        }
        let ch = input[i..].chars().next().unwrap();
        let next_char = input[i + ch.len_utf8()..].chars().next();
        let replacement = match ch {
            '−' => Some("-"),
            '≤' => Some("\\le"),
            '≥' => Some("\\ge"),
            '≠' => Some("\\ne"),
            '∞' => Some("\\infty"),
            '→' => Some("\\to"),
            '±' => Some("\\pm"),
            '≈' => Some("\\approx"),
            '×' => Some("\\times"),
            '·' => Some("\\cdot"),
            '∈' => Some("\\in"),
            '∉' => Some("\\notin"),
            'ℝ' => Some("\\mathbb{R}"),
            _ => None,
        };
        if let Some(rep) = replacement {
            changed = true;
            out.push_str(rep);
            // Insert space if a control word is immediately followed by an ASCII letter.
            if rep.starts_with('\\')
                && !rep.ends_with('}')
                && next_char.is_some_and(|c| c.is_ascii_alphabetic())
            {
                out.push(' ');
            }
        } else {
            out.push(ch);
        }
        i += ch.len_utf8();
    }
    (out, changed)
}

fn is_polish_diacritic(c: char) -> bool {
    matches!(
        c,
        'ą' | 'ć'
            | 'ę'
            | 'ł'
            | 'ń'
            | 'ó'
            | 'ś'
            | 'ź'
            | 'ż'
            | 'Ą'
            | 'Ć'
            | 'Ę'
            | 'Ł'
            | 'Ń'
            | 'Ó'
            | 'Ś'
            | 'Ź'
            | 'Ż'
    )
}

/// Wraps bare Polish words (words containing Polish diacritics) found directly in math mode
/// outside `\text{...}` into `\text{...}` so KaTeX renders them cleanly without error.
fn wrap_bare_polish_words_in_math(input: &str) -> (String, bool) {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len() + 16);
    let mut changed = false;
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'\\' && !is_escaped(bytes, i) {
            if let Some(end) = text_command_arg_end(input, i) {
                out.push_str(&input[i..end]);
                i = end;
                continue;
            }
            // Skip LaTeX control sequences `\alpha`, `\frac`, etc.
            let mut end = i + 1;
            if end < bytes.len() && bytes[end].is_ascii_alphabetic() {
                while end < bytes.len() && bytes[end].is_ascii_alphabetic() {
                    end += 1;
                }
            } else if end < bytes.len() {
                end += input[end..].chars().next().map_or(1, char::len_utf8);
            }
            out.push_str(&input[i..end]);
            i = end;
            continue;
        }
        let ch = input[i..].chars().next().unwrap();
        if ch.is_alphabetic() {
            let word_start = i;
            let mut end = i + ch.len_utf8();
            while end < bytes.len() {
                let next = input[end..].chars().next().unwrap();
                if next.is_alphabetic() {
                    end += next.len_utf8();
                } else {
                    break;
                }
            }
            let word = &input[word_start..end];
            if word.chars().any(is_polish_diacritic) {
                changed = true;
                out.push_str("\\text{");
                out.push_str(word);
                out.push('}');
            } else {
                out.push_str(word);
            }
            i = end;
            continue;
        }
        out.push(ch);
        i += ch.len_utf8();
    }
    (out, changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::ocr::{PixelRect, Uncertainty};

    #[test]
    fn converts_tabular_with_nested_double_dollars_and_polish_headers_to_katex_array() {
        let raw = Transcript {
            blocks: vec![
                Block::Text("Tabela znaków pochodnej.".into()),
                Block::Math(
                    "\\begin{tabular}{|c|c|c|}\\hline Przedział & $x < -1$ & $$x \\ge 2$$ \\\\ \\hline Znak $f'(x)$ & $-$ & $+$ \\\\ \\hline \\end{tabular}"
                        .into(),
                ),
            ],
            uncertainties: vec![],
        };
        let norm = normalize_transcript(&raw);
        assert!(
            norm.latex.contains("\\begin{array}{|c|c|c|}"),
            "{}",
            norm.latex
        );
        assert!(norm.latex.contains("\\end{array}"), "{}", norm.latex);
        assert!(!norm.latex.contains("\\begin{tabular}"), "{}", norm.latex);
        assert!(!norm.latex.contains("$$"), "{}", norm.latex);
        assert!(norm.latex.contains("\\text{Przedział}"), "{}", norm.latex);
        assert!(norm.latex.contains("x < -1"), "{}", norm.latex);
        assert!(norm.latex.contains("x \\ge 2"), "{}", norm.latex);
        assert!(norm.latex.contains("\\text{Znak }f'(x)"), "{}", norm.latex);
        assert!(
            norm.applied_rules
                .iter()
                .any(|r| r.contains("\\begin{tabular}")),
            "{:?}",
            norm.applied_rules
        );
    }

    #[test]
    fn promotes_tabular_inside_text_block_and_preserves_surrounding_prose() {
        let raw = Transcript {
            blocks: vec![Block::Text(
                "Nagłówek.\n\\begin{tabular}{|c|c|}\\hline Warunek & Wynik \\\\ \\hline $x \\le 0$ & $$g(2) = 5$$ \\\\ \\hline \\end{tabular}\nPodsumowanie."
                    .into(),
            )],
            uncertainties: vec![],
        };
        let norm = normalize_transcript(&raw);
        assert!(norm.latex.contains("Nagłówek."), "{}", norm.latex);
        assert!(norm.latex.contains("Podsumowanie."), "{}", norm.latex);
        assert!(
            norm.latex.contains("\\[\n\\begin{array}{|c|c|}"),
            "{}",
            norm.latex
        );
        assert!(norm.latex.contains("g(2) = 5"), "{}", norm.latex);
        assert!(!norm.latex.contains("$$"), "{}", norm.latex);
    }

    #[test]
    fn replaces_mbox_unicode_ops_and_bare_polish_in_math_without_fixing_author_errors() {
        let raw = Transcript {
            blocks: vec![
                Block::Math(
                    "$$f(x) = \\begin{cases} −2x + 1, & \\mbox{dla } x < 0 \\\\ x^2 − 3, & \\text{równość } 0 ≤ x ≤ 2 \\\\ \\frac{1}{\\frac{1}{2}} = 3, & gęślą \\end{cases}$$"
                        .into(),
                ),
                Block::Illegible("zamazany znak".into()),
            ],
            uncertainties: vec![Uncertainty {
                label: "niepewny symbol".into(),
                block_index: Some(0),
                bounds: Some(PixelRect {
                    x: 10,
                    y: 20,
                    width: 30,
                    height: 40,
                }),
            }],
        };
        let norm = normalize_transcript(&raw);
        // Syntactic KaTeX fixes applied:
        assert!(!norm.latex.contains("\\mbox"), "{}", norm.latex);
        assert!(norm.latex.contains("\\text{dla }"), "{}", norm.latex);
        assert!(norm.latex.contains("\\le"), "{}", norm.latex);
        assert!(norm.latex.contains("\\text{gęślą}"), "{}", norm.latex);
        assert!(!norm.latex.contains("$$"), "{}", norm.latex);
        // Author error and illegible/uncertainty marks strictly preserved:
        assert!(
            norm.latex.contains("\\frac{1}{\\frac{1}{2}} = 3"),
            "{}",
            norm.latex
        );
        assert!(
            norm.latex.contains("% [nieczytelne: zamazany znak]"),
            "{}",
            norm.latex
        );
        assert!(
            norm.latex
                .contains("% [niepewność (blok 1, obszar 10,20 30x40): niepewny symbol]"),
            "{}",
            norm.latex
        );
        // Raw transcript remains untouched:
        assert!(raw.blocks[0].content().contains("\\mbox"));
        assert!(raw.blocks[0].content().contains("$$"));
    }

    #[test]
    fn leaves_multicolumn_tabular_untouched_for_validator_and_preserves_escaped_dollar() {
        let raw = Transcript {
            blocks: vec![
                Block::Math(
                    "\\begin{tabular}{|c|c|}\\multicolumn{2}{|c|}{A}\\\\\\end{tabular}".into(),
                ),
                Block::Math("k = \\$5 + $x$".into()),
            ],
            uncertainties: vec![],
        };
        let norm = normalize_transcript(&raw);
        assert!(norm.latex.contains("\\begin{tabular}"), "{}", norm.latex);
        assert!(norm.latex.contains("\\$5 + x"), "{}", norm.latex);
    }

    #[test]
    fn clean_katex_transcript_triggers_zero_normalization_rules() {
        let raw = Transcript {
            blocks: vec![
                Block::Text("Żółtym kolorem podkreślę granicę.".into()),
                Block::Math("\\lim_{n \\to \\infty} \\frac{2}{n} = 0".into()),
            ],
            uncertainties: vec![],
        };
        let norm = normalize_transcript(&raw);
        assert!(norm.applied_rules.is_empty(), "{:?}", norm.applied_rules);
        assert_eq!(norm.latex, crate::ai::ocr::render_transcript_latex(&raw));
    }

    /// Test-only helper for reproducible offline OCR quality benchmarks
    /// (`tools/ocr/eval_complex_ocr.py`): exports the exact production v10.2
    /// prompt and runs production `normalize_transcript` on a captured JSON file.
    #[test]
    #[ignore = "helper invoked explicitly by tools/ocr/eval_complex_ocr.py"]
    fn benchmark_prompt_and_normalize_hook() {
        if let Ok(prompt_out) = std::env::var("MATHNOTES_EVAL_EXPORT_PROMPT") {
            let prompt = format!(
                "{}\n{}",
                crate::ai::ocr::POLICY,
                crate::ai::http_stream::OCR_JSON_FORMAT_INSTRUCTION
            );
            std::fs::write(prompt_out, prompt).unwrap();
        }
        if let (Ok(in_path), Ok(out_path)) = (
            std::env::var("MATHNOTES_EVAL_NORMALIZE_IN"),
            std::env::var("MATHNOTES_EVAL_NORMALIZE_OUT"),
        ) {
            let raw = std::fs::read_to_string(in_path).unwrap();
            let mut doc: serde_json::Value = serde_json::from_str(&raw).unwrap();
            if let Some(results) = doc
                .get_mut("results")
                .and_then(serde_json::Value::as_array_mut)
            {
                for item in results {
                    let Some(raw_json) = item.get("rawJson").and_then(serde_json::Value::as_str)
                    else {
                        continue;
                    };
                    if let Ok(transcript) =
                        crate::ai::http_stream::parse_ocr_transcript_json(raw_json)
                    {
                        let raw_latex = crate::ai::ocr::render_transcript_latex(&transcript);
                        let norm = normalize_transcript(&transcript);
                        item["rawLatex"] = serde_json::json!(raw_latex);
                        item["normalizedLatex"] = serde_json::json!(norm.latex);
                        item["normalizationNotes"] = serde_json::json!(norm.applied_rules);
                    }
                }
            }
            std::fs::write(out_path, serde_json::to_string_pretty(&doc).unwrap() + "\n").unwrap();
        }
    }
}
