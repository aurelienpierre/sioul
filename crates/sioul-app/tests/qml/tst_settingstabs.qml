// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Settings' sections (ParametersPage.qml), on a stand-in for Sioul, in
// English and French. On a computer's width, the sections are tabs across the
// page (Tabs.qml): every one shows, on one row, within the page, none over
// another, each with its words whole; the section's rows sit in a centred
// column of legible width, under their headings in frames (Section.qml), and
// Devices takes the whole width. On a phone's width (412 points), the page
// opens on the list of its sections, each with its name and a line saying
// what it holds; a tap opens one, Back returns to the list, and a link to a
// setting opens its section. The phone's page is told it runs on Android: its
// list holds the same sections, what the tab "This phone" held being this
// phone's card in Devices, where its older keys lead.
// Run by tools/qml-test.sh. To see the pages, set `pictures` below to a
// folder (a change of your own, not to commit).

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    // Where the pictures go; none when empty.
    readonly property string pictures: ""

    width: 1756
    height: 915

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
        // The optional features (`sioul.features`): "" reads as every one on.
        property string features: ""
        // A phone (the page told it runs on Android, below).
        readonly property bool telephony: true
        readonly property string deviceKind: "phone"
        readonly property var words: ({
            "en": {
                "ui-parameters": "Settings",
                "settings-tab-look": "Display",
                "settings-tab-hours": "Hours",
                "settings-tab-attention": "What reaches you",
                "settings-tab-words": "Words",
                "settings-tab-reminders": "Reminders",
                "settings-tab-pauses": "Pauses",
                "settings-tab-files": "Sharing",
                "settings-tab-store": "Sealing",
                "settings-tab-calls": "Calls",
                "settings-tab-devices": "Devices",
                "settings-tab-invoices": "Invoices",
                "settings-tab-extensions": "Extensions",
                "settings-tab-ai": "AI agents",
                "settings-tab-keys": "Keys",
                "settings-tab-issues": "Problems",
                "settings-tab-features": "Features",
                "settings-about-look": "Language, colours, the places' names, passwords as you type, how long text reads.",
                "settings-about-hours": "Time zone, working hours, hours for your admin, meals and the night, time off.",
                "settings-about-attention": "Who reaches you, and when; Sioul's own notices; do not disturb on every device.",
                "settings-about-words": "The words Sioul looks for in mail, papers, calls and tasks, in your languages.",
                "settings-about-reminders": "Reminders of dates asked, with Sioul's window closed too.",
                "settings-about-pauses": "Free time and the pause: when work ends, what helps you, the pause's screen.",
                "settings-about-files": "Your devices in step, through a folder or a server, sealed; what each part carries.",
                "settings-about-store": "What Sioul keeps on this device: sealed or in clear, how it opens, its ways back, a copy in clear.",
                "settings-about-calls": "Calls: numbers not in your contacts, hidden numbers, who to block, the call screening of each phone.",
                "settings-about-devices": "Your devices: what each is, what it is for, what comes forward on each; each phone's calls, and what Android must allow on this one.",
                "settings-about-invoices": "Who issues your invoices, their numbers, VAT, bank and legal lines.",
                "settings-about-extensions": "Programs apart from Sioul that bring an agenda from a service it does not speak, such as a school's timetable.",
                "settings-about-ai": "What AI agents may use: what is in no project, texts, the spam filter.",
                "settings-about-keys": "The key of each of the window's commands: change it, take it away, or give it back as it was.",
                "settings-about-issues": "What does not work and needs fixing, on this device and on your others.",
                "settings-about-features": "The parts of Sioul you use: each one shown, or hidden and quiet with its data kept."
            },
            "fr": {
                "ui-parameters": "Paramètres",
                "settings-tab-look": "Affichage",
                "settings-tab-hours": "Heures",
                "settings-tab-attention": "Ce qui vous joint",
                "settings-tab-words": "Mots",
                "settings-tab-reminders": "Rappels",
                "settings-tab-pauses": "Pauses",
                "settings-tab-files": "Partage",
                "settings-tab-store": "Scellement",
                "settings-tab-calls": "Appels",
                "settings-tab-devices": "Appareils",
                "settings-tab-invoices": "Factures",
                "settings-tab-extensions": "Extensions",
                "settings-tab-ai": "Agents d’IA",
                "settings-tab-keys": "Touches",
                "settings-tab-issues": "Problèmes",
                "settings-tab-features": "Fonctionnalités",
                "settings-about-look": "Langue, couleurs, nom des lieux, mots de passe pendant la saisie, lecture des longs textes.",
                "settings-about-hours": "Fuseau horaire, heures de travail, heures pour vos démarches, repas et nuit, congés.",
                "settings-about-attention": "Qui vous joint, et quand ; les avis de Sioul ; « Ne pas déranger » sur tous vos appareils.",
                "settings-about-words": "Les mots que Sioul cherche dans les courriels, les papiers, les appels et les tâches, dans vos langues.",
                "settings-about-reminders": "Rappels des dates demandées, fenêtre de Sioul fermée aussi.",
                "settings-about-pauses": "Temps libre et pause : quand le travail finit, ce qui vous aide, l’écran de la pause.",
                "settings-about-files": "Vos appareils au même point, par un dossier ou un serveur, scellés ; ce que porte chaque partie.",
                "settings-about-store": "Ce que Sioul garde sur cet appareil : scellé ou en clair, comment il s’ouvre, ses moyens de retour, une copie en clair.",
                "settings-about-calls": "Appels : numéros inconnus de vos contacts, numéros masqués, qui bloquer, le filtrage des appels de chaque téléphone.",
                "settings-about-devices": "Vos appareils : ce qu’est chacun, à quoi il sert, ce qui passe devant sur chacun ; les appels de chaque téléphone, et ce qu’Android doit permettre sur celui-ci.",
                "settings-about-invoices": "Qui émet vos factures, leurs numéros, la TVA, la banque et les mentions légales.",
                "settings-about-extensions": "Des programmes à part de Sioul qui apportent un agenda d’un service qu’il ne parle pas lui-même, comme l’emploi du temps d’une école.",
                "settings-about-ai": "Ce que les agents d’IA peuvent utiliser : ce qui n’est dans aucun projet, les SMS, le filtre à indésirables.",
                "settings-about-keys": "La touche de chaque commande de la fenêtre : la changer, l’enlever, ou la rendre comme elle était.",
                "settings-about-issues": "Ce qui ne marche pas et demande d’être réparé, sur cet appareil et sur vos autres.",
                "settings-about-features": "Les parties de Sioul que vous utilisez : chacune affichée, ou cachée et silencieuse, ses données gardées."
            }
        })

        function text(key) {
            return mock.words[mock.language][key] || key
        }
        // Three rows of Display under two headings (how text reads its own, 24 November 2026),
        // what this device is in no tab (its card in Devices reads it), one row of Hours.
        function settings(view) {
            return JSON.stringify([
                { key: "places_named", section: "look", group: "Language and appearance", kind: "bool", label: "Show the places' names beside their icons", help: "", value: false },
                { key: "passwords_shown", section: "look", group: "Language and appearance", kind: "bool", label: "Show passwords as you type", help: "", value: false },
                { key: "reading.size", section: "look", group: "How text reads", kind: "bool", label: "Size", help: "", value: false },
                { key: "device_kind", section: "device", group: "", kind: "bool", label: "What this device is", help: "", value: false },
                { key: "time_off", section: "hours", group: "Working hours and quiet time", kind: "bool", label: "Time off", help: "", value: false }
            ])
        }
        function setSetting(key, value) {
            return ""
        }
        function changeSetting(key, shown, value) {
            return ""
        }
        function devices() {
            return JSON.stringify({ on: false, why: "", stays: "", rows: [] })
        }
        // What the sections a link opens read, stood in for: nothing to show.
        function textWith(key, name, value) {
            return mock.text(key)
        }
        function textArgs(key, args) {
            return mock.text(key)
        }
        function reachesView() {
            return ""
        }
        function dndSetup() {
            return ""
        }
        function appNotesSetup() {
            return ""
        }
        function callsSetup() {
            return ""
        }
        function phoneMessages() {
            return ""
        }
        function texts() {
            return ""
        }
    }

    // A computer's window, the places beside the page left out (1400 less 56).
    Item {
        id: computer

        width: 1344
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
            android: true
        }
    }

    TestCase {
        name: "SettingsTabs"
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
        function named(item, name) {
            return walk(item, i => i.objectName === name, [])
        }
        function one(item, name) {
            const found = named(item, name)
            verify(found.length === 1, name + ": " + found.length + " found")
            return found[0]
        }
        function columnOf(page) {
            return walk(page, i => i.room !== undefined && i.wide !== undefined, [])[0]
        }
        function save(item, name) {
            if (root.pictures === "")
                return
            wait(100)
            grabImage(item).save(root.pictures + "/" + name + ".png")
        }

        function init() {
            wide.reload()
            narrow.reload()
            wide.section = "look"
            narrow.back()
            wait(50)
        }

        function test_tabs_span_a_computer_s_page_data() {
            return [{ tag: "en", language: "en" }, { tag: "fr", language: "fr" }]
        }

        function test_tabs_span_a_computer_s_page(data) {
            mock.language = data.language
            wait(100)
            const row = one(wide, "settingsTabs")
            verify(row.visible, "the tabs show")
            // The row spans the page, less its margins.
            const rowAt = row.mapToItem(computer, 0, 0)
            fuzzyCompare(rowAt.x, computerTheme.gap, 0.5, "from the page's left margin")
            fuzzyCompare(row.width, computer.width - 2 * computerTheme.gap, 0.5, "to its right margin")
            const tabs = wide.sections.map(s => one(wide, "settingsTabs:" + s))
            verify(wide.sections.indexOf("devices") >= 0, "Devices among them")
            const boxes = tabs.map(t => {
                const at = t.mapToItem(computer, 0, 0)
                return { text: t.text, x: at.x, y: at.y, w: t.width, h: t.height, words: t.contentItem.implicitWidth }
            })
            for (const b of boxes) {
                verify(b.x >= rowAt.x - 0.5 && b.x + b.w <= rowAt.x + row.width + 0.5, b.text + ": within the row")
                verify(b.w >= b.words, b.text + ": its words whole")
                verify(Math.abs(b.y - boxes[0].y) < 0.5, b.text + ": on the one row")
            }
            for (let i = 1; i < boxes.length; ++i)
                verify(boxes[i - 1].x + boxes[i - 1].w <= boxes[i].x + 0.5, boxes[i - 1].text + " before " + boxes[i].text)
            // Every name fits: the row does not scroll, and the tabs fill it.
            verify(!row.scrolls, "no sideways scrolling at 1344 points")
            fuzzyCompare(boxes[boxes.length - 1].x + boxes[boxes.length - 1].w - boxes[0].x, row.width, 1, "the tabs fill the row")
            save(computer, "settings-computer-" + data.language)
            // Display's rows: in a column of legible width, centred, under their two headings.
            const column = columnOf(wide)
            compare(column.width, computerTheme.readable, "a legible width")
            fuzzyCompare(column.x, (column.room - column.width) / 2, 1, "centred")
            const headings = walk(column, i => i.visible && i.Accessible.role === Accessible.Heading, [])
            compare(headings.map(h => h.text).join(" | "), "Language and appearance | How text reads", "a frame per heading")
            compare(walk(column, i => i.visible && i.objectName === "setting:device_kind", []).length, 0, "what this device is: its card in Devices, never Display")
            // Devices pressed: shown, the whole width.
            tabs[wide.sections.indexOf("devices")].clicked()
            compare(wide.section, "devices")
            wait(50)
            compare(columnOf(wide).width, columnOf(wide).room, "Devices: the whole width")
        }

        function test_a_phone_lists_the_sections_data() {
            return [{ tag: "en", language: "en" }, { tag: "fr", language: "fr" }]
        }

        function test_a_phone_lists_the_sections(data) {
            mock.language = data.language
            wait(100)
            verify(!one(narrow, "settingsTabs").visible, "no tabs on a phone")
            verify(narrow.listed, "the list first")
            // No title on the page: the window's bar says "Settings", or the section open.
            verify(!one(narrow, "settingsTitle").visible, "no title under the bar")
            compare(narrow.barTitle, "", "the bar says the page's name")
            compare(narrow.canGoBack, false, "nothing to go back to")
            const entries = narrow.sections.map(s => one(narrow, "settingsSection:" + s))
            for (const entry of entries) {
                const at = entry.mapToItem(phone, 0, 0)
                const section = entry.objectName.slice("settingsSection:".length)
                verify(entry.visible, entry.text + ": shows")
                verify(at.x >= 0 && at.x + entry.width <= phone.width + 0.5, entry.text + ": within the page")
                verify(entry.height >= 44, entry.text + ": a finger's height (" + entry.height + ")")
                // Its line, in words (the stand-in gives a key back when it has no words for it).
                compare(entry.Accessible.description, mock.text("settings-about-" + section), entry.text + ": says what it holds")
                verify(entry.Accessible.description !== "" && entry.Accessible.description.indexOf("settings-about-") < 0, entry.text + ": in words")
                // Its words ask no more than the row's width: they wrap (be09e855).
                verify(entry.contentItem.implicitWidth <= entry.availableWidth + 0.5, entry.text + ": its words within the row (" + Math.round(entry.contentItem.implicitWidth) + " for " + Math.round(entry.availableWidth) + ")")
            }
            compare(entries[0].text, mock.text("settings-tab-look"))
            // The sharing's section, named by what it holds alone (its id kept: "files").
            compare(one(narrow, "settingsSection:files").text, data.language === "en" ? "Sharing" : "Partage")
            save(phone, "settings-phone-list-" + data.language)
            // Hours tapped: its rows, Back to the list.
            entries[narrow.sections.indexOf("hours")].clicked()
            compare(narrow.section, "hours")
            verify(!narrow.listed, "the section shows")
            verify(narrow.canGoBack, "Back returns to the list")
            compare(narrow.barTitle, mock.text("settings-tab-hours"), "the bar says the section")
            // Its rows given once the change has settled (ListPlace.qml).
            tryVerify(() => named(narrow, "setting:time_off").length === 1, 2000, "its row")
            save(phone, "settings-phone-hours-" + data.language)
            narrow.back()
            verify(narrow.listed, "the list again")
            // Display tapped while it is the section already shown: it opens all the same.
            narrow.section = "look"
            narrow.back()
            one(narrow, "settingsSection:look").clicked()
            verify(!narrow.listed, "Display opens")
            narrow.back()
        }

        function test_a_link_opens_its_section_on_a_phone_data() {
            return [
                { tag: "a setting's row", key: "time_off", section: "hours" },
                { tag: "a section", key: "invoices", section: "invoices" },
                { tag: "a section of no rows", key: "ai", section: "ai" },
                { tag: "the sharing, by its id", key: "files", section: "files" },
                { tag: "what Sioul keeps here, its own tab", key: "store", section: "store" },
                { tag: "an older key, devices.store: its own tab now", key: "devices.store", section: "store" },
                { tag: "a list of words", key: "words.voicemail.operators", section: "words" },
                { tag: "an older key, calls (a phone: its card in Devices)", key: "calls", section: "devices" },
                { tag: "an older key, apps (Android: its card in Devices)", key: "apps", section: "devices" },
                { tag: "This phone's own key: its card in Devices", key: "phone", section: "devices" },
                { tag: "an older key, dnd", key: "dnd", section: "attention" },
                { tag: "What reaches you's view", key: "attention.dnd", section: "attention" }
            ]
        }

        // From elsewhere (a notice, the Porch, another page): the section open, and Back where the
        // link was, as from any page; the list again at the next visit.
        function test_a_link_opens_its_section_on_a_phone(data) {
            mock.language = "en"
            verify(narrow.listed, "the list first")
            narrow.showSetting(data.key)
            compare(narrow.section, data.section)
            verify(!narrow.listed, "its section open")
            verify(!narrow.canGoBack, "Back leaves Settings, as from any page")
            narrow.visible = false
            narrow.visible = true
            verify(narrow.listed, "the list at the next visit")
        }

        // The doors to What reaches you's line Your people (a person's page, the notice said once) and to
        // Who is in which circle, through the page's own door (review M3): Your rules, never What comes
        // when; a time still opens What comes when. On a computer and on a phone.
        function test_the_doors_to_your_people() {
            mock.language = "en"
            for (const page of [wide, narrow]) {
                for (const [key, view] of [["attention.people", "rules"], ["attention.pause", "table"], ["attention.circles", "rules"], ["attention.pause", "table"], ["attention.people", "rules"]]) {
                    page.showSetting(key)
                    compare(page.section, "attention", key)
                    tryVerify(() => named(page, "reachesTab").length === 1, 3000, key + ": What reaches you")
                    tryCompare(named(page, "reachesTab")[0], "view", view, 3000, key)
                }
            }
        }

        // The rules have their own page since 5 December 2026 (RulesPage.qml): Settings has no tab for
        // them, nor a link that only says where they went (the interface's rule 1), on a computer and
        // on a phone; SettingDoor.qml sends their key to the page (tst_settingdoor.qml).
        function test_the_rules_have_no_tab_in_settings() {
            mock.language = "en"
            for (const page of [wide, narrow]) {
                verify(page.sections.indexOf("rules") < 0, "no tab Rules")
                compare(named(page, "settingsTabs:rules").length, 0)
                compare(named(page, "settingsSection:rules").length, 0)
                compare(named(page, "rulesTab").length, 0, "no table in Settings")
            }
        }

        // Optional features (docs/features.md): Settings has a tab Features, last; a tab of a
        // feature that is off (Invoices') leaves, on a computer and on a phone; a reading that does
        // not parse hides nothing.
        function test_a_feature_off_takes_its_tab_away() {
            mock.language = "en"
            for (const page of [wide, narrow])
                compare(page.sections[page.sections.length - 1], "features", "Features, last")
            mock.features = JSON.stringify({ hidden: { places: [], kinds: ["invoice"], views: [], sections: ["invoices"], parts: ["invoices"] } })
            for (const page of [wide, narrow]) {
                verify(page.sections.indexOf("invoices") < 0, "Invoices' tab left out")
                verify(page.sections.indexOf("ai") >= 0 && page.sections.indexOf("features") >= 0, "the rest stays")
            }
            mock.features = "{not json"
            verify(wide.sections.indexOf("invoices") >= 0, "fails open")
            mock.features = ""
        }

        // Opened from the list: Back returns to it; a section left open, the list at the next visit.
        function test_back_and_the_next_visit_on_a_phone() {
            mock.language = "en"
            one(narrow, "settingsSection:hours").clicked()
            verify(narrow.canGoBack, "Back to the list")
            narrow.visible = false
            narrow.visible = true
            verify(narrow.listed, "the list again")
            // On a phone, nothing of a section is made behind the list.
            compare(narrow.shown.length, 0, "no rows behind the list")
            compare(one(narrow, "settingsTabs").model.length, 0, "no tabs made on a phone")
        }
    

        // The tabs made of Settings' rows (Words, What reaches you, Devices) show what Settings
        // asked and has not read back yet, as Settings' own rows do (implementer 10: no flick).
        function test_the_tabs_show_what_settings_asked() {
            mock.language = "en"
            for (const [key, type] of [["words.voicemail.operators", WordsTab], ["attention.dnd", ReachesTab], ["phone", DevicesTab]]) {
                wide.showSetting(key)
                const tab = walk(wide, i => i instanceof type, [])[0]
                verify(tab !== undefined, key + ": its tab made")
                wide.save("reading.size", true)
                verify(tab.pending !== null && tab.pending["reading.size"] === true, key + ": given what was asked")
                wide.pendingSettings.forget("reading.size")
                verify(tab.pending["reading.size"] === undefined, key + ": and what was let go")
            }
        }

        // Settings is never let go (PageKeeper.qml) while a change asked here is on its way to the
        // files: its refusal is said by this page. Written, it may go, read back or not.
        function test_a_setting_on_its_way_keeps_settings() {
            verify(!wide.keepMade(), "nothing asked")
            wide.pendingSettings.asked("reading.size", 18)
            verify(wide.keepMade(), "on its way to the files")
            wide.pendingSettings.heard("reading.size", "")
            verify(!wide.keepMade(), "written: nothing keeps the page")
            wide.pendingSettings.forget("reading.size")
        }
    }
}
