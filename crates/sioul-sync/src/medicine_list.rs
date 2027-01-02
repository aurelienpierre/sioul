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

fn renew_at(address: &str, path: &Path, today: jiff::civil::Date) -> Result<Edition, String> {
    let agent = agent();
    let file = |name: &str| -> Result<Vec<u8>, String> {
        let mut answer = agent.get(&format!("{}/{name}", address.trim_end_matches('/'))).header("User-Agent", crate::suggest::AGENT).call().map_err(|e| format!("{name}: {e}"))?;
        match answer.status().as_u16() {
            200 => answer.body_mut().with_config().limit(LARGEST).read_to_vec().map_err(|e| format!("{name}: {e}")),
            other => Err(format!("{name}: {other}")),
        }
    };
    let (medicines, boxes) = (file(list::FILES[0])?, file(list::FILES[1])?);
    let edition = list::renew(path, &medicines, &boxes, today).map_err(|e| e.to_string())?;
    list::renewed(path, today);
    Ok(edition)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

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

    /// Invented files, as many boxes as the shipped list names.
    fn files(path: &Path) -> (Vec<u8>, Vec<u8>) {
        let count = list::edition(path).unwrap().boxes;
        let medicines = "90000001\tEXEMPLINE 500 mg, comprimé\tcomprimé\torale\tx\tx\tx\tx\t\t\tx\tNon\r\n".chars().map(|c| c as u8).collect();
        let boxes = (0..count).map(|n| format!("90000001\t9{n:06}\tplaquette(s) PVC de 30 comprimé(s)\tx\tx\tx\t34009{n:08}\toui\t\t\t\t\t\n")).collect::<String>();
        (medicines, boxes.into_bytes())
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
        let (medicines, boxes) = files(&path);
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
        let (before, (medicines, boxes)) = (list::edition(&path), files(&path));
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
