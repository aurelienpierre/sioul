// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The commit this Sioul is built from, for `sioul_core::build::COMMIT`
//! (docs/building.md, "Which build"): `git rev-parse --short=12 HEAD`, with
//! "-dirty" when tracked files hold changes not committed; else the commit
//! read from the `.git` folder itself (a build where `git` cannot run, or
//! refuses a folder another user owns: a container); else `SIOUL_COMMIT` from
//! the environment (a build without the repository's history); else
//! "unknown".
//!
//! Run again when the commit changes (HEAD; on a branch, its loose file, or
//! the packed references while it is packed; a detached HEAD alone),
//! when `SIOUL_COMMIT` changes, and when this crate's own files change. Not
//! when another crate's files change: watching the whole tree would rebuild
//! every crate at each edit, and `.git/index` changes at each `git status`.
//! "-dirty" thus says the tree held changes when this crate was last built.

use std::path::{Path, PathBuf};
use syn::{Attribute, Fields, GenericArgument, Item, Lit, PathArguments, Type};

#[derive(Clone)]
struct ConfigType {
    module: String,
    fields: Vec<(String, String, String)>,
}

fn doc(attrs: &[Attribute]) -> String {
    attrs
        .iter()
        .filter_map(|attr| match &attr.meta {
            syn::Meta::NameValue(value) if value.path.is_ident("doc") => match &value.value {
                syn::Expr::Lit(expression) => match &expression.lit {
                    Lit::Str(text) => Some(text.value().trim().to_string()),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        })
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn serde_rename_all(attrs: &[Attribute]) -> Option<String> {
    for attr in attrs.iter().filter(|attr| attr.path().is_ident("serde")) {
        let syn::Meta::List(list) = &attr.meta else { continue };
        let Ok(items) = syn::parse::Parser::parse2(
            syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated,
            list.tokens.clone(),
        ) else { continue };
        for item in items {
            if let syn::Meta::NameValue(value) = item {
                if value.path.is_ident("rename_all") {
                    if let syn::Expr::Lit(expr) = value.value {
                        if let Lit::Str(name) = expr.lit { return Some(name.value()); }
                    }
                }
            }
        }
    }
    None
}

fn case_name(name: &str, rename_all: Option<&str>) -> String {
    let Some(rename_all) = rename_all else { return name.to_string() };
    let words: Vec<String> = name.split('_').map(str::to_string).collect();
    match rename_all {
        "lowercase" => name.replace('_', "").to_lowercase(),
        "UPPERCASE" => name.replace('_', "").to_uppercase(),
        "kebab-case" => name.replace('_', "-"),
        "SCREAMING-KEBAB-CASE" => name.replace('_', "-").to_uppercase(),
        "SCREAMING_SNAKE_CASE" => name.to_uppercase(),
        "camelCase" => words.iter().enumerate().map(|(index, word)| if index == 0 { word.to_lowercase() } else { let mut chars = word.chars(); chars.next().map(|first| first.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default() }).collect(),
        "PascalCase" => words.iter().map(|word| { let mut chars = word.chars(); chars.next().map(|first| first.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default() }).collect(),
        "snake_case" => name.to_string(),
        _ => name.to_string(),
    }
}

fn serde_name(attrs: &[Attribute], fallback: &str, rename_all: Option<&str>) -> String {
    for attr in attrs.iter().filter(|attr| attr.path().is_ident("serde")) {
        if let syn::Meta::List(list) = &attr.meta {
            if let Ok(items) = syn::parse::Parser::parse2(
                syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated,
                list.tokens.clone(),
            ) {
                for item in items {
                    if let syn::Meta::NameValue(value) = item {
                        if value.path.is_ident("rename") {
                            if let syn::Expr::Lit(expr) = value.value {
                                if let Lit::Str(name) = expr.lit { return name.value(); }
                            }
                        }
                    }
                }
            }
        }
    }
    case_name(fallback, rename_all)
}

fn serde_aliases(attrs: &[Attribute]) -> Vec<String> {
    let mut aliases = Vec::new();
    for attr in attrs.iter().filter(|attr| attr.path().is_ident("serde")) {
        let syn::Meta::List(list) = &attr.meta else { continue };
        let Ok(items) = syn::parse::Parser::parse2(
            syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated,
            list.tokens.clone(),
        ) else { continue };
        for item in items {
            if let syn::Meta::NameValue(value) = item {
                if value.path.is_ident("alias") {
                    if let syn::Expr::Lit(expr) = value.value {
                        if let Lit::Str(alias) = expr.lit { aliases.push(alias.value()); }
                    }
                }
            }
        }
    }
    aliases
}

fn is_skipped(attrs: &[Attribute]) -> bool {
    attrs.iter().filter(|attr| attr.path().is_ident("serde")).any(|attr| {
        let syn::Meta::List(list) = &attr.meta else { return false };
        let Ok(items) = syn::parse::Parser::parse2(
            syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated,
            list.tokens.clone(),
        ) else { return false };
        items.iter().any(|item| matches!(item, syn::Meta::Path(path) if path.is_ident("skip") || path.is_ident("skip_deserializing")))
    })
}

fn generic_types(ty: &Type) -> Vec<&Type> {
    let Type::Path(path) = ty else { return Vec::new() };
    let Some(segment) = path.path.segments.last() else { return Vec::new() };
    let PathArguments::AngleBracketed(args) = &segment.arguments else { return Vec::new() };
    args.args.iter().filter_map(|arg| if let GenericArgument::Type(ty) = arg { Some(ty) } else { None }).collect()
}

fn rust_type(ty: &Type) -> String {
    let text = quote::ToTokens::to_token_stream(ty).to_string();
    text.replace(" :: ", "::")
        .replace(" , ", ", ")
        .replace(" < ", "<")
        .replace(" >", ">")
}

fn deserializable(attrs: &[Attribute]) -> bool {
    attrs.iter().filter(|attr| attr.path().is_ident("derive")).any(|attr| {
        let syn::Meta::List(list) = &attr.meta else { return false };
        let Ok(paths) = syn::parse::Parser::parse2(
            syn::punctuated::Punctuated::<syn::Path, syn::Token![,]>::parse_terminated,
            list.tokens.clone(),
        ) else { return false };
        paths.iter().any(|path| path.segments.last().is_some_and(|segment| segment.ident == "Deserialize"))
    })
}

fn collect_field(
    prefix: &str,
    name: &str,
    ty: &Type,
    description: String,
    structs: &std::collections::HashMap<String, ConfigType>,
    module: &str,
    visited: &mut Vec<String>,
    output: &mut Vec<serde_json::Value>,
) {
    let path = if prefix.is_empty() { name.to_string() } else { format!("{prefix}.{name}") };
    let mut base_ty = ty;
    let mut suffix = String::new();
    loop {
        let Type::Path(type_path) = base_ty else { break };
        let Some(segment) = type_path.path.segments.last() else { break };
        match segment.ident.to_string().as_str() {
            "Option" | "Box" => { let args = generic_types(base_ty); let Some(inner) = args.first() else { break }; base_ty = inner; }
            "Vec" | "VecDeque" => { suffix.push_str("[]"); let args = generic_types(base_ty); let Some(inner) = args.first() else { break }; base_ty = inner; }
            "BTreeMap" | "HashMap" => { suffix.push_str(".<key>"); let args = generic_types(base_ty); let Some(inner) = args.get(1) else { break }; base_ty = inner; }
            _ => break,
        }
    }
    let full_path = format!("{path}{suffix}");
    if matches!(base_ty, Type::Path(type_path) if type_path.path.segments.first().is_some_and(|segment| segment.ident == "toml") && type_path.path.segments.last().is_some_and(|segment| segment.ident == "Table")) {
        output.push(serde_json::json!({"path": format!("{full_path}.<key>"), "type": "toml::Value", "description": description}));
        return;
    }
    let resolved = resolve_struct(base_ty, module, structs);
    if let Some((definition_key, definition)) = resolved {
        output.push(serde_json::json!({"path": full_path, "type": rust_type(ty), "description": description}));
        if !visited.iter().any(|seen| seen == definition_key) {
            visited.push(definition_key.to_string());
            for (field_name, field_type, field_description) in &definition.fields {
                if let Ok(parsed_type) = syn::parse_str::<Type>(field_type) {
                    collect_field(&full_path, field_name, &parsed_type, field_description.clone(), structs, &definition.module, visited, output);
                }
            }
            visited.pop();
        }
    } else {
        output.push(serde_json::json!({"path": full_path, "type": rust_type(ty), "description": description}));
    }
}

fn resolve_struct<'a>(
    ty: &Type,
    module: &str,
    structs: &'a std::collections::HashMap<String, ConfigType>,
) -> Option<(&'a str, &'a ConfigType)> {
    let Type::Path(path) = ty else { return None };
    let parts: Vec<_> = path.path.segments.iter().map(|segment| segment.ident.to_string()).collect();
    let name = parts.last()?;
    let qualified = if parts.first().is_some_and(|part| part == "crate") {
        Some(parts[1..].join("::"))
    } else if parts.first().is_some_and(|part| part == "self") {
        Some(std::iter::once(module).chain(parts.iter().skip(1).map(String::as_str)).collect::<Vec<_>>().join("::"))
    } else if parts.first().is_some_and(|part| part == "super") {
        let parent = module.rsplit_once("::").map_or("", |(parent, _)| parent);
        Some(std::iter::once(parent).chain(parts.iter().skip(1).map(String::as_str)).filter(|part| !part.is_empty()).collect::<Vec<_>>().join("::"))
    } else {
        Some(format!("{module}::{name}"))
    };
    if let Some(key) = qualified.as_deref() {
        if let Some((key, definition)) = structs.get_key_value(key) { return Some((key.as_str(), definition)); }
    }
    if parts.len() > 1 { return None; }
    // `config.rs` imports a few sibling-module types without qualifying them.
    // Resolve those by name only when exactly one declaration exists.
    let mut matches = structs.iter().filter(|(key, _)| key.ends_with(&format!("::{name}")));
    let (key, definition) = matches.next()?;
    matches.next().is_none().then_some((key.as_str(), definition))
}

fn module_for(src: &Path, file: &Path) -> String {
    let relative = file.strip_prefix(src).expect("source file is under src");
    let mut parts: Vec<String> = relative
        .components()
        .filter_map(|part| part.as_os_str().to_str().map(str::to_string))
        .collect();
    if let Some(last) = parts.last_mut() {
        if last == "mod.rs" { parts.pop(); } else if let Some((stem, _)) = last.rsplit_once('.') { *last = stem.to_string(); }
    }
    parts.join("::")
}

/// Every struct of sioul-core's sources, by `module::Name`: those serde can
/// read (`deserializable`, the configuration's catalogue), and all of them
/// (the records' catalogue reads `tasks::Task` too, which serde only writes).
fn structs_of(src: &Path) -> (std::collections::HashMap<String, ConfigType>, std::collections::HashMap<String, ConfigType>) {
    let mut structs = std::collections::HashMap::<String, ConfigType>::new();
    let mut every = std::collections::HashMap::<String, ConfigType>::new();
    let mut pending = vec![src.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() { pending.push(path); continue; }
            if path.extension().is_none_or(|ext| ext != "rs") { continue; }
            println!("cargo:rerun-if-changed={}", path.display());
            let Ok(source) = std::fs::read_to_string(&path) else { continue };
            let Ok(file) = syn::parse_file(&source) else { continue };
            let module = module_for(src, &path);
            for item in file.items {
                let Item::Struct(item) = item else { continue };
                let readable = deserializable(&item.attrs);
                let structure_description = doc(&item.attrs);
                let rename_all = serde_rename_all(&item.attrs);
                let mut fields = Vec::new();
                if let Fields::Named(named) = item.fields {
                    for field in named.named {
                        if is_skipped(&field.attrs) { continue; }
                        let Some(ident) = field.ident else { continue };
                        let field_name = serde_name(&field.attrs, &ident.to_string(), rename_all.as_deref());
                        let mut field_description = doc(&field.attrs);
                        if field_description.is_empty() && !structure_description.is_empty() {
                            field_description = format!("{structure_description} Field: {field_name}.");
                        }
                        let aliases = serde_aliases(&field.attrs);
                        if !aliases.is_empty() {
                            field_description.push_str(&format!(" Accepted legacy key alias{}: {}.", if aliases.len() == 1 { "" } else { "es" }, aliases.iter().map(|alias| format!("`{alias}`")).collect::<Vec<_>>().join(", ")));
                        }
                        fields.push((field_name, rust_type(&field.ty), field_description));
                    }
                }
                let key = format!("{module}::{}", item.ident);
                let found = ConfigType { module: module.clone(), fields };
                if readable {
                    structs.insert(key.clone(), found.clone());
                }
                every.insert(key, found);
            }
        }
    }
    (structs, every)
}

fn config_catalog(structs: &std::collections::HashMap<String, ConfigType>) -> serde_json::Value {
    let root = structs.get("config::Config").expect("config.rs declares Config");
    let mut fields = Vec::new();
    let mut visited = vec!["config::Config".to_string()];
    for (name, ty, description) in &root.fields {
        let parsed_type = syn::parse_str::<Type>(ty).expect("parsed Config field type");
        collect_field("", name, &parsed_type, description.clone(), structs, "config", &mut visited, &mut fields);
    }
    serde_json::json!({
        "title": "Sioul configuration keys",
        "description": "Every deserializable setting accepted from config.toml. Paths use TOML spelling; [] denotes each array-of-tables entry and <key> a user-chosen map key. Descriptions come from the Rust field documentation beside each declaration.",
        "source": "crates/sioul-core/src",
        "fields": fields
    })
}

/// The records Sioul files in its own lists (step 5 of the plan of 12
/// December 2026), as `RECORDS`: a paper of the wallet, a letter (what it
/// says, `letters::Reading`, the person puts right; the letter beside it),
/// a contract, a supply (its lots and stock beside it). A struct the window
/// writes whole is its own form.
const FILED_RECORDS: &[(&str, &str, &str)] = &[
    ("paper", "papers::Paper", "papers::Paper"),
    ("letter", "letters::Reading", "letters::Letter"),
    ("contract", "contracts::Contract", "contracts::Contract"),
    ("supply", "supplies::Supply", "supplies::Supply"),
];

/// The data types agents read and write field by field (`fields`, the
/// standing rule of 12 December 2026): each by the struct the window's form
/// writes (`form`) and the struct Sioul reads from the item's file (`read`).
const RECORDS: &[(&str, &str, &str)] = &[
    ("task", "tasks::TaskEdit", "tasks::Task"),
    ("event", "agenda::EventEdit", "agenda::EventRef"),
    ("contact", "contacts::ContactEdit", "contacts::Contact"),
    // A person's form and file are one struct: the household's store writes it whole.
    ("person", "persons::Person", "persons::Person"),
];

/// The records Sioul keeps in its own files and folders (step 4 of the
/// plan of 12 December 2026), as `RECORDS`: time noted and the timer
/// running (`time/`), routines (`[[routine]]`), reminders (computed, their
/// mark of told kept apart), projects (the projects' file), calendars and
/// task lists (their folder, and what the person said of each in
/// `[agenda.calendars]`), and a tie (a task's or an event's LINK, or an edge
/// of Sioul's own file). A struct the window writes whole is its own form.
const KEPT_RECORDS: &[(&str, &str, &str)] = &[
    ("time", "timelog::Session", "timelog::Session"),
    ("timer", "timelog::Running", "timelog::Running"),
    // A task in the background and a stretch it spent there (TODO 15p).
    ("background", "background::Held", "background::Held"),
    ("background-stretch", "background::Stretch", "background::Stretch"),
    ("routine", "routines::Routine", "routines::Routine"),
    ("reminder", "reminders::Reminder", "reminders::Reminder"),
    ("project", "projects::ProjectEdit", "projects::Project"),
    ("calendar", "agendas::Said", "vdir::Collection"),
    ("link", "tasks::Link", "links::Edge"),
];

/// Mail (step 7 of the plan of 12 December 2026), as `RECORDS`: a message
/// by the acts the window's menu and buttons do on it (`agentmail::MessageEdit`)
/// and the row the mailbox shows of it (`mailbox::Row`), so that a field the
/// window's row gains is a field agents read; a draft by itself, which the
/// window's form writes whole (`compose::Draft`).
const MAIL_RECORDS: &[(&str, &str, &str)] = &[("message", "agentmail::MessageEdit", "mailbox::Row"), ("draft", "compose::Draft", "compose::Draft")];

/// Money's records and the rules (step 6 of the plan of 12 December 2026),
/// as `RECORDS`: budgets, recurring payments, reserves and bank accounts by
/// the form the window's card writes and the table of the budgets' file; an
/// invoice by its record, which the editor's changes write field by field; a
/// client by its record in the store; a rule by its entry in the rules' list.
const MONEY_RECORDS: &[(&str, &str, &str)] = &[
    ("budget", "budget::BudgetEdit", "budget::Budget"),
    ("recurring", "budget::PresetEdit", "budget::Preset"),
    ("reserve", "accounts::ReserveEdit", "budget::Reserve"),
    ("money-account", "accounts::BankAccountEdit", "budget::BankAccount"),
    ("bank-rule", "accounts::SplitEdit", "budget::Split"),
    ("invoice", "invoice::record::Invoice", "invoice::record::Invoice"),
    ("client", "clients::record::Client", "clients::record::Client"),
    ("rule", "wiring::store::Rule", "wiring::store::Rule"),
];

/// One struct of the records' catalogue: its fields, each with its name as
/// serde writes it, its type and its documentation.
fn record_part(every: &std::collections::HashMap<String, ConfigType>, key: &str) -> serde_json::Value {
    let found = every.get(key).unwrap_or_else(|| panic!("sioul-core declares the struct {key}"));
    let fields: Vec<serde_json::Value> = found.fields.iter().map(|(name, ty, description)| serde_json::json!({"name": name, "type": ty, "description": description})).collect();
    serde_json::json!({"struct": key, "fields": fields})
}

/// What the phones share (their texts, the drafts an agent leaves for them,
/// their calls, their other apps' messages), the notes, the bookmarks and
/// their captures, the sites and the devices (step 8 of the plan of 12
/// December 2026), as `RECORDS`: each by the struct its file or its log
/// keeps (`form`) and the struct an agent's record is read from (`read`).
const SHARED_RECORDS: &[(&str, &str, &str)] = &[
    ("text", "texts::Text", "texts::Text"),
    ("text-draft", "textdraft::TextDraft", "textdraft::TextDraft"),
    ("call", "calls::Held", "calls::Object"),
    ("phone-message", "phonemsgs::Line", "phonemsgs::Line"),
    ("note", "notes::Note", "notes::Note"),
    ("bookmark", "bookmarks::Bookmark", "bookmarks::Bookmark"),
    ("capture", "bookmarks::capture::Record", "bookmarks::capture::Record"),
    ("site", "sites::Site", "sites::Site"),
    ("device", "device_said::Said", "device_said::Said"),
];

/// The records' catalogue (`record-fields.json`, read by `fields`): for each
/// type of `RECORDS`, both structs' fields, each with its name as serde
/// writes it, its type and its documentation.
fn record_catalog(every: &std::collections::HashMap<String, ConfigType>) -> serde_json::Value {
    let mut types = serde_json::Map::new();
    for (kind, form, read) in RECORDS.iter().chain(KEPT_RECORDS).chain(FILED_RECORDS).chain(MAIL_RECORDS).chain(SHARED_RECORDS) {
        let part = |key: &str| {
            let found = every.get(key).unwrap_or_else(|| panic!("sioul-core declares the struct {key}"));
            let fields: Vec<serde_json::Value> = found.fields.iter().map(|(name, ty, description)| serde_json::json!({"name": name, "type": ty, "description": description})).collect();
            serde_json::json!({"struct": key, "fields": fields})
        };
        types.insert(kind.to_string(), serde_json::json!({"form": part(form), "read": part(read)}));
    }
    for (kind, form, read) in MONEY_RECORDS {
        types.insert(kind.to_string(), serde_json::json!({"form": record_part(every, form), "read": record_part(every, read)}));
    }
    serde_json::json!({
        "title": "Sioul's records, field by field",
        "description": "For each data type agents read and write field by field: the struct the window's form writes and the struct read from the item's file, each field with its name as serde writes it, its Rust type and its documentation.",
        "types": types
    })
}
use std::process::Command;

fn main() {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=src");
    println!("cargo::rerun-if-env-changed=SIOUL_COMMIT");
    // Not in a trial nor in the fast tests (Cargo.toml's profiles, whose name is
    // a folder of OUT_DIR): each commit alone would compile sioul-core again, and
    // all that uses it. Such a build says the commit sioul-core was last compiled at.
    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default());
    let by_hand = out_dir.components().any(|part| part.as_os_str() == "trial" || part.as_os_str() == "fast");
    if let Some(git) = git_dir(&manifest).filter(|_| !by_hand) {
        for watched in watched(&git) {
            println!("cargo::rerun-if-changed={}", watched.display());
        }
    }
    let commit = from_git(&manifest)
        .or_else(|| git_dir(&manifest).and_then(|git| from_files(&git)))
        .or_else(|| std::env::var("SIOUL_COMMIT").ok().map(|c| c.trim().to_string()).filter(|c| !c.is_empty() && c.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '.')))
        .unwrap_or_else(|| "unknown".into());
    println!("cargo::rustc-env=SIOUL_BUILD_COMMIT={commit}");
    // The commit's time, a floor for the clock (`moves::closing_floor`); else SOURCE_DATE_EPOCH; else 0.
    println!("cargo::rerun-if-env-changed=SOURCE_DATE_EPOCH");
    let committed = committed_at(&manifest).or_else(|| std::env::var("SOURCE_DATE_EPOCH").ok().map(|t| t.trim().to_string()).filter(|t| t.parse::<i64>().is_ok())).unwrap_or_else(|| "0".into());
    println!("cargo::rustc-env=SIOUL_BUILD_COMMITTED={committed}");
    let (structs, every) = structs_of(&manifest.join("src"));
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    let catalog = config_catalog(&structs);
    std::fs::write(out.join("config-keys.json"), serde_json::to_vec_pretty(&catalog).expect("serialize config catalog")).expect("write config catalog");
    let records = record_catalog(&every);
    std::fs::write(out.join("record-fields.json"), serde_json::to_vec_pretty(&records).expect("serialize the records' catalogue")).expect("write the records' catalogue");
    icon_index(&manifest);
}

/// The tag icons' search index (`looks::search_icons`, docs/looks.md), made
/// from the bundled Breeze set's list (`data/breeze-icons.tsv`, written by
/// tools/bundle-tag-icons.py) and the French words (`data/icon-words-fr.tsv`):
/// each icon's name, the words of its name and its Breeze folder.
fn icon_index(manifest: &Path) {
    let data = manifest.join("data");
    let (icons, french) = (data.join("breeze-icons.tsv"), data.join("icon-words-fr.tsv"));
    println!("cargo::rerun-if-changed={}", icons.display());
    println!("cargo::rerun-if-changed={}", french.display());
    let rows = |path: &Path| -> Vec<Vec<String>> {
        std::fs::read_to_string(path)
            .unwrap_or_default()
            .lines()
            .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
            .map(|line| line.split('\t').map(|cell| cell.trim().to_string()).collect())
            .collect()
    };
    let mut out = String::from("// Made by build.rs from data/breeze-icons.tsv and data/icon-words-fr.tsv.\n");
    out.push_str("pub(crate) static ICONS: &[IconEntry] = &[\n");
    for row in rows(icons.as_path()) {
        let [name, folder, coloured] = row.as_slice() else { continue };
        let mut words: Vec<String> = name.split(['-', '_', '.']).filter(|w| !w.is_empty()).map(str::to_string).collect();
        words.push(folder.clone());
        words.dedup();
        let words = words.iter().map(|w| format!("{w:?}")).collect::<Vec<_>>().join(", ");
        out.push_str(&format!("    IconEntry {{ name: {name:?}, folder: {folder:?}, coloured: {}, words: &[{words}] }},\n", coloured == "1"));
    }
    out.push_str("];\npub(crate) static FRENCH: &[(&str, &[&str])] = &[\n");
    for row in rows(french.as_path()) {
        let [word, english] = row.as_slice() else { continue };
        let english = english.split_whitespace().map(|w| format!("{w:?}")).collect::<Vec<_>>().join(", ");
        out.push_str(&format!("    ({word:?}, &[{english}]),\n"));
    }
    out.push_str("];\n");
    let generated = PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR")).join("icon-index.rs");
    std::fs::write(generated, out).expect("write the icons' index");
}

/// The commit's time from `git` itself, Unix seconds.
fn committed_at(manifest: &Path) -> Option<String> {
    let out = Command::new("git").arg("-C").arg(manifest).args(["log", "-1", "--format=%ct", "HEAD"]).output().ok().filter(|o| o.status.success())?;
    let time = String::from_utf8_lossy(&out.stdout).trim().to_string();
    time.parse::<i64>().is_ok().then_some(time)
}

/// The commit from `git` itself, "-dirty" added when tracked files changed.
fn from_git(manifest: &Path) -> Option<String> {
    let run = |args: &[&str]| Command::new("git").arg("-C").arg(manifest).args(args).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    let commit = run(&["rev-parse", "--short=12", "HEAD"]).filter(|c| is_hash(c))?;
    let dirty = run(&["status", "--porcelain", "--untracked-files=no"]).is_some_and(|s| !s.is_empty());
    Some(if dirty { format!("{commit}-dirty") } else { commit })
}

fn is_hash(text: &str) -> bool {
    text.len() >= 7 && text.chars().all(|c| c.is_ascii_hexdigit())
}

/// The repository's `.git` folder above `manifest` (a worktree's `.git` file followed).
fn git_dir(manifest: &Path) -> Option<PathBuf> {
    let mut at = Some(manifest);
    while let Some(dir) = at {
        let git = dir.join(".git");
        if git.is_dir() {
            return Some(git);
        }
        if let Some(pointed) = std::fs::read_to_string(&git).ok().and_then(|t| t.trim().strip_prefix("gitdir:").map(|p| p.trim().to_string())) {
            let pointed = PathBuf::from(pointed);
            return Some(if pointed.is_absolute() { pointed } else { dir.join(pointed) });
        }
        at = dir.parent();
    }
    None
}

/// Where the references live: a worktree's common folder (`commondir`), else the folder itself.
fn common(git: &Path) -> PathBuf {
    match std::fs::read_to_string(git.join("commondir")) {
        Ok(text) => {
            let path = PathBuf::from(text.trim());
            if path.is_absolute() { path } else { git.join(path) }
        }
        Err(_) => git.to_path_buf(),
    }
}

/// The files whose change means another commit: HEAD, and on a branch the
/// branch's own file, or the packed references when the branch is packed.
///
/// A detached HEAD holds its commit itself: no reference can change it, so
/// HEAD alone is watched. `packed-refs` belongs to the whole repository (any
/// worktree deleting a packed branch, or `git pack-refs`, rewrites it):
/// watching it always made every build after such a change compile sioul-core
/// and everything above it again (build-speed report, cause 3).
fn watched(git: &Path) -> Vec<PathBuf> {
    let mut out = vec![git.join("HEAD")];
    if let Some(branch) = std::fs::read_to_string(git.join("HEAD")).ok().and_then(|t| t.trim().strip_prefix("ref:").map(|r| r.trim().to_string())) {
        let loose = common(git).join(&branch);
        // A branch is either a loose file or a line of packed-refs. Packing
        // removes the loose file: the missing path reruns this once, which
        // then watches packed-refs. The first commit after packing writes the
        // loose file again without touching packed-refs, as before this
        // change: a change under src/ still reruns this, `from_git` asking
        // git itself.
        out.push(if loose.exists() { loose } else { common(git).join("packed-refs") });
    }
    // A path that does not exist would run this again at every build.
    out.into_iter().filter(|p| p.exists()).collect()
}

/// The commit read from the `.git` folder without `git`: HEAD, the branch it
/// names, or that branch among the packed references. Never "-dirty": that
/// needs `git`.
fn from_files(git: &Path) -> Option<String> {
    let head = std::fs::read_to_string(git.join("HEAD")).ok()?;
    let head = head.trim();
    let full = match head.strip_prefix("ref:").map(str::trim) {
        Some(branch) => std::fs::read_to_string(common(git).join(branch)).ok().map(|t| t.trim().to_string()).or_else(|| {
            let packed = std::fs::read_to_string(common(git).join("packed-refs")).ok()?;
            packed.lines().find_map(|line| line.strip_suffix(branch).map(|hash| hash.trim().to_string()))
        })?,
        None => head.to_string(),
    };
    is_hash(&full).then(|| full.chars().take(12).collect())
}
