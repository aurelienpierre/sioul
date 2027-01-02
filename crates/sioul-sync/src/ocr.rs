// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Reading a scan's text (docs/porch.md, "Paper letters"): a PDF's own text
//! when it has one (Poppler's `pdftotext`), else its pages as images
//! (`pdftoppm`) read by Tesseract, as photos and scanned images are. Both are
//! the system's own programs, as the antivirus is: optional, said when missing,
//! with the command that installs them. Nothing leaves this computer.

#[allow(unused_imports)]
use crate::files::Probe as _;
use base64::Engine as _;
use std::path::{Path, PathBuf};

/// Why a scan could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unread {
    /// A program is missing; how to install it.
    Missing(String),
    Failed(String),
}

/// A program, as the system has it: on its path, else where Homebrew puts it
/// (a macOS application does not get the shell's path); on Windows,
/// Tesseract also where its installers put it, since they leave it off the
/// PATH unless asked (`tesseract_places`).
fn program(name: &str) -> PathBuf {
    #[cfg(windows)]
    if name == "tesseract" {
        let path: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
        if let Some(found) = find_in("tesseract.exe", &path, &tesseract_places(|var| std::env::var(var).ok())) {
            return found;
        }
    }
    ["/opt/homebrew/bin", "/usr/local/bin"].iter().map(|dir| Path::new(dir).join(name)).find(|p| p.present_file()).filter(|_| cfg!(target_os = "macos")).unwrap_or_else(|| PathBuf::from(name))
}

/// The folders Windows installers put Tesseract in, from the environment
/// (`env`): UB Mannheim's installer (which winget and Chocolatey use too) in
/// Program Files, 64-bit or 32-bit, or for you alone in
/// `AppData\Local\Programs`; each in `Tesseract-OCR`. Without the
/// environment, the usual one. The registry is not read.
#[cfg(any(windows, test))]
fn tesseract_places(env: impl Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(|var| env(var)).filter(|dir| !dir.trim().is_empty()).map(|dir| PathBuf::from(dir).join("Tesseract-OCR")).collect();
    if let Some(local) = env("LOCALAPPDATA").filter(|dir| !dir.trim().is_empty()) {
        out.push(PathBuf::from(local).join("Programs").join("Tesseract-OCR"));
    }
    out.push(PathBuf::from(r"C:\Program Files\Tesseract-OCR"));
    let mut seen = Vec::new();
    out.retain(|dir| {
        let new = !seen.contains(dir);
        seen.push(dir.clone());
        new
    });
    out
}

/// `file` ("tesseract.exe") in the first folder of `path` that holds it, else
/// in the first of `places` that does.
#[cfg(any(windows, test))]
fn find_in(file: &str, path: &[PathBuf], places: &[PathBuf]) -> Option<PathBuf> {
    path.iter().chain(places).map(|dir| dir.join(file)).find(|candidate| candidate.present_file())
}

fn runs(name: &str) -> bool {
    crate::command(program(name)).arg("--version").output().is_ok()
}

/// Whether this computer can read scans now: Tesseract and Poppler's
/// `pdftotext` start (a program missing does not). Two short processes: off
/// the window's thread, and not every minute (`letters::tick` asks every ten).
pub fn reads_here() -> bool {
    runs("tesseract") && runs("pdftotext")
}

/// How to install what reads scans here, in one line, in your language:
/// Tesseract, its models of the languages `wanted` ("fra", English being
/// in every Tesseract), and Poppler; a command in backticks (the window
/// offers it to copy).
pub fn install_hint(wanted: &[String]) -> String {
    // SUSE names its models by the language's English name.
    #[cfg(all(unix, not(target_os = "macos")))]
    let models = |prefix: &str| {
        let names: Vec<String> = wanted.iter().map(|l| l.trim()).filter(|l| !l.is_empty() && *l != "eng").map(|l| match prefix {
            "tesseract-ocr-traineddata-" => format!("{prefix}{}", match l { "fra" => "french", "deu" => "german", "spa" => "spanish", "ita" => "italian", other => other }),
            _ => format!("{prefix}{l}"),
        }).collect();
        if names.is_empty() { String::new() } else { format!(" {}", names.join(" ")) }
    };
    #[cfg(not(all(unix, not(target_os = "macos"))))]
    let _ = wanted;
    #[cfg(windows)]
    {
        crate::translator().text("ocr-hint-windows", None)
    }
    #[cfg(target_os = "macos")]
    {
        "`brew install tesseract tesseract-lang poppler`".to_string()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let release = crate::files::read_to_string("/etc/os-release").unwrap_or_default().to_ascii_lowercase();
        let like = |name: &str| release.lines().any(|l| (l.starts_with("id=") || l.starts_with("id_like=")) && l.contains(name));
        if like("fedora") || like("rhel") {
            format!("`sudo dnf install tesseract{} poppler-utils`", models("tesseract-langpack-"))
        } else if like("debian") || like("ubuntu") {
            format!("`sudo apt install tesseract-ocr{} poppler-utils`", models("tesseract-ocr-"))
        } else if like("arch") {
            format!("`sudo pacman -S tesseract{} poppler`", models("tesseract-data-"))
        } else if like("suse") {
            format!("`sudo zypper install tesseract-ocr{} poppler-tools`", models("tesseract-ocr-traineddata-"))
        } else {
            crate::translator().text("ocr-hint-packages", None)
        }
    }
}

/// The languages Tesseract has among those wanted ("fra+eng": the models of
/// the languages you read, `words::OcrWords::tesseract`), else English.
fn languages(wanted: &[String]) -> String {
    let out = crate::command(program("tesseract")).arg("--list-langs").output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    let have: Vec<&str> = out.lines().skip(1).map(str::trim).collect();
    let wanted: Vec<&str> = wanted.iter().map(|l| l.trim()).filter(|l| have.contains(l)).collect();
    if wanted.is_empty() { "eng".into() } else { wanted.join("+") }
}

/// Whether Tesseract is on this computer.
pub fn has_tesseract() -> bool {
    runs("tesseract")
}

/// What is printed on a small picture (`picture`, its file in base64: what lies around a code,
/// `cpp/codereader.cpp`), its lines one under the other; "" when it does not read, None when the
/// reading was not done in time: no other is then worth asking for. `file` holds it while it is
/// read, and is then removed. Nothing leaves this computer.
pub fn print_of(picture: &str, file: &Path, wanted: &[String]) -> Option<String> {
    let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(picture) else { return Some(String::new()) };
    let made = file.parent().is_some_and(|dir| crate::files::create_dir_all(dir).is_ok()) && crate::files::write(file, &bytes).is_ok();
    let read = if made { said_within(crate::command(program("tesseract")).arg(file).arg("stdout").args(["-l", &languages(wanted), "--psm", "6"]), PRINT_TIME) } else { Ok(String::new()) };
    let _ = crate::files::remove_file(file);
    read.ok()
}

/// The pictures a reading cut off left in `dir` (`print_of`, files named "box-…") taken away.
pub fn clear_prints(dir: &Path) {
    for one in crate::files::read_dir(dir).into_iter().flatten().flatten() {
        if one.file_name().to_string_lossy().starts_with("box-") {
            let _ = crate::files::remove_file(one.path());
        }
    }
}

/// A program stopped, since it was not done in time.
#[derive(Debug, PartialEq, Eq)]
struct TooLong;

/// The longest one small picture is read for; it takes a second.
const PRINT_TIME: std::time::Duration = std::time::Duration::from_secs(30);

/// What a program says in a few lines, "" when it fails; one not done within `limit` is stopped.
fn said_within(command: &mut std::process::Command, limit: std::time::Duration) -> Result<String, TooLong> {
    use std::io::Read;
    let mut child = command.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn();
    let Ok(child) = child.as_mut() else { return Ok(String::new()) };
    let since = std::time::Instant::now();
    let done = loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break true,
            Ok(Some(_)) => return Ok(String::new()),
            Ok(None) if since.elapsed() < limit => std::thread::sleep(std::time::Duration::from_millis(30)),
            _ => break false,
        }
    };
    if !done {
        let _ = child.kill();
        let _ = child.wait();
        return Err(TooLong);
    }
    let mut said = Vec::new();
    if let Some(mut out) = child.stdout.take() {
        let _ = out.read_to_end(&mut said);
    }
    Ok(String::from_utf8_lossy(&said).to_string())
}

fn tesseract(image: &Path, wanted: &[String]) -> Result<String, Unread> {
    if !runs("tesseract") {
        return Err(Unread::Missing(install_hint(wanted)));
    }
    let out = crate::command(program("tesseract")).arg(image).arg("stdout").args(["-l", &languages(wanted)]).output().map_err(|e| Unread::Failed(e.to_string()))?;
    if !out.status.success() {
        return Err(Unread::Failed(String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("").to_string()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

/// The least confidence Tesseract's orientation answer needs before a
/// picture is turned by it: the test pages of 14 December 2026, typed text
/// turned each way, read 21 to 24; a page with too little text gives none.
const UPRIGHT_CONFIDENCE: f32 = 5.0;

/// The clockwise turn, 0, 90, 180 or 270 degrees, that sets a picture's
/// stored pixels upright, as Tesseract's orientation model reads its text
/// (`--psm 0`, the `osd` model, which Fedora's `tesseract-osd` and Debian's
/// `tesseract-ocr` carry): a scan lying sideways or upside down, for a
/// letter's attachment (docs/letters.md, "Attachments"). None without
/// Tesseract or its model, or for a picture with too little text to tell.
/// Tesseract reads the stored pixels and ignores the picture's own
/// orientation tag (checked on 14 December 2026 with a JPEG tagged 6): the
/// caller takes the tag's turn off (`letter::attach::turn_from_osd`).
/// One process of a second or two, asked once, when the picture is attached.
pub fn upright(image: &Path) -> Option<u16> {
    let out = crate::command(program("tesseract")).arg(image).arg("stdout").args(["--psm", "0"]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    rotate_of(&String::from_utf8_lossy(&out.stdout))
}

/// `Rotate: N` in Tesseract's orientation answer, when its confidence is enough.
fn rotate_of(answer: &str) -> Option<u16> {
    let field = |name: &str| answer.lines().find_map(|l| l.trim().strip_prefix(name)).map(|v| v.trim().to_string());
    let rotate: u16 = field("Rotate:")?.parse().ok()?;
    let confidence: f32 = field("Orientation confidence:").and_then(|c| c.parse().ok()).unwrap_or(0.0);
    (confidence >= UPRIGHT_CONFIDENCE && rotate.is_multiple_of(90) && rotate < 360).then_some(rotate)
}

/// The most pages of a PDF read: a letter is a few pages; a file a site
/// offers chooses its own number of pages, each made a picture at 300 dpi
/// before it is read (docs/porch.md, "Paper letters").
pub const PAGES_READ: u32 = 100;

/// `pdftotext`'s and `pdftoppm`'s words for the pages read: the first `PAGES_READ`.
fn first_pages() -> [String; 4] {
    ["-f".into(), "1".into(), "-l".into(), PAGES_READ.to_string()]
}

/// A scan's text: a PDF's own, else read from its pages; an image's, read.
/// `work` is a folder for the pages while they are read (emptied after);
/// `wanted`, Tesseract's models to read them with ("fra", "eng"). At most
/// `PAGES_READ` pages of a PDF, whether added by hand or offered by a site.
pub fn text_of(file: &Path, work: &Path, wanted: &[String]) -> Result<String, Unread> {
    let extension = file.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if extension != "pdf" {
        return tesseract(file, wanted);
    }
    if !runs("pdftotext") {
        return Err(Unread::Missing(install_hint(wanted)));
    }
    let own = crate::command(program("pdftotext")).args(["-layout"]).args(first_pages()).arg(file).arg("-").output().map_err(|e| Unread::Failed(e.to_string()))?;
    let text = String::from_utf8_lossy(&own.stdout).to_string();
    if text.chars().filter(|c| c.is_alphanumeric()).count() > 80 {
        return Ok(text);
    }
    // A scanned PDF: its pages as images, at 300 dpi, read one by one. The
    // pictures of your letter go afterwards, whether they could be read or not.
    let _ = crate::files::remove_dir_all(work);
    crate::files::create_dir_all(work).map_err(|e| Unread::Failed(e.to_string()))?;
    let read = pages_read(file, work, wanted);
    let _ = crate::files::remove_dir_all(work);
    read
}

/// A PDF's own text (Poppler's `pdftotext`), its pages never read as images
/// and nothing written: none where Poppler is not, or where it holds no words.
/// At most `PAGES_READ` pages.
pub fn own_text(file: &Path) -> Option<String> {
    if !runs("pdftotext") {
        return None;
    }
    let read = crate::command(program("pdftotext")).args(["-layout"]).args(first_pages()).arg(file).arg("-").output().ok()?;
    let text = String::from_utf8_lossy(&read.stdout).trim().to_string();
    (read.status.success() && !text.is_empty()).then_some(text)
}

/// A PDF's pages made images in `work`, then read in their order.
fn pages_read(file: &Path, work: &Path, wanted: &[String]) -> Result<String, Unread> {
    let made = crate::command(program("pdftoppm")).args(["-r", "300", "-png"]).args(first_pages()).arg(file).arg(work.join("page")).output().map_err(|e| Unread::Failed(e.to_string()))?;
    if !made.status.success() {
        return Err(Unread::Failed(String::from_utf8_lossy(&made.stderr).lines().last().unwrap_or("").to_string()));
    }
    let mut pages: Vec<PathBuf> = crate::files::read_dir(work).into_iter().flatten().filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "png")).collect();
    pages.sort();
    let mut out = String::new();
    for page in pages {
        out.push_str(&tesseract(&page, wanted)?);
        out.push('\n');
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pdf_is_read_up_to_a_hundred_pages() {
        assert_eq!(first_pages(), ["-f", "1", "-l", "100"]);
    }

    /// A program that never ends is stopped, and says nothing; one that ends says its lines.
    #[cfg(unix)]
    #[test]
    fn a_picture_that_never_ends_is_left() {
        let limit = std::time::Duration::from_millis(200);
        let since = std::time::Instant::now();
        assert_eq!(said_within(crate::command("sleep").arg("20"), limit), Err(TooLong));
        assert!(since.elapsed() < std::time::Duration::from_secs(10));
        assert_eq!(said_within(crate::command("echo").arg("Lot K731"), std::time::Duration::from_secs(10)).as_deref(), Ok("Lot K731\n"));
        assert_eq!(said_within(&mut crate::command("false"), std::time::Duration::from_secs(10)).as_deref(), Ok(""));
    }

    /// Windows: Tesseract found where its installers put it, off the PATH,
    /// in folders invented for the test standing for Program Files and
    /// AppData; the PATH first when it has it; none when nowhere.
    #[test]
    fn tesseract_is_found_where_windows_installers_put_it() {
        let root = std::env::temp_dir().join(format!("sioul-ocr-places-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (programs, programs32, local, bin) = (root.join("Program Files"), root.join("Program Files (x86)"), root.join("Local"), root.join("bin"));
        for dir in [&programs, &programs32, &local, &bin] {
            std::fs::create_dir_all(dir).unwrap();
        }
        let env = |var: &str| match var {
            "ProgramW6432" | "ProgramFiles" => Some(programs.display().to_string()),
            "ProgramFiles(x86)" => Some(programs32.display().to_string()),
            "LOCALAPPDATA" => Some(local.display().to_string()),
            _ => None,
        };
        let places = tesseract_places(env);
        assert_eq!(places, [programs.join("Tesseract-OCR"), programs32.join("Tesseract-OCR"), local.join("Programs").join("Tesseract-OCR"), PathBuf::from(r"C:\Program Files\Tesseract-OCR")], "each once");
        let path = [bin.clone()];
        assert_eq!(find_in("tesseract.exe", &path, &places), None, "nowhere");
        let put = |dir: PathBuf| {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("tesseract.exe"), "").unwrap();
            dir.join("tesseract.exe")
        };
        // Installed for you alone, then for everyone: the computer's first.
        let yours = put(local.join("Programs").join("Tesseract-OCR"));
        assert_eq!(find_in("tesseract.exe", &path, &places), Some(yours));
        let everyone = put(programs32.join("Tesseract-OCR"));
        assert_eq!(find_in("tesseract.exe", &path, &places), Some(everyone));
        // On the PATH: that one.
        let on_path = put(bin.clone());
        assert_eq!(find_in("tesseract.exe", &path, &places), Some(on_path));
        // No environment at all: the usual folder alone.
        assert_eq!(tesseract_places(|_| None), [PathBuf::from(r"C:\Program Files\Tesseract-OCR")]);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Tesseract's orientation answer read: its turn when confident, none
    /// for a page with too little text or an answer it is not sure of.
    #[test]
    fn tesseract_s_turn_is_read_when_it_is_sure() {
        let sure = "Page number: 0\nOrientation in degrees: 90\nRotate: 270\nOrientation confidence: 22.41\nScript: Latin\nScript confidence: 3.75\n";
        assert_eq!(rotate_of(sure), Some(270));
        assert_eq!(rotate_of(&sure.replace("22.41", "1.20")), None, "not sure enough");
        assert_eq!(rotate_of("Too few characters. Skipping this page\nError during processing.\n"), None);
        assert_eq!(rotate_of(&sure.replace("Rotate: 270", "Rotate: 45")), None);
        assert_eq!(rotate_of(&sure.replace("Rotate: 270", "Rotate: 0")), Some(0));
    }

    /// A page of typed text turned a quarter clockwise, set upright by a
    /// quarter the other way. Needs Tesseract with its `osd` model and
    /// Python's Pillow, which make no part of Sioul: run by hand.
    #[test]
    #[ignore]
    fn a_page_lying_sideways_is_seen() {
        let dir = std::env::temp_dir().join(format!("sioul-osd-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let image = dir.join("sideways.png");
        let script = format!(
            "from PIL import Image, ImageDraw, ImageFont\nimport glob\nfont = ImageFont.truetype(sorted(glob.glob('/usr/share/fonts/**/DejaVuSans.ttf', recursive=True))[0], 34)\nim = Image.new('L', (1240, 1754), 255)\nd = ImageDraw.Draw(im)\nfor i in range(30):\n    d.text((80, 100 + i * 52), 'Je vous informe que je resilie le contrat cite en reference.', fill=0, font=font)\nim.transpose(Image.Transpose.ROTATE_270).save('{}')\n",
            image.display()
        );
        assert!(std::process::Command::new("python3").arg("-c").arg(script).status().unwrap().success());
        assert_eq!(upright(&image), Some(270));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A French letter written as an image, read back. Needs Tesseract with
    /// French and Python's Pillow, which make no part of Sioul: run by hand.
    #[test]
    #[ignore]
    fn a_letter_as_an_image() {
        let dir = std::env::temp_dir().join(format!("sioul-ocr-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let image = dir.join("letter.png");
        let script = format!(
            "from PIL import Image, ImageDraw, ImageFont\nimport glob\nfont = ImageFont.truetype(sorted(glob.glob('/usr/share/fonts/**/DejaVuSans.ttf', recursive=True))[0], 34)\nim = Image.new('L', (1700, 900), 255)\nd = ImageDraw.Draw(im)\nlines = ['CAISSE D ALLOCATIONS FAMILIALES', 'Exempleville, le 28 septembre 2026', 'Objet : notification de décision', 'Voies et délais de recours : vous pouvez contester', 'cette décision dans un délai de deux mois.']\nfor i, l in enumerate(lines):\n    d.text((80, 80 + i * 70), l, fill=0, font=font)\nim.save('{}')\n",
            image.display()
        );
        let made = std::process::Command::new("python3").arg("-c").arg(script).status().unwrap();
        assert!(made.success());
        let words = sioul_core::words::Words::builtin();
        let text = text_of(&image, &dir.join("pages"), &words.ocr.tesseract).unwrap();
        let reading = sioul_core::letters::read(&words, &text, "2026-10-02".parse().unwrap());
        assert_eq!(reading.sender, "CAF", "{text}");
        assert_eq!(reading.deadline, Some("2026-12-02".parse().unwrap()), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What is no picture reads as nothing, and the file made for it does not stay.
    #[test]
    fn a_picture_that_does_not_read_says_nothing() {
        let dir = std::env::temp_dir().join(format!("sioul-print-none-{}", std::process::id()));
        let file = dir.join("near.jpg");
        assert_eq!(print_of("not base64 !", &file, &[]).unwrap_or_default(), "");
        assert_eq!(print_of("bm8gcGljdHVyZQ==", &file, &[]).unwrap_or_default(), "");
        assert!(!file.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A picture left by a reading cut off goes, and nothing else of the folder does.
    #[test]
    fn a_picture_left_behind_goes() {
        let dir = std::env::temp_dir().join(format!("sioul-print-left-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["box-1a2b.jpg", "box-3c4d.jpg", "pages.txt"] {
            std::fs::write(dir.join(name), "x").unwrap();
        }
        clear_prints(&dir);
        let left: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        assert_eq!(left, ["pages.txt"]);
        clear_prints(&dir.join("none"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The lot and the date printed beside a code, on a made picture. Needs
    /// Tesseract with English, and Pillow; run with `--ignored`.
    #[test]
    #[ignore]
    fn the_print_beside_a_code() {
        let dir = std::env::temp_dir().join(format!("sioul-print-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (made, file) = (dir.join("made.png"), dir.join("near.png"));
        let script = format!(
            "from PIL import Image, ImageDraw, ImageFont\nimport glob\nfont = ImageFont.truetype(sorted(glob.glob('/usr/share/fonts/**/DejaVuSans.ttf', recursive=True))[0], 40)\nim = Image.new('L', (900, 300), 255)\nd = ImageDraw.Draw(im)\nd.text((60, 60), 'LOT K731', fill=0, font=font)\nd.text((60, 150), 'EXP 05/2028', fill=0, font=font)\nim.save('{}')\n",
            made.display()
        );
        assert!(std::process::Command::new("python3").arg("-c").arg(script).status().unwrap().success());
        let picture = base64::engine::general_purpose::STANDARD.encode(std::fs::read(&made).unwrap());
        let text = print_of(&picture, &file, &["eng".to_string()]).unwrap();
        let read = sioul_core::boxes::printed(&text, "2027-01-01".parse().unwrap());
        assert_eq!((read.batch.as_str(), read.expiry.as_str()), ("K731", "05/2028"), "{text}");
        assert!(!file.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
