//! Giá trị của biến và trường bản tin.

use crate::{tr, ts};
use serde_json::Value as Json;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Int(i128),
    Float(f64),
    Text(String),
    Bytes(Vec<u8>),
}

impl Value {
    pub fn from_json(v: &Json) -> Result<Self, String> {
        match v {
            Json::Number(n) => Ok(match n.as_i128() {
                Some(i) => Value::Int(i),
                None => Value::Float(n.as_f64().ok_or(ts!("số không hợp lệ", "invalid number", "数字无效"))?),
            }),
            Json::String(s) => Ok(Value::Text(s.clone())),
            Json::Bool(b) => Ok(Value::Int(*b as i128)),
            _ => Err(tr!("giá trị phải là số hoặc chuỗi, không phải {v}", "the value must be a number or text, not {v}", "值必须是数字或字符串，而不是 {v}")),
        }
    }

    /// Đọc chữ người dùng gõ, giữ kiểu số nếu giá trị cũ là số.
    pub fn parse_like(old: &Value, text: &str) -> Result<Self, String> {
        match old {
            Value::Int(_) | Value::Float(_) => number(text).ok_or(tr!("'{text}' không phải là số", "'{text}' is not a number", "'{text}' 不是数字")),
            Value::Text(_) => Ok(Value::Text(text.into())),
            Value::Bytes(_) => parse_hex(text).map(Value::Bytes),
        }
    }

    pub fn as_int(&self) -> Option<i128> {
        match self {
            Value::Int(i) => Some(*i),
            Value::Float(f) if f.fract() == 0.0 && f.abs() < 1e30 => Some(*f as i128),
            Value::Text(s) => number(s)?.int_only(),
            _ => None,
        }
    }

    pub fn as_float(&self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(*i as f64),
            Value::Float(f) => Some(*f),
            Value::Text(s) => number(s)?.as_float(),
            Value::Bytes(_) => None,
        }
    }

    fn int_only(self) -> Option<i128> {
        if let Value::Int(i) = self { Some(i) } else { None }
    }

    /// So sánh theo số khi cả hai đều là số, ngược lại so theo chữ.
    pub fn compare(&self, other: &Value) -> Option<std::cmp::Ordering> {
        if let (Value::Int(a), Value::Int(b)) = (self, other) {
            return Some(a.cmp(b));
        }
        match (self.as_float(), other.as_float()) {
            (Some(a), Some(b)) => a.partial_cmp(&b),
            _ => Some(self.to_string().cmp(&other.to_string())),
        }
    }
}

fn number(s: &str) -> Option<Value> {
    let s = s.trim();
    if let Ok(i) = s.parse() {
        return Some(Value::Int(i));
    }
    s.parse::<f64>().ok().filter(|f| f.is_finite()).map(Value::Float)
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Value::Int(i) => write!(f, "{i}"),
            Value::Float(x) => write!(f, "{x}"),
            Value::Text(s) => f.write_str(s),
            Value::Bytes(b) => f.write_str(&hex(b)),
        }
    }
}

/// Hằng số, hoặc tham chiếu "$tên". Viết "$$" để có ký tự "$" ở đầu.
#[derive(Debug, Clone, PartialEq)]
pub enum Operand {
    Literal(Value),
    Ref(String),
}

impl Operand {
    pub fn from_json(v: &Json) -> Result<Self, String> {
        if let Json::String(s) = v
            && let Some(rest) = s.strip_prefix('$')
        {
            return Ok(match rest {
                "" => return Err(ts!("thiếu tên biến sau '$'", "the variable name after '$' is missing", "'$' 后缺少变量名").into()),
                r if r.starts_with('$') => Operand::Literal(Value::Text(r.into())),
                r => Operand::Ref(r.into()),
            });
        }
        Value::from_json(v).map(Operand::Literal)
    }
}

/// Bỏ ký tự điều khiển khỏi chữ có thể tới từ máy khác, để nó không điều khiển được màn hình dòng lệnh.
pub fn one_line(s: &str) -> String {
    s.chars().map(|c| if c.is_control() { '.' } else { c }).collect()
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ")
}

pub fn parse_hex(s: &str) -> Result<Vec<u8>, String> {
    let digits: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).collect();
    let err = || tr!("'{s}' không phải chuỗi hex hợp lệ, ví dụ đúng: \"0D 0A\"", "'{s}' is not valid hex, a correct example: \"0D 0A\"", "'{s}' 不是有效的十六进制，正确示例：\"0D 0A\"");
    if !digits.len().is_multiple_of(2) {
        return Err(err());
    }
    digits
        .chunks(2)
        .map(|p| Some((p[0].to_digit(16)? * 16 + p[1].to_digit(16)?) as u8))
        .collect::<Option<_>>()
        .ok_or_else(err)
}
