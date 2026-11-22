//! A reader for the YAML that OpenKH mods write their `mod.yml` in
//! (docs/mods.md): block mappings and sequences (also sequences written at
//! their key's own indentation), plain, quoted and block (`|`, `>`) scalars,
//! one-line flow lists and maps, comments. Every scalar comes out as text;
//! the caller reads numbers and true/false from it. Anchors, aliases, tags
//! and several documents in one file are refused by line.
//! [rewrite design: a subset written here, not a full YAML reader]
use serde_json::{Map, Value};

struct Line {
    /// Leading spaces.
    indent: usize,
    /// The line without its indentation, comment and trailing spaces.
    text: String,
    /// The line as written (block scalars keep their own text).
    raw: String,
    number: usize,
}

struct Reader {
    lines: Vec<Line>,
    at: usize,
}

type Parsed<T> = Result<T, String>;

/// `text` up to a comment (`#` at the start or after a space, outside
/// quotes). A quote opens only where a scalar can start, so the apostrophe
/// of a plain word is not one.
fn without_comment(text: &str) -> &str {
    let mut quote = None;
    let mut before = ' ';
    for (i, c) in text.char_indices() {
        let opens = before.is_whitespace() || "[{,:-".contains(before);
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if (c == '"' || c == '\'') && opens => quote = Some(c),
            None if c == '#' && before.is_whitespace() => return &text[..i],
            None => {}
        }
        before = c;
    }
    text
}

/// A quoted scalar at the start of `text`: its value and what follows it.
fn quoted(text: &str, number: usize) -> Parsed<(String, &str)> {
    let mut chars = text.char_indices();
    let (_, quote) = chars.next().ok_or("empty")?;
    let mut out = String::new();
    while let Some((i, c)) = chars.next() {
        if c == quote {
            if quote == '\'' && text[i + 1..].starts_with('\'') {
                out.push('\'');
                chars.next();
                continue;
            }
            return Ok((out, &text[i + 1..]));
        }
        if c == '\\' && quote == '"' {
            match chars.next().map(|(_, e)| e) {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => {}
                Some('0') => {}
                Some(e) => out.push(e),
                None => break,
            }
            continue;
        }
        out.push(c);
    }
    Err(format!("line {number}: a quote is not closed"))
}

/// `key: rest` at the start of a line: the key and what follows the colon.
fn split_key(text: &str, number: usize) -> Parsed<Option<(String, String)>> {
    if text.starts_with('"') || text.starts_with('\'') {
        // (A quote that does not close on the line opens a scalar that
        // runs on below, not a key.)
        let Ok((key, rest)) = quoted(text, number) else {
            return Ok(None);
        };
        let rest = rest.trim_start();
        return Ok(rest
            .strip_prefix(':')
            .filter(|r| r.is_empty() || r.starts_with(' '))
            .map(|r| (key, r.trim().to_owned())));
    }
    // A flow collection or a block scalar is no key.
    if text.starts_with(['[', '{', '|', '>']) {
        return Ok(None);
    }
    let mut at = 0;
    while let Some(found) = text[at..].find(':') {
        let i = at + found;
        let after = &text[i + 1..];
        if after.is_empty() || after.starts_with(' ') {
            return Ok(Some((text[..i].trim().to_owned(), after.trim().to_owned())));
        }
        at = i + 1;
    }
    Ok(None)
}

/// A one-line flow list or map (`[a, b]`, `{a: b}`), from `text`'s start:
/// the value and what follows it.
fn flow(text: &str, number: usize) -> Parsed<(Value, &str)> {
    let text = text.trim_start();
    let bad = || format!("line {number}: a [ ] or {{ }} is not closed");
    if let Some(mut rest) = text.strip_prefix('[') {
        let mut items = Vec::new();
        loop {
            rest = rest.trim_start();
            if let Some(after) = rest.strip_prefix(']') {
                return Ok((Value::Array(items), after));
            }
            let (item, after) = flow(rest, number)?;
            items.push(item);
            rest = after.trim_start();
            rest = match rest.strip_prefix(',') {
                Some(r) => r,
                None if rest.starts_with(']') => rest,
                None => return Err(bad()),
            };
        }
    }
    if let Some(mut rest) = text.strip_prefix('{') {
        let mut map = Map::new();
        loop {
            rest = rest.trim_start();
            if let Some(after) = rest.strip_prefix('}') {
                return Ok((Value::Object(map), after));
            }
            let end = rest.find(':').ok_or_else(bad)?;
            let key = rest[..end].trim().trim_matches(['"', '\'']).to_owned();
            let (value, after) = flow(&rest[end + 1..], number)?;
            map.insert(key, value);
            rest = after.trim_start();
            rest = match rest.strip_prefix(',') {
                Some(r) => r,
                None if rest.starts_with('}') => rest,
                None => return Err(bad()),
            };
        }
    }
    if text.starts_with('"') || text.starts_with('\'') {
        let (s, after) = quoted(text, number)?;
        return Ok((Value::String(s), after));
    }
    let end = text.find([',', ']', '}']).unwrap_or(text.len());
    Ok((plain(text[..end].trim()), &text[end..]))
}

/// A plain scalar: text, or nothing for `~` and `null`.
fn plain(text: &str) -> Value {
    match text {
        "" | "~" | "null" | "Null" | "NULL" => Value::Null,
        _ => Value::String(text.to_owned()),
    }
}

impl Reader {
    /// The next line that holds something, without taking it.
    fn peek(&mut self) -> Option<&Line> {
        while self.lines.get(self.at).is_some_and(|l| l.text.is_empty()) {
            self.at += 1;
        }
        self.lines.get(self.at)
    }

    /// What starts at the next line, when it is indented at least `least`.
    fn block(&mut self, least: usize) -> Parsed<Value> {
        let Some(line) = self.peek() else {
            return Ok(Value::Null);
        };
        let (indent, number) = (line.indent, line.number);
        if indent < least {
            return Ok(Value::Null);
        }
        let text = line.text.clone();
        if text == "-" || text.starts_with("- ") {
            self.sequence(indent)
        } else if split_key(&text, number)?.is_some() {
            self.mapping(indent)
        } else {
            self.at += 1;
            self.scalar(&text, indent.saturating_sub(1), number)
        }
    }

    fn sequence(&mut self, indent: usize) -> Parsed<Value> {
        let mut items = Vec::new();
        while let Some(line) = self.peek() {
            if line.indent != indent || !(line.text == "-" || line.text.starts_with("- ")) {
                break;
            }
            let number = line.number;
            let after = line.text[1..].to_owned();
            let rest = after.trim_start().to_owned();
            // Where the item's own text starts: a mapping begun on the
            // dash's line goes on at that column.
            let column = indent + 1 + (after.len() - rest.len());
            if rest.is_empty() {
                self.at += 1;
                items.push(self.block(indent + 1)?);
            } else if split_key(&rest, number)?.is_some() {
                let line = &mut self.lines[self.at];
                line.indent = column;
                line.text = rest;
                items.push(self.mapping(column)?);
            } else {
                self.at += 1;
                items.push(self.scalar(&rest, indent, number)?);
            }
        }
        Ok(Value::Array(items))
    }

    fn mapping(&mut self, indent: usize) -> Parsed<Value> {
        let mut map = Map::new();
        while let Some(line) = self.peek() {
            let (at, number) = (line.indent, line.number);
            if at < indent {
                break;
            }
            let text = line.text.clone();
            let entry = if at == indent {
                split_key(&text, number)?
            } else {
                None
            };
            let Some((key, rest)) = entry else {
                return Err(format!(
                    "line {number}: this line does not fit where it is (check its indentation)"
                ));
            };
            self.at += 1;
            let value = if rest.is_empty() {
                match self.peek() {
                    Some(next) if next.indent > indent => self.block(indent + 1)?,
                    // A list written at its key's own indentation.
                    Some(next)
                        if next.indent == indent
                            && (next.text == "-" || next.text.starts_with("- ")) =>
                    {
                        self.sequence(indent)?
                    }
                    _ => Value::Null,
                }
            } else {
                self.scalar(&rest, indent, number)?
            };
            map.insert(key, value);
        }
        Ok(Value::Object(map))
    }

    /// A value that starts on its key's (or dash's) line, whose own line
    /// has been taken; lines indented past `parent` may carry it on.
    fn scalar(&mut self, text: &str, parent: usize, number: usize) -> Parsed<Value> {
        if text.starts_with(['&', '*', '!']) {
            return Err(format!(
                "line {number}: anchors, aliases and tags (&, *, !) are not supported"
            ));
        }
        if text.starts_with(['|', '>']) {
            return Ok(Value::String(
                self.block_scalar(text.starts_with('>'), parent),
            ));
        }
        if text.starts_with(['[', '{']) {
            // A flow collection may run over several lines.
            let mut whole = text.to_owned();
            loop {
                let opened = whole.matches(['[', '{']).count();
                let closed = whole.matches([']', '}']).count();
                if closed >= opened {
                    break;
                }
                let Some(next) = self.peek() else { break };
                whole.push(' ');
                whole.push_str(&next.text.clone());
                self.at += 1;
            }
            return Ok(flow(&whole, number)?.0);
        }
        if text.starts_with(['"', '\'']) {
            let mut whole = text.to_owned();
            // A quoted scalar may run over several lines, folded: a line
            // end is a space, and each empty line after it a line end.
            let mut empty = 0;
            loop {
                match quoted(&whole, number) {
                    Ok((value, _)) => return Ok(Value::String(value)),
                    Err(e) => {
                        let Some(next) = self.lines.get(self.at) else {
                            return Err(e);
                        };
                        self.at += 1;
                        let more = next.raw.trim();
                        if more.is_empty() {
                            empty += 1;
                            continue;
                        }
                        if empty == 0 {
                            whole.push(' ');
                        }
                        whole.extend(std::iter::repeat_n('\n', empty));
                        whole.push_str(more);
                        empty = 0;
                    }
                }
            }
        }
        // A plain scalar, carried on by more-indented lines.
        let mut whole = text.to_owned();
        while let Some(next) = self.peek() {
            if next.indent <= parent {
                break;
            }
            whole.push(' ');
            whole.push_str(&next.text.clone());
            self.at += 1;
        }
        Ok(plain(&whole))
    }

    /// A `|` (lines kept) or `>` (lines joined) scalar: the lines indented
    /// past `parent`, without their common indentation or trailing blank
    /// lines.
    fn block_scalar(&mut self, folded: bool, parent: usize) -> String {
        let mut lines: Vec<&str> = Vec::new();
        let mut indent = None;
        while let Some(line) = self.lines.get(self.at) {
            let blank = line.raw.trim().is_empty();
            let own = line.raw.len() - line.raw.trim_start_matches(' ').len();
            if !blank && own <= parent {
                break;
            }
            let cut = *indent.get_or_insert(if blank { parent + 1 } else { own });
            lines.push(if blank {
                ""
            } else {
                line.raw.get(cut.min(own)..).unwrap_or("").trim_end()
            });
            self.at += 1;
        }
        while lines.last().is_some_and(|l| l.is_empty()) {
            lines.pop();
        }
        if !folded {
            return lines.join("\n");
        }
        let mut out = String::new();
        for line in lines {
            if line.is_empty() {
                out.push('\n');
            } else {
                if !out.is_empty() && !out.ends_with('\n') {
                    out.push(' ');
                }
                out.push_str(line);
            }
        }
        out
    }
}

/// `text` as a tree of maps, lists and text.
pub fn parse(text: &str) -> Result<Value, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    // A line ends at `\n`, `\r\n` or a lone `\r` (old Mac files, which some
    // mods are), as YAML has it.
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines = Vec::new();
    let mut documents = 0;
    for (i, raw) in text.lines().enumerate() {
        let number = i + 1;
        let raw = raw.trim_end_matches('\r');
        if raw.starts_with("---") {
            documents += 1;
            if documents > 1 || !lines.iter().all(|l: &Line| l.text.is_empty()) {
                return Err(format!(
                    "line {number}: several documents in one file are not supported"
                ));
            }
            continue;
        }
        if raw.starts_with("...") {
            break;
        }
        // A tab where the indentation would be is no YAML; after the
        // indentation's spaces it is text (of a `|` scalar, say).
        if raw.starts_with('\t') && !raw.trim().is_empty() {
            return Err(format!(
                "line {number}: the line is indented with a tab; use spaces"
            ));
        }
        let indent = raw.len() - raw.trim_start_matches(' ').len();
        lines.push(Line {
            indent,
            text: without_comment(&raw[indent..]).trim().to_owned(),
            raw: raw.to_owned(),
            number,
        });
    }
    let mut reader = Reader { lines, at: 0 };
    let value = reader.block(0)?;
    match reader.peek() {
        Some(line) => Err(format!(
            "line {}: this line does not fit where it is (check its indentation)",
            line.number
        )),
        None => Ok(value),
    }
}
