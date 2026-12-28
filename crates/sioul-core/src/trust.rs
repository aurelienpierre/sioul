// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Who really sent a message, from what the servers recorded.
//!
//! It reads the Authentication-Results headers (RFC 8601) written by your own
//! provider, and nobody else's: any sender can write that header into a
//! message, so only the ones carrying an authserv-id you trust count (RFC 8601
//! §5 and §7.1). Providers differ in what they record, so Sioul also checks
//! each message itself as it is fetched (`sioul_sync::verify`, with
//! Stalwart's mail-auth): its results are one more such header, under its own
//! id ([`config::sioul_authserv_id`](crate::config::sioul_authserv_id)),
//! trusted first.
//!
//! The spam verdicts of the provider's own filters (SpamAssassin, rspamd) are
//! read here too, for the same reason: they are only as good as their source.

use crate::headers::RawHeaders;
use std::net::IpAddr;

/// The result of one authentication method (RFC 8601 §2.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Outcome {
    Pass,
    Fail,
    SoftFail,
    Neutral,
    None,
    TempError,
    PermError,
    Other,
}

impl Outcome {
    fn parse(word: &str) -> Self {
        match word.to_ascii_lowercase().as_str() {
            "pass" => Outcome::Pass,
            "fail" | "hardfail" => Outcome::Fail,
            "softfail" => Outcome::SoftFail,
            "neutral" => Outcome::Neutral,
            "none" => Outcome::None,
            "temperror" => Outcome::TempError,
            "permerror" => Outcome::PermError,
            _ => Outcome::Other,
        }
    }
}

/// What one Authentication-Results header says.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AuthResults {
    pub authserv_id: String,
    pub spf: Option<Outcome>,
    pub dkim: Option<Outcome>,
    pub dmarc: Option<Outcome>,
    pub arc: Option<Outcome>,
    /// The reverse DNS of the server that handed the message over.
    pub iprev: Option<Outcome>,
    /// The domain of the signature that passed, else of the last one read (`header.d`, `header.i`).
    pub dkim_domain: Option<String>,
    /// The domains of every signature that passed: any domain can sign, so a
    /// signature vouches only for the sender's own domain (`judge_sender`).
    pub dkim_passed: Vec<String>,
    /// The domain SPF was checked for (`smtp.mailfrom`).
    pub spf_domain: Option<String>,
    /// The domain DMARC was checked for (`header.from`).
    pub dmarc_domain: Option<String>,
    /// What that domain asks of receivers when DMARC fails (`policy.dmarc`): none, quarantine, reject.
    pub dmarc_policy: Option<String>,
    /// Sioul's own checks, made long after the message arrived (`checked_late`):
    /// they keep only what passed (`late_stamp`), the rest is your provider's
    /// arrival results, or nothing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub late: bool,
    /// Something was recorded when the message arrived: the results read are
    /// not late, or results made on arrival (Sioul's own, your provider's) lie
    /// under a late stamp (`read_auth_results`). Late results alone say
    /// nothing either way (`authenticated`; review 94 R94-1).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub arrival: bool,
    /// The provider's id whose arrival results said what Sioul's own checks
    /// left unsaid (`read_auth_results`); none when nothing was filled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filled_by: Option<String>,
}

impl AuthResults {
    /// What `self` leaves unsaid, method by method, from `other`, each method
    /// with the domains and policy that go with it. Whether anything was taken.
    fn fill_from(&mut self, other: &AuthResults) -> bool {
        let mut took = false;
        if self.spf.is_none() && other.spf.is_some() {
            (self.spf, self.spf_domain) = (other.spf, other.spf_domain.clone());
            took = true;
        }
        if self.dkim.is_none() && other.dkim.is_some() {
            (self.dkim, self.dkim_domain, self.dkim_passed) = (other.dkim, other.dkim_domain.clone(), other.dkim_passed.clone());
            took = true;
        }
        if self.dmarc.is_none() && other.dmarc.is_some() {
            (self.dmarc, self.dmarc_domain, self.dmarc_policy) = (other.dmarc, other.dmarc_domain.clone(), other.dmarc_policy.clone());
            took = true;
        }
        if self.arc.is_none() && other.arc.is_some() {
            self.arc = other.arc;
            took = true;
        }
        if self.iprev.is_none() && other.iprev.is_some() {
            self.iprev = other.iprev;
            took = true;
        }
        took
    }
}

/// How far the sender can be believed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Trust {
    /// The sender's domain vouches for the message (DMARC, or a valid DKIM signature).
    Verified,
    /// Nothing proves it either way.
    Unverified,
    /// The domain in From says the message is not from it (DMARC fail).
    Forged,
}

/// Why the sender is believed or not; the sentence is the translator's (`i18n`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Proof {
    DmarcPass,
    DmarcFail,
    /// DMARC failed, but the domain asks nothing of receivers when it does (`p=none`).
    DmarcFailNoPolicy,
    /// DMARC failed on a mailing list, which rewrites what it relays and breaks
    /// signatures, and someone answered for it (`list_excused`): the domain that
    /// signed it for the list, or that sealed the way it came (`sealed`). Said,
    /// so that an unknown relay shows (review of 01ca9df, 4).
    DmarcFailList { by: String, sealed: bool },
    DkimPass,
    BothFailed,
    NothingProves,
    NoResults,
}

/// What the servers you trust recorded of a message: the topmost
/// Authentication-Results header written by one of them, what it leaves
/// unsaid taken from the others Sioul trusts as much (`trusted_results`).
///
/// Sioul's own checks sit on top (`sioul_sync::verify`). Made when the
/// message arrived, they say everything they could check; made long after
/// (`checked_late`), they keep only what passed (`late_stamp`), and below
/// such a late stamp lies the one made on arrival, when there was one. What
/// the newest leaves unsaid is read from the older one, then from your
/// provider's results, written when the message arrived: a check that runs
/// late can only raise what the arrival said, never lower it (the owner's
/// rule of 16 December 2026: old mail and badly set servers are not to be
/// taken for forgeries).
pub fn read_auth_results(headers: &RawHeaders, trusted_ids: &[String]) -> Option<AuthResults> {
    let mut found = trusted_results(headers, trusted_ids).into_iter().map(|(_, r)| r);
    let mut results = found.next()?;
    results.arrival = !results.late;
    for more in found {
        results.arrival |= !more.late;
        if results.fill_from(&more) && !own_id(&more.authserv_id) {
            results.filled_by = Some(more.authserv_id.clone());
        }
    }
    Some(results)
}

/// How many Authentication-Results headers stand on the very top of a
/// message under an id of Sioul's (`own_id`), before any other field: where
/// Sioul writes its stamps (`sioul_sync::verify`, `own_stamps`), and the only
/// place one of its stamps is read from. A provider writes its lines above
/// whatever arrives, so a header a sender wrote under Sioul's id never stands
/// there (security audit, second pass, B-2).
fn top_stamps(headers: &RawHeaders) -> usize {
    headers.fields().take_while(|(name, value)| name.eq_ignore_ascii_case("Authentication-Results") && stamp_id(value).is_some_and(own_id)).count()
}

/// The authserv-id an Authentication-Results value starts with.
fn stamp_id(value: &str) -> Option<&str> {
    value.split(';').next().and_then(|id| id.split_whitespace().next())
}

/// What this installation's id (`own`, `config::sioul_authserv_id`) is said
/// as wherever a message's headers leave Sioul (an agent's `headers`): a name
/// common to every installation, never this one's (audit B-2).
pub const OWN_ID_SHOWN: &str = "sioul.invalid";

/// `text` with this installation's id (`own`) said as `OWN_ID_SHOWN`.
pub fn own_id_masked(text: &str, own: Option<&str>) -> String {
    let own = own.map(|own| own.trim().to_ascii_lowercase()).filter(|own| !own.is_empty());
    // In any case; an id is ASCII, so the lowered text's places are the text's. This installation's,
    // and any of the shape Sioul makes (`sioul-` and twelve hex digits under `.invalid`: another
    // device's, or this one's where this process cannot read it; review 94 R94-6).
    let lower = text.to_ascii_lowercase();
    let shaped = |at: usize| -> Option<usize> {
        let rest = lower.get(at..)?;
        let hex = rest.strip_prefix("sioul-")?;
        let digits = hex.bytes().take_while(u8::is_ascii_hexdigit).count();
        (digits == 12 && hex[digits..].starts_with(".invalid")).then_some("sioul-".len() + 12 + ".invalid".len())
    };
    let (mut out, mut at, mut copied) = (String::with_capacity(text.len()), 0, 0);
    while at < lower.len() {
        let length = own.as_deref().filter(|own| lower[at..].starts_with(*own)).map(str::len).or_else(|| shaped(at));
        match length {
            Some(length) => {
                out.push_str(&text[copied..at]);
                out.push_str(OWN_ID_SHOWN);
                at += length;
                copied = at;
            }
            None => at += lower[at..].chars().next().map_or(1, char::len_utf8),
        }
    }
    out.push_str(&text[copied..]);
    out
}

/// Whether an authserv-id is one Sioul writes its own checks under
/// (`config::sioul_authserv_id`: `sioul-….invalid`, on this installation
/// or another); a provider's is a host name, never under `.invalid`.
fn own_id(id: &str) -> bool {
    id.trim().to_ascii_lowercase().ends_with(".invalid")
}

/// The Authentication-Results headers that count, each with what it says,
/// top to bottom: the topmost one written under an id you trust; then, only
/// when that one is Sioul's own, Sioul's other stamps and the topmost one
/// your provider wrote (the one read when Sioul has not checked). Below your
/// provider's topmost header, one under its id may be the sender's (RFC 8601
/// §5): never read.
fn trusted_results<'h>(headers: &'h RawHeaders, trusted_ids: &[String]) -> Vec<(&'h str, AuthResults)> {
    let trusted = |r: &AuthResults| trusted_ids.iter().any(|id| id.eq_ignore_ascii_case(&r.authserv_id));
    let mut out: Vec<(&str, AuthResults)> = Vec::new();
    let mut provider_read = false;
    let top = top_stamps(headers);
    for (n, value, results) in headers.all("Authentication-Results").enumerate().filter_map(|(n, v)| parse_auth_results(v).map(|r| (n, v, r))).filter(|(_, _, r)| trusted(r)) {
        let own = own_id(&results.authserv_id);
        // Sioul writes its stamps on the very top, and nowhere else: one under its id further
        // down was written by the message's sender, whoever learned the id (audit B-2).
        if own && n >= top {
            continue;
        }
        match out.first() {
            None => {}
            Some((_, first)) if !own_id(&first.authserv_id) => break,
            Some(_) if !own && provider_read => continue,
            Some(_) => {}
        }
        provider_read |= !own;
        out.push((value, results));
    }
    out
}

/// A DKIM signature that passed, as a results header records it: the
/// signer's domain (`header.d`, else the domain of `header.i`), its selector
/// (`header.s`) and the start of the signature itself (`header.b`), when written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DkimPass {
    pub domain: String,
    pub selector: Option<String>,
    /// As written: base64 is case-sensitive.
    pub b: Option<String>,
}

/// The DKIM signatures that passed, read from the header `read_auth_results`
/// reads (the topmost from a server you trust); none from a header that
/// cannot be read to its end.
pub fn dkim_passes(headers: &RawHeaders, trusted_ids: &[String]) -> Vec<DkimPass> {
    // The first that says anything of DKIM, as `read_auth_results` reads them.
    let Some(value) = trusted_results(headers, trusted_ids).into_iter().find(|(_, r)| r.dkim.is_some()).map(|(v, _)| v) else { return Vec::new() };
    let (parts, balanced) = results_of(value);
    if !balanced {
        return Vec::new();
    }
    parts
        .iter()
        .skip(1)
        .filter_map(|part| {
            let (method, rest) = part.trim().split_once('=')?;
            if !method.split('/').next().unwrap_or(method).trim().eq_ignore_ascii_case("dkim") {
                return None;
            }
            let words = words_of(rest);
            if Outcome::parse(words.first()?) != Outcome::Pass {
                return None;
            }
            let property = |name: &str| words.iter().filter_map(|w| w.split_once('=')).find(|(key, _)| key.eq_ignore_ascii_case(name)).map(|(_, value)| value.trim_matches(['"', ';']).to_string());
            let domain = property("header.d").or_else(|| property("header.i").map(|i| i.rsplit_once('@').map_or(i.clone(), |(_, d)| d.to_string())))?;
            Some(DkimPass { domain: domain.to_ascii_lowercase(), selector: property("header.s").map(|s| s.to_ascii_lowercase()), b: property("header.b").filter(|b| !b.is_empty()) })
        })
        .collect()
}

/// The authserv-id your provider writes, learned from its mail: the id of the
/// topmost Authentication-Results header of most messages.
///
/// A provider that records its checks adds its header on top of whatever the
/// message carried, so the topmost one is its own (RFC 8601 §5). A sender can
/// forge headers below it, never above. When the provider records nothing,
/// the topmost header is whatever senders wrote, and no id wins a majority:
/// then nothing is learned and trust waits for Sioul's own checks.
/// Sioul's own results sit above the provider's, under `.invalid`: they are skipped.
pub fn learn_provider_id<'a>(all_headers: impl IntoIterator<Item = &'a RawHeaders>) -> Option<String> {
    let mut counts: Vec<(String, usize)> = Vec::new();
    let mut messages = 0usize;
    for headers in all_headers {
        messages += 1;
        let topmost = headers
            .all("Authentication-Results")
            .filter_map(parse_auth_results)
            .map(|r| r.authserv_id.to_ascii_lowercase())
            .find(|id| !id.ends_with(".invalid"));
        let Some(id) = topmost else {
            continue;
        };
        // An id is a host name; Microsoft's internal headers start with "spf=" instead.
        if !id.contains('.') || id.contains('=') {
            continue;
        }
        match counts.iter_mut().find(|(known, _)| *known == id) {
            Some((_, n)) => *n += 1,
            None => counts.push((id, 1)),
        }
    }
    let (id, n) = counts.into_iter().max_by_key(|(_, n)| *n)?;
    (n >= LEARN_MINIMUM && n * 2 > messages).then_some(id)
}

/// Messages needed before an id is learned.
const LEARN_MINIMUM: usize = 5;

/// Parses `authserv-id [version]; method=result props; ...`, comments removed.
fn parse_auth_results(value: &str) -> Option<AuthResults> {
    let (parts, balanced) = results_of(value);
    let mut parts = parts.into_iter();
    let authserv_id = parts.next()?.split_whitespace().next()?.to_string();
    if !balanced {
        // A quote or a comment left open: the writer copied a sender's text as
        // it came, so nothing after it proves anything. A DMARC failure said
        // anywhere still counts: it can only set mail aside.
        let fails = value.to_ascii_lowercase().contains("dmarc=fail");
        return Some(AuthResults { authserv_id, dmarc: fails.then_some(Outcome::Fail), ..AuthResults::default() });
    }
    let mut results = AuthResults { authserv_id, late: value.contains(LATE_COMMENT), ..AuthResults::default() };
    for part in parts {
        record_method(&mut results, &part);
    }
    Some(results)
}

/// Records `method=result`: several DKIM signatures count as a pass if any
/// passes, and a DMARC failure is never undone by a pass beside it.
fn record_method(results: &mut AuthResults, part: &str) {
    let Some((method, rest)) = part.trim().split_once('=') else { return };
    let method = method.split('/').next().unwrap_or(method).trim().to_ascii_lowercase();
    let words = words_of(rest);
    let outcome = Outcome::parse(words.first().map_or("", String::as_str));
    // The properties after the result: "header.d=example.org policy.dmarc=reject".
    let property = |name: &str| {
        words
            .iter()
            .filter_map(|w| w.split_once('='))
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.trim_matches(['"', ';']).to_ascii_lowercase())
    };
    let domain_of = |value: String| value.rsplit_once('@').map_or(value.clone(), |(_, d)| d.to_string());
    let signer = || property("header.d").or_else(|| property("header.i").map(domain_of));
    // Every signature that passed is kept: the sender's own may come after a service's.
    if let ("dkim", Outcome::Pass, Some(domain)) = (method.as_str(), outcome, signer()) {
        results.dkim_passed.push(domain);
    }
    let slot = match method.as_str() {
        "spf" => &mut results.spf,
        "dkim" => &mut results.dkim,
        "dmarc" => &mut results.dmarc,
        "arc" => &mut results.arc,
        "iprev" => &mut results.iprev,
        _ => return,
    };
    // Several results of one method: the first pass stays, but for DMARC a failure wins.
    let kept = if method == "dmarc" { Outcome::Fail } else { Outcome::Pass };
    if *slot == Some(kept) {
        return;
    }
    *slot = Some(outcome);
    match method.as_str() {
        "dkim" => results.dkim_domain = signer(),
        "spf" => results.spf_domain = property("smtp.mailfrom").map(domain_of).or_else(|| property("smtp.helo")),
        "dmarc" => {
            results.dmarc_domain = property("header.from");
            results.dmarc_policy = property("policy.dmarc");
        }
        _ => {}
    }
}

/// The results of a header, split at the semicolons between them, comments
/// removed (they may nest: "(google.com: domain of (x))"), and whether every
/// quote and comment was closed. A semicolon, a parenthesis or an equals sign
/// inside a quoted string belongs to a value: a sender chooses the address
/// `"a; dmarc=pass b"@example.org`, and checkers write it as it is, quoted
/// (RFC 8601 §2.2, RFC 5322 §3.2); a backslash escapes the next character.
fn results_of(value: &str) -> (Vec<String>, bool) {
    let mut parts = Vec::new();
    let mut part = String::new();
    let (mut depth, mut quoted, mut escaped) = (0usize, false, false);
    for c in value.chars() {
        let in_comment = depth > 0;
        if escaped {
            escaped = false;
        } else if c == '\\' && (quoted || in_comment) {
            escaped = true;
        } else if c == '"' && !in_comment {
            quoted = !quoted;
        } else if !quoted && c == '(' {
            depth += 1;
            continue;
        } else if !quoted && c == ')' {
            depth = depth.saturating_sub(1);
            continue;
        } else if !quoted && !in_comment && c == ';' {
            parts.push(std::mem::take(&mut part));
            continue;
        }
        if !in_comment {
            part.push(c);
        }
    }
    parts.push(part);
    (parts, depth == 0 && !quoted && !escaped)
}

/// The words of a result, a quoted string kept whole: `pass smtp.mailfrom="a b"@x`.
fn words_of(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let (mut quoted, mut escaped) = (false, false);
    for c in text.chars() {
        if escaped {
            escaped = false;
        } else if c == '\\' && quoted {
            escaped = true;
        } else if c == '"' {
            quoted = !quoted;
        } else if c.is_whitespace() && !quoted {
            if !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
            continue;
        }
        word.push(c);
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

/// A domain's organisational domain, as DMARC's relaxed alignment reads it
/// (RFC 7489 §3.2): the name registered under its public suffix, by the
/// Public Suffix List ("mail.example.co.uk" → "example.co.uk"; the `psl`
/// crate carries the list). None for a public suffix itself ("co.uk",
/// "github.io"), which nobody owns as a whole.
pub fn organisational(domain: &str) -> Option<String> {
    let domain = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    psl::domain_str(&domain).map(str::to_string)
}

/// Whether two domains belong together, as DMARC's relaxed alignment has it:
/// the same, or the same organisational domain (`organisational`):
/// "mail.example.org", "shop.example.org" and "example.org" do;
/// "a.github.io" and "github.io" do not, nor "victim.co.uk" and "co.uk": a
/// name under a public suffix belongs to whoever registered it.
pub(crate) fn aligned(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim().trim_end_matches('.').to_ascii_lowercase(), b.trim().trim_end_matches('.').to_ascii_lowercase());
    !a.is_empty() && !b.is_empty() && (a == b || organisational(&a).is_some_and(|org| organisational(&b).as_deref() == Some(org.as_str())))
}

/// The verdict on the sender, when the domain shown is not at hand: the domain
/// DMARC was checked for stands for it. See `judge_sender`.
pub fn judge(results: Option<&AuthResults>, list: Option<&Excuse>) -> (Trust, Proof) {
    judge_sender(results, list, None)
}

/// The verdict on the sender, and why. A DMARC failure is a forgery when the
/// domain asks receivers to act on it (quarantine, reject, or a provider's
/// result that does not say); with `p=none`, or on a mailing list someone
/// answers for (`list`: list headers, and `list_excused`'s answer), which
/// rewrites what it relays, it only leaves the sender unverified.
///
/// A proof counts only for the domain you are shown (`sender_domain`, the
/// address in From): a valid signature of another domain proves nothing about
/// it (anyone can sign with their own domain), and neither does a DMARC pass
/// for another From than the one shown (a message carrying two).
pub fn judge_sender(results: Option<&AuthResults>, list: Option<&Excuse>, sender_domain: Option<&str>) -> (Trust, Proof) {
    let Some(r) = results else { return (Trust::Unverified, Proof::NoResults) };
    let sender_domain = sender_domain.filter(|d| !d.is_empty());
    let checked = r.dmarc_domain.as_deref().filter(|d| !d.is_empty());
    let dmarc_for_sender = match (sender_domain, checked) {
        (Some(shown), Some(checked)) => aligned(shown, checked),
        _ => true,
    };
    let signed_by_sender = sender_domain.or(checked).is_some_and(|from| r.dkim_passed.iter().any(|d| aligned(from, d)));
    match r.dmarc {
        Some(Outcome::Pass) if dmarc_for_sender => (Trust::Verified, Proof::DmarcPass),
        Some(Outcome::Fail) if list.is_some() => {
            let list = list.cloned().unwrap_or_default();
            (Trust::Unverified, Proof::DmarcFailList { by: list.by, sealed: list.sealed })
        }
        Some(Outcome::Fail) if r.dmarc_policy.as_deref() == Some("none") => (Trust::Unverified, Proof::DmarcFailNoPolicy),
        Some(Outcome::Fail) => (Trust::Forged, Proof::DmarcFail),
        _ if signed_by_sender => (Trust::Verified, Proof::DkimPass),
        _ if r.dkim == Some(Outcome::Fail) && r.spf == Some(Outcome::Fail) => (Trust::Unverified, Proof::BothFailed),
        _ => (Trust::Unverified, Proof::NothingProves),
    }
}

/// How far a message's origin is proven: the confidence ladder of the
/// mail rows' design (the owner's decisions of 16 December 2026, questions
/// 30 to 33). It says what is proven, never whether the content is honest:
/// a forger signs with its own domain. Off the rows; the open message, the
/// sender's tooltip and « Pourquoi il est ici » say it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    /// Nothing could be checked, which is no failure: the domain publishes
    /// nothing, the check could not run, or the key is gone (late checks
    /// keep their passes alone: `read_auth_results`).
    Unknown,
    /// The server that delivered it is one the From domain allows (SPF passes
    /// for an aligned domain): weak, lost in a forward.
    Server,
    /// The From domain signed it (an aligned DKIM signature passes).
    Domain,
    /// Signed with a key kept for the From address (`pgp::Checked::author`):
    /// known only once the message is opened and its signature checked.
    Author,
}

impl Origin {
    /// "unknown", "server", "domain", "author".
    pub fn as_str(self) -> &'static str {
        match self {
            Origin::Unknown => "unknown",
            Origin::Server => "server",
            Origin::Domain => "domain",
            Origin::Author => "author",
        }
    }

    /// Read from its word; none for any other.
    pub fn read(text: &str) -> Option<Origin> {
        match text.trim() {
            "unknown" => Some(Origin::Unknown),
            "server" => Some(Origin::Server),
            "domain" => Some(Origin::Domain),
            "author" => Some(Origin::Author),
            _ => None,
        }
    }
}

/// How far the origin of a message from `sender_domain` is proven by the
/// results its account trusts (`read_auth_results`): an aligned DKIM pass is
/// the domain; an aligned SPF pass, or a DMARC pass that names neither (SPF
/// carries many), is the server; anything else is unknown. DMARC is no step
/// of its own: it asks for one of the two. The author's step comes from
/// OpenPGP (`Origin::Author`), never from these headers.
pub fn origin(results: Option<&AuthResults>, sender_domain: Option<&str>) -> Origin {
    let Some(r) = results else { return Origin::Unknown };
    let checked = r.dmarc_domain.as_deref().filter(|d| !d.is_empty());
    let Some(from) = sender_domain.filter(|d| !d.is_empty()).or(checked) else { return Origin::Unknown };
    if r.dkim_passed.iter().any(|d| aligned(from, d)) {
        return Origin::Domain;
    }
    let spf = r.spf == Some(Outcome::Pass) && r.spf_domain.as_deref().is_some_and(|d| aligned(from, d));
    let dmarc = r.dmarc == Some(Outcome::Pass) && checked.is_none_or(|d| aligned(from, d));
    if spf || dmarc { Origin::Server } else { Origin::Unknown }
}

/// Whether a message comes from the address it shows, as the results its
/// account trusts record it (`read_auth_results`: Sioul's own stamp, else
/// your provider's): a proof aligned with its From domain (`sender_domain`;
/// relaxed alignment, as DMARC: `origin`), a DKIM signature of that domain
/// or an SPF pass for it, DMARC passing; or ARC passing on a chain whose seal
/// placed before your provider received the message is a sealer's you trust
/// (`arc_voucher`: your provider's, when mail was forwarded inside it, or one
/// of your own domains'): forwarding breaks SPF, and a forwarder that changes
/// the message breaks DKIM, but anyone can seal a chain of their own, and
/// your provider's own seal on arrival answers for nothing below it (review
/// of 01ca9df, 1). Results that prove nothing aligned (an SPF pass for
/// another domain, nothing published, a softfail) leave it unproven: until
/// 27 December 2026 only SPF and DKIM both failing did, and a From written
/// at a domain without an enforcing DMARC policy took a known person's place
/// (security audit, second pass, B-3). Unproven is no forgery: it is never
/// set aside for it. No results at all (nothing could be checked), or results
/// made only late with nothing from arrival under them, say nothing either way. DMARC failing under a policy is forged
/// (`judge_sender`), set aside before this is asked. Mail that is not
/// authenticated is not taken as coming from the address it shows: no route
/// on that address, no rule acting on that sender's mail, no agent told it
/// is theirs (porch.rs `Sender::unproven`).
pub fn authenticated(results: Option<&AuthResults>, headers: &RawHeaders, sealers: &Sealers, sender_domain: Option<&str>) -> bool {
    let Some(r) = results else { return true };
    // Checked only long after it arrived, with nothing recorded on arrival under it (a first sync
    // of old mail on a host that writes no results): it says nothing either way, as no results do.
    // A late check only raises what arrival said, never lowers it (the owner's rule of 16 December
    // 2026; review 94 R94-1). What it kept that passes, aligned, still proves.
    if r.late && !r.arrival {
        return true;
    }
    origin(Some(r), sender_domain) != Origin::Unknown || (r.arc == Some(Outcome::Pass) && arc_voucher(headers, sealers).is_some_and(|voucher| sealers.trusts(&voucher)))
}

/// Whose ARC seal vouches for mail that failed on its way (`authenticated`,
/// `list_excused`): your provider's (the hosts of the ids it writes its
/// results under; Sioul's own stamp seals nothing) and your own domains,
/// kept apart: your provider's newest seal may be its own on arrival
/// (`arc_voucher`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sealers {
    pub provider: Vec<String>,
    pub own: Vec<String>,
}

impl Sealers {
    /// Whether a seal's domain is one of them.
    pub fn trusts(&self, domain: &str) -> bool {
        self.provider.iter().chain(&self.own).any(|s| aligned(domain, s))
    }

    /// Whether a seal's domain is your provider's.
    pub fn provider(&self, domain: &str) -> bool {
        self.provider.iter().any(|s| aligned(domain, s))
    }
}

/// The sealers of an account: its trusted ids' hosts, then your own domains
/// (the Porch's, `Config::own_domains`).
pub fn sealers(trusted_ids: &[String], own_domains: &[String]) -> Sealers {
    Sealers {
        provider: trusted_ids.iter().map(|id| id.trim().to_ascii_lowercase()).filter(|id| id.contains('.') && !id.ends_with(".invalid")).collect(),
        own: own_domains.to_vec(),
    }
}

/// Who answered for a mailing list's DMARC failure (`list_excused`): the domain
/// that signed it for the list, or that sealed the way it came (`sealed`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Excuse {
    pub by: String,
    pub sealed: bool,
}

/// Who answers for a mailing list's message that fails DMARC, so that it stays
/// unverified rather than forged (`judge_sender`'s `list`; decided 3 November
/// 2026): none when nobody does. A list rewrites what it relays and breaks the
/// sender's signature, but anyone can write list headers: the exemption holds
/// only when someone answers for the relay. Either a trusted ARC seal passed
/// (the one placed before your provider received the message, `arc_voucher`,
/// as `authenticated` reads it), or a DKIM signature passed for the list's
/// own domain (`list_domains`). Anyone with a domain can sign a "list" naming
/// itself: no reputation of lists exists, so the reason line names who
/// answered (`Proof::DmarcFailList`). Callers ask it only of mail whose
/// headers say it is a list (`Card::is_list`).
pub fn list_excused(results: Option<&AuthResults>, headers: &RawHeaders, sealers: &Sealers) -> Option<Excuse> {
    let r = results?;
    if r.arc == Some(Outcome::Pass)
        && let Some(voucher) = arc_voucher(headers, sealers).filter(|v| sealers.trusts(v))
    {
        return Some(Excuse { by: voucher, sealed: true });
    }
    let lists = list_domains(headers);
    r.dkim_passed.iter().find(|signer| lists.iter().any(|list| aligned(signer, list))).map(|signer| Excuse { by: signer.to_ascii_lowercase(), sealed: false })
}

/// A list's own domains, as its headers name them: List-Id's namespace
/// (`<news.lists.example.org>`: lists.example.org, RFC 2919), the address
/// of List-Post (`<mailto:news@lists.example.org>`), and of Sender, which
/// list servers set to their own address.
fn list_domains(headers: &RawHeaders) -> Vec<String> {
    let bracketed = |value: &str| value.rsplit_once('<').and_then(|(_, rest)| rest.split_once('>')).map(|(inside, _)| inside.trim().to_ascii_lowercase());
    let domain_of = |address: &str| address.rsplit_once('@').map(|(_, d)| d.trim().trim_end_matches('>').to_ascii_lowercase()).filter(|d| d.contains('.'));
    let mut out = Vec::new();
    if let Some(id) = headers.first("List-Id").and_then(bracketed).or_else(|| headers.first("List-Id").map(|v| v.trim().to_ascii_lowercase())) {
        out.extend(id.split_once('.').map(|(_, namespace)| namespace.to_string()).filter(|n| n.contains('.')));
    }
    if let Some(post) = headers.first("List-Post").and_then(bracketed) {
        out.extend(post.strip_prefix("mailto:").and_then(|a| domain_of(a.split('?').next().unwrap_or(a))));
    }
    if let Some(sender) = headers.first("Sender") {
        out.extend(domain_of(&bracketed(sender).unwrap_or_else(|| sender.trim().to_string())));
    }
    out
}

/// The domains that sealed the ARC sets, newest first: each `ARC-Seal`'s `d=`
/// by its instance (`i=`), lower case (RFC 8617 §4.1.3).
fn arc_sealers(headers: &RawHeaders) -> Vec<String> {
    let mut seals: Vec<(u32, String)> = headers
        .all("ARC-Seal")
        .filter_map(|seal| {
            let tags: Vec<(&str, &str)> = seal.split(';').filter_map(|tag| tag.split_once('=')).map(|(k, v)| (k.trim(), v.trim())).collect();
            let tag = |name: &str| tags.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| *v);
            Some((tag("i")?.parse::<u32>().ok()?, tag("d")?.to_ascii_lowercase()))
        })
        .collect();
    seals.sort_by(|a, b| b.0.cmp(&a.0));
    seals.dedup_by_key(|(instance, _)| *instance);
    seals.into_iter().map(|(_, domain)| domain).collect()
}

/// The domain whose ARC seal answers for the way a message came: the newest
/// seal placed before your provider received it (review of 01ca9df, 1).
/// Gmail and Microsoft seal every message as it arrives, so the newest seal
/// is often your provider's own, and it answers for nothing below it: then
/// the seal below answers (your provider again, when mail was forwarded
/// inside it; one of your own domains; anyone), and with none below, none
/// does. A provider that never seals on arrival: the newest seal.
pub fn arc_voucher(headers: &RawHeaders, sealers: &Sealers) -> Option<String> {
    let seals = arc_sealers(headers);
    let newest = seals.first()?;
    if sealers.provider(newest) { seals.get(1).cloned() } else { Some(newest.clone()) }
}

/// Where the message entered your provider: the first server, from the top of
/// the `Received` chain, that handed it over from a public address. SPF and the
/// reverse DNS are checked on it; every hop below it could be written by anyone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Boundary {
    pub ip: IpAddr,
    /// The name the sending server gave (HELO/EHLO).
    pub helo: String,
    /// The receiving server.
    pub by: String,
}

/// Walking down from the top, the lines your provider writes above where mail
/// comes in passed (`above_entry`), the first other line: where the message
/// came in, when the address its server saw reads (`seen_ip`) and is public.
/// A line written another way gives none: the lines below it are the
/// sender's to write, so no address of theirs is taken for where it came in.
/// Nor does a line from a private or local address, a local program's
/// submission, or a hop between Microsoft 365's servers seen from elsewhere:
/// a message can come in on such a line from inside the provider (a script
/// on a shared host, a colleague's mail client), and the first line from a
/// public address below it is then one its sender wrote. Sioul checks no
/// SPF of its own on such mail (`sioul_sync::verify`), and only a signature
/// proves its sender.
pub fn boundary(headers: &RawHeaders) -> Option<Boundary> {
    let mut microsoft = false;
    let received = headers.all("Received").find(|r| {
        let passed = above_entry(r);
        microsoft |= passed && microsoft_hop(r);
        !passed
    })?;
    // Past a hop between Microsoft 365's servers, only its Internet frontend's line is where mail
    // comes in: one sent from inside Microsoft 365 (Outlook, its web app) has none, and the next
    // line is its sender's (review 94 R94-5).
    if microsoft_hop(received) || (microsoft && !microsoft_frontend(received)) {
        return None;
    }
    let ip = seen_ip(received).filter(is_public)?;
    let (first, rest) = from_clause(received)?;
    // qmail writes the name given in HELO apart, when it is not the reverse DNS name it writes first.
    let helo = leading_groups(rest).first().and_then(|g| helo_group(g)).unwrap_or_else(|| first.split('(').next().unwrap_or(first)).trim_end_matches('.').to_string();
    let by = received.split(" by ").nth(1)?.split_whitespace().next()?.trim_end_matches([';', '.']).to_string();
    Some(Boundary { ip, helo, by })
}

/// The envelope sender (MAIL FROM), as the receiving server recorded it in Return-Path;
/// empty for a bounce (`<>`).
pub fn mail_from(headers: &RawHeaders) -> Option<String> {
    let value = headers.first("Return-Path")?.trim();
    Some(value.trim_start_matches('<').trim_end_matches('>').trim().to_string())
}

/// How long after a message arrived Sioul's own check of it still says what
/// was true then: 7 days, in seconds. Later, keys may have rotated or gone
/// (some signatures also expire within days) and servers moved, so a
/// failure says something of today's DNS and nothing of the message; a pass
/// is still a proof, since the key or the server its domain names today
/// verifies it. The number is this design's own (mail rows, question 29,
/// 16 December 2026), long enough for a device left off a week; how long
/// senders keep an old key published was not researched. Not the spam
/// filter's `spam::features::LATE` (30 days), which only weighs features.
pub const ARRIVAL_WINDOW: i64 = 7 * 86_400;

/// Written after the id of a stamp of Sioul's made late (`late_stamp`):
/// what did not pass was left out. Read back by `parse_auth_results`.
pub const LATE_COMMENT: &str = "(checked late: only what passed is kept)";

/// Written beside SPF and DMARC in a stamp of Sioul's when no line of your
/// provider's says where the message came in (`boundary` gives none): both
/// said `none`, so that no header under your provider's id, which its sender
/// may have written on that path, says otherwise (review 94 R94-3). Kept by
/// a late stamp too (`late_stamp`).
pub const NO_WAY_IN: &str = "(no line of your provider's says where it came in)";

/// Written beside `dkim=none` in a stamp of Sioul's when the whole message was
/// read and carries no signature: said, so that no header under your
/// provider's id, which its sender may have written, fills DKIM (review 94
/// R94-8). Kept by a late stamp too (`late_stamp`).
pub const NO_SIGNATURE: &str = "(no signature)";

/// Written after the id of a stamp of Sioul's whose checks did not finish in
/// time on arrival (`unfinished_stamp`): nothing proven, the message checked
/// again at the next start (review 94 R94-2).
pub const UNFINISHED_COMMENT: &str = "(checks did not finish)";

/// The stamp of checks that did not finish on arrival (a sender's keys that
/// never answer, a slow network), under `own_id`: it proves nothing, so the
/// sender stays unproven (`authenticated`), never forged; `sioul_sync::verify`
/// checks such a message again at its next start and puts its own stamp in
/// its place. Without it, mail whose checks a sender makes run out of time
/// would carry no results at all, which say nothing either way.
pub fn unfinished_stamp(own_id: &str) -> String {
    format!("Authentication-Results: {own_id} {UNFINISHED_COMMENT};\r\n\tnone\r\n")
}

/// Whether a stamp of Sioul's says only that the DNS did not answer: no
/// method passed, at least one met a temporary error, and none said more
/// (`none` aside). Such checks prove nothing of the message, so the stamp of
/// checks that did not finish is written in their place and they are made
/// again (review 94 R94-9: a captive portal, a flaky network).
pub fn unanswered(stamp: &str) -> bool {
    let outcomes: Vec<Outcome> = stamp
        .trim_end_matches(['\r', '\n'])
        .split(";\r\n\t")
        .skip(1)
        .filter_map(|part| part.split_once('='))
        // The proofs alone: the reverse DNS and ARC prove nothing of the sender here.
        .filter(|(method, _)| matches!(method.trim().to_ascii_lowercase().as_str(), "spf" | "dkim" | "dmarc"))
        .filter_map(|(_, rest)| words_of(rest).first().map(|word| Outcome::parse(word)))
        .collect();
    outcomes.contains(&Outcome::TempError) && outcomes.iter().all(|o| matches!(o, Outcome::TempError | Outcome::None))
}

/// Whether a stamp of Sioul's (`own_stamps`) is one of checks that did not finish (`unfinished_stamp`).
pub fn unfinished(stamp: &[u8]) -> bool {
    let line = stamp.split(|b| *b == b';').next().unwrap_or_default();
    String::from_utf8_lossy(line).contains(UNFINISHED_COMMENT)
}

/// When the message reached your provider, Unix seconds: the date of its
/// topmost `Received` line, which your provider writes as it delivers it
/// (a sender writes only below it, RFC 5321 §4.4); without any such line
/// (a message copied into the mailbox, never delivered), its Date. None
/// when the one that counts does not read: a sender's Date is never taken
/// for a provider's line that does not.
pub fn arrived_at(headers: &RawHeaders) -> Option<i64> {
    let seconds = |text: &str| mail_parser::DateTime::parse_rfc822(&format!("{}\n", text.trim())).filter(mail_parser::DateTime::is_valid).map(|d| d.to_timestamp());
    match headers.first("Received") {
        Some(received) => received.rsplit_once(';').and_then(|(_, date)| seconds(date)),
        None => headers.first("Date").and_then(seconds),
    }
}

/// Whether checks made at `now` (Unix seconds) are late for this message:
/// more than `ARRIVAL_WINDOW` after it arrived (`arrived_at`), or when that
/// is unknown. Late, a check counts only where it passes.
pub fn checked_late(headers: &RawHeaders, now: i64) -> bool {
    arrived_at(headers).is_none_or(|at| now - at > ARRIVAL_WINDOW)
}

/// A stamp of Sioul's ("Authentication-Results: sioul-….invalid; dkim=… ;
/// spf=…", as `sioul_sync::verify` writes it, each result on a line of its
/// own) made late: its passes alone, `LATE_COMMENT` after its id, "none"
/// when nothing passed. A failure, an error (`temperror`, `permerror`), an
/// expired signature (`neutral`) found late says nothing of the message.
pub fn late_stamp(header: &str) -> String {
    let body = header.trim_end_matches(['\r', '\n']);
    let mut parts = body.split(";\r\n\t");
    let first = parts.next().unwrap_or_default();
    let first = first.strip_suffix("; none").unwrap_or(first);
    let first = if first.contains(LATE_COMMENT) { first.to_string() } else { format!("{first} {LATE_COMMENT}") };
    // What passed, and the methods no way in left unchecked (`NO_WAY_IN`), which no failure is.
    let passed: Vec<&str> = parts.filter(|part| passes(part) || part.contains(NO_WAY_IN) || part.contains(NO_SIGNATURE)).collect();
    if passed.is_empty() { format!("{first};\r\n\tnone\r\n") } else { format!("{first};\r\n\t{}\r\n", passed.join(";\r\n\t")) }
}

/// Whether one result of a stamp ("dkim=pass header.d=…") passed.
fn passes(part: &str) -> bool {
    part.split_once('=').is_some_and(|(_, rest)| words_of(rest).first().is_some_and(|w| Outcome::parse(w) == Outcome::Pass))
}

/// Sioul's own stamps on top of a stored message, under `own_id`: each
/// whole (its folded lines and their line ends), top to bottom, and where
/// the message below them starts.
pub fn own_stamps<'r>(raw: &'r [u8], own_id: &str) -> (Vec<&'r [u8]>, usize) {
    let start = format!("Authentication-Results: {own_id}");
    let (mut stamps, mut at) = (Vec::new(), 0);
    while raw[at..].starts_with(start.as_bytes()) && raw[at + start.len()..].first().is_some_and(|b| matches!(*b, b';' | b' ' | b'\t')) {
        let mut end = at;
        for line in raw[at..].split_inclusive(|b| *b == b'\n') {
            if end > at && !line.starts_with(b" ") && !line.starts_with(b"\t") {
                break;
            }
            end += line.len();
        }
        stamps.push(&raw[at..end]);
        at = end;
    }
    (stamps, at)
}

/// A stored message whose stamp an earlier Sioul wrote late, softened: the
/// first stamp under `own_id`, written with no `LATE_COMMENT` by a version
/// that wrote failures whenever it checked, is taken as made when the file
/// was stored (`fetched`, Unix seconds, its name's first number: Sioul
/// checks as it stores); stored more than `ARRIVAL_WINDOW` after the message
/// arrived (or either unknown), it keeps its passes alone (`late_stamp`).
/// None when there is nothing to change. The limit: mail stored before
/// Sioul checked anything, and checked at a later start, was checked later
/// than its name says; stored within the window, its failures stay.
pub fn soften_legacy(raw: &[u8], own_id: &str, fetched: Option<i64>) -> Option<Vec<u8>> {
    let (stamps, rest) = own_stamps(raw, own_id);
    let first = String::from_utf8_lossy(stamps.first()?).to_string();
    if first.contains(LATE_COMMENT) || first.contains(UNFINISHED_COMMENT) {
        return None;
    }
    let message = &raw[rest..];
    let late = match (fetched, arrived_at(&RawHeaders::parse(message))) {
        (Some(fetched), Some(arrived)) => fetched - arrived > ARRIVAL_WINDOW,
        _ => true,
    };
    // Nothing but passes: nothing to take back.
    if !late || first.trim_end_matches(['\r', '\n']).split(";\r\n\t").skip(1).all(passes) {
        return None;
    }
    let mut out = late_stamp(&first).into_bytes();
    for stamp in &stamps[1..] {
        out.extend_from_slice(stamp);
    }
    out.extend_from_slice(message);
    Some(out)
}

/// Whether an address is on the public Internet: not private, loopback,
/// link-local, unspecified, a documentation range, shared or reserved (and
/// for IPv6, not loopback, unspecified, unique-local or link-local; an
/// IPv4-mapped one as its IPv4). Where a message came in (`boundary`), and
/// what a contact's photo may be asked of (sioul-sync's `stalls::PublicOnly`).
pub fn is_public(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            // Shared (carrier-grade NAT, 100.64/10), "this network" (0/8), benchmarking (198.18/15), reserved (240/4).
            let unrouted = (a == 100 && (64..128).contains(&b)) || a == 0 || (a == 198 && (b & 0xfe) == 18) || a >= 240;
            !(v4.is_private() || v4.is_loopback() || v4.is_link_local() || v4.is_unspecified() || v4.is_documentation() || unrouted)
        }
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => is_public(&IpAddr::V4(v4)),
            None => !(v6.is_loopback() || v6.is_unspecified() || (v6.segments()[0] & 0xfe00) == 0xfc00 || (v6.segments()[0] & 0xffc0) == 0xfe80),
        },
    }
}

/// The verdict of the provider's own spam filter, when it left one.
#[derive(Debug, Clone, PartialEq)]
pub struct SpamVerdict {
    pub flagged: bool,
    pub score: Option<f32>,
    pub source: &'static str,
}

/// Reads SpamAssassin's X-Spam-* headers, else rspamd's, among the fields
/// your provider wrote (`written_on_arrival`) and nowhere else: a sender
/// writes what it likes into its own message, "X-Spam-Flag: NO" too, and its
/// outgoing server's filter judges what it sends, not what you receive.
pub fn read_spam_verdict(headers: &RawHeaders) -> Option<SpamVerdict> {
    let provider = written_on_arrival(headers);
    spamassassin(&provider).or_else(|| rspamd(&provider))
}

/// The fields your provider wrote on a message once it took it in, top to
/// bottom: those above the `Received` line where it came in from the Internet.
///
/// Each server adds its lines on top of what it is handed (RFC 5321 §4.4), so
/// whatever a sender wrote, its own servers' lines included, lies below that
/// line, and nothing above it is theirs. Walking down from the top, the
/// provider's own hops are passed: a line without `from` (a server handing
/// the message to itself), one from a private or local address (a filter, an
/// antivirus, the next server inside), the delivery into the mailbox (LMTP:
/// Dovecot and Cyrus add their line on top of the filters' verdicts). The
/// walk stops at the first line from a public address, where the message came
/// in, or at one it cannot read (an address written another way): the fields
/// above it are the provider's. Sioul's own results, on the very top, are
/// neither a line nor a verdict. Mail that never came from outside (only
/// private addresses) ends at its lowest `Received`; mail without any (copied
/// into the mailbox, never delivered) has nothing of its provider's. A filter
/// that adds its verdict at the bottom of the block, or just below the line
/// where the message came in, cannot be told from the sender: its verdict is not read.
fn written_on_arrival(headers: &RawHeaders) -> RawHeaders {
    let mut lowest = 0;
    for (at, (name, value)) in headers.fields().enumerate() {
        if !name.eq_ignore_ascii_case("Received") {
            continue;
        }
        if !inside_hop(value) {
            return headers.top(at);
        }
        lowest = at;
    }
    headers.top(lowest)
}

/// A hop inside your provider, as its `Received` line says: no `from`, a
/// private or local address in it, the delivery into the mailbox, or a hop
/// between Microsoft 365's own servers (`microsoft_hop`).
fn inside_hop(received: &str) -> bool {
    let from = received.trim_start().get(..5).is_some_and(|w| w.eq_ignore_ascii_case("from "));
    if !from || microsoft_hop(received) {
        return true;
    }
    match seen_ip(received) {
        Some(ip) => !is_public(&ip),
        None => lmtp(received),
    }
}

/// A `Received` line your provider writes above where mail comes in, and on
/// which no message comes in (`boundary`): a line without `from` (a server
/// handing the message to itself), but a local program's submission
/// (`local_submission`); the delivery into the mailbox (LMTP) from no
/// address on the Internet; a hop between Microsoft 365's servers
/// (`microsoft_hop`) seen from an address of Microsoft's own
/// (`microsoft_own`). A line from a private or local address is no longer
/// passed here, as `inside_hop` passes it: a filter's or a relay's on the
/// provider's own machines, it is also how a sender on them hands its
/// message in (security audit, second pass, B-1).
fn above_entry(received: &str) -> bool {
    let from = received.trim_start().get(..5).is_some_and(|w| w.eq_ignore_ascii_case("from "));
    if !from {
        return !local_submission(received);
    }
    if microsoft_hop(received) {
        return seen_ip(received).is_some_and(|ip| microsoft_own(&ip));
    }
    lmtp(received) && seen_ip(received).is_none_or(|ip| !is_public(&ip))
}

/// A line a local program writes as it hands in a message it was given on
/// the machine itself: Postfix's pickup ("by host (Postfix, from userid
/// 1000)"), qmail's injection ("(qmail 2227 invoked by uid 1000)", "invoked
/// by alias"), sendmail's submission ("(from user@localhost) by host
/// (8.15.2/Submit)"). Anyone with an account on that machine writes the rest.
fn local_submission(received: &str) -> bool {
    let lower = received.to_ascii_lowercase();
    lower.trim_start().starts_with("(from ") || lower.contains("from userid") || lower.contains("invoked by ")
}

/// An address Microsoft 365's servers use between themselves: one no server
/// on the Internet sends from (`is_public`), or one of Microsoft's own IPv6
/// blocks (2603:1000::/24, 2a01:111::/32). A colleague's client handing its
/// message to a Microsoft 365 server is seen from its own address.
fn microsoft_own(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V6(v6) if v6.to_ipv4_mapped().is_none() => {
            let [first, second, ..] = v6.segments();
            !is_public(ip) || (first == 0x2603 && (second & 0xff00) == 0x1000) || (first == 0x2a01 && second == 0x0111)
        }
        _ => !is_public(ip),
    }
}

/// The names Microsoft 365's servers carry between themselves, as each
/// writes its own after `by`: its mailboxes and relays (`*.prod.outlook.com`,
/// `*.prod.exchangelabs.com`), its frontends inside (`*.outlook.office365.com`)
/// and its filters (`*.prod.protection.outlook.com`).
const MICROSOFT_INSIDE: [&str; 4] = [".prod.outlook.com", ".prod.exchangelabs.com", ".outlook.office365.com", ".prod.protection.outlook.com"];

/// A hop between Microsoft 365's own servers: received by one of the names
/// they carry between themselves (`MICROSOFT_INSIDE`). Those hops pass the
/// message from one public address of Microsoft's to another, so an address
/// cannot tell them from where the message came in, which is the hop received
/// by its Internet frontend, `*.mail.protection.outlook.com` ("Received: from
/// mail.sender.example (203.0.113.25) by BN8NAM12FT034.mail.protection.outlook.com
/// (10.13.182.135) with Microsoft SMTP Server … via Frontend Transport"). The
/// receiving server writes its own name, and the lines above where the message
/// came in are Microsoft's: no sender writes one of them.
fn microsoft_hop(received: &str) -> bool {
    let Some(by) = received.split(" by ").nth(1).and_then(|b| b.split_whitespace().next()) else { return false };
    let by = by.trim_end_matches([';', '.']).to_ascii_lowercase();
    !by.ends_with(".mail.protection.outlook.com") && MICROSOFT_INSIDE.iter().any(|suffix| by.ends_with(suffix))
}

/// A line received by Microsoft 365's Internet frontend (`*.mail.protection.outlook.com`).
fn microsoft_frontend(received: &str) -> bool {
    received.split(" by ").nth(1).and_then(|b| b.split_whitespace().next()).is_some_and(|by| by.trim_end_matches([';', '.']).to_ascii_lowercase().ends_with(".mail.protection.outlook.com"))
}

/// "… with LMTP id …", LMTPS, LMTPA, LMTPSA (RFC 3848): the mailbox's own delivery.
fn lmtp(received: &str) -> bool {
    let words: Vec<&str> = received.split_whitespace().collect();
    words.windows(2).any(|pair| pair[0].eq_ignore_ascii_case("with") && pair[1].get(..4).is_some_and(|p| p.eq_ignore_ascii_case("LMTP")))
}

/// `X-Spam-Flag: YES`, `X-Spam-Status: Yes, score=9.1 required=5.0 tests=...`.
fn spamassassin(headers: &RawHeaders) -> Option<SpamVerdict> {
    let flag = headers.first("X-Spam-Flag").map(|v| v.trim().eq_ignore_ascii_case("yes"));
    let status = headers.first("X-Spam-Status");
    if flag.is_none() && status.is_none() {
        return None;
    }
    let says_yes = status.is_some_and(|s| s.trim_start().to_ascii_lowercase().starts_with("yes"));
    let score = status.and_then(|s| number_after(s, "score="));
    Some(SpamVerdict { flagged: flag.unwrap_or(false) || says_yes, score, source: "SpamAssassin" })
}

/// `X-Spamd-Result: default: True [12.30 / 15.00]; ...`, `X-Spam: Yes`, `X-Rspamd-Score`.
fn rspamd(headers: &RawHeaders) -> Option<SpamVerdict> {
    let result = headers.first("X-Spamd-Result");
    let flag = headers.first("X-Spam").map(|v| v.trim().eq_ignore_ascii_case("yes"));
    if result.is_none() && flag.is_none() {
        return None;
    }
    let says_true = result.is_some_and(|r| r.to_ascii_lowercase().contains("default: true"));
    let score = result
        .and_then(|r| number_after(r, "["))
        .or_else(|| headers.first("X-Rspamd-Score").and_then(|s| s.trim().parse().ok()));
    Some(SpamVerdict { flagged: flag.unwrap_or(false) || says_true, score, source: "rspamd" })
}

fn number_after(text: &str, marker: &str) -> Option<f32> {
    let start = text.find(marker)? + marker.len();
    let number: String = text[start..]
        .trim_start()
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    number.parse().ok()
}

/// The IP addresses of the servers the message came through, newest first.
///
/// Kept for the next step: the sender's reputation is checked on the address
/// your provider received the message from, the trust boundary
/// (docs/design.md, "Trust").
pub fn route_ips(headers: &RawHeaders) -> Vec<IpAddr> {
    headers.all("Received").filter_map(seen_ip).collect()
}

/// The address the receiving server saw, `[203.0.113.7]` or `[IPv6:2001:db8::1]`,
/// in a Received header's `from` clause: `from helo (rdns [203.0.113.7])`,
/// `from rdns ([203.0.113.7]:5126 helo=x)`, or `from [203.0.113.7] (helo=x)`
/// when the address has no name. The first word is, with most servers, the
/// name the sender gave in HELO, which it may write `[192.0.2.1]`, as it may
/// the `helo=` in the parentheses: neither counts while the server wrote the
/// address it saw.
fn bracketed_ip(received: &str) -> Option<IpAddr> {
    let (first, rest) = from_clause(received)?;
    let address = |inner: &str| inner.strip_prefix("IPv6:").unwrap_or(inner).parse::<IpAddr>().ok();
    let mut depth = 0usize;
    for (at, c) in rest.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            '[' if depth > 0 => {
                let before = rest[..at].trim_end().to_ascii_lowercase();
                let helo = ["helo=", "ehlo=", "helo", "ehlo"].iter().any(|w| before.strip_suffix(w).is_some_and(|b| b.is_empty() || b.ends_with([' ', '\t', '('])));
                let seen = rest[at + 1..].find(']').and_then(|end| address(&rest[at + 1..at + 1 + end]));
                if let (false, Some(ip)) = (helo, seen) {
                    return Some(ip);
                }
            }
            _ => {}
        }
    }
    first.strip_prefix('[').and_then(|f| f.split(']').next()).and_then(address)
}

/// A `Received` line's `from` clause, up to " by ": its first word (the
/// name given in HELO, with most servers; the reverse DNS name with qmail)
/// and what follows it; none for a line without `from`.
fn from_clause(received: &str) -> Option<(&str, &str)> {
    let clause = received.split(" by ").next().unwrap_or(received).trim_start();
    let words = clause.get(..5).filter(|w| w.eq_ignore_ascii_case("from ")).map(|_| clause[5..].trim_start())?;
    Some(words.split_once(char::is_whitespace).map_or((words, ""), |(first, rest)| (first, rest.trim_start())))
}

/// The parenthesised groups that open `text`, one after the other:
/// "(HELO x) (203.0.113.5) with SMTP" → "HELO x", "203.0.113.5".
fn leading_groups(text: &str) -> Vec<&str> {
    let mut groups = Vec::new();
    let mut at = text.trim_start();
    while let Some(inner) = at.strip_prefix('(') {
        let mut depth = 1usize;
        let Some(end) = inner.char_indices().find_map(|(i, c)| {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
            (depth == 0).then_some(i)
        }) else {
            break;
        };
        groups.push(&inner[..end]);
        at = inner[end + 1..].trim_start();
    }
    groups
}

/// The name a group gives in HELO, qmail's "(HELO mail.sender.example)".
fn helo_group(group: &str) -> Option<&str> {
    let (head, name) = group.trim().split_once(char::is_whitespace)?;
    (head.eq_ignore_ascii_case("HELO") || head.eq_ignore_ascii_case("EHLO")).then(|| name.trim())
}

/// The address in parentheses without brackets, right after the first word,
/// as Microsoft 365 and Exchange write it ("from mail.sender.example
/// (203.0.113.25) by …", "(2001:db8::25)"), and qmail ("from unknown (HELO
/// mail.sender.example) (203.0.113.5) by …"; "(ident@203.0.113.5)", where what
/// comes before the last "@" is what the sender's ident service said). The
/// group holds the address alone, a HELO group before it passed: a group
/// holding anything else is not read.
fn parenthesised_ip(rest: &str) -> Option<IpAddr> {
    let groups = leading_groups(rest);
    let mut groups = groups.iter().skip_while(|g| helo_group(g).is_some());
    let group = groups.next()?.trim();
    let address = group.rsplit_once('@').map_or(group, |(_, ip)| ip);
    address.strip_prefix("IPv6:").unwrap_or(address).parse().ok()
}

/// The address the receiving server saw, in any of the forms servers write
/// it: in brackets (`bracketed_ip`), else in parentheses alone
/// (`parenthesised_ip`: Microsoft 365, Exchange, qmail).
fn seen_ip(received: &str) -> Option<IpAddr> {
    bracketed_ip(received).or_else(|| from_clause(received).and_then(|(_, rest)| parenthesised_ip(rest)))
}

// Your provider's subject tag (part 2 of 4 November 2026). A filter that calls
// a message spam often writes a tag at the start of its Subject
// (SpamAssassin's `rewrite_header Subject`, Amavis, rspamd's "rewrite
// subject"), whatever string its administrator chose; a signature over the
// Subject then fails, though nothing its sender wrote changed. The tags are
// found by their shape, never by a list of words, and a Subject without them
// is taken only when a signature verifies over it: a signature can only
// verify over the Subject its signer signed.

/// The most tags taken off one Subject, one at a time.
pub const SUBJECT_TAGS: usize = 3;

/// Where each of the first tags at the start of a Subject's value ends, its
/// spaces after it included (a fold too: a line end and the spaces of the
/// next line), as many as there are up to `SUBJECT_TAGS`, the first one's
/// start before them: `(start, ends)`, offsets into `value`. A tag is text
/// between stars ("***Possible-SPAM***", "*****SPAM*****"), brackets
/// (`[SPAM]`), braces ("{Spam?}") or parentheses ("(Pourriel)"), at most 60
/// bytes inside, or a word ending with a colon ("SPAM:"), at most 40 bytes.
/// An encoded Subject (RFC 2047) keeps its tag before its encoded words, as
/// `rewrite_header` writes it: there it is found; a Subject encoded again
/// whole, its tag inside the encoded text, has none to find.
pub fn subject_tag_ends(value: &[u8]) -> (usize, Vec<usize>) {
    let spaces = |at: usize| -> usize {
        let mut at = at;
        loop {
            match value.get(at) {
                Some(b' ' | b'\t') => at += 1,
                Some(b'\r') if value.get(at + 1) == Some(&b'\n') && matches!(value.get(at + 2), Some(b' ' | b'\t')) => at += 2,
                Some(b'\n') if matches!(value.get(at + 1), Some(b' ' | b'\t')) => at += 1,
                _ => return at,
            }
        }
    };
    let start = spaces(0);
    let mut ends = Vec::new();
    let mut at = start;
    while ends.len() < SUBJECT_TAGS {
        let Some(end) = tag_at(value, at) else { break };
        at = spaces(end);
        ends.push(at);
    }
    (start, ends)
}

/// The end of one tag starting at `at` (`subject_tag_ends`), its closing mark included.
fn tag_at(value: &[u8], at: usize) -> Option<usize> {
    let inside = |b: &u8, close: u8| *b != close && *b != b'\r' && *b != b'\n';
    match *value.get(at)? {
        b'*' => {
            let open = value[at..].iter().take_while(|b| **b == b'*').count();
            let text = value[at + open..].iter().take_while(|b| inside(b, b'*')).count();
            let close = value[at + open + text..].iter().take_while(|b| **b == b'*').count();
            (text > 0 && text <= 60 && close > 0).then_some(at + open + text + close)
        }
        open @ (b'[' | b'{' | b'(') => {
            let close = match open {
                b'[' => b']',
                b'{' => b'}',
                _ => b')',
            };
            let text = value[at + 1..].iter().take_while(|b| inside(b, close)).count();
            (text > 0 && text <= 60 && value.get(at + 1 + text) == Some(&close)).then_some(at + 2 + text)
        }
        _ => {
            let word = value[at..].iter().take_while(|b| !b.is_ascii_whitespace() && !matches!(b, b':' | b'*' | b'[' | b']' | b'{' | b'}' | b'(' | b')')).count();
            (word > 0 && word <= 40 && value.get(at + word) == Some(&b':')).then_some(at + word + 1)
        }
    }
}

/// The message with its Subject's first `tags` tags taken off, each with the
/// spaces after it, in its raw header block, all else byte for byte; none
/// when it has no Subject, more than one (no signer's choice can be told
/// then), or fewer tags.
pub fn without_subject_tags(raw: &[u8], tags: usize) -> Option<Vec<u8>> {
    if tags == 0 {
        return None;
    }
    let block = header_block_end(raw);
    let mut subject: Option<(usize, usize)> = None;
    let mut at = 0;
    while at < block {
        // One field: its first line, then the lines that fold it (starting with a space or a tab).
        let line_end = |from: usize| raw[from..block].iter().position(|b| *b == b'\n').map_or(block, |p| from + p + 1);
        let mut end = line_end(at);
        while end < block && matches!(raw.get(end), Some(b' ' | b'\t')) {
            end = line_end(end);
        }
        let field = &raw[at..end];
        if field.len() > 8 && field[..8].eq_ignore_ascii_case(b"subject:") {
            if subject.is_some() {
                return None;
            }
            subject = Some((at + 8, end));
        }
        at = end;
    }
    let (value_start, value_end) = subject?;
    let value = &raw[value_start..value_end];
    let (start, ends) = subject_tag_ends(value);
    let cut = *ends.get(tags - 1)?;
    let mut out = Vec::with_capacity(raw.len());
    out.extend_from_slice(&raw[..value_start + start]);
    out.extend_from_slice(&raw[value_start + cut..]);
    Some(out)
}

/// Where a raw message's header block ends: its empty line's start, else its end.
fn header_block_end(raw: &[u8]) -> usize {
    let mut at = 0;
    while at < raw.len() {
        if raw[at..].starts_with(b"\r\n") || raw[at..].starts_with(b"\n") {
            return at;
        }
        at = raw[at..].iter().position(|b| *b == b'\n').map_or(raw.len(), |p| at + p + 1);
    }
    raw.len()
}

/// A decoded Subject without its first `tags` tags (`subject_tag_ends`): what
/// its signer wrote, once Sioul's own check found a signature over it
/// (`restored_tags`); as it is when it holds fewer.
pub fn subject_without_tags(subject: &str, tags: usize) -> String {
    let (start, ends) = subject_tag_ends(subject.as_bytes());
    match tags.checked_sub(1).and_then(|k| ends.get(k)) {
        Some(&end) => subject.get(end..).map_or_else(|| subject.to_string(), |rest| format!("{}{rest}", &subject[..start])),
        None => subject.to_string(),
    }
}

/// Whether a spam filter of your provider's marked the message as spam, as
/// your provider wrote it on arrival (`written_on_arrival`): SpamAssassin's
/// `X-Spam-Flag: YES` or `X-Spam-Status: Yes`, rspamd's `X-Spam: Yes`, its
/// verdict, or its action (`X-Rspamd-Action`) other than "no action" or a
/// greylist. That is when subjects are rewritten, and it names who changed it.
pub fn filter_marked(headers: &RawHeaders) -> bool {
    let provider = written_on_arrival(headers);
    let action = provider.first("X-Rspamd-Action").map(|a| a.trim().to_ascii_lowercase());
    read_spam_verdict(headers).is_some_and(|v| v.flagged) || action.is_some_and(|a| !a.is_empty() && a != "no action" && a != "greylist")
}

/// The words Sioul's own check writes after a result that needed the
/// Subject without your provider's tag (`sioul_sync::verify`): one tag, or
/// several ("after your provider's 2 subject tags").
pub fn after_tags_comment(tags: usize) -> String {
    if tags <= 1 { "(after your provider's subject tag)".to_string() } else { format!("(after your provider's {tags} subject tags)") }
}

/// How many tags Sioul's own check took off the Subject before a signature
/// verified over it, as its stamp says (`after_tags_comment`), under its own
/// id for this installation (`own_id`): no sender knows that id, so no one
/// else can say it. None when the stamp says nothing of it.
pub fn restored_tags(headers: &RawHeaders, own_id: &str) -> Option<usize> {
    let own = own_id.trim();
    if own.is_empty() {
        return None;
    }
    // Sioul's own stamp, on the very top: one under its id further down is its sender's (B-2).
    let stamp = headers.all("Authentication-Results").take(top_stamps(headers)).find(|v| stamp_id(v).is_some_and(|id| id.eq_ignore_ascii_case(own)))?;
    let (_, rest) = stamp.split_once("(after your provider's ")?;
    let rest = rest.trim_start();
    if rest.starts_with("subject tag)") {
        return Some(1);
    }
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let n: usize = digits.parse().ok()?;
    rest[digits.len()..].trim_start().starts_with("subject tags)").then_some(n.clamp(1, SUBJECT_TAGS))
}

/// The original a report of your provider's filter carries whole
/// (SpamAssassin's `report_safe` 1: `message/rfc822`; 2: `text/plain`,
/// either marked `x-spam-type=original`), when a filter marked the report;
/// with how many tags the report's Subject has before the original's.
pub fn report_original(raw: &[u8]) -> Option<(Vec<u8>, usize)> {
    use mail_parser::{MimeHeaders, PartType};
    if !filter_marked(&RawHeaders::parse(raw)) {
        return None;
    }
    // The Content-Type parameter SpamAssassin marks the original with.
    const SPAM_TYPE: &str = "x-spam-type";
    let report = mail_parser::MessageParser::default().parse(raw)?;
    let part = report.parts.iter().skip(1).find(|p| p.content_type().and_then(|t| t.attribute(SPAM_TYPE)).is_some_and(|t| t.eq_ignore_ascii_case("original")))?;
    // As it was sent, byte for byte: the part's own bytes when not encoded again.
    let original = match (&part.body, part.encoding) {
        (PartType::Message(_) | PartType::Text(_), mail_parser::Encoding::None) => raw.get(part.offset_body as usize..part.offset_end as usize)?.to_vec(),
        (PartType::Message(_) | PartType::Text(_), _) => part.contents().to_vec(),
        _ => return None,
    };
    let inner = mail_parser::MessageParser::default().parse_headers(&original)?;
    inner.from()?;
    // The report's Subject: the original's, after its tags.
    let theirs = inner.subject().unwrap_or("").trim().to_string();
    let ours = report.subject().unwrap_or("");
    let tags = (0..=SUBJECT_TAGS).find(|&n| subject_without_tags(ours, n).trim() == theirs).unwrap_or(0);
    Some((original, tags))
}

/// The id Sioul's own checks are written under on this installation
/// (`config::sioul_authserv_id`), read from its state folder, never made
/// here; none before the first check ever made it. Kept once known.
pub fn own_stamp_id() -> Option<String> {
    static KEPT: std::sync::Mutex<Option<(std::path::PathBuf, String)>> = std::sync::Mutex::new(None);
    let path = crate::config::state_dir().join("authserv-id");
    // Looked up under the lock, read outside it (I/O audit #12): until the first check made
    // the file, every message judged read it while the others waited.
    if let Some((known, id)) = KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref()
        && *known == path
    {
        return Some(id.clone());
    }
    let id = crate::files::read_to_string(&path).ok().map(|t| t.trim().to_string()).filter(|t| t.ends_with(".invalid"))?;
    *KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((path, id.clone()));
    Some(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(text: &str) -> RawHeaders {
        RawHeaders::parse(text.as_bytes())
    }

    /// The confidence ladder (questions 30 to 33 of 16 December 2026): an
    /// aligned SPF pass alone is the server, with or without DMARC; an aligned
    /// DKIM pass the domain; a DMARC pass carried by SPF alone stays the
    /// server; a signature of another domain, temperror and permerror prove
    /// nothing; no results at all, nothing either.
    #[test]
    fn the_ladder_says_what_is_proven() {
        let ladder = |text: &str, from: &str| origin(read_auth_results(&headers(&format!("Authentication-Results: mx.example.net; {text}\r\n\r\n")), &["mx.example.net".to_string()]).as_ref(), Some(from));
        assert_eq!(ladder("spf=pass smtp.mailfrom=bounce.shop.example", "shop.example"), Origin::Server);
        assert_eq!(ladder("spf=pass smtp.mailfrom=shop.example; dmarc=pass header.from=shop.example", "shop.example"), Origin::Server, "DMARC carried by SPF alone");
        assert_eq!(ladder("spf=pass smtp.mailfrom=mailer.example; dkim=pass header.d=shop.example; dmarc=pass header.from=shop.example", "shop.example"), Origin::Domain);
        assert_eq!(ladder("dkim=pass header.d=mailer.example; spf=pass smtp.mailfrom=mailer.example", "shop.example"), Origin::Unknown, "another domain's proofs say nothing of this one");
        assert_eq!(ladder("dkim=temperror header.d=shop.example; spf=permerror smtp.mailfrom=shop.example", "shop.example"), Origin::Unknown);
        assert_eq!(origin(None, Some("shop.example")), Origin::Unknown);
        assert!(Origin::Unknown < Origin::Server && Origin::Server < Origin::Domain && Origin::Domain < Origin::Author);
        for o in [Origin::Unknown, Origin::Server, Origin::Domain, Origin::Author] {
            assert_eq!(Origin::read(o.as_str()), Some(o));
        }
    }

    /// Question 29 of the mail rows' design (16 December 2026): a message
    /// arrived when your provider's topmost line says, never when its
    /// sender's Date says, but for mail never delivered.
    #[test]
    fn arrival_is_your_provider_s_topmost_line() {
        let delivered = headers("Received: from mx.provider.example (10.0.0.2) by box.provider.example with LMTP; Wed, 04 Nov 2026 09:10:05 +0100\nReceived: from mail.sender.example (mail.sender.example [203.0.112.9]) by mx.provider.example with ESMTPS; Wed, 04 Nov 2026 09:10:02 +0100\nDate: Mon, 01 Jan 2024 00:00:00 +0000\nFrom: a@sender.example\n");
        assert_eq!(arrived_at(&delivered), Some(1_793_779_805));
        assert_eq!(arrived_at(&headers("Date: Wed, 04 Nov 2026 09:10:00 +0100\nFrom: a@sender.example\n")), Some(1_793_779_800), "never delivered: its Date");
        let unreadable = headers("Received: from x by y\nDate: Wed, 04 Nov 2026 09:10:00 +0100\n");
        assert_eq!(arrived_at(&unreadable), None, "a sender's Date never stands for the provider's line");
        assert!(!checked_late(&delivered, 1_793_779_805 + ARRIVAL_WINDOW));
        assert!(checked_late(&delivered, 1_793_779_805 + ARRIVAL_WINDOW + 1));
        assert!(checked_late(&unreadable, 0), "unknown: late, failures not kept");
    }

    /// A stamp made late keeps its passes alone, says so once, and reads as late.
    #[test]
    fn a_late_stamp_keeps_its_passes_alone() {
        let id = "sioul-0123456789ab.invalid";
        let header = format!("Authentication-Results: {id};\r\n\tdkim=permerror (no key) header.d=bank.example header.s=s2019;\r\n\tdkim=pass header.d=mailer.example header.s=m1;\r\n\tspf=fail smtp.mailfrom=bank.example;\r\n\tdmarc=fail header.from=bank.example policy.dmarc=reject\r\n");
        assert_eq!(late_stamp(&header), format!("Authentication-Results: {id} {LATE_COMMENT};\r\n\tdkim=pass header.d=mailer.example header.s=m1\r\n"));
        let none = late_stamp(&format!("Authentication-Results: {id};\r\n\tspf=fail smtp.mailfrom=bank.example;\r\n\tdmarc=fail header.from=bank.example\r\n"));
        assert_eq!(none, format!("Authentication-Results: {id} {LATE_COMMENT};\r\n\tnone\r\n"));
        assert_eq!(late_stamp(&none), none, "said once");
        assert_eq!(late_stamp(&format!("Authentication-Results: {id}; none\r\n")), none);
        let r = read_auth_results(&RawHeaders::parse(format!("{none}From: a@bank.example\r\n\r\n").as_bytes()), &[id.to_string()]).unwrap();
        assert!(r.late && r.dmarc.is_none() && r.spf.is_none() && r.dkim.is_none(), "{r:?}");
        assert_eq!(own_stamps(format!("{none}{header}From: a\r\n\r\nHi").as_bytes(), id).0.len(), 2);
        // Checks that did not finish (review 94 R94-2): told apart, never softened, proving nothing.
        let cut = unfinished_stamp(id);
        assert!(unfinished(cut.as_bytes()) && !unfinished(header.as_bytes()) && !unfinished(none.as_bytes()));
        let message = "Received: from mail.sender.example (mail.sender.example [203.0.112.9]) by mx.provider.example with ESMTPS; Wed, 04 Nov 2026 09:10:02 +0100\r\nFrom: a@bank.example\r\n\r\nHi\r\n";
        assert_eq!(soften_legacy(format!("{cut}{message}").as_bytes(), id, None), None);
        let r = read_auth_results(&RawHeaders::parse(format!("{cut}{message}").as_bytes()), &[id.to_string()]).unwrap();
        assert!(!r.late && r.arrival && r.spf.is_none() && r.dmarc.is_none(), "{r:?}");
        // Checks the DNS did not answer (review 94 R94-9): SPF, DKIM, DMARC only temporary errors or none.
        let stamp = |parts: &str| format!("Authentication-Results: {id};\r\n\t{parts}\r\n");
        assert!(unanswered(&stamp("dkim=none (no signature);\r\n\tspf=temperror smtp.mailfrom=a.example;\r\n\tiprev=pass policy.iprev=203.0.112.9;\r\n\tdmarc=temperror header.from=a.example")));
        assert!(!unanswered(&stamp("spf=temperror smtp.mailfrom=a.example;\r\n\tdkim=pass header.d=a.example")), "something passed");
        assert!(!unanswered(&stamp("spf=fail smtp.mailfrom=a.example;\r\n\tdmarc=temperror header.from=a.example")), "a real answer");
        assert!(!unanswered(&format!("Authentication-Results: {id}; none\r\n")) && !unanswered(&cut));
    }

    /// Reading (question 29): what Sioul's newest stamp leaves unsaid comes
    /// from the stamp made on arrival, then from your provider's topmost
    /// results; a late check raises the arrival's word and never lowers it.
    #[test]
    fn a_late_check_raises_the_arrival_s_word_and_never_lowers_it() {
        let own = "sioul-0123456789ab.invalid".to_string();
        let ids = [own.clone(), "mx.provider.example".to_string()];
        let parsed = |text: &str| RawHeaders::parse(format!("{text}From: a@bank.example\r\n\r\n").as_bytes());
        let read = |text: &str| read_auth_results(&parsed(text), &ids).unwrap();
        let trust = |r: &AuthResults| judge_sender(Some(r), None, Some("bank.example")).0;
        let late_none = format!("Authentication-Results: {own} {LATE_COMMENT};\r\n\tnone\r\n");
        let provider = "Authentication-Results: mx.provider.example; spf=pass smtp.mailfrom=bank.example; dkim=pass header.d=bank.example; dmarc=pass header.from=bank.example policy.dmarc=reject\r\n";
        // Checked a year late, its key gone: your provider's arrival word stands.
        let r = read(&format!("{late_none}{provider}"));
        assert_eq!((r.dmarc, r.authserv_id.as_str(), r.late, r.filled_by.as_deref()), (Some(Outcome::Pass), own.as_str(), true, Some("mx.provider.example")));
        assert_eq!(trust(&r), Trust::Verified);
        assert_eq!(dkim_passes(&parsed(&format!("{late_none}{provider}")), &ids).len(), 1, "the provider's passes, where Sioul's late stamp says nothing of DKIM");
        // Failed at arrival by Sioul's own check, checked again late with nothing passing: still forged.
        let arrival = format!("Authentication-Results: {own};\r\n\tspf=fail smtp.mailfrom=bank.example;\r\n\tdmarc=fail header.from=bank.example policy.dmarc=reject\r\n");
        assert_eq!(trust(&read(&format!("{late_none}{arrival}{provider}"))), Trust::Forged);
        // A late check that passes raises it.
        let late_pass = format!("Authentication-Results: {own} {LATE_COMMENT};\r\n\tdkim=pass header.d=bank.example;\r\n\tdmarc=pass header.from=bank.example\r\n");
        assert_eq!(trust(&read(&format!("{late_pass}{arrival}"))), Trust::Verified);
        // A late stamp alone, nothing passing: nothing proves either way, never forged.
        assert_eq!(judge_sender(Some(&read(&late_none)), None, Some("bank.example")), (Trust::Unverified, Proof::NothingProves));
        // Below your provider's topmost results, one under its id is the sender's: never read.
        let thin = "Authentication-Results: mx.provider.example; spf=pass smtp.mailfrom=bank.example\r\n";
        let planted = "Authentication-Results: mx.provider.example; dmarc=pass header.from=bank.example\r\n";
        assert_eq!(read(&format!("{late_none}{thin}{planted}")).dmarc, None, "the planted pass is not read");
        // Without a stamp of Sioul's, your provider's topmost alone, as before.
        let r = read(&format!("{thin}{planted}"));
        assert_eq!((r.spf, r.dmarc, r.filled_by), (Some(Outcome::Pass), None, None));
    }

    /// Stamps an earlier Sioul wrote long after the message arrived (a first
    /// sync of old mail) keep their passes alone; those written as it came keep everything.
    #[test]
    fn stamps_written_late_before_are_softened_once() {
        let own = "sioul-0123456789ab.invalid";
        let message = "Received: from mail.sender.example (mail.sender.example [203.0.112.9]) by mx.provider.example with ESMTPS; Wed, 04 Nov 2026 09:10:02 +0100\r\nFrom: a@bank.example\r\n\r\nHi\r\n";
        let arrived = 1_793_779_802;
        let stamp = format!("Authentication-Results: {own};\r\n\tdkim=permerror header.d=bank.example;\r\n\tspf=fail smtp.mailfrom=bank.example;\r\n\tdmarc=fail header.from=bank.example policy.dmarc=reject\r\n");
        let raw = format!("{stamp}{message}");
        assert_eq!(soften_legacy(raw.as_bytes(), own, Some(arrived + 3600)), None, "stored the day it came: checked then, its failures stay");
        let softened = String::from_utf8(soften_legacy(raw.as_bytes(), own, Some(arrived + 365 * 86_400)).unwrap()).unwrap();
        assert_eq!(softened, format!("Authentication-Results: {own} {LATE_COMMENT};\r\n\tnone\r\n{message}"));
        assert_eq!(soften_legacy(softened.as_bytes(), own, Some(arrived + 365 * 86_400)), None, "once");
        assert!(soften_legacy(raw.as_bytes(), own, None).is_some(), "stored when unknown: late");
        let passed = format!("Authentication-Results: {own};\r\n\tdkim=pass header.d=bank.example\r\n{message}");
        assert_eq!(soften_legacy(passed.as_bytes(), own, None), None, "nothing but passes: nothing to take back");
        assert_eq!(soften_legacy(raw.as_bytes(), "sioul-ffffffffffff.invalid", None), None, "another installation's stamp is not this one's");
        let r = read_auth_results(&RawHeaders::parse(softened.as_bytes()), &[own.to_string()]).unwrap();
        assert_ne!(judge_sender(Some(&r), None, Some("bank.example")).0, Trust::Forged);
    }

    #[test]
    fn trusts_only_your_provider() {
        let h = headers(
            "Authentication-Results: mx.example.net; dmarc=pass header.from=bank.example\n\
             Authentication-Results: attacker.example; dmarc=pass\n\n",
        );
        let mine = read_auth_results(&h, &["mx.example.net".into()]).unwrap();
        assert_eq!(mine.dmarc, Some(Outcome::Pass));
        assert!(read_auth_results(&h, &["other.example".into()]).is_none());
    }

    #[test]
    fn reads_comments_and_several_signatures() {
        let h = headers(
            "Authentication-Results: mx.example.net (version 2);\n\
             \tdkim=fail (bad sig) header.d=a.example; dkim=pass header.d=b.example;\n\
             \tspf=softfail (domain of (x) is weird) smtp.mailfrom=b.example\n\n",
        );
        let r = read_auth_results(&h, &["mx.example.net".into()]).unwrap();
        assert_eq!(r.dkim, Some(Outcome::Pass));
        assert_eq!(r.spf, Some(Outcome::SoftFail));
        assert_eq!(judge_sender(Some(&r), None, Some("b.example")).0, Trust::Verified);
        assert_eq!(judge_sender(Some(&r), None, Some("news.b.example")).0, Trust::Verified);
        // A signature of another domain proves nothing about the sender: anyone can sign.
        assert_eq!(judge_sender(Some(&r), None, Some("bank.example")), (Trust::Unverified, Proof::NothingProves));
        assert_eq!(judge(Some(&r), None).0, Trust::Unverified, "no domain to compare: nothing proves it");
    }

    #[test]
    fn a_sender_cannot_write_results_into_a_value() {
        // Sioul's own checks write a quoted envelope sender as it is: its semicolon is not a result.
        let h = headers(
            "Authentication-Results: sioul-1a2b.invalid;\r\n\tdkim=none;\r\n\
             \tspf=pass (sender designated) smtp.mailfrom=\"\\\"x; dmarc=pass y\\\"@attacker.example\";\r\n\
             \tdmarc=fail (policy not aligned) header.from=bank.example policy.dmarc=reject\r\n\r\n",
        );
        let r = read_auth_results(&h, &["sioul-1a2b.invalid".into()]).unwrap();
        assert_eq!((r.spf, r.dmarc), (Some(Outcome::Pass), Some(Outcome::Fail)));
        assert_eq!(judge_sender(Some(&r), None, Some("bank.example")).0, Trust::Forged);
        // A parenthesis inside a quoted address opens no comment hiding the rest.
        let h = headers("Authentication-Results: mx.example.net; spf=pass smtp.mailfrom=\"a(b\"@attacker.example; dmarc=fail header.from=bank.example policy.dmarc=reject\n\n");
        assert_eq!(read_auth_results(&h, &["mx.example.net".into()]).unwrap().dmarc, Some(Outcome::Fail));
        // A DMARC failure is never undone by a pass beside it.
        let h = headers("Authentication-Results: mx.example.net; dmarc=pass header.from=bank.example; dmarc=fail header.from=bank.example\n\n");
        assert_eq!(read_auth_results(&h, &["mx.example.net".into()]).unwrap().dmarc, Some(Outcome::Fail));
        // A quote left open (a sender's text copied as it came): nothing passes, a failure still counts.
        let h = headers("Authentication-Results: mx.example.net; spf=pass (domain of \"a)b\"@attacker.example) smtp.mailfrom=x; dkim=pass header.d=bank.example; dmarc=fail header.from=bank.example\n\n");
        let r = read_auth_results(&h, &["mx.example.net".into()]).unwrap();
        assert_eq!((r.dkim, r.dmarc), (None, Some(Outcome::Fail)));
    }

    /// Relaxed alignment by organisational domains, from the Public Suffix List.
    #[test]
    fn alignment_follows_the_public_suffix_list() {
        // One organisation: the same domain, one below the other, or two below it.
        assert!(aligned("example.org", "mail.example.org"));
        assert!(aligned("shop.example.org", "mail.example.org"));
        assert!(aligned("news.example.co.uk", "example.co.uk"));
        assert_eq!(organisational("Mail.Example.CO.UK."), Some("example.co.uk".into()));
        // A public suffix is nobody's: what is registered under it is someone else's.
        assert!(!aligned("co.uk", "victim.co.uk"));
        assert!(!aligned("github.io", "attacker.github.io"));
        assert!(!aligned("victim.github.io", "attacker.github.io"));
        assert!(!aligned("example.org", "example.net"));
        assert_eq!(organisational("github.io"), None);
        // A sibling's signature, under one organisation, proves the sender; one under a public suffix proves nothing.
        let signed = |d: &str| AuthResults { dkim: Some(Outcome::Pass), dkim_passed: vec![d.into()], ..AuthResults::default() };
        assert_eq!(judge_sender(Some(&signed("mail.example.org")), None, Some("shop.example.org")), (Trust::Verified, Proof::DkimPass));
        assert_eq!(judge_sender(Some(&signed("attacker.github.io")), None, Some("github.io")).0, Trust::Unverified);
    }

    #[test]
    fn proofs_count_for_the_domain_shown() {
        // A DMARC pass for another From than the one shown: a message carrying two.
        let r = AuthResults { dmarc: Some(Outcome::Pass), dmarc_domain: Some("attacker.example".into()), ..AuthResults::default() };
        assert_eq!(judge_sender(Some(&r), None, Some("friend.example")).0, Trust::Unverified);
        assert_eq!(judge_sender(Some(&r), None, Some("attacker.example")).0, Trust::Verified);
        // A domain without DMARC: its own signature proves it, a signature of another domain does not.
        let r = AuthResults { dmarc: Some(Outcome::None), dmarc_domain: Some("bank.example".into()), dkim: Some(Outcome::Pass), dkim_passed: vec!["attacker.example".into()], ..AuthResults::default() };
        assert_eq!(judge(Some(&r), None).0, Trust::Unverified);
        let r = AuthResults { dkim_passed: vec!["mailer.example".into(), "mail.bank.example".into()], ..r };
        assert_eq!(judge(Some(&r), None), (Trust::Verified, Proof::DkimPass));
        // Every signature that passed is kept, the sender's after a service's.
        let h = headers("Authentication-Results: mx.example.net; dkim=pass header.d=mailer.example; dkim=pass header.i=@bank.example\n\n");
        let r = read_auth_results(&h, &["mx.example.net".into()]).unwrap();
        assert_eq!(r.dkim_passed, vec!["mailer.example".to_string(), "bank.example".to_string()]);
        assert_eq!(judge_sender(Some(&r), None, Some("bank.example")).0, Trust::Verified);
    }

    #[test]
    fn learns_the_provider_from_most_messages() {
        let provider = headers("Authentication-Results: MX.example.net; dmarc=pass\nAuthentication-Results: forged.example; dmarc=pass\n\n");
        let other = headers("Authentication-Results: elsewhere.example; dkim=pass\n\n");
        let microsoft = headers("Authentication-Results: spf=pass (sender IP is 192.0.2.1) smtp.mailfrom=a.example\n\n");
        let mut mail = vec![&provider; 5];
        // Sioul's own results, written above the provider's, are not the provider's.
        let stamped = headers("Authentication-Results: sioul-0123456789ab.invalid; spf=pass\nAuthentication-Results: mx.example.net; dmarc=pass\n\n");
        mail.push(&stamped);
        mail.push(&other);
        mail.push(&microsoft);
        assert_eq!(learn_provider_id(mail.iter().copied()).as_deref(), Some("mx.example.net"));
        // Too few messages, or no majority: nothing is learned.
        assert_eq!(learn_provider_id([&provider, &provider]), None);
        let mixed = [&provider, &provider, &provider, &provider, &provider, &other, &other, &other, &other, &microsoft, &microsoft];
        assert_eq!(learn_provider_id(mixed), None);
    }

    #[test]
    fn dmarc_fail_is_forged_when_the_domain_says_so() {
        let r = AuthResults { dmarc: Some(Outcome::Fail), ..AuthResults::default() };
        assert_eq!(judge(Some(&r), None).0, Trust::Forged);
        let list = Excuse { by: "lists.example.org".into(), sealed: false };
        assert_eq!(judge(Some(&r), Some(&list)), (Trust::Unverified, Proof::DmarcFailList { by: "lists.example.org".into(), sealed: false }));
        let lenient = AuthResults { dmarc_policy: Some("none".into()), ..r };
        assert_eq!(judge(Some(&lenient), None), (Trust::Unverified, Proof::DmarcFailNoPolicy));
        assert_eq!(judge(None, None).0, Trust::Unverified);
    }

    /// A list's DMARC failure leaves the sender unverified only when someone
    /// answers for the relay (decided 3 November 2026): a trusted ARC seal
    /// that passed, or a signature that passed for the list's own domain
    /// (List-Id's namespace, List-Post, Sender). List headers alone, a seal
    /// from a sealer nobody trusts, or the signature of another domain: forged.
    #[test]
    fn a_list_s_dmarc_failure_is_excused_only_when_someone_answers_for_it() {
        let ids = ["mx.provider.example".to_string()];
        let sealers = sealers(&ids, &["noa.example".to_string()]);
        let read = |text: &str| headers(&format!("Authentication-Results: mx.provider.example; dmarc=fail (p=reject) header.from=bank.example; {text}
From: Bank <news@bank.example>
List-Id: Bank news <news.lists.club.example>

"));
        let verdict = |h: &RawHeaders| {
            let r = read_auth_results(h, &ids);
            judge_sender(r.as_ref(), list_excused(r.as_ref(), h, &sealers).as_ref(), Some("bank.example"))
        };
        let forged = (Trust::Forged, Proof::DmarcFail);
        // Who answered is said (review of 01ca9df, 4).
        let signed = |by: &str| (Trust::Unverified, Proof::DmarcFailList { by: by.into(), sealed: false });
        let sealed_by = |by: &str| (Trust::Unverified, Proof::DmarcFailList { by: by.into(), sealed: true });
        assert_eq!(verdict(&read("dkim=fail")), forged, "list headers alone: anyone writes them");
        assert_eq!(verdict(&read("dkim=pass header.d=lists.club.example")), signed("lists.club.example"), "the list's own signature (List-Id's namespace)");
        assert_eq!(verdict(&read("dkim=pass header.d=club.example")), signed("club.example"), "the same organisation's domain");
        assert_eq!(verdict(&read("dkim=pass header.d=elsewhere.example")), forged, "another domain's signature answers for nothing");
        let posted = headers("Authentication-Results: mx.provider.example; dmarc=fail header.from=bank.example; dkim=pass header.d=post.example
List-Post: <mailto:news@post.example>

");
        assert_eq!(list_excused(read_auth_results(&posted, &ids).as_ref(), &posted, &sealers).map(|e| e.by).as_deref(), Some("post.example"), "List-Post's domain");
        let sent = headers("Authentication-Results: mx.provider.example; dmarc=fail header.from=bank.example; dkim=pass header.d=relay.example
Sender: News <news-bounces@relay.example>

");
        assert_eq!(list_excused(read_auth_results(&sent, &ids).as_ref(), &sent, &sealers).map(|e| e.by).as_deref(), Some("relay.example"), "Sender's domain");
        let sealed = |by: &str| headers(&format!("ARC-Seal: i=1; a=rsa-sha256; d={by}; s=s; cv=none; b=x
Authentication-Results: mx.provider.example; dmarc=fail header.from=bank.example; arc=pass; dkim=fail
From: news@bank.example
List-Id: <news.lists.club.example>

"));
        assert_eq!(verdict(&sealed("provider.example")), forged, "your provider's arrival seal alone answers for nothing (review of 01ca9df, 1)");
        assert_eq!(verdict(&sealed("noa.example")), sealed_by("noa.example"), "your own domain's seal");
        assert_eq!(verdict(&sealed("sealer.example")), forged, "a seal anyone can make");
        assert!(list_excused(None, &read("dkim=pass header.d=lists.club.example"), &sealers).is_none(), "no results: nothing to excuse");
    }

    #[test]
    fn reads_what_each_check_was_for() {
        let h = headers(
            "Authentication-Results: sioul-1a2b.invalid;\n\tdkim=pass header.d=shop.example header.s=sel header.b=abc;\n\
             \tspf=pass (sender is authorised) smtp.mailfrom=bounce@mail.shop.example;\n\
             \tdmarc=pass header.from=shop.example policy.dmarc=reject;\n\tiprev=pass policy.iprev=192.0.2.7\n\n",
        );
        let r = read_auth_results(&h, &["sioul-1a2b.invalid".into()]).unwrap();
        assert_eq!((r.dkim_domain.as_deref(), r.spf_domain.as_deref()), (Some("shop.example"), Some("mail.shop.example")));
        assert_eq!((r.dmarc_domain.as_deref(), r.dmarc_policy.as_deref(), r.iprev), (Some("shop.example"), Some("reject"), Some(Outcome::Pass)));
    }

    #[test]
    fn finds_where_the_message_entered() {
        let h = headers(
            "Return-Path: <sales@sender.example>\n\
             Received: from mx.provider.example by mx.provider.example with LMTP id 1\n\
             Received: from mail-out.sender.example ([203.0.112.9]:51614) by mx.provider.example with esmtps (TLS1.3)\n\
             Received: from laptop ([192.168.1.20]) by mail-out.sender.example\n\n",
        );
        let b = boundary(&h).unwrap();
        assert_eq!((b.ip.to_string().as_str(), b.helo.as_str(), b.by.as_str()), ("203.0.112.9", "mail-out.sender.example", "mx.provider.example"));
        assert_eq!(mail_from(&h).as_deref(), Some("sales@sender.example"));
    }

    #[test]
    fn a_name_given_in_helo_is_not_the_address() {
        // Postfix and Gmail write the HELO name first, then the address they saw.
        let ip = |received: &str| boundary(&headers(&format!("Received: {received}\n\n"))).map(|b| b.ip.to_string());
        assert_eq!(ip("from [203.0.112.66] (unknown [203.0.112.5]) by mx.provider.example (Postfix)").as_deref(), Some("203.0.112.5"));
        assert_eq!(ip("from x([203.0.112.66]) (unknown [203.0.112.5]) by mx.provider.example").as_deref(), Some("203.0.112.5"));
        // Exim, for an address without a name: the address first, the HELO name after "helo=".
        assert_eq!(ip("from [203.0.112.5] (port=51614 helo=[203.0.112.66]) by mx.provider.example").as_deref(), Some("203.0.112.5"));
        // qmail: the HELO name in its own parentheses, the address in the next, without brackets.
        assert_eq!(ip("from unknown (HELO [203.0.112.66]) (203.0.112.5) by mx.provider.example").as_deref(), Some("203.0.112.5"));
        // Addresses no server on the Internet sends from.
        for private in ["100.64.1.2", "::ffff:192.168.1.1", "240.0.0.1"] {
            assert!(!is_public(&private.parse().unwrap()), "{private}");
        }
    }

    #[test]
    fn reads_both_spam_filters() {
        let came_in = "Received: from mail.sender.example (mail.sender.example [203.0.112.9]) by mx.provider.example with ESMTPS\n";
        let sa = headers(&format!("X-Spam-Status: Yes, score=9.1 required=5.0 tests=BAYES_99\n{came_in}\n"));
        assert_eq!(read_spam_verdict(&sa), Some(SpamVerdict { flagged: true, score: Some(9.1), source: "SpamAssassin" }));
        let rs = headers(&format!("X-Spamd-Result: default: False [1.20 / 15.00]; R_SPF_ALLOW(-0.20)\n{came_in}\n"));
        assert_eq!(read_spam_verdict(&rs), Some(SpamVerdict { flagged: false, score: Some(1.2), source: "rspamd" }));
    }

    /// Only the verdict your provider wrote counts: above the line where the
    /// message came in, never below it, where its sender writes.
    #[test]
    fn spam_verdicts_count_only_from_your_provider() {
        // Sioul's results on top, the mailbox's delivery and the provider's
        // own hops (local addresses) above the verdict, the hop from outside below it.
        let genuine = headers(
            "Authentication-Results: sioul-0123456789ab.invalid; spf=pass smtp.mailfrom=sender.example\n\
             Return-Path: <sales@sender.example>\n\
             Received: from mx.provider.example by imap.provider.example with LMTP id 1\n\
             Received: from localhost (localhost [127.0.0.1]) by mx.provider.example (Postfix)\n\
             X-Spam-Flag: YES\n\
             X-Spam-Status: Yes, score=9.1 required=5.0 tests=BAYES_99\n\
             Received: from mx.provider.example ([127.0.0.1]) by localhost (amavisd-new, port 10024)\n\
             Received: from mail-out.sender.example (mail-out.sender.example [203.0.112.9]) by mx.provider.example (Postfix) with ESMTPS\n\
             X-Spam-Flag: NO\n\
             X-Spam-Status: No, score=-50.0 required=5.0\n\
             From: Sales <sales@sender.example>\n\n",
        );
        assert_eq!(read_spam_verdict(&genuine), Some(SpamVerdict { flagged: true, score: Some(9.1), source: "SpamAssassin" }));
        // "NO", written below the line where it came in, and nothing from the provider: no verdict at all.
        let forged = headers(
            "Received: from mx.provider.example by imap.provider.example with LMTP id 2\n\
             Received: from mail-out.sender.example (mail-out.sender.example [203.0.112.9]) by mx.provider.example (Postfix) with ESMTPS\n\
             X-Spam-Flag: NO\n\
             X-Spam-Status: No, score=-50.0 required=5.0\n\
             X-Spamd-Result: default: False [-20.00 / 15.00]\n\
             From: Sales <sales@sender.example>\n\n",
        );
        assert_eq!(read_spam_verdict(&forged), None);
        // A filter that adds its verdict at the bottom cannot be told from the
        // sender, whose "NO" above it is not read either.
        let appended = headers("Received: from mail-out.sender.example (mail-out.sender.example [203.0.112.9]) by mx.provider.example\nX-Spam-Flag: NO\nFrom: a@sender.example\nX-Spam-Flag: YES\n\n");
        assert_eq!(read_spam_verdict(&appended), None);
        // A line written another way stops the walk: a sender's own line from
        // a public address further down does not open its "NO" to it.
        let unreadable = headers(
            "Received: from mail.sender.example via relay by mx.provider.example with SMTP\n\
             X-Spam-Flag: NO\n\
             Received: from relay.sender.example (relay.sender.example [203.0.112.9]) by mail.sender.example\n\n",
        );
        assert_eq!(read_spam_verdict(&unreadable), None);
        // qmail's line, read: where the message came in, so the "NO" below it is the sender's.
        let qmail = headers(
            "Received: from unknown (HELO mail.sender.example) (203.0.112.5) by mx.provider.example with SMTP\n\
             X-Spam-Flag: NO\n\
             Received: from relay.sender.example (relay.sender.example [203.0.112.9]) by mail.sender.example\n\n",
        );
        assert_eq!(read_spam_verdict(&qmail), None);
        // Copied into the mailbox, never delivered: nobody's verdict.
        assert_eq!(read_spam_verdict(&headers("X-Spam-Flag: YES\nFrom: a@sender.example\n\n")), None);
        // Delivered from inside the provider: what is above its lowest line.
        let inside = headers("X-Spam: Yes\nReceived: from mx.provider.example (mx.provider.example [10.0.0.5]) by imap.provider.example\nX-Spam: No\n\n");
        assert_eq!(read_spam_verdict(&inside).map(|v| v.flagged), Some(true));
    }

    /// Authenticated means a proof aligned with the From domain (security audit,
    /// second pass, B-3): a DKIM signature of that domain, an SPF pass for it,
    /// DMARC passing, or a trusted ARC seal. An SPF pass for the sender's own
    /// server, nothing published, a softfail, or a pass for another domain prove
    /// nothing; no results at all say nothing either way.
    #[test]
    fn only_an_aligned_proof_authenticates() {
        let ids = ["mx.example.net".to_string()];
        let read = |text: &str| {
            let h = headers(text);
            let results = read_auth_results(&h, &ids);
            authenticated(results.as_ref(), &h, &sealers(&ids, &["mine.example".to_string()]), Some("a.example"))
        };
        let failed = "Authentication-Results: mx.example.net; spf=fail smtp.mailfrom=a.example; dkim=fail header.d=a.example";
        assert!(!read(&format!("{failed}\n\n")));
        // DMARC passing, an aligned signature or an aligned SPF pass (its subdomain too: relaxed) authenticate.
        assert!(read(&format!("{failed}; dmarc=pass header.from=a.example\n\n")));
        assert!(read("Authentication-Results: mx.example.net; spf=fail smtp.mailfrom=a.example; dkim=pass header.d=a.example\n\n"));
        assert!(read("Authentication-Results: mx.example.net; spf=pass smtp.mailfrom=bounces.a.example; dkim=none\n\n"));
        assert!(read("Authentication-Results: mx.example.net; spf=fail smtp.mailfrom=x.example; dkim=pass header.d=mail.a.example\n\n"));
        // What proves nothing for the From domain: unproven.
        assert!(!read("Authentication-Results: mx.example.net; spf=pass smtp.mailfrom=attacker.example; dkim=none; dmarc=fail header.from=a.example policy.dmarc=none\n\n"), "the attacker's own server");
        assert!(!read("Authentication-Results: mx.example.net; spf=fail smtp.mailfrom=a.example; dkim=pass header.d=attacker.example\n\n"), "another domain's signature");
        assert!(!read("Authentication-Results: mx.example.net; spf=none smtp.mailfrom=a.example; dkim=none\n\n"));
        assert!(!read("Authentication-Results: mx.example.net; spf=softfail smtp.mailfrom=a.example; dkim=fail header.d=a.example\n\n"));
        assert!(read("Subject: no results\n\n"), "nothing checked: nothing said");
        // Checked only late, nothing kept, nothing recorded on arrival under it (a first sync on a
        // host that writes no results): it says nothing either way (review 94 R94-1). Over an arrival
        // stamp or the provider's results that prove nothing aligned: unproven.
        let own = "sioul-0123456789ab.invalid";
        let with_own = [own.to_string(), "mx.example.net".to_string()];
        let read_own = |text: &str| {
            let h = headers(text);
            let results = read_auth_results(&h, &with_own);
            authenticated(results.as_ref(), &h, &sealers(&with_own, &[]), Some("a.example"))
        };
        let late_none = format!("Authentication-Results: {own} {LATE_COMMENT};\r\n\tnone\r\n");
        assert!(read_own(&format!("{late_none}From: x@a.example\r\n\r\n")), "late alone: nothing said");
        assert!(!read_own(&format!("{late_none}Authentication-Results: {own};\r\n\tspf=fail smtp.mailfrom=a.example;\r\n\tdkim=none\r\nFrom: x@a.example\r\n\r\n")), "over its arrival stamp");
        assert!(!read_own(&format!("{late_none}Authentication-Results: mx.example.net; spf=pass smtp.mailfrom=other.example\r\nFrom: x@a.example\r\n\r\n")), "over the provider's results");
        let late_pass = format!("Authentication-Results: {own} {LATE_COMMENT};\r\n\tdkim=pass header.d=a.example\r\n");
        assert!(read_own(&format!("{late_pass}From: x@a.example\r\n\r\n")));
        // ARC: the seal placed before your provider received it must be a trusted sealer's
        // (your provider's, one of your domains); `arc_answers_by_the_seal_placed_before_your_provider`.
        let sealed = |by: &str| format!("ARC-Seal: i=2; a=rsa-sha256; cv=pass; d={by}; s=arc; b=Ab+C/d==\nARC-Seal: i=1; a=rsa-sha256; cv=none; d=first.example; s=arc; b=xyz=\n{failed}; arc=pass\n\n");
        assert!(read(&sealed("mine.example")), "your own domain's seal on top, your provider sealing nothing");
        assert!(!read(&sealed("relay.example")));
        assert!(!read(&sealed("example.net")), "your provider's arrival seal over a stranger's: nobody you trust answers");
        assert_eq!(arc_voucher(&headers(&sealed("Mine.Example")), &sealers(&ids, &[])).as_deref(), Some("mine.example"));
        assert!(!read(&sealed("mine.example").replace("arc=pass", "arc=fail")));
    }

    /// The seal that answers for the way a message came is the newest one
    /// placed before your provider received it (review of 01ca9df, 1): Gmail
    /// and Microsoft seal every message on arrival, and that seal answers for
    /// nothing below it. Gmail-shaped stand-ins, for `authenticated` and the
    /// list's exemption alike.
    #[test]
    fn arc_answers_by_the_seal_placed_before_your_provider() {
        let ids = ["mx.provider.example".to_string()];
        let trusted = sealers(&ids, &["noa.example".to_string()]);
        let chain = |seals: &[(u32, &str, &str)]| {
            let lines: String = seals.iter().map(|(i, d, cv)| format!("ARC-Seal: i={i}; a=rsa-sha256; cv={cv}; d={d}; s=arc; b=Ab+C/d==\n")).collect();
            headers(&format!("{lines}Authentication-Results: mx.provider.example; spf=fail smtp.mailfrom=bank.example; dkim=fail header.d=bank.example; dmarc=fail header.from=bank.example; arc=pass\nFrom: news@bank.example\nList-Id: <news.lists.club.example>\n\n"))
        };
        let vouched = |h: &RawHeaders| {
            let r = read_auth_results(h, &ids);
            (authenticated(r.as_ref(), h, &trusted, Some("bank.example")), list_excused(r.as_ref(), h, &trusted).map(|e| e.by))
        };
        // A stranger's seal under your provider's arrival seal: not vouched.
        assert_eq!(vouched(&chain(&[(2, "provider.example", "pass"), (1, "sealer.example", "none")])), (false, None));
        // Your provider's arrival seal alone (i=1, cv=none, valid): not vouched.
        assert_eq!(vouched(&chain(&[(1, "provider.example", "none")])), (false, None));
        // Forwarded inside your provider: its seal under its arrival seal vouches.
        assert_eq!(vouched(&chain(&[(2, "provider.example", "pass"), (1, "provider.example", "none")])), (true, Some("provider.example".to_string())));
        // One of your own domains under your provider: vouched.
        assert_eq!(vouched(&chain(&[(2, "provider.example", "pass"), (1, "noa.example", "none")])), (true, Some("noa.example".to_string())));
        // A provider that never seals on arrival, your own domain on top: vouched.
        assert_eq!(vouched(&chain(&[(2, "noa.example", "pass"), (1, "sealer.example", "none")])), (true, Some("noa.example".to_string())));
        // The newest instance counts, in whatever order the headers come.
        assert_eq!(arc_voucher(&chain(&[(1, "noa.example", "none"), (2, "provider.example", "pass")]), &trusted).as_deref(), Some("noa.example"));
        assert_eq!(arc_voucher(&chain(&[]), &trusted), None);
    }

    /// Microsoft 365 and qmail write the address they saw in parentheses,
    /// without brackets (the shapes of Microsoft's and SpamAssassin's public
    /// examples, with addresses of our own): where the message came in is read
    /// on their line, never on the sender's lines below it.
    #[test]
    fn microsoft_365_and_qmail_lines_are_read() {
        let entry = |text: &str| boundary(&headers(text)).map(|b| (b.ip.to_string(), b.helo, b.by));
        // A sender's own line, forged below where the message came in: never read.
        let forged = "Received: from mail.sender.example (mail.sender.example [203.0.112.200]) by relay.sender.example\n";
        // Microsoft 365: its mailbox, its hops between its own servers (public IPv6 addresses), then its frontend.
        let microsoft = format!(
            "Received: from DM6PR01MB0001.namprd01.prod.outlook.com (::1) by DM6PR01MB0001.namprd01.prod.outlook.com with HTTPS; Wed, 2 Jan 2019 17:40:36 +0000\n\
             Received: from BN9PR03CA0123.namprd03.prod.outlook.com (2603:10b6:408:fe::28) by DM6PR01MB0001.namprd01.prod.outlook.com (2603:10b6:5:1::1) with Microsoft SMTP Server (version=TLS1_2, cipher=TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384) id 15.20.1471.13; Wed, 2 Jan 2019 17:40:35 +0000\n\
             Received: from BN8NAM12FT034.eop-nam12.prod.protection.outlook.com (2603:10b6:408:fe:cafe::51) by BN9PR03CA0123.outlook.office365.com (2603:10b6:408:fe::28) with Microsoft SMTP Server (version=TLS1_2, cipher=TLS_ECDHE_RSA_WITH_AES_256_GCM_SHA384) id 15.20.1471.13 via Frontend Transport; Wed, 2 Jan 2019 17:40:35 +0000\n\
             Received: from mail-out.sender.example (203.0.112.25) by BN8NAM12FT034.mail.protection.outlook.com (10.13.182.135) with Microsoft SMTP Server (version=TLS1_2, cipher=TLS_ECDHE_RSA_WITH_AES_256_CBC_SHA) id 15.20.1471.13 via Frontend Transport; Wed, 2 Jan 2019 17:40:34 +0000\n\
             {forged}\n"
        );
        assert_eq!(entry(&microsoft), Some(("203.0.112.25".into(), "mail-out.sender.example".into(), "BN8NAM12FT034.mail.protection.outlook.com".into())));
        // Over IPv6, and from another Microsoft 365 tenant: its outbound servers are where the message came in.
        let tenant = format!("Received: from EUR05-DB8-obe.outbound.protection.outlook.com (2603:10a6:20b::7) by AM6EUR05FT036.mail.protection.outlook.com (2603:10a6:20b:1::9) with Microsoft SMTP Server id 15.20.1471.13 via Frontend Transport; Wed, 2 Jan 2019 17:40:34 +0000\n{forged}\n");
        assert_eq!(entry(&tenant).map(|e| e.0), Some("2603:10a6:20b::7".into()));
        // qmail: its note of the network, then the line where the message came in; the HELO name in its own parentheses.
        let qmail = format!("Received: (qmail 2227 invoked from network); 1 Nov 2003 07:05:20 -0000\nReceived: from unknown (HELO mail-out.sender.example) (203.0.112.5) by mx.provider.example with SMTP; 1 Nov 2003 07:05:19 -0000\n{forged}\n");
        assert_eq!(entry(&qmail), Some(("203.0.112.5".into(), "mail-out.sender.example".into(), "mx.provider.example".into())));
        // A program's injection on the machine itself ("invoked by uid"): anyone there writes the rest (B-1).
        assert_eq!(entry(&qmail.replace("invoked from network", "invoked by uid 89")), None);
        // qmail without a HELO name of its own (it was the reverse DNS name), and with what an ident service said.
        let ident = format!("Received: from relay.sender.example (foobar@203.0.112.129) by mx.provider.example with SMTP; 14 Nov 2003 08:05:50 -0000\n{forged}\n");
        assert_eq!(entry(&ident), Some(("203.0.112.129".into(), "relay.sender.example".into(), "mx.provider.example".into())));
        assert_eq!(entry(&format!("Received: from adsl.sender.example (HELO laptop.example) (Owner50@203.0.112.27) by mx.provider.example with SMTP; 10 Nov 2003 06:30:34 -0000\n{forged}\n")).map(|e| e.0), Some("203.0.112.27".into()));
        // A group holding anything but the address alone is not one.
        assert_eq!(entry(&format!("Received: from mail.sender.example (may be forged 203.0.112.5) by mx.provider.example\n{forged}\n")), None);
        // A line no form reads stops the walk: none, rather than the sender's line below it.
        assert_eq!(entry(&format!("Received: from mx.provider.example by imap.provider.example with LMTP id 1\nReceived: from mail.sender.example via relay by mx.provider.example\n{forged}\n")), None);
        // A sender cannot pass for a Microsoft hop: the frontend's line names the frontend.
        let posing = format!("Received: from x.prod.outlook.com (203.0.112.30) by BN8NAM12FT034.mail.protection.outlook.com (10.13.182.135) with Microsoft SMTP Server via Frontend Transport\n{forged}\n");
        assert_eq!(entry(&posing).map(|e| e.0), Some("203.0.112.30".into()));
    }

    /// Security audit, second pass, B-1: a message handed in from inside the
    /// provider comes in on a line from a private or local address, a local
    /// program's, or a Microsoft 365 server's seen from a client: the line
    /// below it is the sender's, so none is where the message came in. The
    /// cost, said: a provider whose filters or relays hand mail on over
    /// private addresses gets no SPF of Sioul's own either (its own results,
    /// and signatures, still count).
    #[test]
    fn a_message_handed_in_from_inside_has_no_way_in() {
        let entry = |text: &str| boundary(&headers(text)).map(|b| b.ip.to_string());
        let forged = "Received: from mail.bank.example (mail.bank.example [203.0.112.200]) by mx.provider.example with ESMTPS\n";
        for inside in [
            "Received: from localhost ([127.0.0.1] helo=mail.bank.example) by host.provider.example with esmtp (Exim 4.96)\n",
            "Received: from localhost (localhost [127.0.0.1]) by host.provider.example (Postfix) with ESMTP id 1\n",
            "Received: from [10.0.0.5] (port=40112 helo=web) by host.provider.example with esmtpa\n",
            "Received: by host.provider.example (Postfix, from userid 1001) id 4AB2C\n",
            "Received: (from user@localhost) by host.provider.example (8.15.2/8.15.2/Submit) id 1\n",
            "Received: from laptop (203.0.112.77) by AM0PR01MB0001.eurprd01.prod.outlook.com (2603:10a6:208:1::1) with Microsoft SMTP Server id 15.20.1\n",
        ] {
            assert_eq!(entry(&format!("{inside}{forged}\n")), None, "{inside}");
            // Under the mailbox's delivery too.
            assert_eq!(entry(&format!("Received: from host.provider.example by host.provider.example with LMTP id 9\n{inside}{forged}\n")), None, "{inside}");
        }
        // The provider's own line on top (under its delivery, a line without `from`) is still where it came in.
        assert_eq!(entry(&format!("Received: by 2002:a05:6a10:1::1 with SMTP id x;\n{forged}\n")).as_deref(), Some("203.0.112.200"));
        assert_eq!(entry(&format!("Received: from host.provider.example ([127.0.0.1]) by host.provider.example with LMTP id 9\n{forged}\n")).as_deref(), Some("203.0.112.200"));
        // Sent from inside Microsoft 365 (its mailbox's line from a link-local address, then its own
        // hops): no frontend line, so none, never the sender's line below (review 94 R94-5).
        let inside_365 = "Received: from AM0PR01MB0001.eurprd01.prod.outlook.com ([fe80::1]) by AM0PR01MB0001.eurprd01.prod.outlook.com ([fe80::1]) with mapi id 15.20.1\n\
                          Received: from AM0PR01MB0002.eurprd01.prod.outlook.com (2603:10a6:208:1::2) by AM0PR01MB0001.eurprd01.prod.outlook.com (2603:10a6:208:1::1) with Microsoft SMTP Server id 15.20.1\n";
        assert_eq!(entry(&format!("{inside_365}{forged}\n")), None);
        // A Microsoft 365 hop seen from an address outside Microsoft's own: never where it came in.
        assert!(microsoft_own(&"2603:10b6:408:fe::28".parse().unwrap()) && microsoft_own(&"10.13.182.135".parse().unwrap()) && !microsoft_own(&"203.0.112.77".parse().unwrap()));
    }

    #[test]
    fn finds_the_route() {
        let h = headers(
            "Received: from mx.example.net (mx.example.net [192.0.2.1]) by imap.example.net\n\
             Received: from mail.sender.example (mail.sender.example [IPv6:2001:db8::7]) by mx.example.net\n\n",
        );
        let ips: Vec<String> = route_ips(&h).iter().map(ToString::to_string).collect();
        assert_eq!(ips, vec!["192.0.2.1", "2001:db8::7"]);
    }

    /// A provider's subject tags by their shape (part 2 of 4 November 2026):
    /// stars, brackets, braces, parentheses, a word with its colon; one at a
    /// time, each with its spaces and a fold after it; never a word list, and
    /// nothing found where the tag hides inside an encoded word.
    #[test]
    fn subject_tags_are_found_by_their_shape() {
        let cut = |value: &str| {
            let (start, ends) = subject_tag_ends(value.as_bytes());
            ends.iter().map(|&end| value[end..].to_string()).collect::<Vec<_>>().into_iter().map(|rest| (start, rest)).collect::<Vec<_>>()
        };
        assert_eq!(cut(" ***Possible-SPAM*** Registered letter"), vec![(1, "Registered letter".to_string())]);
        for (value, rest) in [("[SPAM] Invoice", "Invoice"), ("{Spam?} Invoice", "Invoice"), ("(Pourriel)  Invoice", "Invoice"), ("*****SPAM***** Invoice", "Invoice"), ("SPAM: Invoice", "Invoice"), ("[VERDÄCHTIG] Rechnung", "Rechnung")] {
            assert_eq!(cut(value).first().map(|(_, r)| r.as_str()), Some(rest), "{value}");
        }
        // Several, one at a time; three at most.
        assert_eq!(cut("[SPAM] [External] Re: Hello").iter().map(|(_, r)| r.as_str()).collect::<Vec<_>>(), ["[External] Re: Hello", "Re: Hello", "Hello"]);
        // A fold after the tag goes with it.
        assert_eq!(cut(" ***SPAM***\r\n Hello").first().map(|(_, r)| r.as_str()), Some("Hello"));
        // Nothing of that shape, an empty mark, a tag encoded inside a word: none.
        for value in ["Hello [SPAM]", "[] Hello", "** Hello", " =?UTF-8?B?W1NQQU1dIEhlbGxv?=", ""] {
            assert!(cut(value).is_empty(), "{value}");
        }
        // Before encoded words, as rewrite_header writes it: found.
        assert_eq!(cut(" [SPAM] =?UTF-8?B?SGVsbG8=?=").first().map(|(_, r)| r.as_str()), Some("=?UTF-8?B?SGVsbG8=?="));
        // A decoded Subject, as a card shows it.
        assert_eq!(subject_without_tags("***Possible-SPAM*** Letter", 1), "Letter");
        assert_eq!(subject_without_tags("[SPAM] [External] Hello", 1), "[External] Hello");
        assert_eq!(subject_without_tags("Hello", 1), "Hello");
        assert_eq!(subject_without_tags("[SPAM] Hello", 0), "[SPAM] Hello");
    }

    /// The raw Subject restored in place, every other byte as it was: the
    /// tag and its spaces only, a folded Subject too; none without a single
    /// Subject or enough tags.
    #[test]
    fn a_subject_is_restored_in_its_raw_header_block() {
        let raw = b"From: Notices <notification@notif.post.example>\r\nSubject: ***Possible-SPAM*** Proof of\r\n posting\r\nTo: noa@example.org\r\n\r\nBody, Subject: [SPAM] not a header.\r\n";
        let restored = without_subject_tags(raw, 1).unwrap();
        assert_eq!(String::from_utf8(restored).unwrap(), "From: Notices <notification@notif.post.example>\r\nSubject: Proof of\r\n posting\r\nTo: noa@example.org\r\n\r\nBody, Subject: [SPAM] not a header.\r\n");
        assert!(without_subject_tags(raw, 2).is_none(), "one tag only");
        assert!(without_subject_tags(b"Subject: [SPAM] a\r\nSubject: [SPAM] b\r\n\r\n", 1).is_none(), "two Subjects: no choice is made");
        assert!(without_subject_tags(b"From: a@example.org\r\n\r\n", 1).is_none());
        // Bare line ends, and a header name in another case.
        assert_eq!(without_subject_tags(b"subject: [SPAM]  Hi\n\nText", 1).unwrap(), b"subject: Hi\n\nText".to_vec());
    }

    /// A filter's mark, as your provider wrote it on arrival: SpamAssassin's,
    /// rspamd's, its action; a sender's own header below where the message
    /// came in is no provider's.
    #[test]
    fn a_filter_s_mark_is_your_provider_s() {
        let came_in = "Received: from mail.sender.example (mail.sender.example [203.0.112.9]) by mx.provider.example with ESMTPS\r\n";
        let marked = |above: &str, below: &str| filter_marked(&headers(&format!("{above}{came_in}{below}From: a@sender.example\r\n\r\n")));
        assert!(marked("X-Spam-Flag: YES\r\n", ""));
        assert!(marked("X-Spam-Status: Yes, score=5.3 required=5.0\r\n", ""));
        assert!(marked("X-Spam: Yes\r\n", ""));
        assert!(marked("X-Rspamd-Action: rewrite subject\r\n", ""));
        assert!(!marked("X-Rspamd-Action: no action\r\n", ""));
        assert!(!marked("X-Spam-Status: No, score=4.4 required=5.0\r\n", ""));
        assert!(!marked("", "X-Spam-Flag: YES\r\n"), "a sender's own header");
    }

    /// Security audit, second pass, B-2: Sioul's stamps are read only from the
    /// very top of a message, where Sioul writes them; a header a sender wrote
    /// under this installation's id (learned from a leaked header) stands below
    /// the provider's lines and is never read, neither alone nor to fill what
    /// the real stamp leaves unsaid, nor for the Subject's tags. The id itself
    /// is never given with the headers.
    #[test]
    fn a_header_under_sioul_s_id_below_the_top_is_the_sender_s() {
        let own = "sioul-0123456789ab.invalid";
        let ids = [own.to_string()];
        let planted = format!("Authentication-Results: {own};\r\n\tdkim=pass (after your provider's subject tag) header.d=bank.example;\r\n\tspf=pass smtp.mailfrom=bank.example;\r\n\tdmarc=pass header.from=bank.example\r\n");
        let came_in = "Received: from mail.attacker.example (mail.attacker.example [203.0.112.66]) by mx.provider.example with ESMTPS\r\n";
        let message = format!("{came_in}{planted}From: billing@bank.example\r\n\r\n");
        assert_eq!(read_auth_results(&headers(&message), &ids), None, "as it came: nothing of Sioul's");
        assert_eq!(restored_tags(&headers(&message), own), None);
        let real = format!("Authentication-Results: {own};\r\n\tspf=fail smtp.mailfrom=attacker.example\r\n");
        let stored = headers(&format!("{real}{message}"));
        let r = read_auth_results(&stored, &ids).unwrap();
        assert_eq!((r.spf, r.dmarc, r.dkim), (Some(Outcome::Fail), None, None), "the planted passes fill nothing");
        assert_ne!(judge_sender(Some(&r), None, Some("bank.example")).0, Trust::Verified);
        assert!(dkim_passes(&stored, &ids).is_empty());
        assert_eq!(top_stamps(&stored), 1);
        // Two stamps of Sioul's on top (a late one over the arrival's): both are read.
        assert_eq!(top_stamps(&headers(&format!("{real}{real}{message}"))), 2);
        // The id said under a name common to every installation.
        assert_eq!(own_id_masked(&format!("{own}; spf=fail (sioul-0123456789AB.INVALID)"), Some(own)), format!("{OWN_ID_SHOWN}; spf=fail ({OWN_ID_SHOWN})"));
        assert_eq!(own_id_masked("mx.provider.example; spf=pass", Some(own)), "mx.provider.example; spf=pass");
        assert_eq!(own_id_masked(own, None), OWN_ID_SHOWN, "the shape alone masks it (review 94 R94-6)");
        assert_eq!(own_id_masked("sioul-fedcba987654.invalid; dkim=pass", Some(own)), format!("{OWN_ID_SHOWN}; dkim=pass"), "another device's");
        assert_eq!(own_id_masked("sioul-123.invalid é sioul-0123456789abc.invalid", None), "sioul-123.invalid é sioul-0123456789abc.invalid", "not the shape");
    }

    /// Sioul's own stamp says how many tags it restored, under this
    /// installation's id alone; another id, or none of it said, nothing.
    #[test]
    fn the_stamp_says_the_tags_restored() {
        let own = "sioul-0123456789ab.invalid";
        let stamp = |id: &str, comment: &str| headers(&format!("Authentication-Results: {id};\r\n\tdkim=pass {comment} header.d=notif.post.example header.s=s1\r\nSubject: x\r\n\r\n"));
        assert_eq!(restored_tags(&stamp(own, &after_tags_comment(1)), own), Some(1));
        assert_eq!(restored_tags(&stamp(own, &after_tags_comment(2)), own), Some(2));
        assert_eq!(after_tags_comment(1), "(after your provider's subject tag)");
        assert_eq!(restored_tags(&stamp("sioul-ffffffffffff.invalid", &after_tags_comment(1)), own), None, "another installation's, or a sender's");
        assert_eq!(restored_tags(&stamp(own, ""), own), None);
        assert_eq!(restored_tags(&stamp(own, &after_tags_comment(1)), ""), None);
        // The comment is no result: the stamp still reads as a pass.
        let results = read_auth_results(&stamp(own, &after_tags_comment(1)), &[own.to_string()]).unwrap();
        assert_eq!((results.dkim, results.dkim_passed.clone()), (Some(Outcome::Pass), vec!["notif.post.example".to_string()]));
    }

    /// I/O audit #12: this installation's id is looked up in its cache under the lock and
    /// read outside it.
    #[test]
    fn the_own_stamp_id_s_cache_holds_its_lock_for_copies_only() {
        let source = include_str!("trust.rs");
        let body = source.split("pub fn own_stamp_id()").nth(1).unwrap().split("\n}\n").next().unwrap();
        let held: Vec<&str> = body.match_indices("KEPT.lock()").map(|(at, _)| body[at..].split(';').next().unwrap()).collect();
        assert_eq!(held.len(), 2, "a look, an id kept");
        assert!(held.iter().all(|statement| !statement.contains("read_to_string(")), "{held:?}");
    }
}
