// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A subject as Sioul shows it: without the tags a filter on the way wrote at
//! its start (`***SPAM*** `, `[SPAM] `, `{Spam?} `).
//!
//! A filter of your provider's that calls a message spam often writes a tag
//! before its subject (SpamAssassin's `rewrite_header Subject`, Amavis's
//! `$sa_spam_subject_tag`, rspamd's "rewrite subject", MailScanner's "Spam
//! Subject Text"), in whatever words its administrator chose. Sioul has its
//! own spam filter and says what it thinks in its own quiet way, so every view
//! shows the subject without them: the mailbox's rows, the reader and its
//! title, the Porch, search results, notifications, what agents read (`mask`),
//! and the "Re:" of an answer, which never carries the tag.
//!
//! The tags are words of the packs (`words::SubjectWords`, `subjects.tags`,
//! docs/words.md), which each person can add to: matched at the start of the
//! subject only, capitals and accents aside, one after the other (a subject
//! tagged by two filters), each with the spaces and a separator after it
//! (":", "-", "|"). A tag-like text further in is the sender's and stays.
//!
//! The message itself never changes: the file keeps its subject as it came,
//! the spam filter's tokenizer reads it as before (`spam::tokenize` takes
//! its own list of marks off, `spam.provider_tags`), and the rules read it
//! whole. The reader says the tag where the shield's checks are
//! (`view::message_from`).

use crate::words::Words;

/// The most tags taken off one subject, one after the other.
const MOST: usize = 8;

/// The words that stand for a score in a tag, as the filters write them in
/// their settings: SpamAssassin's and Amavis's `_SCORE_` (`_REQD_` the
/// threshold, `_HITS_` an older name of the score), rspamd's `%d`.
const SCORES: [&str; 4] = ["_SCORE_", "_REQD_", "_HITS_", "%d"];

/// What may stand between a tag and the subject, besides spaces.
const SEPARATORS: [char; 5] = [':', '-', '–', '—', '|'];

/// The subject as every view shows it: without the tags of `words`
/// (`subjects.tags`) at its start; as it is when it has none.
pub fn shown<'a>(words: &Words, subject: &'a str) -> &'a str {
    split_with(&words.subjects.tags, subject).1
}

/// The same with a list of tags.
pub fn shown_with<'a>(tags: &[String], subject: &'a str) -> &'a str {
    split_with(tags, subject).1
}

/// The tags at the start of a subject as it writes them, and the subject
/// shown; `("", subject)` when it has none.
pub fn split<'a>(words: &Words, subject: &'a str) -> (&'a str, &'a str) {
    split_with(&words.subjects.tags, subject)
}

/// The same with a list of tags.
pub fn split_with<'a>(tags: &[String], subject: &'a str) -> (&'a str, &'a str) {
    let start = subject.len() - subject.trim_start().len();
    let (mut at, mut tags_end) = (start, start);
    for _ in 0..MOST {
        let rest = &subject[at..];
        let Some(end) = tags.iter().filter_map(|tag| tag_end(tag, rest)).max() else { break };
        tags_end = at + end;
        at = tags_end + separator_len(&subject[tags_end..]);
    }
    if tags_end == start { ("", subject) } else { (&subject[start..tags_end], &subject[at..]) }
}

/// Where one tag ends at the start of `text`, if it is there.
fn tag_end(tag: &str, text: &str) -> Option<usize> {
    let tag = tag.trim();
    // rspamd's setting writes the subject after its tag as "%s".
    let tag = tag.strip_suffix("%s").map_or(tag, str::trim_end);
    let first = tag.chars().next()?;
    // Most tags differ from the subject at their first character: nothing made for them.
    let opens_with_score = matches!(first, '_' | '%');
    if !opens_with_score && text.chars().next().is_none_or(|c| crate::text::fold_char(c) != crate::text::fold_char(first)) {
        return None;
    }
    let tag: Vec<char> = tag.chars().collect();
    let next = |pos: usize| text[pos..].chars().next();
    let (mut i, mut pos) = (0, 0);
    while i < tag.len() {
        let c = tag[i];
        if c.is_whitespace() {
            // Spaces inside a tag: any run of spaces in the subject, or none.
            while i < tag.len() && tag[i].is_whitespace() {
                i += 1;
            }
            while let Some(d) = next(pos).filter(|d| d.is_whitespace()) {
                pos += d.len_utf8();
            }
            continue;
        }
        if let Some(len) = score_word(&tag[i..]) {
            pos += number_len(&text[pos..])?;
            i += len;
            continue;
        }
        if matches!(c, '*' | '#' | '!') {
            // A run of stars, hashes or exclamation marks: a run of any length.
            while i < tag.len() && tag[i] == c {
                i += 1;
            }
            let from = pos;
            while next(pos) == Some(c) {
                pos += c.len_utf8();
            }
            if pos == from {
                return None;
            }
            continue;
        }
        let d = next(pos)?;
        if crate::text::fold_char(c) != crate::text::fold_char(d) {
            return None;
        }
        pos += d.len_utf8();
        i += 1;
    }
    // A tag ending with a letter or a digit ends a word: "Spam" never takes "Spammers" apart.
    if tag.last().is_some_and(|c| c.is_alphanumeric()) && next(pos).is_some_and(char::is_alphanumeric) {
        return None;
    }
    (pos > 0).then_some(pos)
}

/// How many characters of a tag a score's word takes, when one starts there.
fn score_word(tag: &[char]) -> Option<usize> {
    SCORES.iter().find(|word| word.len() <= tag.len() && word.chars().zip(tag).all(|(w, t)| w.eq_ignore_ascii_case(t))).map(|word| word.len())
}

/// The length of a score at the start of `text`: "7", "-1.5", "12,3".
fn number_len(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let digits = |from: usize| bytes.get(from..).map_or(0, |b| b.iter().take_while(|c| c.is_ascii_digit()).count());
    let mut len = usize::from(matches!(bytes.first(), Some(b'-' | b'+')));
    let whole = digits(len);
    if whole == 0 {
        return None;
    }
    len += whole;
    if matches!(bytes.get(len), Some(b'.' | b',')) {
        let fraction = digits(len + 1);
        if fraction > 0 {
            len += 1 + fraction;
        }
    }
    Some(len)
}

/// The spaces after a tag, and a separator with its spaces: ": ", " - ", " | ".
fn separator_len(text: &str) -> usize {
    let spaces = |s: &str| s.len() - s.trim_start().len();
    let mut len = spaces(text);
    let rest = &text[len..];
    if let Some(c) = rest.chars().next().filter(|c| SEPARATORS.contains(c)) {
        let after = &rest[c.len_utf8()..];
        if after.is_empty() || after.starts_with(char::is_whitespace) {
            len += c.len_utf8() + spaces(after);
        }
    }
    len
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(list: &[&str]) -> Vec<String> {
        list.iter().map(|t| t.to_string()).collect()
    }

    /// The packs built in (French, English, the international pack).
    fn builtin(subject: &str) -> &str {
        shown(crate::words::Words::builtin_ref(), subject)
    }

    /// Every form the packs ship comes off a real-looking subject, whatever
    /// its capitals, and the subject after it stays whole.
    #[test]
    fn each_researched_form_is_taken_off() {
        for (subject, rest) in [
            // SpamAssassin's own example, and Amavis's default.
            ("*****SPAM***** Your parcel is waiting", "Your parcel is waiting"),
            ("***SPAM*** Invoice 2026-118", "Invoice 2026-118"),
            ("*** SPAM *** Meeting moved to Thursday", "Meeting moved to Thursday"),
            // A French cPanel host's wording, and its English twin.
            ("***Potentiel-SPAM*** Votre colis est en route", "Votre colis est en route"),
            ("***Possible-SPAM*** Registered letter", "Registered letter"),
            ("[SPAM] Choir rehearsal", "Choir rehearsal"),
            ("[Spam] Choir rehearsal", "Choir rehearsal"),
            ("(SPAM) Choir rehearsal", "Choir rehearsal"),
            ("{Spam?} Garden party", "Garden party"),
            ("{Definitely Spam?} Garden party", "Garden party"),
            ("{SPAM} Garden party", "Garden party"),
            ("SPAM: Your account statement", "Your account statement"),
            ("[POSSIBLE SPAM] Lunch on Friday", "Lunch on Friday"),
            ("[SUSPECTED SPAM] Lunch on Friday", "Lunch on Friday"),
            ("[SPAM?] Lunch on Friday", "Lunch on Friday"),
            ("[Pourriel] Réunion de copropriété", "Réunion de copropriété"),
            ("[Indésirable] Réunion de copropriété", "Réunion de copropriété"),
            ("[INDESIRABLE] Réunion de copropriété", "Réunion de copropriété"),
            ("[Courrier indésirable] Réunion", "Réunion"),
            // Proofpoint's scores in stars and hashes, of any length.
            ("[SPAM?:****] Quarterly report", "Quarterly report"),
            ("[SPAM?:*******] Quarterly report", "Quarterly report"),
            ("[SPAM – DEFINITE] Quarterly report", "Quarterly report"),
            ("[SPAM - DEFINITE] Quarterly report", "Quarterly report"),
            ("[SPAM:###] Quarterly report", "Quarterly report"),
            ("[BULK] Weekly offers", "Weekly offers"),
            // Scores written by the filter's settings.
            ("[SPAM 7.3] Weekly offers", "Weekly offers"),
            ("[SPAM: 12,5] Weekly offers", "Weekly offers"),
            ("*** Spam (6.1) *** Weekly offers", "Weekly offers"),
            ("*****SPAM***** (9.2) Weekly offers", "Weekly offers"),
            // The virus and unchecked forms.
            ("***UNCHECKED*** Scan of the lease", "Scan of the lease"),
            ("***INFECTED*** Scan of the lease", "Scan of the lease"),
            ("[VIRUS] Scan of the lease", "Scan of the lease"),
            ("{Virus?} Scan of the lease", "Scan of the lease"),
            ("{Disarmed} Scan of the lease", "Scan of the lease"),
            // Kaspersky's gateways.
            ("[!!SPAM] Parcel notice", "Parcel notice"),
            ("[!!Probable Spam] Parcel notice", "Parcel notice"),
            ("[!!Massmail] Parcel notice", "Parcel notice"),
        ] {
            assert_eq!(builtin(subject), rest, "{subject}");
        }
    }

    /// German, Spanish, Italian, Portuguese and Dutch wordings: each language's
    /// pack, read when the language is (Portuguese and Dutch have no pack yet:
    /// theirs are in the international one).
    #[test]
    fn other_languages_tags_come_off_with_their_packs() {
        let words = |languages: &str| {
            let config: crate::config::Config = toml::from_str(&format!("[words]\nlanguages = [{languages}]\ncountries = [\"FR\"]\n")).unwrap();
            crate::words::Words::of(&config)
        };
        let german = words("\"de\"");
        for subject in ["[SPAM-Verdacht] Rechnung März", "*** SPAMVERDACHT *** Rechnung März", "[Verdacht auf Spam] Rechnung März", "[Möglicher Spam] Rechnung März"] {
            assert_eq!(shown(&german, subject), "Rechnung März", "{subject}");
        }
        let spanish = words("\"es\"");
        for subject in ["[POSIBLE SPAM] Factura de marzo", "***POSIBLE SPAM*** Factura de marzo", "[Correo no deseado] Factura de marzo"] {
            assert_eq!(shown(&spanish, subject), "Factura de marzo", "{subject}");
        }
        let italian = words("\"it\"");
        for subject in ["[POSSIBILE SPAM] Fattura di marzo", "***POSSIBILE SPAM*** Fattura di marzo", "[Posta indesiderata] Fattura di marzo"] {
            assert_eq!(shown(&italian, subject), "Fattura di marzo", "{subject}");
        }
        // The international pack is always read: a host's own wording too.
        let english = words("\"en\"");
        for (subject, rest) in [("***Potentiel-SPAM*** Votre colis", "Votre colis"), ("[POSSÍVEL SPAM] Fatura de março", "Fatura de março"), ("[Lixo eletrônico] Fatura de março", "Fatura de março"), ("[MOGELIJK SPAM] Factuur maart", "Factuur maart"), ("[Ongewenste e-mail] Factuur maart", "Factuur maart")] {
            assert_eq!(shown(&english, subject), rest, "{subject}");
        }
        // A language not read keeps its own wording.
        assert_eq!(shown(&english, "[SPAM-Verdacht] Rechnung"), "[SPAM-Verdacht] Rechnung");
    }

    /// Two filters, two tags: both come off, with what goes between them.
    #[test]
    fn a_subject_tagged_twice_loses_both() {
        assert_eq!(builtin("***SPAM*** [SPAM] Dentist appointment"), "Dentist appointment");
        assert_eq!(builtin("[SPAM]***Potentiel-SPAM***Dentist appointment"), "Dentist appointment");
        assert_eq!(builtin("  {Spam?}  ***UNCHECKED***   Dentist appointment"), "Dentist appointment");
        assert_eq!(split(crate::words::Words::builtin_ref(), "***SPAM*** [SPAM] Dentist"), ("***SPAM*** [SPAM]", "Dentist"));
    }

    /// The spaces and one separator after a tag go with it; a dash that
    /// starts a word stays.
    #[test]
    fn the_separator_after_a_tag_goes_with_it() {
        assert_eq!(builtin("[SPAM]: Hello"), "Hello");
        assert_eq!(builtin("[SPAM] - Hello"), "Hello");
        assert_eq!(builtin("[SPAM] | Hello"), "Hello");
        assert_eq!(builtin("[SPAM] -50% this week"), "-50% this week");
        assert_eq!(builtin("[SPAM] Re: Hello"), "Re: Hello");
        // A subject that was the tag alone shows as none.
        assert_eq!(builtin("***SPAM***"), "");
        assert_eq!(builtin("[SPAM]   "), "");
    }

    /// A tag-like text further in is the sender's; so is a word that only starts like a tag.
    #[test]
    fn a_tag_elsewhere_in_the_subject_is_kept() {
        for subject in ["Re: [SPAM] filters at the office", "Why my mail says ***SPAM***", "Spammers again", "SPAMMING: a history", "[Spam filter news] March", "Hello [VIRUS] world", "", "   "] {
            assert_eq!(builtin(subject), subject, "{subject}");
        }
        assert_eq!(shown_with(&tags(&["Spam"]), "Spammers again"), "Spammers again");
        assert_eq!(shown_with(&tags(&["Spam"]), "Spam again"), "again");
    }

    /// A gateway's `[EXTERNAL]` and `[SUSPICIOUS]` go as a spam filter's tags
    /// do (the owner's word of 28 December 2026: the shield says how far the
    /// origin is proven); a list's tag and other wordings stay.
    #[test]
    fn external_and_suspicious_go_list_tags_stay() {
        for subject in ["[EXTERNAL] Board minutes", "[External] Board minutes", "[SUSPICIOUS] Board minutes", "[EXTERNAL] [SPAM] Board minutes", "[SPAM] [EXTERNAL] Board minutes"] {
            assert_eq!(builtin(subject), "Board minutes", "{subject}");
        }
        for subject in ["[CAUTION: External] Board minutes", "[choir-list] Rehearsal", "Board minutes [EXTERNAL]"] {
            assert_eq!(builtin(subject), subject, "{subject}");
        }
        // After a tag of the list, the next tag that is not one stays.
        assert_eq!(builtin("[SPAM] [choir-list] Rehearsal"), "[choir-list] Rehearsal");
    }

    /// A person's own tag counts as the packs' do; rspamd's "%s" and a score's word as written in a filter's settings.
    #[test]
    fn a_tag_you_add_counts() {
        let mine = tags(&["[Ofiltré]", "***Spam (_SCORE_/_REQD_)*** %s", "  "]);
        assert_eq!(shown_with(&mine, "[OFILTRÉ] Bake sale"), "Bake sale");
        assert_eq!(shown_with(&mine, "***Spam (7.2/5.0)*** Bake sale"), "Bake sale");
        assert_eq!(shown_with(&mine, "***Spam (seven/5.0)*** Bake sale"), "***Spam (seven/5.0)*** Bake sale");
        assert_eq!(shown_with(&[], "[SPAM] Bake sale"), "[SPAM] Bake sale");
        // In the configuration, as Settings ▸ Words writes it.
        let config: crate::config::Config = toml::from_str("[words]\nlanguages = [\"en\"]\ncountries = [\"FR\"]\n[words.subjects.tags]\nadd = [\"[Ofiltré]\"]\nremove = [\"[BULK]\"]\n").unwrap();
        let words = crate::words::Words::of(&config);
        assert_eq!(shown(&words, "[Ofiltre] Bake sale"), "Bake sale");
        assert_eq!(shown(&words, "[BULK] Bake sale"), "[BULK] Bake sale");
        assert_eq!(builtin("[Ofiltré] Bake sale"), "[Ofiltré] Bake sale", "the packs alone do not know it");
    }

    #[test]
    fn scores_are_numbers() {
        assert_eq!(number_len("7.3]"), Some(3));
        assert_eq!(number_len("-1,25)"), Some(5));
        assert_eq!(number_len("12."), Some(2));
        assert_eq!(number_len("x"), None);
        assert_eq!(number_len("-"), None);
        assert_eq!(number_len(""), None);
    }
}
