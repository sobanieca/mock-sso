//! XML for SAML: escaping that matches Exclusive XML Canonicalization, so the
//! XML mock-sso writes is already in its canonical form, a small reader for
//! the elements of an `AuthnRequest`, and a tree of a document the person
//! edited, written back in its canonical form.

/// Text content, as canonical XML writes it.
pub fn text(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\r' => out.push_str("&#xD;"),
            c => out.push(c),
        }
    }
    out
}

/// An attribute value, as canonical XML writes it.
pub fn attribute(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push_str("&#x9;"),
            '\n' => out.push_str("&#xA;"),
            '\r' => out.push_str("&#xD;"),
            c => out.push(c),
        }
    }
    out
}

/// An element with its attributes (by local name) and the text that
/// directly follows its start tag.
#[derive(Debug, PartialEq)]
pub struct Element {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub text: String,
}

impl Element {
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

fn local_name(name: &str) -> &str {
    name.rsplit_once(':').map_or(name, |(_, local)| local)
}

fn decode_entities(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        let after = &rest[start..];
        let Some(end) = after.find(';') else {
            out.push_str(after);
            return out;
        };
        let entity = &after[1..end];
        let decoded = match entity {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => entity
                .strip_prefix("#x")
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|dec| dec.parse().ok()))
                .and_then(char::from_u32),
        };
        match decoded {
            Some(c) => out.push(c),
            None => out.push_str(&after[..=end]),
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

fn parse_attributes(tag: &str) -> Vec<(String, String)> {
    let mut attributes = Vec::new();
    let mut rest = tag;
    while let Some(equals) = rest.find('=') {
        let name = rest[..equals].trim();
        let after = rest[equals + 1..].trim_start();
        let Some(quote) = after.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            break;
        };
        let Some(end) = after[1..].find(quote) else {
            break;
        };
        if !name.starts_with("xmlns") {
            attributes.push((
                local_name(name).to_string(),
                decode_entities(&after[1..=end]),
            ));
        }
        rest = &after[end + 2..];
    }
    attributes
}

/// Every element in document order. Comments, processing instructions and
/// declarations are skipped. This is not a validating parser: it reads the
/// requests of service providers, not arbitrary documents.
pub fn elements(xml: &str) -> Vec<Element> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find('<') {
        rest = &rest[start..];
        if let Some(comment) = rest.strip_prefix("<!--") {
            rest = comment.find("-->").map_or("", |end| &comment[end + 3..]);
            continue;
        }
        if rest.starts_with("<?") || rest.starts_with("<!") || rest.starts_with("</") {
            rest = rest.find('>').map_or("", |end| &rest[end + 1..]);
            continue;
        }
        let mut end = None;
        let mut quote = None;
        for (index, c) in rest.char_indices().skip(1) {
            match (quote, c) {
                (None, '"' | '\'') => quote = Some(c),
                (Some(open), c) if c == open => quote = None,
                (None, '>') => {
                    end = Some(index);
                    break;
                }
                _ => {}
            }
        }
        let Some(end) = end else { break };
        let tag = rest[1..end].trim_end_matches('/');
        let name_end = tag.find(|c: char| c.is_whitespace()).unwrap_or(tag.len());
        let after = &rest[end + 1..];
        let text = after.find('<').map_or(after, |next| &after[..next]);
        out.push(Element {
            name: local_name(&tag[..name_end]).to_string(),
            attributes: parse_attributes(&tag[name_end..]),
            text: decode_entities(text.trim()),
        });
        rest = after;
    }
    out
}

pub fn find<'a>(elements: &'a [Element], name: &str) -> Option<&'a Element> {
    elements.iter().find(|element| element.name == name)
}

/// An element of a parsed document: its qualified name, its attributes as
/// written (namespace declarations included) and its children.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<Child>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Child {
    Element(Node),
    Text(String),
}

const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";
const MAX_DEPTH: usize = 128;

/// Namespace declarations in scope: `(prefix, uri)`, the default namespace
/// with the empty prefix. Later entries win.
pub type Namespaces = Vec<(String, String)>;

fn prefix_of(name: &str) -> &str {
    name.split_once(':').map_or("", |(prefix, _)| prefix)
}

fn lookup<'a>(namespaces: &'a [(String, String)], prefix: &str) -> Option<&'a str> {
    namespaces
        .iter()
        .rev()
        .find(|(name, _)| name == prefix)
        .map(|(_, uri)| uri.as_str())
}

impl Node {
    pub fn local_name(&self) -> &str {
        local_name(&self.name)
    }

    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    /// The namespaces this element declares.
    pub fn declarations(&self) -> Namespaces {
        self.attributes
            .iter()
            .filter_map(|(name, value)| {
                let prefix = if name == "xmlns" {
                    ""
                } else {
                    name.strip_prefix("xmlns:")?
                };
                Some((prefix.to_string(), value.clone()))
            })
            .collect()
    }

    pub fn position(&self, local: &str) -> Option<usize> {
        self.children.iter().position(
            |child| matches!(child, Child::Element(element) if element.local_name() == local),
        )
    }

    pub fn child_mut(&mut self, local: &str) -> Option<&mut Node> {
        let index = self.position(local)?;
        match &mut self.children[index] {
            Child::Element(element) => Some(element),
            Child::Text(_) => None,
        }
    }

    /// Drops the whitespace between elements, which indentation adds: the
    /// text of an element that has element children and only blank text.
    pub fn strip_indentation(&mut self) {
        let has_elements = self
            .children
            .iter()
            .any(|child| matches!(child, Child::Element(_)));
        if has_elements {
            self.children
                .retain(|child| !matches!(child, Child::Text(text) if text.trim().is_empty()));
        }
        for child in &mut self.children {
            if let Child::Element(element) = child {
                element.strip_indentation();
            }
        }
    }

    /// The element in Exclusive XML Canonicalization (without comments), as
    /// the apex of a document subset: `inherited` are the namespaces its
    /// ancestors declare, none of them rendered yet.
    pub fn canonical(&self, inherited: &[(String, String)]) -> String {
        let mut out = String::new();
        self.write(inherited, &[], None, &mut out);
        out
    }

    /// The canonical form with every element that holds only elements
    /// indented, for a person to read and edit.
    pub fn pretty(&self) -> String {
        let mut out = String::new();
        self.write(&[], &[], Some(0), &mut out);
        out
    }

    fn write(
        &self,
        inherited: &[(String, String)],
        rendered: &[(String, String)],
        indent: Option<usize>,
        out: &mut String,
    ) {
        let mut scope = inherited.to_vec();
        scope.extend(self.declarations());
        let mut used = vec![prefix_of(&self.name).to_string()];
        let attributes: Vec<&(String, String)> = self
            .attributes
            .iter()
            .filter(|(name, _)| name != "xmlns" && !name.starts_with("xmlns:"))
            .collect();
        for (name, _) in &attributes {
            let prefix = prefix_of(name);
            if !prefix.is_empty() && !used.iter().any(|item| item == prefix) {
                used.push(prefix.to_string());
            }
        }
        let mut declared: Namespaces = used
            .into_iter()
            .filter(|prefix| prefix != "xml")
            .filter_map(|prefix| {
                let uri = lookup(&scope, &prefix).unwrap_or_default().to_string();
                let shown = lookup(rendered, &prefix);
                let needed = if prefix.is_empty() {
                    shown.unwrap_or_default() != uri
                } else {
                    !uri.is_empty() && shown != Some(uri.as_str())
                };
                needed.then_some((prefix, uri))
            })
            .collect();
        declared.sort();
        let mut sorted: Vec<(&str, &str, &str)> = attributes
            .iter()
            .map(|(name, _)| {
                let prefix = prefix_of(name);
                let uri = match prefix {
                    "" => "",
                    "xml" => XML_NAMESPACE,
                    prefix => lookup(&scope, prefix).unwrap_or_default(),
                };
                (uri, local_name(name), name.as_str())
            })
            .collect();
        sorted.sort();

        out.push('<');
        out.push_str(&self.name);
        for (prefix, uri) in &declared {
            let name = if prefix.is_empty() {
                "xmlns".to_string()
            } else {
                format!("xmlns:{prefix}")
            };
            out.push_str(&format!(r#" {name}="{}""#, attribute(uri)));
        }
        for (_, _, name) in sorted {
            let value = self.attribute(name).unwrap_or_default();
            out.push_str(&format!(r#" {name}="{}""#, attribute(value)));
        }
        out.push('>');

        let mut now_rendered = rendered.to_vec();
        now_rendered.extend(declared);
        let block = indent.filter(|_| {
            !self.children.is_empty()
                && self.children.iter().all(|child| match child {
                    Child::Element(_) => true,
                    Child::Text(text) => text.trim().is_empty(),
                })
        });
        for child in &self.children {
            match child {
                Child::Text(_) if block.is_some() => {}
                Child::Text(value) => out.push_str(&text(value)),
                Child::Element(element) => {
                    if let Some(depth) = block {
                        out.push('\n');
                        out.push_str(&"  ".repeat(depth + 1));
                    }
                    element.write(&scope, &now_rendered, block.map(|depth| depth + 1), out);
                }
            }
        }
        if let Some(depth) = block {
            out.push('\n');
            out.push_str(&"  ".repeat(depth));
        }
        out.push_str(&format!("</{}>", self.name));
    }
}

struct Parser<'a> {
    text: &'a str,
    position: usize,
}

impl<'a> Parser<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.position..]
    }

    fn fail(&self, message: &str) -> String {
        let line = self.text[..self.position].matches('\n').count() + 1;
        format!("Line {line}: {message}")
    }

    fn skip_whitespace(&mut self) {
        let rest = self.rest();
        self.position += rest.len() - rest.trim_start().len();
    }

    fn skip_past(&mut self, end: &str, what: &str) -> Result<(), String> {
        match self.rest().find(end) {
            Some(index) => {
                self.position += index + end.len();
                Ok(())
            }
            None => Err(self.fail(&format!("{what} is not closed with {end}"))),
        }
    }

    /// Comments and processing instructions, which canonical XML without
    /// comments leaves out of a signed element.
    fn skip_misc(&mut self) -> Result<bool, String> {
        if self.rest().starts_with("<!--") {
            self.skip_past("-->", "A comment")?;
            return Ok(true);
        }
        if self.rest().starts_with("<?") {
            self.skip_past("?>", "A processing instruction")?;
            return Ok(true);
        }
        Ok(false)
    }

    fn name(&mut self) -> Result<String, String> {
        let rest = self.rest();
        let end = rest
            .find(|c: char| c.is_whitespace() || matches!(c, '>' | '/' | '=' | '<'))
            .unwrap_or(rest.len());
        if end == 0 {
            return Err(self.fail("A name is missing"));
        }
        let name = rest[..end].to_string();
        self.position += end;
        Ok(name)
    }

    fn element(&mut self, depth: usize) -> Result<Node, String> {
        if depth > MAX_DEPTH {
            return Err(self.fail("The elements are nested too deep"));
        }
        self.position += 1;
        let name = self.name()?;
        let mut attributes: Vec<(String, String)> = Vec::new();
        loop {
            self.skip_whitespace();
            if self.rest().starts_with("/>") {
                self.position += 2;
                return Ok(Node {
                    name,
                    attributes,
                    children: Vec::new(),
                });
            }
            if self.rest().starts_with('>') {
                self.position += 1;
                break;
            }
            let attribute = self.name()?;
            self.skip_whitespace();
            if !self.rest().starts_with('=') {
                return Err(self.fail(&format!("The attribute {attribute} has no value")));
            }
            self.position += 1;
            self.skip_whitespace();
            let Some(quote) = self
                .rest()
                .chars()
                .next()
                .filter(|c| matches!(c, '"' | '\''))
            else {
                return Err(self.fail(&format!("The value of {attribute} is not quoted")));
            };
            let Some(end) = self.rest()[1..].find(quote) else {
                return Err(self.fail(&format!("The value of {attribute} is not closed")));
            };
            let raw = self.rest()[1..=end].replace(['\t', '\n'], " ");
            if attributes.iter().any(|(name, _)| *name == attribute) {
                return Err(self.fail(&format!("The attribute {attribute} is repeated")));
            }
            attributes.push((attribute, decode_entities(&raw)));
            self.position += end + 2;
        }
        let mut children = Vec::new();
        loop {
            let rest = self.rest();
            if rest.is_empty() {
                return Err(self.fail(&format!("<{name}> is not closed")));
            }
            if let Some(after) = rest.strip_prefix("</") {
                let end = after.find('>').unwrap_or(after.len());
                let closing = after[..end].trim();
                if closing != name {
                    return Err(
                        self.fail(&format!("The end tag </{closing}> does not match <{name}>"))
                    );
                }
                self.position += end + 3;
                return Ok(Node {
                    name,
                    attributes,
                    children,
                });
            }
            if let Some(after) = rest.strip_prefix("<![CDATA[") {
                let Some(end) = after.find("]]>") else {
                    return Err(self.fail("A CDATA section is not closed"));
                };
                push_text(&mut children, &after[..end]);
                self.position += "<![CDATA[".len() + end + 3;
                continue;
            }
            if self.skip_misc()? {
                continue;
            }
            if rest.starts_with('<') {
                children.push(Child::Element(self.element(depth + 1)?));
                continue;
            }
            let end = rest.find('<').unwrap_or(rest.len());
            push_text(&mut children, &decode_entities(&rest[..end]));
            self.position += end;
        }
    }
}

fn push_text(children: &mut Vec<Child>, value: &str) {
    if let Some(Child::Text(text)) = children.last_mut() {
        text.push_str(value);
    } else {
        children.push(Child::Text(value.to_string()));
    }
}

/// Parses a document into the tree of its root element. Comments,
/// processing instructions and the XML declaration are dropped; a DOCTYPE is
/// refused.
pub fn parse(text: &str) -> Result<Node, String> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut parser = Parser {
        text: &normalized,
        position: 0,
    };
    loop {
        parser.skip_whitespace();
        if !parser.skip_misc()? {
            break;
        }
    }
    if parser.rest().starts_with("<!") {
        return Err(parser.fail("A DOCTYPE is not supported"));
    }
    if !parser.rest().starts_with('<') {
        return Err(parser.fail("The document has no root element"));
    }
    let root = parser.element(0)?;
    loop {
        parser.skip_whitespace();
        if !parser.skip_misc()? {
            break;
        }
    }
    if !parser.rest().is_empty() {
        return Err(parser.fail("There is content after the root element"));
    }
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_like_canonical_xml() {
        assert_eq!(text("a<b>&\"c\"\r"), "a&lt;b&gt;&amp;\"c\"&#xD;");
        assert_eq!(attribute("a<b>&\"\t\n"), "a&lt;b>&amp;&quot;&#x9;&#xA;");
    }

    #[test]
    fn reads_elements() {
        let xml = r#"<?xml version="1.0"?><!-- c --><samlp:AuthnRequest xmlns:samlp="urn:p" ID="_1" AssertionConsumerServiceURL='https://sp/acs?a=1&amp;b=2'><saml:Issuer xmlns:saml="urn:a"> https://sp </saml:Issuer><samlp:NameIDPolicy Format="urn:email" AllowCreate="true"/></samlp:AuthnRequest>"#;
        let elements = elements(xml);
        let request = find(&elements, "AuthnRequest").unwrap();
        assert_eq!(request.attribute("ID"), Some("_1"));
        assert_eq!(
            request.attribute("AssertionConsumerServiceURL"),
            Some("https://sp/acs?a=1&b=2")
        );
        assert_eq!(find(&elements, "Issuer").unwrap().text, "https://sp");
        assert_eq!(
            find(&elements, "NameIDPolicy").unwrap().attribute("Format"),
            Some("urn:email")
        );
    }

    #[test]
    fn writes_an_edited_document_in_canonical_form() {
        let edited = "<?xml version=\"1.0\"?>\r\n<p:R xmlns:p=\"urn:p\" xmlns:a=\"urn:a\" b='2' a=\"1&amp;\">\n  <!-- note -->\n  <a:I/>\n  <a:V> x &lt; y </a:V><![CDATA[<raw>]]>\n</p:R>";
        let mut root = parse(edited).unwrap();
        root.strip_indentation();
        assert_eq!(
            root.canonical(&[]),
            r#"<p:R xmlns:p="urn:p" a="1&amp;" b="2"><a:I xmlns:a="urn:a"></a:I><a:V xmlns:a="urn:a"> x &lt; y </a:V>&lt;raw&gt;
</p:R>"#
        );
        let inner = root.child_mut("V").unwrap().clone();
        assert_eq!(
            inner.canonical(&root.declarations()),
            r#"<a:V xmlns:a="urn:a"> x &lt; y </a:V>"#
        );
        assert_eq!(
            parse(&root.pretty()).unwrap().canonical(&[]),
            root.canonical(&[])
        );
    }

    #[test]
    fn reports_where_a_document_is_broken() {
        assert_eq!(
            parse("<a>\n<b></a>").unwrap_err(),
            "Line 2: The end tag </a> does not match <b>"
        );
        assert!(parse("<!DOCTYPE x><a></a>").is_err());
        assert!(parse("<a></a><b></b>").is_err());
    }
}
