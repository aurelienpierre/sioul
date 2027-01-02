// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The official list of France's medicines fetched once a month
//! (`sioul_core::medicine_list`, docs/supplies.md, "A box's name"): its two
//! files asked whole, one after the other, over https alone (redirects
//! included), each request a line of the connection log. What leaves the
//! device: two addresses that are the same for everyone, Sioul's name and
//! version, and the device's IP address; never a box's code. Files that do
//! not read as the list, or a site that does not answer, change nothing.

use crate::http::{Policy, Said};
use sioul_core::medicine_list::{self as list, Edition};
use std::io::Read;
use std::path::Path;
use std::time::Duration;

/// A file longer than this is not the list's (4 MB in January 2027).
const LARGEST: u64 = 32 << 20;

pub(crate) fn agent() -> ureq::Agent {
    let policy = Policy::new().timeout_connect(Some(Duration::from_secs(30))).timeout_global(Some(Duration::from_secs(600))).http_status_as_error(false).https_only(!cfg!(test)).max_redirects(3);
    // The tests' stand-in is on this computer.
    crate::http::agent(Said::new("medicine-names"), if cfg!(test) { policy } else { policy.public_only() })
}

/// The list at `address` (the folder of its two files) read on `today`, put in
/// the place of the one at `path` when it is good (`list::renew`); the one
/// there stays otherwise, and the answer says why. Off the window's thread.
pub fn renew(address: &str, path: &Path, today: jiff::civil::Date) -> Result<Edition, String> {
    if !address.starts_with("https://") {
        return Err("the medicines' list is asked for over https alone".into());
    }
    renew_at(address, path, today)
}

/// A file read whole, its length counted as it comes out of any unpacking (none is asked for).
fn read_capped(reader: impl Read) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    reader.take(LARGEST + 1).read_to_end(&mut body).map_err(|e| e.to_string())?;
    if body.len() as u64 > LARGEST { Err("too large".into()) } else { Ok(body) }
}

fn renew_at(address: &str, path: &Path, today: jiff::civil::Date) -> Result<Edition, String> {
    let agent = agent();
    let file = |name: &str| -> Result<Vec<u8>, String> {
        let mut answer = agent.get(&format!("{}/{name}", address.trim_end_matches('/'))).header("User-Agent", crate::suggest::AGENT).header("Accept-Encoding", "identity").call().map_err(|e| format!("{name}: {e}"))?;
        match answer.status().as_u16() {
            200 => read_capped(answer.body_mut().as_reader()).map_err(|e| format!("{name}: {e}")),
            other => Err(format!("{name}: {other}")),
        }
    };
    let (medicines, boxes) = (file(list::FILES[0])?, file(list::FILES[1])?);
    let made = list::renew(path, &medicines, &boxes, today);
    if !matches!(made, Err(list::Refused::Write(_))) {
        list::renewed(path, today);
    }
    made.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sioul_core::medicine_list::stand_in::{files, same};
    use std::io::Write;

    /// A stand-in site that answers each of `answers` in turn, and gives back the requests it read.
    fn site(answers: Vec<(&'static str, Vec<u8>)>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/download/file/", listener.local_addr().unwrap());
        let served = std::thread::spawn(move || {
            answers
                .into_iter()
                .map(|(status, body)| {
                    let (mut stream, _) = listener.accept().unwrap();
                    stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                    let mut request = vec![0u8; 8192];
                    let n = stream.read(&mut request).unwrap();
                    write!(stream, "HTTP/1.1 {status}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).unwrap();
                    let _ = stream.write_all(&body);
                    String::from_utf8_lossy(&request[..n]).to_string()
                })
                .collect()
        });
        (address, served)
    }

    fn state(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("sioul-medicine-list-sync-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// Two requests, the same for everyone, and the list in use is the new one.
    #[test]
    fn the_whole_list_is_fetched_and_nothing_of_a_box_leaves() {
        let dir = state("whole");
        let path = list::path_in(&dir);
        let (medicines, boxes) = files(0, same);
        let (address, served) = site(vec![("200 OK", medicines), ("200 OK", boxes)]);
        let today: jiff::civil::Date = "2027-02-03".parse().unwrap();
        let edition = renew_at(&address, &path, today).unwrap();
        assert_eq!((edition.day, list::edition(&path)), (today, Some(edition)));
        assert!(!list::take_turn(&path, today), "the next one in a month");
        let requests = served.join().unwrap();
        let asked: Vec<&str> = requests.iter().map(|r| r.lines().next().unwrap()).collect();
        assert_eq!(asked, ["GET /download/file/CIS_bdpm.txt HTTP/1.1", "GET /download/file/CIS_CIP_bdpm.txt HTTP/1.1"]);
        for request in &requests {
            let request = request.to_lowercase();
            assert!(request.contains("user-agent: sioul/") && !request.contains("cookie") && !request.contains("3400"), "{request}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A site that is gone, answers with a page, or cuts a file short: the list in use stays.
    #[test]
    fn a_failure_keeps_the_list_there_is() {
        let dir = state("kept");
        let path = list::path_in(&dir);
        let (before, (medicines, boxes)) = (list::edition(&path), files(0, same));
        let today: jiff::civil::Date = "2027-02-03".parse().unwrap();
        let page = b"<html>This site is closed</html>".to_vec();
        for answers in [vec![("404 Not Found", page.clone())], vec![("200 OK", page.clone()), ("200 OK", page.clone())], vec![("200 OK", medicines.clone()), ("503 Service Unavailable", page.clone())], vec![("200 OK", medicines), ("200 OK", boxes[..boxes.len() / 2].to_vec())]] {
            let (address, served) = site(answers);
            assert!(renew_at(&address, &path, today).is_err());
            served.join().unwrap();
            assert!(list::edition(&path) == before && !path.exists());
        }
        assert!(renew_at("http://127.0.0.1:9/never", &path, today).is_err(), "no answer");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A small packed answer never becomes a large one in memory, and none is asked for; files that are not the list are not
    /// asked for again before a month, a site that does not answer before three days.
    #[test]
    fn a_packed_or_refused_answer_waits() {
        let dir = state("packed");
        let path = list::path_in(&dir);
        let today: jiff::civil::Date = "2027-02-03".parse().unwrap();
        let mut packer = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
        std::io::copy(&mut std::io::repeat(b'a').take(LARGEST * 2), &mut packer).unwrap();
        let packed = packer.finish().unwrap();
        assert!((packed.len() as u64) < LARGEST / 100);
        let (address, served) = site(vec![("200 OK\r\nContent-Encoding: gzip", packed)]);
        let said = renew_at(&address, &path, today).unwrap_err();
        assert!(said.ends_with("too large"), "{said}");
        assert!(served.join().unwrap()[0].to_lowercase().contains("accept-encoding: identity"));
        assert!(!list::waits(&path, today), "a site's fault: the turn's own three days hold");
        let page = b"<html>This site is closed</html>".to_vec();
        let (address, served) = site(vec![("200 OK", page.clone()), ("200 OK", page)]);
        assert!(renew_at(&address, &path, today).is_err());
        served.join().unwrap();
        assert!(list::waits(&path, today.checked_add(jiff::Span::new().days(list::DAYS - 1)).unwrap()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An address that is not https is asked nothing.
    #[test]
    fn https_alone() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = format!("http://{}/", listener.local_addr().unwrap());
        assert!(renew(&address, &list::path_in(&state("https")), "2027-02-03".parse().unwrap()).is_err());
        assert!(listener.accept().is_err(), "no connection");
    }
}
