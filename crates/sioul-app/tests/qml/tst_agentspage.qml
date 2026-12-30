// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Settings ▸ AI agents (ParametersPage.qml's section "ai", its rows drawn by
// SettingRow.qml; the core's `settings::agents_rows`), on a stand-in for
// Sioul, in English and French, on a computer's page (900 points) and a
// phone's (412): its parts in the owner's order of 14 December 2026, under
// their headings (what agents are, what they reach by type, the projects,
// people and clients, the protections, what never changes); a row per type
// with Off, Read, and Read and write; each project, person and client a row
// of its own; every row and every choice within the page; a choice saved as
// the core takes it (`mcp.reach.<type>`, `project.<id>.ai`, `person.<id>`),
// and a protection's switch by its key.
// Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 1312
    height: 2600

    Theme {
        id: computerTheme
    }
    Theme {
        id: phoneTheme

        compact: true
        touch: true
    }

    QtObject {
        id: mock

        property string language: "en"
        readonly property bool telephony: false
        readonly property string deviceKind: "computer"
        // What the rows saved: [key, shown, value], as `changeSetting` and `setSetting` were asked.
        property var saved: []
        readonly property var types: ["mail", "tasks", "agenda", "contacts", "people", "projects", "notes", "bookmarks", "sites", "time", "money", "invoices", "clients", "papers", "letters", "contracts", "supplies", "texts", "phone", "rules", "settings", "spam"]
        readonly property var words: ({
            "en": {
                "ui-parameters": "Settings",
                "settings-tab-ai": "AI agents",
                "settings-tab-keys": "Keys",
                "settings-about-ai": "What AI agents may read and change: each type of thing, each project, person and client, and the protections.",
                "group-agents": "AI agents",
                "group-reach": "What agents reach",
                "group-where": "Projects, people and clients",
                "group-protect": "Protections",
                "group-limits": "What never changes",
                "note": "An AI agent you connect with sioul mcp reads and changes what this page opens to it, nothing more.",
                "reach": "Each type of thing",
                "reach-help": "Read: an agent lists, searches and reads them. Read and write: it may also add and change them.",
                "off": "Off",
                "read": "Read",
                "write": "Read and write",
                "kept": "Kept",
                "open": "Open",
                "health": "Open, their health too",
                "outside": "Things in no project",
                "projects": "Each project",
                "people": "Each person of your household",
                "codes": "One-time codes and passwords",
                "numbers": "Account, card and social security numbers, and sign-in links",
                "purge": "Delete mail from the trash for good",
                "calls": "Calls",
                "limits": "Whatever this page says, an agent never sends mail, and never writes, moves nor deletes a meeting with others.",
                "type-mail": "Mail and drafts", "type-tasks": "Tasks, routines and reminders", "type-agenda": "Agenda", "type-contacts": "Contacts", "type-people": "Your household", "type-projects": "Projects", "type-notes": "Notes", "type-bookmarks": "Bookmarks", "type-sites": "Sites", "type-time": "Time spent", "type-money": "Budgets and payments", "type-invoices": "Invoices and books", "type-clients": "Clients", "type-papers": "Papers", "type-letters": "Letters", "type-contracts": "Contracts", "type-supplies": "Supplies", "type-texts": "Texts", "type-phone": "Other apps' messages on the phone", "type-rules": "Rules", "type-settings": "Settings, hours and devices", "type-spam": "Your spam filter"
            },
            "fr": {
                "ui-parameters": "Paramètres",
                "settings-tab-ai": "Agents d’IA",
                "settings-tab-keys": "Touches",
                "settings-about-ai": "Ce que les agents d’IA peuvent lire et changer : chaque type de chose, chaque projet, personne et client, et les protections.",
                "group-agents": "Agents d’IA",
                "group-reach": "Ce que les agents atteignent",
                "group-where": "Projets, personnes et clients",
                "group-protect": "Protections",
                "group-limits": "Ce qui ne change jamais",
                "note": "Un agent d’IA que vous connectez avec sioul mcp lit et change ce que cette page lui ouvre, rien de plus.",
                "reach": "Chaque type de chose",
                "reach-help": "Lecture : un agent les liste, les cherche et les lit. Lecture et écriture : il peut aussi en ajouter et les changer.",
                "off": "Désactivé",
                "read": "Lecture",
                "write": "Lecture et écriture",
                "kept": "Gardé",
                "open": "Ouvert",
                "health": "Ouvert, sa santé aussi",
                "outside": "Ce qui n’est dans aucun projet",
                "projects": "Chaque projet",
                "people": "Chaque personne de votre foyer",
                "codes": "Codes à usage unique et mots de passe",
                "numbers": "Numéros de compte, de carte et de sécurité sociale, et liens de connexion",
                "purge": "Supprimer définitivement un courriel de la corbeille",
                "calls": "Appels",
                "limits": "Quoi que dise cette page, un agent n’envoie jamais de courriel, et n’écrit, ne déplace ni ne supprime jamais une réunion avec d’autres.",
                "type-mail": "Courriels et brouillons", "type-tasks": "Tâches, routines et rappels", "type-agenda": "Agenda", "type-contacts": "Contacts", "type-people": "Votre foyer", "type-projects": "Projets", "type-notes": "Notes", "type-bookmarks": "Signets", "type-sites": "Sites", "type-time": "Temps passé", "type-money": "Budgets et paiements", "type-invoices": "Factures et livres", "type-clients": "Clients", "type-papers": "Papiers", "type-letters": "Courriers", "type-contracts": "Contrats", "type-supplies": "Fournitures", "type-texts": "SMS", "type-phone": "Les messages des autres applications du téléphone", "type-rules": "Règles", "type-settings": "Paramètres, heures et appareils", "type-spam": "Votre filtre à indésirables"
            }
        })

        function text(key) {
            return mock.words[mock.language][key] || key
        }
        function textWith(key, name, value) {
            return mock.text(key)
        }
        function textArgs(key, args) {
            return mock.text(key)
        }
        function choice(value, key) {
            return { value: value, label: mock.text(key) }
        }
        // The section's rows as the core makes them (`settings::agents_rows`), in their order.
        function settings(view) {
            const w = key => mock.text(key)
            const row = (key, group, kind, label, help, value) => ({ key: key, section: "ai", group: w(group), kind: kind, label: label, help: help, value: value })
            const reach = row("mcp.reach", "group-reach", "radios", w("reach"), w("reach-help"), mock.types.map(t => t + ":" + (t === "texts" ? "off" : t === "phone" ? "read" : "write")))
            reach.rows = mock.types.map(t => ({ value: t, label: w("type-" + t) }))
            reach.choices = [mock.choice("off", "off"), mock.choice("read", "read"), mock.choice("write", "write")]
            const projects = row("project", "group-where", "radios", w("projects"), "", ["taxes.ai:open", "flat.ai:closed"])
            projects.rows = [{ value: "taxes.ai", label: "Taxes" }, { value: "flat.ai", label: "The flat, its lease and the long repairs of its roof" }]
            projects.choices = [mock.choice("closed", "kept"), mock.choice("open", "open")]
            const people = row("person", "group-where", "radios", w("people"), "", ["p1:closed"])
            people.rows = [{ value: "p1", label: "Léa" }]
            people.choices = [mock.choice("closed", "kept"), mock.choice("open", "open"), mock.choice("health", "health")]
            return JSON.stringify([
                row("note.0", "group-agents", "note", w("note"), "", ""),
                reach,
                row("mcp.outside_projects", "group-where", "bool", w("outside"), "", true),
                projects,
                people,
                row("mcp.show_codes", "group-protect", "bool", w("codes"), "", false),
                row("mcp.show_numbers", "group-protect", "bool", w("numbers"), "", false),
                row("mcp.purge_trash", "group-protect", "bool", w("purge"), "", false),
                row("mcp.calls", "group-protect", "bool", w("calls"), "", false),
                row("note.1", "group-limits", "note", w("limits"), "", "")
            ])
        }
        function setSetting(key, value) {
            mock.saved = mock.saved.concat([[key, null, JSON.parse(value)]])
            return ""
        }
        function changeSetting(key, shown, value) {
            mock.saved = mock.saved.concat([[key, JSON.parse(shown), JSON.parse(value)]])
            return ""
        }
        function devices() {
            return JSON.stringify({ on: false, why: "", stays: "", rows: [] })
        }
    }

    // A computer's page, 900 points, the places beside it left out.
    Item {
        id: computer

        width: 900
        height: root.height

        ParametersPage {
            id: wide

            anchors.fill: parent
            sioul: mock
            theme: computerTheme
        }
    }

    // A phone held upright, beside it.
    Item {
        id: phone

        x: computer.width
        width: 412
        height: root.height

        ParametersPage {
            id: narrow

            anchors.fill: parent
            sioul: mock
            theme: phoneTheme
        }
    }

    TestCase {
        name: "AgentsPage"
        when: windowShown

        function walk(item, test, found) {
            if (!item)
                return found
            if (test(item))
                found.push(item)
            const children = item.children || []
            for (let i = 0; i < children.length; ++i)
                walk(children[i], test, found)
            if (item.contentItem && item.contentItem !== item && children.indexOf(item.contentItem) < 0)
                walk(item.contentItem, test, found)
            return found
        }
        function one(item, name) {
            const found = walk(item, i => i.objectName === name && i.visible, [])
            verify(found.length === 1, name + ": " + found.length + " found")
            return found[0]
        }
        // A row's choice, by what a screen reader says of it: "<row>, <choice>".
        function radio(page, name) {
            const found = walk(page, i => i.visible && i.checked !== undefined && i.Accessible.name === name, [])
            verify(found.length === 1, name + ": " + found.length + " found")
            return found[0]
        }
        // What of the section's column (PageColumn.qml) shows past the right edge of its page.
        function past(page, holder) {
            const column = walk(page, i => i.room !== undefined && i.wide !== undefined, [])[0]
            verify(column !== undefined, "the section's column")
            return walk(column, i => i.visible && i.width > 0 && i.height > 0 && (i.text !== undefined || i.checked !== undefined), []).filter(i => i.mapToItem(holder, i.width, 0).x > holder.width + 0.5).map(i => (i.text || i.objectName) + " ends at " + Math.round(i.mapToItem(holder, i.width, 0).x))
        }

        // Waits until the page's rows stand in their order and the buttons named stop moving
        // (two reads 100 ms apart alike), for a click to land on them.
        function settled(page, holder, names) {
            const order = ["mcp.reach", "mcp.outside_projects", "project", "person", "mcp.show_codes"]
            const at = key => one(page, "setting:" + key).mapToItem(holder, 0, 0).y
            const where = () => names.map(n => { const p = radio(page, n).mapToItem(holder, 0, 0); return p.x + "," + p.y }).join(" ")
            let before = ""
            for (let t = 0; t < 50; ++t) {
                const inOrder = order.every((key, i) => i === 0 || at(order[i - 1]) < at(key))
                const now = where()
                if (inOrder && now === before)
                    return
                before = now
                wait(100)
            }
            verify(false, "the rows never settled: " + where())
        }

        function init() {
            mock.saved = []
            wide.reload()
            narrow.reload()
            wide.open("ai")
            narrow.open("ai")
            wait(50)
        }

        function test_the_page_in_its_order_data() {
            return [
                { tag: "computer en", page: "wide", language: "en" },
                { tag: "computer fr", page: "wide", language: "fr" },
                { tag: "phone en", page: "narrow", language: "en" },
                { tag: "phone fr", page: "narrow", language: "fr" }
            ]
        }

        // Its parts under their headings, in the owner's order; each row in its part; a row per
        // type with its three choices, the person's choice ticked; nothing past the page's edge.
        function test_the_page_in_its_order(data) {
            mock.language = data.language
            const page = data.page === "wide" ? wide : narrow
            const holder = data.page === "wide" ? computer : phone
            page.reload()
            tryVerify(() => walk(page, i => i.objectName === "setting:mcp.reach" && i.visible, []).length === 1, 3000, "the grid of types")
            // Its rows read again in the language now (ListPlace.qml settles them).
            const headings = () => walk(page, i => i.visible && i.Accessible.role === Accessible.Heading, []).map(h => h.text).join(" | ")
            const expected = ["group-agents", "group-reach", "group-where", "group-protect", "group-limits"].map(k => mock.text(k)).join(" | ")
            tryVerify(() => headings() === expected, 3000, "its parts, in order: " + headings())
            const at = key => one(page, "setting:" + key).mapToItem(holder, 0, 0).y
            const order = ["mcp.reach", "mcp.outside_projects", "project", "person", "mcp.show_codes", "mcp.show_numbers", "mcp.purge_trash", "mcp.calls"]
            // The rows are laid out in the frames after the language changed: waited for, as the headings are.
            for (let i = 1; i < order.length; ++i) {
                for (let t = 0; t < 30 && !(at(order[i - 1]) < at(order[i])); ++t)
                    wait(100)
                verify(at(order[i - 1]) < at(order[i]), order[i - 1] + " (" + at(order[i - 1]) + ") before " + order[i] + " (" + at(order[i]) + ")")
            }
            for (const t of mock.types)
                for (const c of ["off", "read", "write"])
                    radio(page, mock.text("type-" + t) + ", " + mock.text(c))
            verify(radio(page, mock.text("type-mail") + ", " + mock.text("write")).checked, "as set: read and written")
            verify(radio(page, mock.text("type-texts") + ", " + mock.text("off")).checked, "as set: off")
            verify(!radio(page, mock.text("type-texts") + ", " + mock.text("read")).checked)
            verify(radio(page, "Taxes, " + mock.text("open")).checked && radio(page, "Léa, " + mock.text("kept")).checked)
            // What shows past the right edge is read when the rows are laid out, as above.
            let beyond = past(page, holder)
            for (let t = 0; t < 30 && beyond.length > 0; ++t) {
                wait(100)
                beyond = past(page, holder)
            }
            compare(beyond.join("; "), "", "nothing past " + holder.width + " points")
        }

        // Run last (Qt runs them by name): its clicks leave radio buttons ticked by hand.
        // Each choice saved as the core takes it: a type's row by `mcp.reach.<type>`, a project's
        // by `project.<id>.ai`, a person's by `person.<id>`, each over the grid it showed; a
        // protection's switch by its key.
        function test_where_each_choice_is_saved() {
            mock.language = "en"
            for (const page of [wide, narrow]) {
                mock.saved = []
                // Its rows read again in English, after the tests in French.
                page.reload()
                tryVerify(() => walk(page, i => i.visible && i.checked !== undefined && i.Accessible.name === "Mail and drafts, Read", []).length === 1, 3000, "the grid of types, in English")
                // The rows are laid out in the frames after the reload: a click on a button not yet
                // where it stays lands elsewhere and saves nothing (CI run 49359678508: the three
                // radios' clicks were lost, the switch's, clicked last, was saved).
                settled(page, page === wide ? computer : phone, ["Mail and drafts, Read", "The flat, its lease and the long repairs of its roof, Open", "Léa, Open, their health too"])
                mouseClick(radio(page, "Mail and drafts, Read"))
                mouseClick(radio(page, "The flat, its lease and the long repairs of its roof, Open"))
                mouseClick(radio(page, "Léa, Open, their health too"))
                const switchOf = key => walk(one(page, "setting:" + key), i => i.visible && i.checked !== undefined && i.toggle !== undefined, [])[0]
                mouseClick(switchOf("mcp.show_codes"))
                compare(mock.saved.map(s => s[0] + "=" + JSON.stringify(s[2])).join(" "), "mcp.reach.mail=\"read\" project.flat.ai=\"open\" person.p1=\"health\" mcp.show_codes=true")
                verify(mock.saved[0][1].indexOf("mail:write") >= 0, "over the grid it showed")
                // A choice already ticked saves nothing.
                mock.saved = []
                mouseClick(radio(page, "Taxes, Open"))
                compare(mock.saved.length, 0)
            }
        }
    }
}
