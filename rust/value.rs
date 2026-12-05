use std::fmt;

/// A BAS value. Percent is kept distinct from a plain number because
/// `fontSize = 3%` and `fontSize = 3` mean very different things.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Number(f64),
    Percent(f64),
    Time(f64), // milliseconds
    Hex(u32),
    Str(String),
    Ident(String),
    Bool(bool),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
}

impl Value {
    pub fn number(&self) -> Option<f64> {
        match self {
            Value::Number(v) => Some(*v),
            Value::Percent(v) => Some(*v),
            Value::Time(v) => Some(*v),
            Value::Hex(v) => Some(*v as f64),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) | Value::Ident(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(v) => Some(*v),
            Value::Number(v) => Some(*v != 0.0),
            Value::Ident(s) => match s.as_str() {
                "true" | "yes" | "on" => Some(true),
                "false" | "no" | "off" => Some(false),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn as_color(&self) -> Option<u32> {
        match self {
            Value::Hex(v) => Some(*v & 0xFFFFFF),
            Value::Number(v) if v.is_finite() => Some((*v as i64 as u64 & 0xFFFFFF) as u32),
            Value::Str(s) => parse_hex_color(s),
            _ => None,
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Number(v) => write!(f, "{v}"),
            Value::Percent(v) => write!(f, "{v}%"),
            Value::Time(v) => write!(f, "{v}ms"),
            Value::Hex(v) => write!(f, "0x{v:06x}"),
            Value::Str(v) => write!(f, "{v:?}"),
            Value::Ident(v) => write!(f, "{v}"),
            Value::Bool(v) => write!(f, "{v}"),
            Value::Array(v) => {
                write!(f, "[")?;
                for (i, x) in v.iter().enumerate() {
                    if i != 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{x}")?;
                }
                write!(f, "]")
            }
            Value::Object(v) => {
                write!(f, "{{")?;
                for (i, (k, x)) in v.iter().enumerate() {
                    if i != 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{k} = {x}")?;
                }
                write!(f, "}}")
            }
        }
    }
}

pub fn parse_hex_color(s: &str) -> Option<u32> {
    let s = s.trim();
    let s = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .or_else(|| s.strip_prefix('#'))?;
    u32::from_str_radix(s, 16).ok().map(|v| v & 0xFFFFFF)
}

/// Ordered attribute list. BAS objects have 10-25 attributes, so a compact
/// Vec with linear lookup is faster and cheaper than a hash map, and keeps
/// duplicate keys deterministic (last write wins).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Attrs {
    items: Vec<(String, Value)>,
}

impl Attrs {
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    pub fn with_capacity(n: usize) -> Self {
        Self {
            items: Vec::with_capacity(n),
        }
    }

    pub fn insert(&mut self, key: impl Into<String>, value: Value) {
        let key = key.into();
        if let Some(slot) = self.items.iter_mut().find(|(k, _)| *k == key) {
            slot.1 = value;
        } else {
            self.items.push((key, value));
        }
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.items.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub fn contains(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    pub fn get_num(&self, key: &str) -> Option<f64> {
        self.get(key).and_then(Value::number)
    }

    pub fn get_str(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(Value::as_str)
    }

    pub fn get_bool(&self, key: &str) -> Option<bool> {
        self.get(key).and_then(Value::as_bool)
    }

    pub fn get_color(&self, key: &str) -> Option<u32> {
        self.get(key).and_then(Value::as_color)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.items.iter().map(|(k, v)| (k.as_str(), v))
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn remove(&mut self, key: &str) -> Option<Value> {
        let idx = self.items.iter().position(|(k, _)| k == key)?;
        Some(self.items.remove(idx).1)
    }

    pub fn merge_from(&mut self, other: &Attrs) {
        for (k, v) in &other.items {
            self.insert(k.clone(), v.clone());
        }
    }
}

impl FromIterator<(String, Value)> for Attrs {
    fn from_iter<T: IntoIterator<Item = (String, Value)>>(iter: T) -> Self {
        let mut a = Attrs::new();
        for (k, v) in iter {
            a.insert(k, v);
        }
        a
    }
}
