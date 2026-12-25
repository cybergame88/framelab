//! Bản tin dạng danh sách lệnh: `cờ Tag Tên Giá-trị [, Tên Giá-trị] [; Tag ...]`.
//! Phản hồi lặp lại từng lệnh kèm byte trạng thái.

use crate::tr;
use crate::config::Syntax;
use indexmap::IndexMap;

#[derive(Debug)]
pub struct CommandSet {
    pub syntax: Syntax,
    pub ok: String,
    pub bad_value: String,
    pub unknown: String,
    /// Theo thứ tự khai báo; đó cũng là thứ tự trả về khi hỏi cả nhóm.
    pub parameters: IndexMap<String, Parameter>,
}

#[derive(Debug)]
pub struct Parameter {
    pub default: String,
    pub kind: Kind,
    pub listed: bool,
}

#[derive(Debug)]
pub enum Kind {
    /// Các khoảng [thấp, cao] và chuỗi gốc để trả lời truy vấn.
    Range(Vec<(u64, u64)>, String),
    Hex(usize),
    Info,
    Reset,
}

pub fn parse_range(spec: &str) -> Result<Vec<(u64, u64)>, String> {
    spec.split('|')
        .map(|part| {
            let (lo, hi) = part.split_once('-').unwrap_or((part, part));
            let r = (lo.parse().ok()?, hi.parse().ok()?);
            (r.0 <= r.1).then_some(r)
        })
        .collect::<Option<_>>()
        .ok_or(tr!("range '{spec}' không hợp lệ, ví dụ đúng: \"0|2-4|7\"", "range '{spec}' is not valid, a correct example: \"0|2-4|7\"", "range '{spec}' 无效，正确示例：\"0|2-4|7\""))
}

impl Kind {
    pub fn accepts(&self, v: &str) -> bool {
        match self {
            Kind::Range(ranges, _) => {
                // EM27 thật từ chối "01", nên số có 0 ở đầu là sai.
                let plain = v.bytes().all(|b| b.is_ascii_digit()) && (v == "0" || !v.starts_with('0'));
                let n = if plain { v.parse::<u64>().ok() } else { None };
                n.is_some_and(|n| ranges.iter().any(|r| (r.0..=r.1).contains(&n)))
            }
            Kind::Hex(max) => {
                v.len().is_multiple_of(2) && v.len() / 2 <= *max && v.bytes().all(|b| b.is_ascii_hexdigit())
            }
            Kind::Info | Kind::Reset => v.is_empty(),
        }
    }
}

/// Giá trị hiện tại và giá trị đã lưu vĩnh viễn.
#[derive(Debug, Clone)]
pub struct Store {
    pub current: IndexMap<String, String>,
    pub saved: IndexMap<String, String>,
}

impl Store {
    pub fn new(set: &CommandSet) -> Self {
        let d: IndexMap<_, _> = set.parameters.iter().map(|(k, p)| (k.clone(), p.default.clone())).collect();
        Self { current: d.clone(), saved: d }
    }

    /// Mất nguồn: thiết lập tạm thời bị huỷ.
    pub fn restart(&mut self) {
        self.current = self.saved.clone();
    }
}

/// Phản hồi, và các tham số vừa được đặt kèm giá trị.
pub type Executed = (Vec<u8>, Vec<(String, String)>);

impl CommandSet {
    /// None nếu khung không phải lệnh.
    pub fn execute(&self, store: &mut Store, frame: &[u8]) -> Option<Executed> {
        let s = &self.syntax;
        // Mỗi byte thành một ký tự, để lặp lại nguyên vẹn mọi byte nhận được.
        let body: String = frame.iter().map(|&b| b as char).collect();
        let flag = body.chars().next().filter(|c| *c == s.permanent || *c == s.temporary)?;
        let mut reply = String::from(flag);
        let mut changes = Vec::new();
        for (g, group) in body[flag.len_utf8()..].split(s.group_separator).enumerate() {
            if g > 0 {
                reply.push(s.group_separator);
            }
            let mut tag = "";
            for (i, item) in group.split(s.item_separator).enumerate() {
                let rest = if i == 0 {
                    let (t, r) = split_chars(item, s.tag_length).unwrap_or((item, ""));
                    tag = t;
                    reply.push_str(t);
                    r
                } else {
                    reply.push(s.item_separator);
                    item
                };
                reply.push_str(&self.item(store, tag, rest, flag == s.permanent, &mut changes));
            }
        }
        Some((reply.chars().map(|c| c as u8).collect(), changes))
    }

    fn item(
        &self,
        store: &mut Store,
        tag: &str,
        rest: &str,
        permanent: bool,
        changes: &mut Vec<(String, String)>,
    ) -> String {
        let s = &self.syntax;
        let queries = [s.query_current, s.query_default, s.query_range];
        let query = |t: &str| {
            let mut c = t.chars();
            c.next().filter(|q| queries.contains(q) && c.next().is_none())
        };
        let answer = |store: &Store, name: &str, p: &Parameter, q: char| {
            // Máy thật trả giá trị rỗng khi hỏi mục thông tin bằng '*' hay '^'.
            if matches!(p.kind, Kind::Info) {
                return String::new();
            }
            if q == s.query_current {
                return store.current[name].clone();
            }
            match &p.kind {
                Kind::Range(_, spec) if q == s.query_range => spec.clone(),
                Kind::Hex(_) if q == s.query_range => "00-FF".into(),
                _ => p.default.clone(),
            }
        };
        if let Some(q) = query(rest) {
            let all: Vec<_> = self
                .parameters
                .iter()
                .filter(|(name, p)| p.listed && name.starts_with(tag))
                .map(|(name, p)| format!("{}{}{}", &name[tag.len()..], answer(store, name, p, q), self.ok))
                .collect();
            return if all.is_empty() {
                self.unknown.clone()
            } else {
                all.join(&s.item_separator.to_string())
            };
        }
        let unknown = || format!("{}{}", rest.trim_end_matches(queries), self.unknown);
        let Some((sub, data)) = split_chars(rest, s.name_length) else { return unknown() };
        let Some((name, p)) = self.parameters.get_key_value(&format!("{tag}{sub}")) else { return unknown() };
        // Lệnh khôi phục chỉ được nhận khi gửi đúng nguyên tên.
        if matches!(p.kind, Kind::Reset) && !data.is_empty() {
            return unknown();
        }
        if let Some(q) = query(data) {
            return format!("{sub}{}{}", answer(store, name, p, q), self.ok);
        }
        if !p.kind.accepts(data) {
            return format!("{rest}{}", self.bad_value);
        }
        match p.kind {
            Kind::Info => return format!("{sub}{}{}", p.default, self.ok),
            Kind::Reset => *store = Store::new(self),
            _ => {
                store.current.insert(name.clone(), data.into());
                if permanent {
                    store.saved.insert(name.clone(), data.into());
                }
            }
        }
        changes.push((name.clone(), data.into()));
        format!("{rest}{}", self.ok)
    }
}

/// Tách `n` ký tự đầu; None nếu không đủ.
fn split_chars(s: &str, n: usize) -> Option<(&str, &str)> {
    match s.char_indices().nth(n) {
        Some((i, _)) => Some(s.split_at(i)),
        None => (s.chars().count() == n).then_some((s, "")),
    }
}
