// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Written letters from the command line (docs/letters.md): a letter's
//! source, a Markdown file with a YAML header written in any text editor,
//! rendered as its PDF by the same function the window and the agents use
//! (`sioul_core::letter::render`), its attachments read beside it
//! (`x.attached.<name>`), its remarks said one per line. Nothing is posted,
//! printed or signed.

use crate::Session;
use sioul_core::letter::{self, Context};
use std::path::PathBuf;

#[derive(clap::Subcommand)]
pub(crate) enum LetterCommand {
    /// Renders a letter's source (Markdown with a YAML header) as its PDF, beside it unless said, and says its remarks.
    Render {
        /// The letter's source, a .md file.
        file: PathBuf,
        /// Where the PDF goes; beside the source, with its name, otherwise.
        #[arg(long)]
        out: Option<PathBuf>,
    },
}

pub(crate) fn run(s: &Session, command: LetterCommand) -> Result<(), String> {
    match command {
        LetterCommand::Render { file, out } => {
            let source = crate::files::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let profile = sioul_core::persons::here();
            let mut context = Context::new(sioul_core::zone::now().date(), &profile);
            if let Some(format) = &s.config.letters.format {
                context.format = format.clone();
            }
            if let Some(envelope) = &s.config.letters.envelope {
                context.envelope = envelope.clone();
            }
            if let Some(shows) = &s.config.letters.from_shows {
                context.from_shows = shows.clone();
            }
            let beside = letter::written::Beside::source(&file);
            context.attached = &beside;
            let rendered = letter::render(&source, &context).map_err(|e| format!("{}: {e}", file.display()))?;
            let out = out.unwrap_or_else(|| file.with_extension("pdf"));
            crate::files::write(&out, &rendered.pdf).map_err(|e| format!("{}: {e}", out.display()))?;
            println!("{}", s.say("letter-rendered", &[("file", out.display().to_string()), ("pages", rendered.pages.to_string())]));
            for remark in &rendered.remarks {
                println!("- {}", remark.say(&s.tr));
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The command writes the PDF beside its source and says the remarks.
    #[test]
    fn a_source_is_rendered_beside_itself() {
        let dir = std::env::temp_dir().join(format!("sioul-cli-letter-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("lettre.md");
        std::fs::write(&file, "---\nletter: 1\nformat: fr\nfrom:\n  name: Camille Exemple\n  address: |\n    8 impasse des Glycines\n    69007 Lyon\nto:\n  - name: Lucie Exemple\n    address: |\n      3 rue B\n      75001 Paris\ndate: 2026-12-12\nsubject: Essai\n---\n\nBonjour.\n").unwrap();
        let session = Session { config: sioul_core::config::Config::default(), config_path: dir.join("config.toml"), tr: sioul_core::i18n::Translator::new("en") };
        run(&session, LetterCommand::Render { file: file.clone(), out: None }).unwrap();
        let alone = std::fs::read(dir.join("lettre.pdf")).unwrap();
        assert!(alone.starts_with(b"%PDF-"));
        // An attachment listed and beside the source prints after it; one not there is said, never fatal.
        let with = std::fs::read_to_string(&file).unwrap().replace("subject: Essai\n", "subject: Essai\nattachments:\n  - extrait.pdf\n  - absent.pdf\n");
        std::fs::write(&file, with).unwrap();
        std::fs::write(dir.join("lettre.attached.extrait.pdf"), crate::mcp::tests::hand_pdf(&[(595.28, 841.89)])).unwrap();
        run(&session, LetterCommand::Render { file: file.clone(), out: None }).unwrap();
        let both = std::fs::read(dir.join("lettre.pdf")).unwrap();
        // Another PDF's page inside: written plain, no PDF/A claimed (and smaller, without the archival colour profile).
        assert!(both != alone && alone.windows(6).any(|w| w == b"pdfaid") && !both.windows(6).any(|w| w == b"pdfaid"), "the attached page printed");
        assert!(run(&session, LetterCommand::Render { file: dir.join("missing.md"), out: None }).is_err());
        std::fs::write(dir.join("note.md"), "# Not a letter\n").unwrap();
        let error = run(&session, LetterCommand::Render { file: dir.join("note.md"), out: None }).unwrap_err();
        assert!(error.contains("not a letter"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
