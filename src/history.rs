//! The command history as the panel shows it: lines too long for the
//! window are wrapped onto more rows instead of being cut off.

use crate::commands::{LogKind, LogLine};

/// One row of text in the panel.
#[derive(Debug, PartialEq)]
pub struct Row {
    pub kind: LogKind,
    pub text: String,
}

/// Splits `text` into rows of at most `cols` characters, breaking at spaces
/// where it can (at a gap of several spaces for choice) and inside a word
/// only when the word alone is too long.
/// Rows after the first are set in a little further than the line starts,
/// so a wrapped line reads as one.
pub fn wrap(text: &str, cols: usize) -> Vec<String> {
    let cols = cols.max(1);
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= cols {
        return vec![text.to_string()];
    }
    let lead = chars.iter().take_while(|&&c| c == ' ').count();
    // In a very narrow window the room is better spent on the text.
    let hang = if lead + 4 + 16 <= cols { lead + 4 } else { 0 };
    let mut rows = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let (indent, keep) = if at == 0 { (0, lead) } else { (hang, 0) };
        let room = cols - indent;
        let rest = &chars[at..];
        let take = if rest.len() <= room {
            rest.len()
        } else {
            // The last space the row can end at, leaving something on the
            // row. A wider gap is where one item of a listing ends and the
            // next begins, so one in the second half of the row is better.
            let ends = |k: &usize| rest[*k] == ' ';
            let gap = |k: &usize| rest[*k] == ' ' && (rest[*k - 1] == ' ' || rest.get(*k + 1) == Some(&' '));
            (keep + 1..=room)
                .rev()
                .take_while(|&k| 2 * k >= room)
                .find(gap)
                .or_else(|| (keep + 1..=room).rev().find(ends))
                .unwrap_or(room)
        };
        let row: String = rest[..take].iter().collect();
        rows.push(format!("{}{}", " ".repeat(indent), row.trim_end()));
        at += take;
        while at < chars.len() && chars[at] == ' ' {
            at += 1;
        }
    }
    rows
}

/// The last `want` rows of the history wrapped to `cols` characters, oldest
/// first; fewer when the history is shorter than that. Only as many lines
/// as are needed are wrapped, however long the history has grown.
pub fn last_rows(log: &[LogLine], cols: usize, want: usize) -> Vec<Row> {
    let mut newest_first = Vec::new();
    for line in log.iter().rev() {
        if newest_first.len() >= want {
            break;
        }
        newest_first.extend(wrap(&line.text, cols).into_iter().rev().map(|text| Row { kind: line.kind, text }));
    }
    newest_first.truncate(want);
    newest_first.reverse();
    newest_first
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_lines_are_left_alone() {
        assert_eq!(wrap("line - first point: 0,0", 40), ["line - first point: 0,0"]);
        assert_eq!(wrap("exactly ten", 11), ["exactly ten"]);
        assert_eq!(wrap("", 10), [""]);
        assert_eq!(wrap("  two in", 10), ["  two in"]);
    }

    #[test]
    fn long_lines_break_at_spaces_and_lose_nothing() {
        let text = "A radius of 5 cannot reach between points 30 apart; it needs at least 15.";
        let rows = wrap(text, 30);
        assert_eq!(rows, ["A radius of 5 cannot reach", "    between points 30 apart;", "    it needs at least 15."]);
        assert!(rows.iter().all(|r| r.chars().count() <= 30));
        // every word is still there, in order
        let words = |s: &str| s.split_whitespace().map(str::to_string).collect::<Vec<_>>();
        for cols in 1..90 {
            let rows = wrap(text, cols);
            assert!(rows.iter().all(|r| r.chars().count() <= cols), "{cols}: {rows:?}");
            assert!(rows.iter().all(|r| !r.trim().is_empty()), "{cols}: {rows:?}");
            if cols >= 8 {
                assert_eq!(words(&rows.join(" ")), words(text), "{cols}");
            } else {
                // words longer than the row are split, but every letter is kept
                let letters = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
                assert_eq!(letters(&rows.concat()), letters(text), "{cols}");
            }
        }
    }

    #[test]
    fn rows_after_the_first_hang_under_the_line() {
        // a row of a listing: set in 2, so what wraps is set in 6
        let text = "  2  150,17   arc to 3   bulge 1   center 150,25   radius 8";
        assert_eq!(wrap(text, 40), ["  2  150,17   arc to 3   bulge 1", "      center 150,25   radius 8"]);
        // spacing inside a row is kept; spaces at a break are dropped
        assert_eq!(wrap("aaa   bbb   ccc   ddd   eee   fff", 22), ["aaa   bbb   ccc   ddd", "    eee   fff"]);
        // too narrow to spare the room
        assert_eq!(wrap("one two three four five", 10), ["one two", "three four", "five"]);
        // a break never leaves a row of nothing but the indent
        assert_eq!(wrap("    abcdefghijklmnopqrstuvwxyz and more to follow", 24), ["    abcdefghijklmnopqrst", "        uvwxyz and more", "        to follow"]);
    }

    #[test]
    fn a_word_longer_than_the_row_is_split() {
        assert_eq!(wrap("abcdefghij", 4), ["abcd", "efgh", "ij"]);
        assert_eq!(wrap("Command: xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx", 25), ["Command:", "    xxxxxxxxxxxxxxxxxxxxx", "    xxxxxxxxxxxxxxxxxxxxx"]);
        // any width at all is safe, and other alphabets count by character
        assert_eq!(wrap("abc", 0), ["a", "b", "c"]);
        assert_eq!(wrap("90\u{b0} to 270\u{b0} clockwise", 8), ["90\u{b0} to", "270\u{b0}", "clockwis", "e"]);
    }

    fn log(lines: &[&str]) -> Vec<LogLine> {
        lines.iter().map(|t| LogLine { kind: LogKind::Info, text: t.to_string() }).collect()
    }

    #[test]
    fn the_last_rows_come_from_the_end_of_the_history() {
        let log = log(&["one", "two is a longer line", "three"]);
        let texts = |cols: usize, want: usize| last_rows(&log, cols, want).into_iter().map(|r| r.text).collect::<Vec<_>>();
        assert_eq!(texts(40, 2), ["two is a longer line", "three"]);
        assert_eq!(texts(40, 10), ["one", "two is a longer line", "three"]);
        assert_eq!(texts(40, 0), [""; 0]);
        // wrapped: the middle line takes three rows, and a cut can fall inside it
        assert_eq!(texts(8, 10), ["one", "two is a", "longer", "line", "three"]);
        assert_eq!(texts(8, 3), ["longer", "line", "three"]);
        assert!(last_rows(&[], 40, 5).is_empty());
        // each row keeps the kind of its line
        let mixed = vec![
            LogLine { kind: LogKind::Echo, text: "Command: list".into() },
            LogLine { kind: LogKind::Error, text: "a mistake that is long".into() },
        ];
        let kinds: Vec<LogKind> = last_rows(&mixed, 12, 9).iter().map(|r| r.kind).collect();
        assert_eq!(kinds, [LogKind::Echo, LogKind::Echo, LogKind::Error, LogKind::Error]);
    }
}
