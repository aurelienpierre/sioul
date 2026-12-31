// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A phone's width, 412 points, with the words Sioul really shows (the two catalogues, read as
// tst_formwidths.qml reads them): the shared parts that the real profile's review of
// 24 December 2026 found cut at the screen's edge, each laid in a page's column (392 points
// inside a phone's margins) and read for anything that ends past it. Fiction only. Run by
// tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 900

    // The two fonts Sioul carries for the whole window (Settings ▸ Display ▸ « Police », 15cc),
    // from the window's folder, as lib.rs `add_face` adds them from its resources.
    FontLoader {
        source: "../../fonts/AtkinsonHyperlegibleNext-Regular.ttf"
    }
    FontLoader {
        source: "../../fonts/AtkinsonHyperlegibleNext-Bold.ttf"
    }
    FontLoader {
        source: "../../fonts/OpenDyslexic-Regular.otf"
    }
    FontLoader {
        source: "../../fonts/OpenDyslexic-Bold.otf"
    }

    Theme {
        id: phoneTheme

        compact: true
        touch: true
    }

    // A catalog's simple messages: `key = value`, a value on the next indented lines joined.
    function catalog(lang) {
        const file = new XMLHttpRequest()
        file.open("GET", Qt.resolvedUrl("../../../sioul-core/locales/" + lang + "/sioul.ftl"), false)
        file.send()
        const words = {}
        let key = ""
        for (const line of file.responseText.split("\n")) {
            const said = /^([a-z0-9][a-z0-9-]*) = ?(.*)$/.exec(line)
            if (said) {
                key = said[1]
                words[key] = said[2]
            } else if (key !== "" && /^\s+[^.\s*[]/.test(line) && words[key] === "") {
                words[key] = line.trim()
            } else if (!/^\s/.test(line)) {
                key = ""
            }
        }
        return words
    }

    readonly property var french: catalog("fr")
    readonly property var english: catalog("en")

    QtObject {
        id: mock

        property var words: root.french
        property string status: ""
        // Keys whose words are made longer than a phone's line (`test_long_words_…`): another
        // language's words, or a larger font's, standing in (review 45, R45-5).
        property var longer: []

        function text(key) {
            const said = mock.words[key]
            if (said === undefined)
                return key
            if (mock.longer.indexOf(key) < 0)
                return said
            let long = said
            while (long.length < 90)
                long += " " + said
            return long
        }
        function textWith(key, name, value) {
            return mock.text(key).replace(new RegExp("\\{ *\\$" + name + " *\\}", "g"), value)
        }
        function textCounted(key, n) { return mock.text(key) }
        function textArgs(key, args) { return mock.text(key) }
        // A device's details open (Settings ▸ Devices), every other fold as it is.
        function viewFlag(name) { return name.startsWith("devices-details.") }
        function setViewFlag(name, on) {}
        function copyText(text) { return true }
        function setInvoiceSetting(key, value) { return "" }
        // The settings page's rows (`settings("parameters")`), as the core gives them: the AI
        // agents' grid of types, Invoices' block, Hours' week (review 40 R40-4).
        property string features: ""
        function settings(view) {
            return JSON.stringify([
                { section: "ai", group: mock.text("settings-tab-ai"), key: "mcp.reach", kind: "radios", label: mock.text("set-ai-reach"), help: mock.text("set-ai-reach-help"),
                  value: ["mail:write", "texts:off", "phone:read"], rows: ["phone", "settings", "spam", "tasks", "mail"].map(t => ({ value: t, label: mock.text("set-ai-type-" + t) })),
                  choices: ["off", "read", "write"].map(c => ({ value: c, label: mock.text("set-ai-reach-" + c) })) },
                // A project's name longer than a phone's line, as a person's own projects may be (the real profile's review).
                { section: "ai", group: mock.text("set-ai-where-group"), key: "project", kind: "radios", label: mock.text("set-ai-projects"), help: "",
                  value: ["p1:read"], rows: [{ value: "p1", label: "Restauration complète de la reliure ancienne de la bibliothèque municipale" }, { value: "p2", label: "Impôts" }],
                  choices: ["off", "read", "write"].map(c => ({ value: c, label: mock.text("set-ai-reach-" + c) })) },
                { section: "ai", group: mock.text("set-ai-where-group"), key: "mcp.outside_projects", kind: "bool", label: mock.text("set-mcp-outside-projects"), help: mock.text("set-mcp-outside-projects-help"), value: true },
                { section: "invoices", group: mock.text("settings-tab-invoices"), key: "invoice", kind: "invoicing", label: mock.text("set-invoicing"), help: mock.text("set-invoicing-help"), value: "" },
                { section: "hours", group: mock.text("settings-tab-hours"), key: "hours.work", kind: "windows", label: mock.text("set-hours-work"), help: "",
                  value: [{ day: "monday", start: "09:00", end: "12:30", minutes: 0 }, { day: "monday", start: "14:00", end: "17:30", minutes: 0 }] }
            ])
        }
        function setSetting(key, value) { return "" }
        function changeSetting(key, shown, value) { return "" }
        // Settings ▸ Sharing as the core gives it (`share::status_json`), sharing on, its longest lines.
        property bool sharing: true
        function shareStatus(folder) {
            return JSON.stringify({
                on: mock.sharing, folder: "/home/personne/Nextcloud/Dossier de partage de Sioul pour la maison", sealed: true,
                lines: ["Dernier envoi de cet ordinateur : aujourd’hui à 16:42, quatre fichiers, rien en attente.", "Dernière réception : aujourd’hui à 16:40, du téléphone de la maison."],
                problems: ["/home/personne/Nextcloud/Documents/Sioul/devices/0f3c2a1e-7b2d-4c8e-9a6f-5d4e3c2b1a09.device : Système de fichiers accessible en lecture seulement (os error 30)"], parts: [{ id: "settings", name: "Paramètres et mots", on: true, why: "" }, { id: "notes", name: "Notes, papiers et courriers sur votre serveur", on: true, why: "" }],
                vanished: [], withheld: [], gone_devices: [{ id: "g1", name: "Ancien téléphone de la maison, remplacé en novembre", state: "Plus vu depuis le 12 novembre 2026" }],
                backup: { shown: true, on: true, found: true, given: "", said: "", line: "Pas cherché sur cloud.atelier-de-reliure-et-dorure.example : éteint sur cet appareil.", send_line: "Envoi à cloud.atelier-de-reliure-et-dorure.example impossible jeudi 15 octobre : le serveur n’a pas pu être joint." },
                never: ["Archives/Ancien travail de reliure", "Documents/Comptabilité-de-l-atelier-de-reliure-et-de-dorure-2019-2026"],
                servers: [{ id: "acc1", label: "Nextcloud de l’atelier (personne@cloud.atelier-de-reliure-et-dorure.example)" }], replace: null, add_device: null,
                build: "Cet appareil : Sioul 0.6.0 (adc7d53c4e1, construite le 24 décembre 2026 sur cet ordinateur)", can_again: true, again: "Tout a été renvoyé jeudi 15 octobre à 16:42 : 1 234 fichiers.", medicines: null, carried_ask: null, leaving: null
            })
        }
        function shareCandidates() { return "[]" }
        function filesAccess() { return true }
        property string notesFolder: JSON.stringify({ state: "ready", path: "/home/personne/Notes et papiers de toute la maison" })
        property string storageMove: JSON.stringify({ moved: false })
        function shareHistory() { return "[]" }
        function shareEstimate(folder) { return "" }
        // Settings ▸ Devices as the core gives it (`devices::view`): this computer, its details' longest lines.
        function devices() {
            const row = { id: "d1", name: "Ordinateur portable du bureau de la maison", system: "Fedora Linux 44 (KDE Plasma Desktop Edition)", given: "", here: true, state: "on", off: false, older: false,
                          opened: "aujourd’hui à 16:42, depuis la fenêtre et la ligne de commande", shared: "aujourd’hui à 16:40, quatre fichiers envoyés, rien en attente",
                          parts_words: "Paramètres et mots, temps et agendas, notes, papiers et courriers, argent et factures, santé et doses", sealed_words: "Les fichiers de Sioul sont scellés sur cet appareil, ouverts par le trousseau de la session",
                          version: "0.6.0 (a871ce29c, construite le 24 décembre 2026)", build: "", code: "", form: "computer", form_words: "Ordinateur", number: "", number_android: "", number_android_words: "", number_given: "", number_words: "", notes: "", area: "", forget: false, forget_now: false }
            return JSON.stringify({ on: true, why: "", stays: "", rows: [row] })
        }
        // Settings ▸ Sealing as the core gives it (`store_page`): sealed, a code and two security keys.
        // `store` changes some: a phone in clear, a store whose key is lost.
        property var store: ({})
        function sealPrepare() { return true }
        function sealCode() { return "ABCD-EFGH-JKMN-PQRS-TVWX-0123-4567-89YZ-ABCD-EFGH-JKMN-PQRS-TVWX" }
        function sealCancel() {}
        function codeGroupIs(code, group, typed) { return false }
        function storePage() {
            return JSON.stringify(Object.assign({ sealed: true, busy: "", closing: false, cards_known: 1, versions: 3, opens: "keyring",
                ways: [{ kind: "passphrase", made: "12 décembre 2026" }, { kind: "code", made: "12 décembre 2026" }, { kind: "card", card: "1234 5678", stale: false }, { kind: "card", card: "8765 4321", stale: true }] }, mock.store))
        }
        // A budget's detail as the core gives it (`budgets::detail`), its longest French labels.
        function budgetDetail(id, anchor, step) {
            return JSON.stringify({
                area: "", period_title: "Décembre 2026", money_in: "1 250,00 €", money_out: "3 480,25 €", movements: [], points: [], low_cents: 0, high_cents: 0, target_cents: 0,
                card: { title: "Courses et maison", verdict: "", words: [], figures: [
                    { label: "Ce qui reste à venir ce mois-ci, prélèvements annoncés compris", value: "−1 234 567,89 €" },
                    { label: "Pas encore passé sur le compte", value: "−12 345,67 €" }] }
            })
        }
        // Settings ▸ Invoices as the core gives it (`invoices::settings_view`), its longest French
        // values; `invoiceMore` changes some (a company, the books declared).
        property var invoiceMore: ({})
        function invoiceSettings() {
            return JSON.stringify(Object.assign({
                preset: "fr", chosen: true, presets: [{ id: "fr", name: "France, entreprise individuelle et société", supported: true, why_not: "" }],
                limits: "Les règles de votre pays pour une facture émise en France, mentions obligatoires comprises.", why_not: "",
                forms: [{ id: "ei", name: "Entrepreneur individuel (EI, micro-entreprise comprise)", company: false }], form: "ei", form_asked: true, company: false,
                regimes: [{ id: "micro", name: "Micro-entreprise : franchise en base de TVA" }], regime: "micro",
                schemes: [], scheme_now: "", name: "Atelier de reliure et de dorure à la main", address: "12 rue des Tanneurs, 44000 Nantes",
                ids: [{ kind: "siret", value: "123 456 789 00012", printed: true }], id_kinds: [{ kind: "siret", name: "Numéro SIRET de l’établissement" }],
                tax: [], banks: [{ holder: "Atelier de reliure", iban: "FR76 0000 0000 0000 0000 0000 000", bic: "AGRIFRPP000" }],
                lines: [{ id: "penalty", text: "Pénalités de retard : 12 % (trois fois le taux d’intérêt légal), indemnité forfaitaire de 40 € pour frais de recouvrement", own: "", subject: "", off: false, preset: true }],
                contributions: [], activities: [], activity_choices: [], asks: ["Le numéro SIRET de votre établissement, imprimé sur chaque facture"],
                capital: "", country_default: "FR", credit_pattern: "", currency: "EUR", currency_default: "EUR", debits: false, declare: false, declares: false,
                end_of_month: false, external_overlap: "", insurance: "", language: "fr", next: "2026-017", older_siret: "",
                pattern: "{YYYY}-{N:3}", pattern_default: "{YYYY}-{N:3}", pattern_problem: "", payment: "Virement bancaire à réception de la facture",
                penalty_default: "", penalty_rate: 12, periods: [], platform: "", qr: false, reset: "never", started: "2026-01-01",
                terms_days: 30, terms_default: 30, trade: "", unread: [], vat_period: "", vl: false
            }, mock.invoiceMore))
        }
    }

    // A page's column on a phone: the screen less its margins. Its letters spaced out
    // (`spaced`) stand for a wider font, or longer words.
    Control {
        id: page

        property real spaced: 0
        // The window's font, as SioulWindow.qml gives it (`laid`'s `family`): "" for the system's.
        property string family: ""

        x: 10
        width: 392
        height: root.height
        font.letterSpacing: page.spaced
        font.family: page.family !== "" ? page.family : Qt.application.font.family
    }

    // Settings ▸ AI agents' grid of types, each with its three choices (SettingRow.qml, kind
    // "radios"), with the longest types' names Sioul gives.
    Component {
        id: radiosRow

        ColumnLayout {
            width: page.width

            SettingRow {
                Layout.fillWidth: true
                sioul: mock
                theme: phoneTheme
                setting: ({
                    key: "mcp.reach",
                    kind: "radios",
                    label: mock.text("set-ai-reach"),
                    help: mock.text("set-ai-reach-help"),
                    value: ["mail:write", "texts:off", "phone:read"],
                    rows: ["phone", "settings", "spam", "tasks", "mail"].map(t => ({ value: t, label: mock.text("set-ai-type-" + t) })),
                    choices: ["off", "read", "write"].map(c => ({ value: c, label: mock.text("set-ai-reach-" + c) }))
                })
            }
        }
    }

    // Settings ▸ Hours' week (SettingRow.qml, kind "windows"): each day's times and its « + ».
    Component {
        id: hoursRow

        ColumnLayout {
            width: page.width

            SettingRow {
                Layout.fillWidth: true
                sioul: mock
                theme: phoneTheme
                setting: ({
                    key: "hours.work",
                    kind: "windows",
                    label: mock.text("set-hours-work"),
                    help: "",
                    value: [{ day: "monday", start: "09:00", end: "12:30", minutes: 0 }, { day: "monday", start: "14:00", end: "17:30", minutes: 0 }, { day: "wednesday", start: "09:00", end: "17:00", minutes: 0 }]
                })
            }
        }
    }

    // A Porch row on a phone (NoticeRow.qml, compact): who, when, what, and its action in words.
    Component {
        id: porchRow

        ColumnLayout {
            width: page.width

            NoticeRow {
                Layout.fillWidth: true
                sioul: mock
                theme: phoneTheme
                compact: true
                notice: ({ id: "n1", who: "Service des impôts des particuliers de la ville", what: "Votre avis de taxe foncière est disponible dans votre espace", when: "mer. 23 déc. 12:38" })
                iconName: "mail-unread"
                amount: "1 234,56 €"
                mainText: mock.text("porch-open-budgets")
                mainIcon: "go-next"
            }
        }
    }

    // Settings ▸ Invoices (InvoiceSettings.qml), everything under More shown.
    Component {
        id: invoicesBlock

        ColumnLayout {
            width: page.width

            InvoiceSettings {
                Layout.fillWidth: true
                sioul: mock
                theme: phoneTheme
                about: mock.text("set-invoicing-help")
                more: true
            }
        }
    }

    // Settings ▸ Invoices, everything shown: under More, and the books' part opened.
    Component {
        id: invoicesWhole

        ColumnLayout {
            width: page.width

            InvoiceSettings {
                Layout.fillWidth: true
                sioul: mock
                theme: phoneTheme
                about: mock.text("set-invoicing-help")
                more: true
                books: true
            }
        }
    }

    // The same block as Settings shows it: in its setting's row (SettingRow.qml), through its Loader.
    Component {
        id: invoicesRow

        ColumnLayout {
            width: page.width

            SettingRow {
                Layout.fillWidth: true
                sioul: mock
                theme: phoneTheme
                setting: ({ key: "invoice", kind: "invoicing", label: mock.text("set-invoicing"), help: mock.text("set-invoicing-help"), value: "" })
            }
        }
    }

    // Settings ▸ Sharing (SharePanel.qml), in a Loader as the settings page has it.
    Component {
        id: shareBlock

        ColumnLayout {
            width: page.width

            Loader {
                Layout.fillWidth: true
                sourceComponent: Component {
                    SharePanel {
                        sioul: mock
                        theme: phoneTheme
                    }
                }
            }
        }
    }

    // Settings ▸ Devices (DevicesTab.qml): a device's card, its details open.
    Component {
        id: devicesBlock

        ColumnLayout {
            width: page.width

            DevicesTab {
                Layout.fillWidth: true
                sioul: mock
                theme: phoneTheme
            }
        }
    }

    // Settings ▸ Sealing (StorePage.qml): its ways back and their buttons.
    Component {
        id: storeBlock

        ColumnLayout {
            width: page.width

            StorePage {
                Layout.fillWidth: true
                sioul: mock
                theme: phoneTheme
            }
        }
    }

    // A PDF form's card (PdfFormDialog.qml), a form that can be filled beside its file.
    QtObject {
        id: formWindow

        property var pdfForms: QtObject {
            id: forms

            signal answered(int ticket, string answer)
            function form(file) {
                Qt.callLater(() => forms.answered(1, JSON.stringify({ name: "Demande.pdf", pages: [{ number: 1, width: 210, height: 297 }], xfa: "", fillable: true, beside: true, copy_name: "Demande – remplie.pdf", signers: [], fields: [
                    { name: "name", label: "Nom de naissance", kind: "text", kind_said: "", value: "", values: [], options: [], multiline: false, comb: false, max_len: 0, read_only: false, required: true, multiple: false, editable: false, date_format: "", places: [] }] })))
                return 1
            }
            function signatureOf(person) { return 2 }
        }
        function openFile(url) {}
    }
    Component {
        id: pdfForm

        PdfFormDialog {
            sioul: mock
            theme: phoneTheme
            window: formWindow
        }
    }

    // A sentence too long for the line, in a switch, a radio button and a check box.
    Component {
        id: longChoices

        ColumnLayout {
            width: page.width

            WrapSwitch {
                Layout.fillWidth: true
                text: mock.text("event-for-you").repeat(4)
            }
            WrapRadioButton {
                Layout.fillWidth: true
                text: mock.text("letter-attach-fewest").repeat(4)
            }
            WrapCheckBox {
                Layout.fillWidth: true
                text: mock.text("pdf-form-flatten").repeat(4)
            }
        }
    }

    // A budget's page (BudgetDetail.qml): its totals beside their labels.
    Component {
        id: budgetBlock

        ColumnLayout {
            width: page.width

            BudgetDetail {
                Layout.fillWidth: true
                sioul: mock
                theme: phoneTheme
                window: ({})
                budget: "food"
                Component.onCompleted: reload()
            }
        }
    }

    // The real settings page (ParametersPage.qml) as the window lays it on a phone: a page of the
    // window's StackLayout, through its Loader, 412 points wide (main.qml's `pages`), its own
    // margins, ScrollView and column; not a column set to 392 by the test (review 40 R40-4).
    Component {
        id: settingsWindow

        Control {
            property alias page: pageLoader.item
            // The letters spaced out (`laid`'s `spaced`).
            property real spaced: 0
            // The window's font (`laid`'s `family`).
            property string family: ""

            width: 412
            height: 891
            font.letterSpacing: spaced
            font.family: family !== "" ? family : Qt.application.font.family

            StackLayout {
                anchors.fill: parent
                currentIndex: 0

                Loader {
                    id: pageLoader

                    sourceComponent: Component {
                        ParametersPage {
                            sioul: mock
                            theme: phoneTheme
                            android: true
                        }
                    }
                }
            }
        }
    }

    TestCase {
        name: "PhoneWidths"
        when: windowShown

        function walk(item, found) {
            if (!item || item.visible === false)
                return found
            found.push(item)
            for (const kid of item.children || [])
                walk(kid, found)
            if (item.contentItem && item.contentItem !== item && (item.children || []).indexOf(item.contentItem) < 0)
                walk(item.contentItem, found)
            return found
        }

        // What ends past the column's right edge, in words.
        function past(box) {
            const out = []
            for (const item of walk(box, [])) {
                if (item === box || item.width <= 0 || item.height <= 0)
                    continue
                const at = item.mapToItem(box, 0, 0)
                if (at.x + item.width > box.width + 1)
                    out.push(String(item).split("(")[0] + (item.objectName ? " " + item.objectName : "") + (item.text ? " « " + String(item.text).slice(0, 40) + " »" : "") + " ends at " + Math.round(at.x + item.width))
            }
            return out
        }

        // Letters back to the font's own spacing after each test.
        function cleanup() {
            page.spaced = 0
            page.family = ""
            page.width = 392
        }

        // `spaced`: the letters spaced out, a wider font standing in (the tour's offscreen pictures
        // draw words about a third wider than a phone does; a larger system font, or a font made
        // for dyslexia, as wide): a page must still keep within the screen, its words wrapping or
        // cut short, never the whole column laid wider than the screen.
        // `family`: one of the fonts Sioul carries, the window's (15cc); `narrow`: a 360-point
        // phone's column (340) rather than a 412-point one's (392).
        function laid(component, lang, spaced, family, narrow) {
            page.spaced = spaced || 0
            page.family = family || ""
            page.width = narrow ? 340 : 392
            mock.words = lang === "fr" ? root.french : root.english
            const made = createTemporaryObject(component, page)
            verify(made !== null)
            waitForRendering(made)
            wait(50)
            return made
        }

        function test_settings_radios_fit_a_phone_data() {
            return [{ tag: "fr", lang: "fr" }, { tag: "en", lang: "en" }, { tag: "fr, wide letters", lang: "fr", spaced: 3 }, { tag: "fr, Atkinson Hyperlegible Next", lang: "fr", family: "Atkinson Hyperlegible Next" }, { tag: "fr, OpenDyslexic", lang: "fr", family: "OpenDyslexic" }, { tag: "fr, Atkinson Hyperlegible Next, 360", lang: "fr", family: "Atkinson Hyperlegible Next", narrow: true }, { tag: "fr, OpenDyslexic, 360", lang: "fr", family: "OpenDyslexic", narrow: true }]
        }
        // Settings ▸ AI agents (the review: each row of three choices 436 points wide, « Lecture
        // et écriture » cut on every row): the choices wrap under their type's name.
        function test_settings_radios_fit_a_phone(data) {
            const made = laid(radiosRow, data.lang, data.spaced, data.family, data.narrow)
            compare(past(made).join("; "), "", "nothing past the phone's column")
        }

        function test_invoice_settings_fit_a_phone_data() {
            return [{ tag: "fr", lang: "fr" }, { tag: "en", lang: "en" }, { tag: "fr, wide letters", lang: "fr", spaced: 3 }, { tag: "fr, Atkinson Hyperlegible Next", lang: "fr", family: "Atkinson Hyperlegible Next" }, { tag: "fr, OpenDyslexic", lang: "fr", family: "OpenDyslexic" }, { tag: "fr, Atkinson Hyperlegible Next, 360", lang: "fr", family: "Atkinson Hyperlegible Next", narrow: true }, { tag: "fr, OpenDyslexic, 360", lang: "fr", family: "OpenDyslexic", narrow: true }]
        }
        // Settings ▸ Invoices (the review: the whole block laid 629 points wide on a phone).
        function test_invoice_settings_fit_a_phone(data) {
            const made = laid(invoicesBlock, data.lang, data.spaced, data.family, data.narrow)
            compare(past(made).join("; "), "", "nothing past the phone's column")
            const row = laid(invoicesRow, data.lang, data.spaced, data.family, data.narrow)
            compare(past(row).join("; "), "", "in its setting's row too")
        }

        function test_a_budget_s_totals_stand_beside_their_labels_data() {
            return [{ tag: "fr", lang: "fr" }, { tag: "en", lang: "en" }]
        }
        // A budget's page (the review: on a phone the totals' figures over their labels): each
        // label ends before its figure begins, and nothing passes the column's edge.
        function test_a_budget_s_totals_stand_beside_their_labels(data) {
            const made = laid(budgetBlock, data.lang)
            const cells = walk(made, []).filter(i => i.text === "Ce qui reste à venir ce mois-ci, prélèvements annoncés compris" || i.text === "−1 234 567,89 €")
            compare(cells.length, 2, "the label and its figure")
            const [label, figure] = cells[0].text.startsWith("−") ? [cells[1], cells[0]] : [cells[0], cells[1]]
            verify(label.mapToItem(made, label.width, 0).x <= figure.mapToItem(made, 0, 0).x + 0.5, "the label ends before its figure")
            verify(label.contentWidth <= label.width + 0.5, "its words within it: " + label.contentWidth + " in " + label.width)
            compare(past(made).join("; "), "", "nothing past the phone's column")
        }

        function test_settings_hours_fit_a_phone_data() {
            return [{ tag: "fr", lang: "fr" }, { tag: "en", lang: "en" }, { tag: "fr, wide letters", lang: "fr", spaced: 3 }, { tag: "fr, Atkinson Hyperlegible Next", lang: "fr", family: "Atkinson Hyperlegible Next" }, { tag: "fr, OpenDyslexic", lang: "fr", family: "OpenDyslexic" }, { tag: "fr, Atkinson Hyperlegible Next, 360", lang: "fr", family: "Atkinson Hyperlegible Next", narrow: true }, { tag: "fr, OpenDyslexic, 360", lang: "fr", family: "OpenDyslexic", narrow: true }]
        }
        // Settings ▸ Hours (the review: each day's row 410 points in 392, its end time cut).
        function test_settings_hours_fit_a_phone(data) {
            const made = laid(hoursRow, data.lang, data.spaced, data.family, data.narrow)
            compare(past(made).join("; "), "", "nothing past the phone's column")
        }

        function test_settings_sharing_fits_a_phone_data() {
            return [{ tag: "fr on", lang: "fr", on: true }, { tag: "fr off", lang: "fr", on: false }, { tag: "en on", lang: "en", on: true }, { tag: "fr on, wide letters", lang: "fr", on: true, spaced: 3 }, { tag: "fr off, wide letters", lang: "fr", on: false, spaced: 3 }, { tag: "fr on, Atkinson Hyperlegible Next", lang: "fr", on: true, family: "Atkinson Hyperlegible Next" }, { tag: "fr on, OpenDyslexic", lang: "fr", on: true, family: "OpenDyslexic" }, { tag: "fr on, system, 360", lang: "fr", on: true, narrow: true }, { tag: "fr on, Atkinson Hyperlegible Next, 360", lang: "fr", on: true, family: "Atkinson Hyperlegible Next", narrow: true }, { tag: "fr on, OpenDyslexic, 360", lang: "fr", on: true, family: "OpenDyslexic", narrow: true }]
        }
        // Settings ▸ Sharing (the review: from « Between your devices » down, the whole column laid
        // 648 points wide on a phone).
        function test_settings_sharing_fits_a_phone(data) {
            mock.sharing = data.on
            try {
                const made = laid(shareBlock, data.lang, data.spaced, data.family, data.narrow)
                wait(100)
                compare(past(made).join("; "), "", "nothing past the phone's column")
            } finally {
                mock.sharing = true
            }
        }

        function test_settings_devices_fit_a_phone_data() {
            return [{ tag: "fr", lang: "fr" }, { tag: "en", lang: "en" }, { tag: "fr, wide letters", lang: "fr", spaced: 3 }, { tag: "fr, Atkinson Hyperlegible Next", lang: "fr", family: "Atkinson Hyperlegible Next" }, { tag: "fr, OpenDyslexic", lang: "fr", family: "OpenDyslexic" }, { tag: "fr, Atkinson Hyperlegible Next, 360", lang: "fr", family: "Atkinson Hyperlegible Next", narrow: true }, { tag: "fr, OpenDyslexic, 360", lang: "fr", family: "OpenDyslexic", narrow: true }]
        }
        // Settings ▸ Devices and ▸ Calls (the review: a device's « Détails » grid 1839 points wide).
        function test_settings_devices_fit_a_phone(data) {
            const made = laid(devicesBlock, data.lang, data.spaced, data.family, data.narrow)
            wait(100)
            compare(past(made).join("; "), "", "nothing past the phone's column")
        }

        function test_settings_sealing_fits_a_phone_data() {
            return [{ tag: "fr", lang: "fr" }, { tag: "en", lang: "en" }, { tag: "fr, wide letters", lang: "fr", spaced: 3 }, { tag: "fr, Atkinson Hyperlegible Next", lang: "fr", family: "Atkinson Hyperlegible Next" }, { tag: "fr, OpenDyslexic", lang: "fr", family: "OpenDyslexic" }, { tag: "fr, Atkinson Hyperlegible Next, 360", lang: "fr", family: "Atkinson Hyperlegible Next", narrow: true }, { tag: "fr, OpenDyslexic, 360", lang: "fr", family: "OpenDyslexic", narrow: true }]
        }
        // Settings ▸ Sealing (the review: « Retirer… » and « Ajouter ma clé de sécurité comme moyen de
        // retour » past the screen's edge).
        function test_settings_sealing_fits_a_phone(data) {
            const made = laid(storeBlock, data.lang, data.spaced, data.family, data.narrow)
            wait(50)
            compare(past(made).join("; "), "", "nothing past the phone's column")
        }

        // A text laid out whole: neither cut short nor wider than its own item.
        function cutShort(box) {
            return walk(box, []).filter(i => i.truncated === true && i.height > 0).map(i => String(i.text).slice(0, 40)).join("; ")
        }

        function test_a_lost_key_s_way_back_fits_a_phone_data() {
            return [{ tag: "fr", lang: "fr" }, { tag: "en", lang: "en" }, { tag: "fr, OpenDyslexic", lang: "fr", family: "OpenDyslexic" }]
        }
        // A phone whose key is lost: the code's field, its button and « Repartir… » within 360 points.
        function test_a_lost_key_s_way_back_fits_a_phone(data) {
            mock.store = { phone: true, lost: true, way_back: true, seal: false, unseal: false }
            try {
                const made = laid(storeBlock, data.lang, 0, data.family, true)
                verify(findChild(made, "storeBackCode").visible, "the code's field")
                verify(findChild(made, "storeStartAgain").visible, "starting again, beside it")
                compare(past(made).join("; "), "", "nothing past the phone's column")
            } finally {
                mock.store = ({})
            }
        }

        function test_the_sealing_s_code_is_whole_on_a_phone_data() {
            return [{ tag: "fr", lang: "fr" }, { tag: "en", lang: "en" }, { tag: "fr, OpenDyslexic", lang: "fr", family: "OpenDyslexic" }]
        }
        // The sealing's card at 360 points, its code of thirteen groups shown: every part within
        // the card, the code's last group too.
        function test_the_sealing_s_code_is_whole_on_a_phone(data) {
            mock.store = { sealed: false, phone: true, seal: true, unseal: false, ways: [] }
            root.width = 360
            try {
                const made = laid(storeBlock, data.lang, 0, data.family, true)
                findChild(made, "storeSealOpen").clicked()
                const card = findChild(made, "storeSealCard")
                tryVerify(() => card.opened, 2000)
                findChild(card.contentItem, "storeSealCodeMake").clicked()
                waitForRendering(card.contentItem)
                wait(50)
                const code = findChild(card.contentItem, "storeCodeText")
                verify(code.visible && code.text.endsWith("TVWX"), code.text)
                verify(code.contentWidth <= code.width + 0.5 && code.contentHeight <= code.height + 0.5, "the code within its item")
                compare(past(card.contentItem).join("; "), "", "nothing past the card")
                card.close()
            } finally {
                root.width = 412
                mock.store = ({})
            }
        }

        function test_a_pdf_form_fits_a_phone_data() {
            return [{ tag: "fr", lang: "fr" }, { tag: "en", lang: "en" }, { tag: "fr, wide letters", lang: "fr", spaced: 3 }]
        }
        // A PDF form's card at 360 points: its box of a frozen copy, and its three buttons.
        function test_a_pdf_form_fits_a_phone(data) {
            root.width = 360
            try {
                mock.words = data.lang === "fr" ? root.french : root.english
                const made = createTemporaryObject(pdfForm, page)
                made.font.letterSpacing = data.spaced || 0
                made.begin("/stand-in/Demande.pdf")
                tryVerify(() => made.opened && !made.reading, 2000)
                waitForRendering(made.contentItem)
                wait(50)
                verify(findChild(made.contentItem, "pdfFlatten").visible)
                verify(findChild(made.contentItem, "pdfSave").visible && findChild(made.contentItem, "pdfSaveAs").visible)
                compare(past(made.contentItem).join("; "), "", "nothing past the card")
                made.close()
            } finally {
                root.width = 412
            }
        }

        // A long sentence beside its switch, its radio button or its box: on more lines, read whole.
        function test_a_long_choice_wraps() {
            const made = laid(longChoices, "fr", 0, "OpenDyslexic", true)
            compare(past(made).join("; "), "")
            compare(cutShort(made), "")
            for (const choice of made.children)
                verify(choice.height > 60, "on more than one line")
        }

        function test_the_real_settings_page_keeps_within_a_phone_data() {
            const out = []
            for (const lang of ["fr", "en"])
                for (const section of ["ai", "invoices", "hours", "files", "devices", "store"])
                    out.push({ tag: section + " " + lang, lang: lang, section: section })
            for (const section of ["ai", "invoices", "hours", "files", "devices", "store", "calls"])
                out.push({ tag: section + " fr, wide letters", lang: "fr", section: section, spaced: 3 })
            for (const family of ["Atkinson Hyperlegible Next", "OpenDyslexic"])
                for (const section of ["ai", "invoices", "hours", "files", "devices", "store", "calls"])
                    out.push({ tag: section + " fr, " + family, lang: "fr", section: section, family: family })
            return out
        }
        // Review 40 R40-4: the real page, in the window's own place at 412 points, each section
        // opened, every fold opened as the tour opens them: no part ends past the window's edge,
        // and nothing widens the page's column past it.
        function test_the_real_settings_page_keeps_within_a_phone(data) {
            mock.words = data.lang === "fr" ? root.french : root.english
            const shell = createTemporaryObject(settingsWindow, root, { spaced: data.spaced || 0, family: data.family || "" })
            verify(shell !== null && shell.page !== null)
            const page = shell.page
            page.reload()
            page.open(data.section)
            waitForRendering(shell)
            wait(100)
            // Every fold opened (the tour's `tourUnfold`), twice: a fold's body may hold folds.
            for (let round = 0; round < 2; ++round) {
                for (const item of walk(page, []))
                    if (typeof item.want === "function" && item.folds === true)
                        item.want(true)
                waitForRendering(shell)
                wait(100)
            }
            const sideways = item => item.contentWidth !== undefined && item.contentX !== undefined && item.clip && item.contentWidth > item.width + 1
            const out = []
            const look = item => {
                if (!item || item.visible === false || sideways(item))
                    return
                if (item.width > 0 && item.height > 0) {
                    const end = item.mapToItem(shell, item.width, 0).x
                    if (end > shell.width + 1)
                        out.push(String(item).split("(")[0] + (item.objectName ? " " + item.objectName : "") + (item.text ? " « " + String(item.text).slice(0, 40) + " »" : "") + " ends at " + Math.round(end))
                }
                for (const kid of item.children || [])
                    look(kid)
            }
            look(page)
            compare(out.slice(0, 12).join("; "), "", out.length + " parts past the window's 412 points")
        }

        function test_long_words_never_widen_a_phone_s_settings_data() {
            const labels = ["invoices-settings-preset", "set-invoice-legal-form", "set-invoice-name", "invoices-settings-ids", "invoices-settings-regime",
                            "invoices-settings-schemes", "invoices-settings-banks", "set-invoice-payment", "invoices-settings-penalty", "invoices-settings-pattern",
                            "invoices-settings-lines", "invoices-settings-insurance", "invoices-settings-capital", "invoices-settings-activities",
                            "invoices-settings-started", "invoices-settings-rates", "invoices-settings-platform"]
            const rows = [
                { tag: "Sharing's link to Sealing", block: "share", key: "share-store-link" },
                { tag: "Devices' link to Sealing", block: "devices", key: "devices-store-link" },
                { tag: "Devices' change what travels", block: "devices", key: "devices-parts-change" },
                { tag: "Invoices' QR code switch", block: "invoices", key: "invoices-settings-qr" },
                // Found by this test: the books' switch laid the block 401 wide in French as it is.
                { tag: "Invoices' books' switch", block: "invoices", key: "invoices-settings-vl" },
                { tag: "Invoices' debits' box", block: "invoices", key: "invoices-settings-debits" }
            ]
            for (const key of labels)
                rows.push({ tag: "Invoices' label " + key, block: "invoices", key: key })
            return rows
        }
        // Review 45, R45-5: words longer than a phone's line (another language's, a larger
        // font's) on each part item 6 fixed, one at a time, each row checked to fail on the files
        // before the fix (1b2212341): Sharing's and Devices' links to Sealing, Devices' « Changer
        // ce qui voyage… », Invoices' seventeen labels and its QR code's switch. Each wraps or is
        // cut short; none widens the page. The words are on the page (a label hidden would prove
        // nothing): Invoices as a company, its books declared and opened.
        function test_long_words_never_widen_a_phone_s_settings(data) {
            mock.longer = [data.key]
            mock.invoiceMore = data.block === "invoices" ? { company: true, declares: true, activities: ["craft"],
                                                             activity_choices: [{ id: "craft", name: "Prestations de services artisanales relevant des bénéfices industriels et commerciaux" }] } : {}
            try {
                const made = laid(data.block === "share" ? shareBlock : (data.block === "devices" ? devicesBlock : invoicesWhole), "fr")
                wait(100)
                const long = mock.text(data.key)
                verify(long.length >= 90, "long words")
                verify(walk(made, []).some(item => item.text === long), "the long words are on the page")
                compare(past(made).join("; "), "", "nothing past the phone's column")
            } finally {
                mock.longer = []
                mock.invoiceMore = ({})
            }
        }

        function test_a_porch_row_fits_a_phone_data() {
            return [{ tag: "fr", lang: "fr" }, { tag: "en", lang: "en" }]
        }
        // The Porch (the review: each row's action button beside a line that does not wrap, cut
        // at the edge with the row's time).
        function test_a_porch_row_fits_a_phone(data) {
            const made = laid(porchRow, data.lang)
            compare(past(made).join("; "), "", "nothing past the phone's column")
        }
    }
}
