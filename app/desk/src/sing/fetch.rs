//! Bringing the singing program in, when the person asks for it: one file from one fixed place, checked against
//! the sum we name before anything of it is used, unpacked into the program's own data folder.
use super::sha::Sha256;
use crate::say::{Said, say, say_with};
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

/// What is fetched. A new version of the singing program is a change here, and a new trial of it.
pub struct Package {
    pub url: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
    /// How much room it takes once unpacked.
    pub unpacked: u64,
}

pub const PACKAGE: Package = Package {
    url: "https://github.com/chiakich/OpenUtau-chiaki/releases/download/v1.4.0/OpenUtau-Chiaki-win-x64-Portable.zip",
    bytes: 622_303_203,
    sha256: "e8599a54a44076b5ed879c0a8c410739bd8d69477363a2ffa3d5bb3c3a791c03",
    unpacked: 859_174_922,
};

/// Never more than this out of an archive, whatever it claims: a file from outside is data.
const MOST_UNPACKED: u64 = 3_000_000_000;

fn stopped() -> String {
    "stopped".to_string()
}

fn cannot(e: impl std::fmt::Display) -> String {
    say_with("No se pudo descargar el programa de canto.", "The singing program could not be downloaded.", e)
}

/// The system's own downloader. Windows has carried it since 2018; it follows the redirect of the source and
/// checks its certificates. `schemes` is "https" for the real thing.
fn curl() -> Option<PathBuf> {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from)?;
    Some(root.join("System32").join("curl.exe")).filter(|p| p.is_file())
}

/// What the downloader is told. Nothing of it comes from outside but the fixed address.
fn curl_args(url: &str, schemes: &str, bytes: u64, to: &Path) -> Vec<OsString> {
    let allowed = format!("={schemes}");
    // "--disable" must stand first: then no settings file of the person is read, which could name a proxy or switch
    // the check of certificates off. A source that does not answer within half a minute, or sends less than a
    // thousand bytes a second for a minute, is given up on: a download that stands still would never end by itself.
    let mut args: Vec<OsString> = ["--disable", "--connect-timeout", "30", "--speed-limit", "1000", "--speed-time", "60", "--location", "--fail", "--silent", "--show-error", "--proto", &allowed, "--proto-redir", &allowed, "--max-filesize", &bytes.to_string(), "--output"].iter().map(OsString::from).collect();
    args.extend([to.into(), url.into()]);
    args
}

/// Fetches `url` into `to`. `tell` gets the share that is there, of `bytes`.
pub fn download(url: &str, schemes: &str, bytes: u64, to: &Path, stop: &AtomicBool, tell: &mut dyn FnMut(f32)) -> Said<()> {
    let curl = curl().ok_or_else(|| say("Este Windows no trae la herramienta de descarga (curl). Descarga el archivo a mano y elige su carpeta.", "This Windows lacks its download tool (curl). Download the file by hand and choose its folder."))?;
    let _ = std::fs::remove_file(to);
    let mut command = std::process::Command::new(curl);
    command.args(curl_args(url, schemes, bytes, to));
    command.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped());
    let mut child = super::child::start(&mut command, false).map_err(cannot)?;
    let status = loop {
        if stop.load(Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(to);
            return Err(stopped());
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(e) => return Err(cannot(e)),
        }
        let there = std::fs::metadata(to).map_or(0, |m| m.len());
        tell((there as f32 / bytes.max(1) as f32).min(1.0));
        std::thread::sleep(Duration::from_millis(200));
    };
    if !status.success() {
        let mut why = String::new();
        if let Some(mut err) = child.stderr.take() {
            let _ = err.read_to_string(&mut why);
        }
        let _ = std::fs::remove_file(to);
        return Err(cannot(why.trim()));
    }
    Ok(())
}

/// The file's SHA-256 as hex.
pub fn sum(file: &Path, stop: &AtomicBool, tell: &mut dyn FnMut(f32)) -> Said<String> {
    let mut open = std::fs::File::open(file).map_err(cannot)?;
    let size = open.metadata().map_or(1, |m| m.len().max(1));
    let mut sha = Sha256::default();
    let mut buffer = vec![0u8; 1 << 20];
    let mut read = 0u64;
    loop {
        if stop.load(Relaxed) {
            return Err(stopped());
        }
        let n = open.read(&mut buffer).map_err(cannot)?;
        if n == 0 {
            return Ok(sha.hex());
        }
        sha.update(&buffer[..n]);
        read += n as u64;
        tell(read as f32 / size as f32);
    }
}

/// Unpacks an archive into `folder`, which must not exist. No entry leaves that folder, whatever its name says.
pub fn unpack(archive: &Path, folder: &Path, stop: &AtomicBool, tell: &mut dyn FnMut(f32)) -> Said<()> {
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(archive).map_err(cannot)?)).map_err(cannot)?;
    let total: u64 = (0..zip.len()).filter_map(|i| zip.by_index_raw(i).ok().map(|e| e.size())).sum();
    if total > MOST_UNPACKED {
        return Err(cannot("too large"));
    }
    std::fs::create_dir_all(folder).map_err(cannot)?;
    let mut done = 0u64;
    let mut buffer = vec![0u8; 1 << 20];
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(cannot)?;
        // `enclosed_name` gives nothing for "..", a drive or a root: such an entry is left out.
        let Some(inside) = entry.enclosed_name() else { continue };
        let target = folder.join(inside);
        if entry.is_dir() {
            std::fs::create_dir_all(&target).map_err(cannot)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(cannot)?;
        }
        let mut file = std::fs::File::create(&target).map_err(cannot)?;
        loop {
            if stop.load(Relaxed) {
                return Err(stopped());
            }
            let n = entry.read(&mut buffer).map_err(cannot)?;
            if n == 0 {
                break;
            }
            done += n as u64;
            // The sizes in the list are only what the archive says of itself.
            if done > MOST_UNPACKED {
                return Err(cannot("too large"));
            }
            file.write_all(&buffer[..n]).map_err(cannot)?;
            tell(done as f32 / total.max(1) as f32);
        }
    }
    Ok(())
}

/// The whole way: fetch, check, unpack, put in place. `home` is the singer's folder in the program's data;
/// the program ends up in `home/app`. On any failure and on a stop nothing new is left behind.
/// `tell` gets the step ("download", "check", "unpack") and the share of the whole.
pub fn install(package: &Package, schemes: &str, home: &Path, stop: &AtomicBool, tell: &mut dyn FnMut(&str, f32)) -> Said<()> {
    std::fs::create_dir_all(home).map_err(cannot)?;
    let archive = home.join("download.part");
    let fresh = home.join(format!("app.part-{}", std::process::id()));
    // An unpacking that a crash or a power cut ended left its folder under the number of a process that is gone:
    // hundreds of megabytes that nothing else would ever remove.
    for old in std::fs::read_dir(home).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("app.part-")) {
        let _ = std::fs::remove_dir_all(old.path());
    }
    let made = (|| {
        download(package.url, schemes, package.bytes, &archive, stop, &mut |x| tell("download", 0.8 * x))?;
        let size = std::fs::metadata(&archive).map_or(0, |m| m.len());
        let sum = if size == package.bytes { sum(&archive, stop, &mut |x| tell("check", 0.8 + 0.06 * x))? } else { String::new() };
        if sum != package.sha256 {
            return Err(say("El archivo descargado no es el que esperábamos, así que no se usó. Inténtalo otra vez más tarde.", "The downloaded file is not the one we expected, so it was not used. Try again later."));
        }
        unpack(&archive, &fresh, stop, &mut |x| tell("unpack", 0.86 + 0.14 * x))?;
        if super::program_in(&fresh).is_none() {
            return Err(cannot("no program inside"));
        }
        let place = home.join("app");
        let _ = std::fs::remove_dir_all(&place);
        std::fs::rename(&fresh, &place).map_err(cannot)
    })();
    let _ = std::fs::remove_file(&archive);
    if made.is_err() {
        let _ = std::fs::remove_dir_all(&fresh);
    }
    made
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("vodkadaw-fetch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("folder");
        folder
    }

    /// A small archive shaped like the real one, with one entry that tries to leave its folder.
    fn archive(at: &Path, program: bool) -> (u64, String) {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(at).expect("file"));
        let packed = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        if program {
            zip.start_file("current/OpenUtau.Cli.exe", packed).expect("entry");
            zip.write_all(&vec![7u8; 300_000]).expect("bytes");
        }
        zip.start_file("current/Singers/Voz/character.txt", packed).expect("entry");
        zip.write_all(b"name=Voz v1.0").expect("bytes");
        zip.start_file("../outside.txt", packed).expect("entry");
        zip.write_all(b"must never be written").expect("bytes");
        zip.finish().expect("zip");
        let never = AtomicBool::new(false);
        (std::fs::metadata(at).expect("file").len(), sum(at, &never, &mut |_| {}).expect("sum"))
    }

    #[test]
    fn the_downloader_reads_no_settings_of_the_person_and_gives_up_on_a_dead_line() {
        let args: Vec<String> = curl_args("https://example.org/a.zip", "https", 9, Path::new("C:/x/download.part")).iter().map(|a| a.to_string_lossy().into_owned()).collect();
        // A curl settings file in the person's folder could send the download through a proxy or switch the
        // certificate check off; "--disable" only counts as the very first argument.
        assert_eq!(args[0], "--disable");
        let pair = |name: &str| args.iter().position(|a| a == name).map(|i| args[i + 1].as_str());
        assert_eq!((pair("--connect-timeout"), pair("--speed-limit"), pair("--speed-time")), (Some("30"), Some("1000"), Some("60")));
        assert_eq!((pair("--proto"), pair("--proto-redir"), pair("--max-filesize"), pair("--output")), (Some("=https"), Some("=https"), Some("9"), Some("C:/x/download.part")));
        assert_eq!(args.last().map(String::as_str), Some("https://example.org/a.zip"));
    }

    fn url(file: &Path) -> &'static str {
        Box::leak(format!("file:///{}", file.to_string_lossy().replace('\\', "/")).into_boxed_str())
    }

    #[test]
    fn the_program_is_fetched_checked_and_unpacked_and_a_wrong_file_is_never_used() {
        crate::say::set_language("en");
        if curl().is_none() {
            return;
        }
        let dir = folder("install");
        let (bytes, sha) = archive(&dir.join("source.zip"), true);
        let sha: &'static str = Box::leak(sha.into_boxed_str());
        let home = dir.join("singer");
        let never = AtomicBool::new(false);
        let mut steps = Vec::new();
        let good = Package { url: url(&dir.join("source.zip")), bytes, sha256: sha, unpacked: 0 };
        // What an unpacking left that was cut short by a crash or a power cut: hundreds of megabytes under another
        // process's number, which nothing would ever remove.
        std::fs::create_dir_all(home.join("app.part-4321/current")).expect("folder");
        std::fs::write(home.join("app.part-4321/current/half.bin"), b"half").expect("file");
        std::fs::create_dir_all(home.join("app.part-1")).expect("folder");
        install(&good, "file", &home, &never, &mut |step, share| steps.push((step.to_string(), share))).expect("installed");
        assert!(!home.join("app.part-4321").exists() && !home.join("app.part-1").exists(), "old leftovers are gone");
        assert!(home.join("app/current/OpenUtau.Cli.exe").is_file() && home.join("app/current/Singers/Voz/character.txt").is_file());
        assert!(!dir.join("outside.txt").exists() && !home.join("outside.txt").exists(), "no entry leaves the folder");
        assert!(!home.join("download.part").exists(), "the archive is gone");
        assert!(steps.iter().any(|(s, _)| s == "unpack") && steps.windows(2).all(|w| w[0].1 <= w[1].1 + 1e-6), "{steps:?}");

        // Another sum than the one we name: nothing of it is unpacked, and what was there before stays.
        let wrong = Package { sha256: "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855", ..Package { url: good.url, bytes, sha256: sha, unpacked: 0 } };
        std::fs::write(home.join("app/mark.txt"), b"old").expect("mark");
        let said = install(&wrong, "file", &home, &never, &mut |_, _| {}).expect_err("refused");
        assert!(said.contains("not the one we expected"), "{said}");
        assert!(home.join("app/mark.txt").is_file() && !home.join("download.part").exists());
        assert_eq!(std::fs::read_dir(&home).expect("dir").count(), 1, "only the program from before is there");

        // The real source is https only: a file address is refused by the downloader itself.
        assert!(install(&good, "https", &home, &never, &mut |_, _| {}).is_err());
        // An archive without the program in it is not put in place; a stop leaves nothing.
        let (bytes, sha) = archive(&dir.join("empty.zip"), false);
        let empty = Package { url: url(&dir.join("empty.zip")), bytes, sha256: Box::leak(sha.into_boxed_str()), unpacked: 0 };
        assert!(install(&empty, "file", &home, &never, &mut |_, _| {}).is_err());
        let stop = AtomicBool::new(true);
        assert_eq!(install(&good, "file", &home, &stop, &mut |_, _| {}).expect_err("stopped"), "stopped");
        assert_eq!(std::fs::read_dir(&home).expect("dir").count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
