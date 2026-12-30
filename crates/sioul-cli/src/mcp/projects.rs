// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Projects, every field read and written by agents (step 4 of the plan of
//! 12 December 2026; docs/mcp.md, "Every field"): `get_project` gives one
//! whole in `fields`; `update_project` and `add_project` write them as the
//! project's page does: its form's fields through `projects::save_project`
//! (whether it is open to agents never: the person's own switch), its files
//! (`set_files`), its routes (`set_routes`) and its models of task
//! (`set_models`), in the projects' file under its lock, said in the window
//! with one Undo. A project closed to agents is refused, as everywhere.

use super::access;
use super::kept::{object_of, patched, whole};
use super::tools::{Answer, Args};
use crate::{Session, one_line};
use serde_json::{Map, Value, json};
use sioul_core::agentwrites::FileChange;
use sioul_core::dossier;
use sioul_core::links::{self, Loaded};
use sioul_core::projects::{self, ModelValue, Project, ProjectEdit, RouteValue, State};

/// A project's whole record, as `get_project` gives it in `fields`: its
/// form's fields (`ProjectEdit`), its id, files, routes and models of task.
pub(super) fn project_record(project: &Project) -> Map<String, Value> {
    let mut record = object_of(&ProjectEdit::of(project));
    record.insert("id".into(), json!(project.id));
    record.insert("files".into(), json!(project.files));
    record.insert("routes".into(), json!(project.routes.iter().map(RouteValue::from).collect::<Vec<_>>()));
    record.insert("models".into(), json!(project.models.iter().map(ModelValue::from).collect::<Vec<_>>()));
    whole("project", record)
}

/// The fields of a project that belong to another type's row: its hour's
/// rate and its budget to money, its client to clients (the owner's rule 3
/// of 15 December 2026: a type off is off in every project).
const OTHER_TYPES: &[(&str, &str)] = &[("rate", "money"), ("budget", "money"), ("client", "clients")];

/// A project's record as an agent may read it: every field, but those whose
/// type's row is off (`OTHER_TYPES`), left out.
fn shown(s: &Session, project: &Project) -> Map<String, Value> {
    let access = sioul_core::agents::Access::of(&s.config);
    let mut record = project_record(project);
    record.retain(|key, _| OTHER_TYPES.iter().copied().all(|(field, id)| field != key.as_str() || access.reach(id).reads()));
    record
}

/// Why a field asked of a project is refused by another type's row (money,
/// clients) not read and written; none when every field given may be written.
fn other_type_refusal(s: &Session, given: &Map<String, Value>) -> Option<String> {
    let access = sioul_core::agents::Access::of(&s.config);
    given.keys().find_map(|key| {
        let (field, id) = OTHER_TYPES.iter().copied().find(|(field, _)| *field == key.as_str())?;
        (!access.reach(id).writes()).then(|| format!("A project's “{field}” belongs to {id}, which Settings ▸ AI agents does not let agents change. Nothing was changed; tell the person what you would change."))
    })
}

/// A project open to agents, by its id or its address.
pub(super) fn find<'a>(s: &Session, loaded: &'a Loaded, wanted: &str) -> Result<&'a Project, String> {
    let wanted = wanted.trim();
    let id = if wanted.starts_with("sioul:project/") { links::id_of(wanted) } else { wanted.to_string() };
    let project = loaded.projects.iter().find(|p| p.id == id).ok_or_else(|| format!("No project “{}”: list_projects gives their ids.", one_line(wanted)))?;
    let consent = access::of(s, loaded);
    if !consent.is_open(&project.id) {
        return Err(access::closed_project(&project.id));
    }
    Ok(project)
}

/// One project, every field of it.
pub fn get_project(s: &Session, args: &Args) -> Result<Answer, String> {
    if s.config.records_root().is_none() {
        return Err(s.tr.text("error-no-store", None));
    }
    let loaded = Loaded::read(&s.config);
    let project = find(s, &loaded, &args.needed("project")?)?;
    let fields = shown(s, project);
    Ok(Answer { text: format!("{} <{}>", one_line(&project.title), links::project_uri(&project.id)), data: json!({ "project": project.id, "title": project.title, "fields": fields }) })
}

/// What `fields` asks of a project, checked before anything is written:
/// its form as it will be (when one of its fields changed), its files, its
/// routes and its models (each given whole).
struct Asked {
    edit: Option<ProjectEdit>,
    files: Option<Vec<String>>,
    routes: Option<Vec<RouteValue>>,
    models: Option<Vec<ModelValue>>,
}

/// The fields changed, checked as the project's page checks them: a title;
/// a kind ("project", or none for a matter of the person's own); a state it knows; what it is for in its
/// words; a rate of none or more; files in the notes folder; each model's
/// list a task list here, its supplies Sioul's; each route making nothing
/// or one of its models.
fn asked(base: &Project, changed: &Map<String, Value>, note_open: &dyn Fn(&str) -> bool, card_open: &dyn Fn(&str) -> bool) -> Result<Asked, String> {
    let form: Map<String, Value> = changed.iter().filter(|(k, _)| !matches!(k.as_str(), "files" | "routes" | "models")).map(|(k, v)| (k.clone(), v.clone())).collect();
    let edit = if form.is_empty() && !base.id.is_empty() {
        None
    } else {
        let mut edit: ProjectEdit = patched("project", &ProjectEdit::of(base), &form)?;
        edit.title = one_line(edit.title.trim());
        if edit.title.is_empty() {
            return Err("A project has a title (“title”).".into());
        }
        if !matches!(edit.kind.trim(), "" | "project") {
            return Err(format!("“kind” is \"project\" for work for a client, or \"\" for a matter of the person's own; not “{}”.", one_line(&edit.kind)));
        }
        if State::parse(&edit.status).is_none() {
            return Err(format!("“status” is open (\"\"), waiting, closed or archived; not “{}”.", one_line(&edit.status)));
        }
        if !edit.area.trim().is_empty() && projects::area_words(Some(edit.area.as_str())).is_empty() {
            return Err(format!("“area” is work, admin or personal, joined by + (admin+personal); not “{}”.", one_line(&edit.area)));
        }
        if !edit.rate.is_finite() || edit.rate < 0.0 {
            return Err("“rate” is an hour's fee, 0 or more (0: the invoices' settings').".into());
        }
        edit.client = one_line(edit.client.trim());
        edit.budget = one_line(edit.budget.trim());
        // Where things stand, said by hand (projects-resume): each on one line, "" taking it out.
        for said in [&mut edit.outcome, &mut edit.waiting_for] {
            if let Some(text) = said.as_mut() {
                *text = one_line(text.trim());
            }
        }
        if form.contains_key("look_again")
            && let Some(day) = edit.look_again.as_deref().map(str::trim).filter(|d| !d.is_empty())
            && day.parse::<jiff::civil::Date>().is_err()
        {
            return Err(format!("“look_again” is a day, as 2026-10-05; not “{}”.", one_line(day)));
        }
        // Its main note: one the agent may read now, never a place of its own (rooted, a drive,
        // a prefix, on every system) nor a way out of the notes folder.
        if form.contains_key("record")
            && let Some(record) = edit.record.as_mut()
        {
            let path = sioul_core::notes::path_of(record.trim()).unwrap_or_else(|| record.trim().to_string());
            if !path.is_empty() && (projects::names_its_own_place(&path) || projects::climbs_out(&path) || !note_open(&path)) {
                return Err(format!("“{}” cannot be its main note: name a note of the notes folder open to agents (search_notes gives their addresses).", one_line(&path)));
            }
            *record = path;
        }
        // Who helps: a card the agent may read; the page's parts, by words Sioul knows.
        if form.contains_key("helper")
            && let Some(helper) = edit.helper.as_mut()
        {
            *helper = helper.trim().to_string();
            if !helper.is_empty() && !card_open(helper) {
                return Err(format!("“{}” cannot be its helper: give a contact's address (sioul:contact/…) open to agents, or \"\" for nobody.", one_line(helper)));
            }
        }
        if form.contains_key("dossier_parts")
            && let Some(parts) = edit.dossier_parts.as_mut()
        {
            if let Some(wrong) = parts.split('+').map(str::trim).find(|w| !w.is_empty() && *w != dossier::HIDE_NUMBERS && !dossier::PARTS.contains(w)) {
                return Err(format!("“dossier_parts” joins {} and {} by +; not “{}”.", dossier::PARTS.join(", "), dossier::HIDE_NUMBERS, one_line(wrong)));
            }
            *parts = dossier::parts_kept(parts);
        }
        // Whether it is open to agents is the person's alone: the file's stays.
        edit.ai = None;
        Some(edit)
    };
    let files: Option<Vec<String>> = changed.get("files").map(|v| super::fields::read::<Vec<String>>("files", v)).transpose()?;
    for file in files.iter().flatten() {
        let path = file.trim().replace('\\', "/");
        if path.is_empty() || path.starts_with('/') || path.contains(':') || path.split('/').any(|part| part == "..") {
            return Err(format!("“files” are paths in the notes folder, relative to its root (Taxes/2026.md, Taxes/); not “{}”.", one_line(file)));
        }
    }
    let models: Option<Vec<ModelValue>> = changed.get("models").map(|v| super::fields::read::<Vec<ModelValue>>("models", v)).transpose()?;
    let lists: Vec<String> = sioul_core::tasks::lists().iter().filter(|c| !c.read_only).map(|c| format!("{}/{}", c.account, c.id)).collect();
    for model in models.iter().flatten() {
        if model.name.trim().is_empty() {
            return Err("Each model of task has a name (what its tasks are: “Send a gift card”).".into());
        }
        if !model.list.trim().is_empty() && !lists.iter().any(|l| l == model.list.trim()) {
            return Err(format!("“{}”: its list is \"\" (the usual one) or a task list here, as account/id; not “{}”.", one_line(&model.name), one_line(&model.list)));
        }
        if model.business_days > 60 || model.estimate > 600 {
            return Err(format!("“{}”: business_days from 0 to 60, estimate from 0 to 600 minutes.", one_line(&model.name)));
        }
        if let Some(bad) = model.supplies.iter().find(|u| !sioul_core::supplies::is_id(&u.id)) {
            return Err(format!("“{}”: “{}” is no supply's id.", one_line(&model.name), one_line(&bad.id)));
        }
    }
    let routes: Option<Vec<RouteValue>> = changed.get("routes").map(|v| super::fields::read::<Vec<RouteValue>>("routes", v)).transpose()?;
    // A route makes one of the models the project keeps (an id it has, or one given with its id).
    let model_ids: Vec<String> = match &models {
        Some(models) => models.iter().map(|m| m.id.trim().to_string()).filter(|id| base.models.iter().any(|m| &m.id == id)).collect(),
        None => base.models.iter().map(|m| m.id.clone()).collect(),
    };
    for route in routes.iter().flatten() {
        let makes = route.makes.trim();
        if !makes.is_empty() && !model_ids.iter().any(|id| id == makes) {
            return Err(format!("A route makes one of the project's models (models' ids: {}), or nothing (\"\"); not “{}”. Add the model first.", model_ids.join(", "), one_line(makes)));
        }
    }
    Ok(Asked { edit, files, routes, models })
}

/// The change written into the projects' file `file`, under its lock, for
/// the project `id` ("" a new one, its id made from its title): its form,
/// then its files, its models and its routes. Its id.
fn written(file: &std::path::Path, id: &str, asked: &Asked) -> Result<String, String> {
    let id = match &asked.edit {
        Some(edit) => projects::save_project(file, id, edit)?,
        None => id.to_string(),
    };
    if let Some(files) = &asked.files {
        projects::set_files(file, &id, files)?;
    }
    if let Some(models) = &asked.models {
        projects::set_models(file, &id, models)?;
    }
    if let Some(routes) = &asked.routes {
        projects::set_routes(file, &id, routes)?;
    }
    // A `changed` given is the last word: the files', models' and routes' writes stamped now.
    if let Some(edit) = asked.edit.as_ref().filter(|e| e.changed.as_deref().is_some_and(|c| !c.trim().is_empty())) {
        if asked.files.is_some() || asked.models.is_some() || asked.routes.is_some() {
            let now = sioul_core::projects::ProjectStore::load(file.parent().unwrap_or(file)).ok().and_then(|store| store.get(&id).cloned());
            if let Some(project) = now {
                projects::save_project(file, &id, &projects::ProjectEdit { changed: edit.changed.clone(), ..projects::ProjectEdit::of(&project) })?;
            }
        }
    }
    Ok(id)
}

/// Whether `uri` names a card an agent may read.
fn card_open(loaded: &Loaded, consent: &sioul_core::consent::Consent, world: &links::World, uri: &str) -> bool {
    sioul_core::contacts::card_named(&loaded.contacts, uri).is_some_and(|card| access::allows(consent, world, &links::contact_uri(&card.uid)))
}

/// The projects' file and the project as it reads now, for the answer.
fn now_read(s: &Session, id: &str) -> Value {
    let loaded = Loaded::read(&s.config);
    loaded.projects.iter().find(|p| p.id == id).map_or(Value::Null, |p| Value::Object(shown(s, p)))
}

/// The fields an agent may give `update_project` by name, each alone, as
/// `fields` would give it (branch projects-resume): "" takes a text out.
const NAMED: &[&str] = &["title", "outcome", "waiting_for", "look_again", "record", "helper", "for_client", "client", "rate", "budget", "area"];

/// The named fields given, as a `fields` patch: `for_client` is the form's
/// `kind`, `area` its words joined by +, `look_again` a day.
fn named(args: &Args) -> Result<Map<String, Value>, String> {
    let mut out = Map::new();
    for &name in NAMED.iter().filter(|name| args.has(name)) {
        let value = match name {
            "look_again" => json!(args.date(name)?.map(|day| day.to_string()).unwrap_or_default()),
            "for_client" => json!(if args.flag(name)? { "project" } else { "" }),
            "rate" => json!(args.decimal(name, 0.0, 100_000.0)?.unwrap_or(0.0)),
            "area" => {
                let asked = args.list(name)?;
                if let Some(wrong) = asked.iter().find(|word| !projects::KINDS.contains(&word.as_str())) {
                    return Err(format!("“area” takes work, admin and personal, any of them; not “{}”.", one_line(wrong)));
                }
                json!(projects::KINDS.iter().filter(|kind| asked.iter().any(|word| word == *kind)).copied().collect::<Vec<_>>().join("+"))
            }
            _ => json!(args.line(name)?.unwrap_or_default()),
        };
        out.insert(if name == "for_client" { "kind".to_string() } else { name.to_string() }, value);
    }
    Ok(out)
}

/// Changes a project's fields, merged over it, as its page does: `fields`
/// as `get_project` gives them, or each field by name (`NAMED`), not both
/// for one field. An archived project is read-only but for its status.
pub fn update_project(s: &Session, args: &Args) -> Result<Answer, String> {
    let root = s.config.records_root().ok_or_else(|| s.tr.text("error-no-store", None))?;
    let mut given = super::fields::given(args)?.unwrap_or_default();
    for (key, value) in named(args)? {
        if given.contains_key(&key) {
            return Err(format!("“{key}” is given twice: in “fields” and by name. Give it once."));
        }
        given.insert(key, value);
    }
    if given.is_empty() {
        return Err(format!("Nothing to change: give “fields”, as get_project gives them, or at least one of {}.", NAMED.join(", ")));
    }
    let loaded = Loaded::read(&s.config);
    let project = find(s, &loaded, &args.needed("project")?)?;
    if let Some(why) = other_type_refusal(s, &given) {
        return Err(why);
    }
    let consent = access::of(s, &loaded);
    let record = project_record(project);
    let changed = super::fields::changed("project", &record, &given)?;
    if changed.is_empty() {
        return Ok(Answer { text: super::settings::told(None), data: json!({ "project": project.id, "changed": false, "fields": shown(s, project) }) });
    }
    if project.state() == State::Archived && changed.keys().any(|key| key != "status") {
        return Err(format!("“{}” is archived, read-only: it is reopened first (its status, or set_project_state), when the person asks.", one_line(&project.title)));
    }
    let world = loaded.world();
    let asked = asked(project, &changed, &|path| consent.allows_note(path), &|uri| card_open(&loaded, &consent, &world, uri))?;
    let file = projects::file_in(&root);
    let before = crate::files::read_to_string(&file).ok();
    written(&file, &project.id, &asked)?;
    let change = FileChange::of(&file, before);
    let title = asked.edit.as_ref().map_or(project.title.clone(), |e| e.title.clone());
    let names: Vec<&str> = changed.keys().map(String::as_str).collect();
    let line = s.say("agent-project-changed", &[("project", one_line(&title)), ("fields", names.join(", "))]);
    let changed = change.before != change.after;
    if changed {
        super::items::say_in_window(line.clone(), vec![change]);
    }
    let text = if changed { format!("{line} Sioul's window says so, with Undo. list_projects with its id gives where it stands now.") } else { super::settings::told(None) };
    Ok(Answer { text, data: json!({ "project": project.id, "changed": changed, "asked": names, "fields": now_read(s, &project.id) }) })
}

/// Adds a project, its fields in `fields`, as the Projects page does; it
/// opens to agents, as a new project does (since 0.5.2).
pub fn add_project(s: &Session, args: &Args) -> Result<Answer, String> {
    let root = s.config.records_root().ok_or_else(|| s.tr.text("error-no-store", None))?;
    let given = super::fields::given(args)?.ok_or("add_project needs “fields”: its title at least.")?;
    if let Some(why) = other_type_refusal(s, &given) {
        return Err(why);
    }
    let blank = Project::default();
    let changed = super::fields::changed("project", &project_record(&blank), &given)?;
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let world = loaded.world();
    let mut asked = asked(&blank, &changed, &|path| consent.allows_note(path), &|uri| card_open(&loaded, &consent, &world, uri))?;
    // Its switch for agents is the person's: a project an agent makes takes the profile's
    // default, written as such (rule 3 and 5 of 15 December 2026: kept on a new profile), never
    // the open one `save_project` gives a new project said nothing of.
    if let Some(edit) = asked.edit.as_mut() {
        edit.ai = Some(sioul_core::agents::opens_unsaid(&s.config.mcp));
    }
    let file = projects::file_in(&root);
    let before = crate::files::read_to_string(&file).ok();
    let id = written(&file, "", &asked)?;
    let title = asked.edit.as_ref().map(|e| e.title.clone()).unwrap_or_default();
    let line = s.say("agent-project-made", &[("project", one_line(&title))]);
    super::items::say_in_window(line.clone(), vec![FileChange::of(&file, before)]);
    Ok(Answer { text: format!("{line} Sioul's window says so, with Undo."), data: json!({ "project": id, "uri": links::project_uri(&id), "changed": true, "fields": now_read(s, &id) }) })
}
