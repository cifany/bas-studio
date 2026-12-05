use crate::value::Attrs;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefKind {
    Text,
    Path,
    Button,
}

impl Default for DefKind {
    fn default() -> Self {
        DefKind::Text
    }
}

impl DefKind {
    pub fn as_str(self) -> &'static str {
        match self {
            DefKind::Text => "text",
            DefKind::Path => "path",
            DefKind::Button => "button",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "text" => Some(DefKind::Text),
            "path" => Some(DefKind::Path),
            "button" => Some(DefKind::Button),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Def {
    pub name: String,
    pub kind: DefKind,
    pub attrs: Attrs,
}

#[derive(Clone, Debug)]
pub struct Segment {
    pub attrs: Attrs,
    pub duration_ms: f64,
}

#[derive(Clone, Debug)]
pub struct Chain {
    pub target: String,
    pub segments: Vec<Segment>,
}

#[derive(Clone, Debug, Default)]
pub struct Script {
    pub defs: Vec<Def>,
    pub chains: Vec<Chain>,
    pub source_bytes: usize,
}

impl Script {
    pub fn def(&self, name: &str) -> Option<&Def> {
        self.defs.iter().find(|d| d.name == name)
    }

    pub fn def_index(&self, name: &str) -> Option<usize> {
        self.defs.iter().position(|d| d.name == name)
    }

    pub fn chain_for<'a>(&'a self, target: &'a str) -> impl Iterator<Item = &'a Chain> + 'a {
        self.chains.iter().filter(move |c| c.target == target)
    }
}
