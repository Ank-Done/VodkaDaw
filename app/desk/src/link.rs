//! The door for Claude: a helper program on this computer (the MCP server, `app/mcp`) may ask the open program
//! for its song and hand a changed one back. Nothing else comes in here.
//!
//! It listens on this computer only (127.0.0.1, a port the system picks). Whoever connects must say a secret
//! first, which stands in `link.json` in the program's own data folder: other users of the computer cannot read
//! that folder, and a web page cannot read files at all. A browser that is sent to the port speaks HTTP, which is
//! no greeting, and is hung up on without an answer. After the greeting each line is one request and gets one line
//! back. What a request means is not decided here: the window program does that (`Desk`).
use crate::home::write_private;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::time::Duration;

/// The name of the file with port and secret, in the data folder.
pub const FILE: &str = "link.json";
/// The word a greeting must carry.
pub const HELLO: &str = "vodkadaw";
/// A whole project comes in one line. The biggest the screens allow is far smaller; a longer line ends the talk
/// before it is read to its end, so nobody can make the program hold what it will not use.
const LONGEST_LINE: u64 = 32 << 20;
/// A greeting is one short line, and all of it must be here this soon.
const GREETING: Duration = Duration::from_secs(3);
const GUESTS: u32 = 4;
/// Connections that have not said the secret yet.
const WAITING: u32 = 8;

/// Who answers the requests. `ask` may take seconds (the window is asked); it runs on the guest's own thread.
pub trait Desk: Send + Sync + 'static {
    fn ask(&self, request: Value) -> Result<Value, String>;
    /// A guest came or went: for the sign in the window.
    fn guests(&self, _now: u32) {}
}

pub struct Link {
    pub port: u16,
    door: Arc<Door>,
    file: PathBuf,
}

/// The switch. The program starts with the door shut: only the window knows whether the person left the switch
/// on, and until it has said so (`switch`), nothing is answered. So a link that was switched off is never on,
/// not even for the moment of starting.
#[derive(Default)]
struct Door {
    on: AtomicBool,
    said: AtomicBool,
}

impl Link {
    /// Starts listening and writes `link.json`. Requests are answered from `switch(true)` on.
    pub fn open(data: &Path, desk: Arc<dyn Desk>) -> std::io::Result<Link> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = listener.local_addr()?.port();
        let token = secret()?;
        std::fs::create_dir_all(data)?;
        let file = data.join(FILE);
        if !write_private(&file, json!({ "port": port, "token": token, "pid": std::process::id() }).to_string().as_bytes()) {
            return Err(std::io::Error::other("link.json could not be written"));
        }
        let door = Arc::new(Door::default());
        let (open, here, waiting) = (door.clone(), Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0)));
        std::thread::Builder::new().name("vodkadaw-link".into()).spawn(move || {
            for stream in listener.incoming().flatten() {
                // Bound to this computer already; asked again, as it costs nothing.
                // Whoever has not said the secret yet costs a thread: only a few may wait at once, the rest are hung up on.
                if !stream.peer_addr().is_ok_and(|a| a.ip().is_loopback()) || here.load(Relaxed) >= GUESTS || waiting.load(Relaxed) >= WAITING {
                    continue;
                }
                waiting.fetch_add(1, Relaxed);
                let (desk, token, open, here, waiting) = (desk.clone(), token.clone(), open.clone(), here.clone(), waiting.clone());
                let _ = std::thread::Builder::new().name("vodkadaw-guest".into()).spawn(move || {
                    let known = greeted(&stream, &token);
                    waiting.fetch_sub(1, Relaxed);
                    if known {
                        desk.guests(here.fetch_add(1, Relaxed) + 1);
                        serve(stream, &*desk, &open);
                        desk.guests(here.fetch_sub(1, Relaxed) - 1);
                    }
                });
            }
        })?;
        Ok(Link { port, door, file })
    }

    /// The switch in the window. Off: guests stay connected and every request is refused with a sentence.
    pub fn switch(&self, on: bool) {
        self.door.on.store(on, Relaxed);
        self.door.said.store(true, Relaxed);
    }
    pub fn is_on(&self) -> bool {
        self.door.on.load(Relaxed)
    }
    /// The program ends: the file goes, so nobody knocks on a port that another program may get next.
    pub fn close(&self) {
        let _ = std::fs::remove_file(&self.file);
    }
}

/// 32 bytes from the system's own source of chance, as hex.
fn secret() -> std::io::Result<String> {
    let mut bytes = [0u8; 32];
    #[cfg(windows)]
    {
        use windows_sys::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};
        // SAFETY: the buffer is ours and as long as we say.
        let status = unsafe { BCryptGenRandom(std::mem::zeroed(), bytes.as_mut_ptr(), bytes.len() as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
        if status != 0 {
            return Err(std::io::Error::other("the system gave no random numbers"));
        }
    }
    #[cfg(not(windows))]
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Compares all of both, so the time it takes says nothing about where they differ.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |all, (x, y)| all | (x ^ y)) == 0
}

/// The first line must be `{"hello":"vodkadaw","token":"..."}`, and all of it within three seconds: one deadline
/// for the whole line, so that a byte now and then does not keep the wait alive. Anything else, an HTTP request
/// above all, gets no answer.
fn greeted(stream: &TcpStream, token: &str) -> bool {
    let until = std::time::Instant::now() + GREETING;
    let mut line = Vec::with_capacity(160);
    let mut input = stream;
    while !line.contains(&b'\n') {
        let left = until.saturating_duration_since(std::time::Instant::now());
        let mut some = [0u8; 256];
        if left.is_zero() || line.len() > 600 || stream.set_read_timeout(Some(left)).is_err() {
            return false;
        }
        match input.read(&mut some) {
            Ok(n) if n > 0 => line.extend_from_slice(&some[..n]),
            _ => return false,
        }
    }
    // The greeting is the whole of what came: a guest waits for the answer before it asks.
    let ok = line.last() == Some(&b'\n') && serde_json::from_slice::<Value>(&line).ok().is_some_and(|v| v["hello"] == HELLO && v["token"].as_str().is_some_and(|t| same(t, token)));
    if ok {
        let _ = stream.set_read_timeout(None);
        let mut out = stream;
        return out.write_all(b"{\"ok\":\"vodkadaw\"}\n").is_ok();
    }
    false
}

fn serve(stream: TcpStream, desk: &dyn Desk, door: &Door) {
    let Ok(mut out) = stream.try_clone() else { return };
    let mut lines = BufReader::new(stream);
    loop {
        let mut line = String::new();
        match (&mut lines).take(LONGEST_LINE).read_line(&mut line) {
            Ok(n) if n > 0 && line.ends_with('\n') => {}
            _ => return,
        }
        let answer = match serde_json::from_str::<Value>(&line) {
            Ok(_) if !door.said.load(Relaxed) => Err("VodkaDaw is still starting: its window has not said yet whether Claude's link is switched on. Try again in a moment.".to_string()),
            Ok(_) if !door.on.load(Relaxed) => Err("The person has switched Claude's link off in VodkaDaw (the Claude button at the bottom of the window). Ask them to switch it on, or work on a project file instead.".to_string()),
            Ok(request) => desk.ask(request),
            Err(e) => Err(format!("This line is not JSON: {e}")),
        };
        let reply = match answer {
            Ok(value) => json!({ "ok": value }),
            Err(why) => json!({ "error": why }),
        };
        if out.write_all((reply.to_string() + "\n").as_bytes()).is_err() {
            return;
        }
    }
}

/// The guest's side: reads `link.json`, greets, and asks. Used by the MCP server and by the tests.
pub struct Guest {
    lines: BufReader<TcpStream>,
}

impl Guest {
    pub fn knock(data: &Path) -> Result<Guest, String> {
        let closed = || "VodkaDaw is not open (or it is an older version without the link). Open the program, or work on a project file: vodka_session with action \"new\" or \"open\".".to_string();
        let file: Value = std::fs::read(data.join(FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or_else(closed)?;
        let port = file["port"].as_u64().filter(|p| *p > 0 && *p < 65536).ok_or_else(closed)? as u16;
        let stream = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_secs(2)).map_err(|_| closed())?;
        let _ = stream.set_nodelay(true);
        let mut guest = Guest { lines: BufReader::new(stream) };
        guest.send(&json!({ "hello": HELLO, "token": file["token"] }))?;
        let _ = guest.lines.get_ref().set_read_timeout(Some(Duration::from_secs(3)));
        let hello = guest.line().map_err(|_| "VodkaDaw did not accept the greeting: another program may have its port. Close and open VodkaDaw again.".to_string())?;
        if hello["ok"] != HELLO {
            return Err("Something else than VodkaDaw answered on its port. Close and open VodkaDaw again.".to_string());
        }
        // The window may be asked, and a person may be turning a knob: generous, but never for ever.
        let _ = guest.lines.get_ref().set_read_timeout(Some(Duration::from_secs(60)));
        Ok(guest)
    }
    fn send(&mut self, what: &Value) -> Result<(), String> {
        self.lines.get_mut().write_all((what.to_string() + "\n").as_bytes()).map_err(|_| "The link to VodkaDaw broke: the program was closed. Open it again and call vodka_session with action \"live\".".to_string())
    }
    fn line(&mut self) -> Result<Value, String> {
        let mut line = String::new();
        match self.lines.read_line(&mut line) {
            Ok(n) if n > 0 => serde_json::from_str(&line).map_err(|e| format!("VodkaDaw answered something that is not JSON: {e}")),
            _ => Err("VodkaDaw did not answer: the program was closed or is busy. Call vodka_session with action \"live\" again.".to_string()),
        }
    }
    pub fn ask(&mut self, request: Value) -> Result<Value, String> {
        self.send(&request)?;
        let mut answer = self.line()?;
        match answer["error"].as_str() {
            Some(why) => Err(why.to_string()),
            None => Ok(answer["ok"].take()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Echo;
    impl Desk for Echo {
        fn ask(&self, request: Value) -> Result<Value, String> {
            if request["do"] == "fail" { Err("no".into()) } else { Ok(json!({ "you said": request })) }
        }
    }

    #[test]
    fn only_who_knows_the_secret_is_answered() {
        let data = std::env::temp_dir().join(format!("vodkadaw-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let link = Link::open(&data, Arc::new(Echo)).expect("link");
        link.switch(true);
        let read_all = |mut s: TcpStream| {
            let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
            let mut got = Vec::new();
            let _ = s.read_to_end(&mut got);
            got
        };

        // A web page that was sent here: no answer at all, whatever it claims to be.
        let mut page = TcpStream::connect((Ipv4Addr::LOCALHOST, link.port)).expect("connect");
        page.write_all(b"POST / HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: https://example.com\r\n\r\n{\"hello\":\"vodkadaw\"}\n").expect("write");
        assert!(read_all(page).is_empty(), "HTTP is no greeting");
        // The right word with a wrong secret.
        let mut wrong = TcpStream::connect((Ipv4Addr::LOCALHOST, link.port)).expect("connect");
        wrong.write_all(b"{\"hello\":\"vodkadaw\",\"token\":\"0000\"}\n").expect("write");
        assert!(read_all(wrong).is_empty(), "a wrong secret gets nothing");

        let mut guest = Guest::knock(&data).expect("the secret from the file opens");
        assert_eq!(guest.ask(json!({ "do": "get" })).expect("answer")["you said"]["do"], "get");
        assert_eq!(guest.ask(json!({ "do": "fail" })), Err("no".to_string()));
        link.switch(false);
        assert!(guest.ask(json!({ "do": "get" })).expect_err("switched off").contains("switched Claude's link off"));
        link.switch(true);
        assert!(guest.ask(json!({ "do": "get" })).is_ok());

        let token = std::fs::read_to_string(data.join(FILE)).expect("file");
        assert!(token.contains("\"token\"") && token.len() > 80, "64 hex digits of chance");
        link.close();
        assert!(!data.join(FILE).exists());
        assert!(Guest::knock(&data).err().expect("closed").contains("not open"));
        let _ = std::fs::remove_dir_all(&data);
    }

    fn door(name: &str) -> (std::path::PathBuf, Link) {
        let data = std::env::temp_dir().join(format!("vodkadaw-link-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        let link = Link::open(&data, Arc::new(Echo)).expect("link");
        (data, link)
    }
    /// Whether the other side hung up: a read that ends, not one that only finds nothing yet.
    fn hung_up(stream: &mut TcpStream) -> bool {
        let _ = stream.set_read_timeout(Some(Duration::from_millis(30)));
        matches!(stream.read(&mut [0u8; 8]), Ok(0)) || matches!(stream.read(&mut [0u8; 8]), Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset || e.kind() == std::io::ErrorKind::ConnectionAborted)
    }

    #[test]
    fn the_door_is_shut_until_the_window_says_the_switch_is_on() {
        let (data, link) = door("shut");
        assert!(!link.is_on(), "a person who switched it off must never find it on, not for a moment");
        let mut guest = Guest::knock(&data).expect("the greeting is taken");
        assert!(guest.ask(json!({ "do": "get" })).expect_err("shut").contains("still starting"));
        link.switch(true);
        assert!(guest.ask(json!({ "do": "get" })).is_ok());
        link.close();
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_greeting_has_three_seconds_in_all() {
        let (data, link) = door("slow");
        let mut slow = TcpStream::connect((Ipv4Addr::LOCALHOST, link.port)).expect("connect");
        let started = std::time::Instant::now();
        // A byte now and then keeps a wait for each byte alive for ever; the whole greeting has one deadline.
        while started.elapsed() < Duration::from_secs(8) && !hung_up(&mut slow) {
            let _ = slow.write_all(b" ");
            std::thread::sleep(Duration::from_millis(300));
        }
        assert!(started.elapsed() < Duration::from_secs(5), "still listening after {:?}", started.elapsed());
        link.close();
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn strangers_who_say_nothing_are_few_and_do_not_keep_the_guest_out() {
        let (data, link) = door("many");
        link.switch(true);
        let mut silent: Vec<TcpStream> = (0..40).map(|_| TcpStream::connect((Ipv4Addr::LOCALHOST, link.port)).expect("connect")).collect();
        std::thread::sleep(Duration::from_millis(400));
        let mut waiting = 0;
        for stream in silent.iter_mut() {
            waiting += usize::from(!hung_up(stream));
        }
        assert!(waiting <= WAITING as usize, "{waiting} connections that said nothing are kept waiting");
        drop(silent);
        std::thread::sleep(Duration::from_millis(300));
        let mut guest = Guest::knock(&data).expect("who knows the secret comes in");
        assert!(guest.ask(json!({ "do": "get" })).is_ok());
        link.close();
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_line_of_more_than_32_mb_ends_the_talk() {
        let (data, link) = door("long");
        link.switch(true);
        let mut guest = Guest::knock(&data).expect("guest");
        let chunk = vec![b'a'; 1 << 20];
        for _ in 0..33 {
            if guest.lines.get_mut().write_all(&chunk).is_err() {
                break;
            }
        }
        let _ = guest.lines.get_mut().write_all(b"\n");
        assert!(guest.line().is_err(), "a line that long is not read to its end, and not answered");
        link.close();
        let _ = std::fs::remove_dir_all(&data);
    }

    #[cfg(unix)]
    #[test]
    fn only_the_owner_may_read_the_secret() {
        use std::os::unix::fs::PermissionsExt;
        let (data, link) = door("mode");
        let mode = std::fs::metadata(data.join(FILE)).expect("file").permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        link.close();
        let _ = std::fs::remove_dir_all(&data);
    }
}
