//! Файлы настроек Steam (VDF): вложенные пары «ключ - значение» в кавычках.
//! Порядок и незнакомые части сохраняются: чужие настройки мы не трогаем.
use crate::Res;

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Text(String),
    Map(Vec<(String, Node)>),
}

impl Node {
    /// Steam сам пишет одни и те же ключи то с большой, то с маленькой буквы
    pub fn get(&self, path: &[&str]) -> Option<&Node> {
        let [first, rest @ ..] = path else { return Some(self) };
        let Self::Map(items) = self else { return None };
        items.iter().find(|(key, _)| key.eq_ignore_ascii_case(first))?.1.get(rest)
    }
    pub fn text(&self, path: &[&str]) -> &str {
        match self.get(path) { Some(Self::Text(text)) => text, _ => "" }
    }
    pub fn items(&self) -> &[(String, Node)] {
        match self { Self::Map(items) => items, Self::Text(_) => &[] }
    }
    /// Записать значение, создав недостающие уровни. None удаляет ключ.
    pub fn set(&mut self, path: &[&str], value: Option<Node>) {
        let [first, rest @ ..] = path else { return };
        if !matches!(self, Self::Map(_)) { *self = Self::Map(vec![]); }
        let Self::Map(items) = self else { return };
        let place = items.iter().position(|(key, _)| key.eq_ignore_ascii_case(first));
        match (rest.is_empty(), place, value) {
            (true, Some(place), Some(value)) => items[place].1 = value,
            (true, Some(place), None) => { items.remove(place); }
            (true, None, Some(value)) => items.push((first.to_string(), value)),
            (false, Some(place), value) => items[place].1.set(rest, value),
            (false, None, Some(value)) => {
                let mut inner = Self::Map(vec![]);
                inner.set(rest, Some(value));
                items.push((first.to_string(), inner));
            }
            (_, None, None) => {}
        }
    }
}

enum Token { Text(String), Open, Close }

fn tokens(text: &str) -> Res<Vec<Token>> {
    let mut found = vec![];
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' => found.push(Token::Open),
            '}' => found.push(Token::Close),
            '"' => {
                let mut value = String::new();
                loop {
                    match chars.next().ok_or("Файл настроек Steam обрывается на полуслове")? {
                        '"' => break,
                        '\\' => match chars.next() {
                            Some('n') => value.push('\n'),
                            Some('t') => value.push('\t'),
                            Some(c @ ('"' | '\\')) => value.push(c),
                            Some(c) => value.extend(['\\', c]),
                            None => {}
                        },
                        c => value.push(c),
                    }
                }
                found.push(Token::Text(value));
            }
            '/' if chars.peek() == Some(&'/') => { while chars.next().is_some_and(|c| c != '\n') {} }
            c if c.is_whitespace() || c == '\u{feff}' => {}
            c => {
                let mut value = String::from(c);
                while let Some(c) = chars.next_if(|c| !c.is_whitespace() && !"{}\"".contains(*c)) { value.push(c); }
                found.push(Token::Text(value));
            }
        }
    }
    Ok(found)
}

pub fn parse(text: &str) -> Res<Node> {
    let mut stack: Vec<(String, Vec<(String, Node)>)> = vec![(String::new(), vec![])];
    let mut key: Option<String> = None;
    for token in tokens(text)? {
        match (token, key.take()) {
            (Token::Text(text), None) => key = Some(text),
            (Token::Text(text), Some(name)) => stack.last_mut().unwrap().1.push((name, Node::Text(text))),
            (Token::Open, Some(name)) => stack.push((name, vec![])),
            (Token::Close, None) if stack.len() > 1 => {
                let (name, items) = stack.pop().unwrap();
                stack.last_mut().unwrap().1.push((name, Node::Map(items)));
            }
            _ => return Err("Не понял файл настроек Steam".into()),
        }
    }
    if stack.len() != 1 || key.is_some() { return Err("Файл настроек Steam неполный".into()); }
    Ok(Node::Map(stack.pop().unwrap().1))
}

fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\t', "\\t"))
}

/// Тот же вид, в котором пишет сам Steam
pub fn write(node: &Node) -> String {
    fn put(items: &[(String, Node)], level: usize, out: &mut String) {
        let indent = "\t".repeat(level);
        for (key, value) in items {
            match value {
                Node::Text(text) => *out += &format!("{indent}{}\t\t{}\n", quoted(key), quoted(text)),
                Node::Map(items) => {
                    *out += &format!("{indent}{}\n{indent}{{\n", quoted(key));
                    put(items, level + 1, out);
                    *out += &format!("{indent}}}\n");
                }
            }
        }
    }
    let mut out = String::new();
    put(node.items(), 0, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\"Root\"\n{\n\t\"Software\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\x \\\"y\\\"\"\n\t\t\"empty\"\n\t\t{\n\t\t}\n\t}\n}\n";

    #[test]
    fn same_text_back() {
        let node = parse(SAMPLE).unwrap();
        assert_eq!(node.text(&["root", "SOFTWARE", "Path"]), "C:\\x \"y\"");
        assert_eq!(write(&node), SAMPLE);
    }

    #[test]
    fn values_are_set_and_removed() {
        let mut node = parse(SAMPLE).unwrap();
        node.set(&["Root", "a", "b"], Some(Node::Text("1".into())));
        assert_eq!(node.text(&["Root", "a", "b"]), "1");
        node.set(&["root", "a"], None);
        node.set(&["root", "no", "such"], None);
        assert_eq!(write(&node), SAMPLE);
    }

    #[test]
    fn broken_files_are_refused() {
        for text in ["\"a\"", "\"a\" {", "}", "\"a\" \"b", "{ }"] { assert!(parse(text).is_err(), "{text}"); }
        assert_eq!(parse("// note\nkey value").unwrap().text(&["key"]), "value");
    }
}
