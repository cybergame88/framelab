//! Cổng COM ở máy khác qua RFC 2217 (Telnet COM Port Control), như hub4com và ser2net cung cấp.
//! Không mã hoá và không xác thực, nên chỉ dùng trong mạng nội bộ hoặc VPN.

use crate::link::{Control, Hub, Line, LinkEvent, Once, Out, Pacer};
use framelab_core::config::Rfc2217;
use framelab_core::{LogEvent, tr};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::{Notify, watch};
use tokio::time::{Instant, sleep, sleep_until, timeout};

const IAC: u8 = 255;
const DONT: u8 = 254;
const DO: u8 = 253;
const WONT: u8 = 252;
const WILL: u8 = 251;
const SB: u8 = 250;
const SE: u8 = 240;

const BINARY: u8 = 0;
const SUPPRESS_GO_AHEAD: u8 = 3;
const COM_PORT: u8 = 44;

const SET_BAUD: u8 = 1;
const SET_DATA: u8 = 2;
const SET_PARITY: u8 = 3;
const SET_STOP: u8 = 4;
const SET_CONTROL: u8 = 5;

/// Máy chủ trả lời thương lượng chậm hơn mức này thì coi như không hỗ trợ RFC 2217.
const NEGOTIATE: Duration = Duration::from_secs(3);
const STALL: Duration = Duration::from_secs(5);

#[derive(Debug, PartialEq)]
enum Event {
    Data(Vec<u8>),
    /// DO, DONT, WILL, WONT và lựa chọn
    Option(u8, u8),
    /// Phần thương lượng con, đã bỏ byte thoát
    Sub(Vec<u8>),
}

#[derive(Default)]
struct Parser {
    state: State,
    sub: Vec<u8>,
}

#[derive(Default, Clone, Copy)]
enum State {
    #[default]
    Data,
    Iac,
    Option(u8),
    Sub,
    SubIac,
}

impl Parser {
    fn push(&mut self, input: &[u8]) -> Vec<Event> {
        let mut out = Vec::new();
        let mut data = Vec::new();
        for &b in input {
            let event = match (self.state, b) {
                (State::Data, IAC) => {
                    self.state = State::Iac;
                    continue;
                }
                (State::Data, _) => {
                    data.push(b);
                    continue;
                }
                (State::Iac, IAC) => {
                    self.state = State::Data;
                    data.push(IAC);
                    continue;
                }
                (State::Iac, WILL..=DONT) => {
                    self.state = State::Option(b);
                    continue;
                }
                (State::Iac, SB) => {
                    self.state = State::Sub;
                    self.sub.clear();
                    continue;
                }
                (State::Iac, _) => {
                    self.state = State::Data; // NOP và các lệnh không có tham số
                    continue;
                }
                (State::Option(verb), _) => {
                    self.state = State::Data;
                    Event::Option(verb, b)
                }
                (State::Sub, IAC) => {
                    self.state = State::SubIac;
                    continue;
                }
                (State::SubIac, SE) => {
                    self.state = State::Data;
                    Event::Sub(std::mem::take(&mut self.sub))
                }
                (State::Sub | State::SubIac, _) => {
                    self.state = State::Sub;
                    if self.sub.len() < 256 {
                        self.sub.push(b);
                    }
                    continue;
                }
            };
            if !data.is_empty() {
                out.push(Event::Data(std::mem::take(&mut data)));
            }
            out.push(event);
        }
        if !data.is_empty() {
            out.push(Event::Data(data));
        }
        out
    }
}

fn escape(out: &mut Vec<u8>, bytes: &[u8]) {
    for &b in bytes {
        out.push(b);
        if b == IAC {
            out.push(IAC);
        }
    }
}

fn command(out: &mut Vec<u8>, code: u8, value: &[u8]) {
    out.extend([IAC, SB, COM_PORT, code]);
    escape(out, value);
    out.extend([IAC, SE]);
}

fn set_line(out: &mut Vec<u8>, l: &Line) {
    command(out, SET_BAUD, &l.baud.to_be_bytes());
    command(out, SET_DATA, &[l.data_bits]);
    command(out, SET_PARITY, &[l.parity + 1]);
    command(out, SET_STOP, &[match l.stop {
        1 => 3, // 1.5 bit
        2 => 2,
        _ => 1,
    }]);
}

fn set_signals(out: &mut Vec<u8>, dtr: bool, rts: bool) {
    command(out, SET_CONTROL, &[if dtr { 8 } else { 9 }]);
    command(out, SET_CONTROL, &[if rts { 11 } else { 12 }]);
}

/// Giữ kết nối, và nối lại mỗi khi mất.
pub async fn run(cfg: Rfc2217, hub: Hub) {
    let mut once = Once::default();
    loop {
        match TcpStream::connect(&cfg.connect).await {
            Ok(s) => {
                once.clear();
                session(s, &cfg, &hub).await;
            }
            Err(e) => once.report(&hub.log, tr!("Chưa kết nối được {}, sẽ thử lại: {e}", "Not connected to {} yet, will retry: {e}", "尚未连接到 {}，将重试：{e}", cfg.connect)),
        }
        sleep(Duration::from_millis(cfg.reconnect_ms.max(10))).await;
    }
}

/// Phát hiện mất mạng cả khi không có dữ liệu: im lặng quá khoảng 5 giây thì kết nối bị cắt.
fn watch_network(s: &TcpStream) {
    let k = socket2::TcpKeepalive::new().with_time(Duration::from_secs(2)).with_interval(Duration::from_secs(1)).with_retries(3);
    let _ = socket2::SockRef::from(s).set_tcp_keepalive(&k);
}

async fn session(stream: TcpStream, cfg: &Rfc2217, hub: &Hub) {
    let _ = stream.set_nodelay(true);
    watch_network(&stream);
    let name = format!("rfc2217 {}", cfg.connect);
    let (mut r, mut w) = stream.into_split();
    let hello = [IAC, WILL, COM_PORT, IAC, WILL, BINARY, IAC, DO, BINARY, IAC, WILL, SUPPRESS_GO_AHEAD, IAC, DO, SUPPRESS_GO_AHEAD];
    if w.write_all(&hello).await.is_err() {
        return;
    }
    let (id, conn, mut queue) = hub.conn(name.clone(), false);
    let mut conn = Some(conn);
    let (support_tx, mut support) = watch::channel(None);
    let (answer_tx, mut answers) = tokio::sync::mpsc::unbounded_channel::<[u8; 3]>();
    // Phần mềm chỉ được nối vào sau khi cổng đã có đúng thông số.
    let ready = Notify::new();

    let read = async {
        let mut parser = Parser::default();
        let mut buf = vec![0; 4096];
        let mut early = Vec::new();
        loop {
            let n = tokio::select! {
                biased;
                _ = ready.notified(), if conn.is_some() => {
                    hub.send(LinkEvent::Opened(id, conn.take().expect("vừa kiểm tra"))).await;
                    if !early.is_empty() {
                        hub.send(LinkEvent::Data(id, std::mem::take(&mut early))).await;
                    }
                    continue;
                }
                n = r.read(&mut buf) => match n {
                    Ok(0) | Err(_) => return,
                    Ok(n) => n,
                },
            };
            for e in parser.push(&buf[..n]) {
                match e {
                    Event::Data(b) if conn.is_some() => early.extend(b),
                    Event::Data(b) => hub.send(LinkEvent::Data(id, b)).await,
                    Event::Option(DO, COM_PORT) => _ = support_tx.send_replace(Some(true)),
                    Event::Option(DONT, COM_PORT) => _ = support_tx.send_replace(Some(false)),
                    // Mục mình đã đề nghị thì không trả lời lại; mục lạ thì từ chối.
                    Event::Option(DO | DONT | WILL | WONT, BINARY | SUPPRESS_GO_AHEAD | COM_PORT) => {}
                    Event::Option(DO, o) => _ = answer_tx.send([IAC, WONT, o]),
                    Event::Option(WILL, o) => _ = answer_tx.send([IAC, DONT, o]),
                    // Các xác nhận thông số và thông báo tín hiệu modem không cần xử lý.
                    Event::Option(..) | Event::Sub(_) => {}
                }
            }
        }
    };

    let write = async {
        let mut send = async |bytes: &[u8]| match timeout(STALL, w.write_all(bytes)).await {
            Ok(r) => r.is_ok(),
            Err(_) => {
                hub.log.send(LogEvent::Error(tr!("{name} không đọc dữ liệu, ngắt kết nối", "{name} is not reading data, disconnected", "{name} 未读取数据，已断开连接")));
                false
            }
        };
        let _ = timeout(NEGOTIATE, support.changed()).await;
        let supported = *support.borrow() == Some(true);
        let mut line = Line::of(&cfg.serial());
        if supported {
            let mut out = Vec::new();
            set_line(&mut out, &line);
            // 1: không dùng điều khiển luồng
            command(&mut out, SET_CONTROL, &[1]);
            set_signals(&mut out, cfg.dtr, cfg.rts);
            if !send(&out).await {
                return;
            }
        } else {
            hub.log.send(LogEvent::Error(tr!(
                "{name} không hỗ trợ RFC 2217: chỉ truyền được dữ liệu, không đổi được baud và DTR/RTS",
                "{name} does not support RFC 2217: data only, baud and DTR/RTS cannot be changed",
                "{name} 不支持 RFC 2217：只能传输数据，无法更改 baud 和 DTR/RTS"
            )));
        }
        ready.notify_one();
        let mut sent = Pacer(Instant::now());
        loop {
            let mut out = Vec::new();
            tokio::select! {
                Some(a) = answers.recv() => out.extend(a),
                o = queue.recv() => match o {
                    None => break,
                    Some(Out::Data(b)) => {
                        sent.add(line.duration(b.len()));
                        escape(&mut out, &b);
                    }
                    Some(Out::Control(_)) if !supported => continue,
                    Some(Out::Control(Control::Line(new))) if new == line => continue,
                    Some(Out::Control(Control::Line(new))) => {
                        // Máy chủ đổi baud ngay khi nhận, nên byte cũ phải đi hết trước.
                        sleep_until(sent.0 + Duration::from_millis(20)).await;
                        line = new;
                        set_line(&mut out, &line);
                        hub.log.send(LogEvent::Note(tr!("{name} đổi sang {new}", "{name} changed to {new}", "{name} 已改为 {new}")));
                    }
                    Some(Out::Control(Control::Signals(dtr, rts))) => set_signals(&mut out, dtr, rts),
                },
            }
            if !send(&out).await {
                return;
            }
        }
        sleep_until(sent.0 + Duration::from_millis(20)).await;
        let _ = w.shutdown().await;
    };
    tokio::select! {
        _ = read => {}
        _ = write => {}
    }
    hub.send(LinkEvent::Closed(id)).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_split_and_escaped_input() {
        let input = [b'a', IAC, IAC, b'b', IAC, DO, COM_PORT, IAC, SB, COM_PORT, 101, 0, IAC, IAC, IAC, SE, b'c', IAC, 241, b'd'];
        let expected = [
            Event::Data(vec![b'a', IAC, b'b']),
            Event::Option(DO, COM_PORT),
            Event::Sub(vec![COM_PORT, 101, 0, IAC]),
            Event::Data(b"cd".to_vec()),
        ];
        assert_eq!(Parser::default().push(&input), expected);
        // Từng byte một: nội dung phải như nhau.
        let mut p = Parser::default();
        let mut data = Vec::new();
        let mut rest = Vec::new();
        for b in input {
            for e in p.push(&[b]) {
                if let Event::Data(d) = e { data.extend(d) } else { rest.push(e) }
            }
        }
        assert_eq!(data, [b'a', IAC, b'b', b'c', b'd']);
        assert_eq!(rest, expected[1..3]);
    }

    #[test]
    fn escapes_values() {
        let mut out = Vec::new();
        command(&mut out, SET_BAUD, &0xFF00u32.to_be_bytes());
        assert_eq!(out, [IAC, SB, COM_PORT, 1, 0, 0, IAC, IAC, 0, IAC, SE]);
    }
}
