// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// One setting: its name, the control that changes it, and a sentence on what
// it does. Used in a page's settings panel, Settings' tabs and a few cards.
// Each kind's control is made for a setting of that kind only (a Loader
// each): with every kind's controls in each row, hidden, the Porch's settings
// panel alone took some 18 MB, and each page has its panel.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts

ColumnLayout {
    id: field

    // The setting, as the core describes it (`settings::Setting`): its key, kind, name,
    // words, value and choices.
    required property var setting
    // A setting that changes nothing as things stand (`Setting::idle`: the hours of « Ménage »
    // while no work or admin hours are set): greyed, no sentence added (review 23).
    enabled: field.setting.idle !== true
    opacity: field.setting.idle === true ? 0.5 : 1

    // Sioul's backend (backend.rs): its words in your language and what it does.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // What its page asked of this setting and has not read back yet (PendingSettings.qml's
    // `values`, SettingsPanel and Settings), else what this row asked itself: shown instead of
    // the setting's value, so that a control never flicks back to its old value while its
    // change is written off the window's thread (review 10 R10-4).
    property var pending: null
    property var ownPending: ({})
    // This row's own keys heard written: let go at the next reading of its setting, never before
    // (a reading made for another key's write would show the old value).
    property var ownWritten: []
    // Its change is written by the settings' writer, told later (`settingWritten`): held until
    // then. False for a host that writes at once and gives the row what holds (a phone's own
    // switches: Android's answer, the apps', the texts', the calls'): the next reading shows it.
    property bool heldUntilWritten: true
    readonly property var value: {
        const key = field.setting.key
        if (field.pending !== null && Object.prototype.hasOwnProperty.call(field.pending, key))
            return field.pending[key]
        if (Object.prototype.hasOwnProperty.call(field.ownPending, key))
            return field.ownPending[key]
        return field.setting.value
    }
    // What this row's page or the row itself asked of `key` and has not read back yet:
    // {has, value}. A sub-key ("key.row", an attention row's cell) as well (review 11 R11-8).
    function askedOf(key) {
        if (field.pending !== null && Object.prototype.hasOwnProperty.call(field.pending, key))
            return { has: true, value: field.pending[key] }
        if (Object.prototype.hasOwnProperty.call(field.ownPending, key))
            return { has: true, value: field.ownPending[key] }
        return { has: false, value: undefined }
    }
    // Readings come since a key's write that did not hold it (review 11 R11-6).
    property var ownSeen: ({})
    // Key → this row's changes of it still on their way.
    property var ownCounts: ({})
    // Its setting read again: what was written is in it now, unless it was read before the
    // write (another key's write made it read): then kept for the next reading, asked after it.
    // A cell of radios is found in the row's cells.
    onSettingChanged: {
        if (!field.heldUntilWritten) {
            field.ownPending = ({})
            return
        }
        if (field.ownWritten.length === 0)
            return
        const left = Object.assign({}, field.ownPending)
        const seen = Object.assign({}, field.ownSeen)
        const still = []
        const now = field.setting.value
        for (const key of field.ownWritten) {
            const asked = field.ownPending[key]
            const held = key === field.setting.key ? field.same(now, asked) : Array.isArray(now) && now.indexOf(key.slice(field.setting.key.length + 1) + ":" + asked) >= 0
            if (!held && (seen[key] || 0) < 1) {
                seen[key] = (seen[key] || 0) + 1
                still.push(key)
                continue
            }
            delete left[key]
            delete seen[key]
        }
        field.ownPending = left
        field.ownSeen = seen
        field.ownWritten = still
    }
    // A change asked from this row: shown at once (a page with no `pending` of its own). A
    // Connections, so that the page's own `onSave` on the row never replaces it.
    readonly property Connections saving: Connections {
        target: field

        function onSave(key, asked, shown) {
            // A host that writes at once gives the row what holds then (a refusal included). A
            // page with a `pending` of its own holds the value asked there, and lets it go after
            // the reading it asks once written: a second hold here would outlive it, since a
            // reading equal to the last one does not change the row's setting (review 12 R12-5).
            if (!field.heldUntilWritten || field.pending !== null)
                return
            field.ownPending = Object.assign({}, field.ownPending, { [key]: asked })
            field.ownCounts = Object.assign({}, field.ownCounts, { [key]: (field.ownCounts[key] || 0) + 1 })
            field.ownWritten = field.ownWritten.filter(k => k !== key)
        }
    }
    // Written: let go at the next reading. Refused: the files' value shown again at once.
    readonly property Connections refused: Connections {
        target: field.sioul
        ignoreUnknownSignals: true

        function onSettingWritten(key, problem) {
            if (!Object.prototype.hasOwnProperty.call(field.ownPending, key))
                return
            // Another change of it still on its way: the later one stays shown.
            const left = Math.max(0, (field.ownCounts[key] || 1) - 1)
            field.ownCounts = Object.assign({}, field.ownCounts, { [key]: left })
            if (left > 0)
                return
            if (problem === "") {
                if (field.ownWritten.indexOf(key) < 0)
                    field.ownWritten = field.ownWritten.concat([key])
                field.ownSeen = Object.assign({}, field.ownSeen, { [key]: 0 })
                return
            }
            const kept = Object.assign({}, field.ownPending)
            delete kept[key]
            field.ownPending = kept
            field.ownWritten = field.ownWritten.filter(k => k !== key)
        }
    }
    // The days of a week, in the order the office hours and windows are listed.
    readonly property var weekdays: ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"]

    // `shown`: the value the row showed, what its change is set over the files
    // from (`changeSetting`), so that what another device added meanwhile stays.
    signal save(string key, var value, var shown)
    // Another row of the panel asked for (a calendar of busy blocks opens Your availability).
    signal goTo(string key)
    // A door pressed: its setting opened in its place, the panel that showed the door closes.
    signal doorPressed()
    // What the panel shows changed behind its back (lists left, the vault locked): its rows read again.
    signal changedElsewhere()
    // The vault's state as the card that holds a "vault" row reads it ("locked", "unlocked"),
    // read again by the card at each change; "" where no card says it.
    property string vaultState: ""
    // The vault's Unlock pressed: the card that shows it opens its dialog (VaultCard.qml).
    signal unlockAsked()

    // Nothing drawn at all: the row that leaves the lists of the mail you called spam while
    // there are none (its panel then shows no frame for it, SettingsPanel.qml).
    readonly property bool blank: field.theme.settingSilent(field.setting) || field.setting.kind === "leavespam" && !(!!leaveSpam.made && leaveSpam.made.found.count > 0) || field.setting.kind === "childrenevents" && !(!!childrenEvents.made && childrenEvents.made.any) || field.setting.kind === "removedcopies" && !(!!removedCopies.made && removedCopies.made.any)

    // What is printed under its control (Theme.qml, `settingHint`); its whole sentence is its
    // group's « ? » to say (`explained`: the page's Section holds it), else its own, beside its name.
    readonly property string hint: field.theme.settingHint(field.setting)
    property bool explained: false
    readonly property var notes: field.explained ? [] : field.theme.settingNotes([field.setting])

    // Whether two values are the same, whatever the order of an object's keys (as
    // PendingSettings.qml's `same`: a window or a time for you built here holds its keys in
    // another order than the files' reading, and was never seen held: review 12 R12-5).
    function same(a, b) {
        if (a === b)
            return true
        if (a === null || b === null || a === undefined || b === undefined || typeof a !== "object" || typeof b !== "object")
            return false
        if (Array.isArray(a) !== Array.isArray(b))
            return false
        const ka = Object.keys(a)
        const kb = Object.keys(b)
        if (ka.length !== kb.length)
            return false
        return ka.every(k => Object.prototype.hasOwnProperty.call(b, k) && field.same(a[k], b[k]))
    }

    spacing: 3

    // A block under a heading of its own (the panel's Section) says no title again.
    readonly property bool titled: field.setting.kind !== "note" && field.setting.kind !== "filters" && field.setting.kind !== "action" && field.setting.kind !== "leavespam" && field.setting.kind !== "invoicing" && field.setting.kind !== "needs" && field.setting.kind !== "foryou" && field.setting.kind !== "textssending" && field.setting.kind !== "addressbooks" && field.setting.kind !== "contactbatches" && field.setting.kind !== "childrenevents" && field.setting.kind !== "removedcopies" && field.setting.kind !== "mapsearch" && field.setting.kind !== "door"

    RowLayout {
        visible: field.titled || field.notes.length > 0 && !field.blank
        Layout.fillWidth: true
        spacing: 4

        Label {
            Layout.fillWidth: true
            text: field.titled ? field.setting.label : ""
            textFormat: Text.PlainText
            font.weight: Font.DemiBold
            wrapMode: Text.Wrap
            color: field.theme.text
        }
        Loader {
            active: field.notes.length > 0
            visible: active

            sourceComponent: Component {
                ManualButton {
                    sioul: field.sioul
                    theme: field.theme
                    about: field.setting.label
                    notes: field.notes
                }
            }
        }
    }

    // Nothing to change: what a lane holds, then how mail lands there.
    Label {
        visible: field.setting.kind === "note" && !field.blank
        Layout.fillWidth: true
        text: field.setting.kind === "note" ? field.hint : ""
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        lineHeight: 1.25
        color: field.theme.text
    }

    // The Bitwarden vault as it is now on this device, Unlock while it is
    // locked and Lock while it is open (decided 3 November 2026); asked again
    // each time the card shows (VaultCard.qml).
    Loader {
        active: field.setting.kind === "vault"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            RowLayout {
                id: vault

                // Asked of the backend when the row is made; then as the card that holds the row
                // says (`vaultState`), since nothing tells a binding that the backend's answer
                // changed: a row that asked once went on saying "locked" after the vault opened.
                property string asked: field.sioul.bitwardenState()
                readonly property string open: field.vaultState !== "" ? field.vaultState : vault.asked

                spacing: 8

                Label {
                    objectName: "vaultState"
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    text: field.sioul.text(vault.open === "unlocked" ? "set-bitwarden-vault-open" : "set-bitwarden-vault-locked")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: field.theme.text
                }
                Button {
                    objectName: "vaultUnlock"
                    visible: vault.open === "locked"
                    implicitWidth: implicitContentWidth + leftPadding + rightPadding
                    icon.name: "dialog-password"
                    icon.color: field.theme.text
                    text: field.theme.plain(field.sioul.text("set-bitwarden-unlock"))
                    onClicked: field.unlockAsked()
                }
                Button {
                    objectName: "vaultLock"
                    visible: vault.open === "unlocked"
                    implicitWidth: implicitContentWidth + leftPadding + rightPadding
                    icon.name: "dialog-password"
                    icon.color: field.theme.text
                    text: field.theme.plain(field.sioul.text("set-bitwarden-lock"))
                    onClicked: {
                        field.sioul.bitwardenLock()
                        vault.asked = field.sioul.bitwardenState()
                        field.changedElsewhere()
                    }
                }
            }
        }
    }

    // Words to take elsewhere (the command that connects a program), whole and as they are, with Copy.
    Loader {
        active: field.setting.kind === "copy"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            RowLayout {
                spacing: 8

                CopyText {
                    objectName: "copyWords"
                    sioul: field.sioul
                    theme: field.theme
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    copyButton: false
                    text: field.setting.kind === "copy" ? String(field.value) : ""
                    wrapMode: TextEdit.WrapAnywhere
                    font.family: field.theme.mono
                }
                Button {
                    objectName: "copyIt"
                    Layout.alignment: Qt.AlignTop
                    icon.name: "edit-copy"
                    icon.color: field.theme.text
                    text: field.theme.plain(field.sioul.text("ui-copy"))
                    Accessible.name: text + ", " + field.setting.label
                    onClicked: {
                        if (field.sioul.copyText(String(field.value)))
                            field.sioul.status = field.sioul.text("ui-copied")
                    }
                }
            }
        }
    }

    // A door to a setting whose one place is elsewhere (the reminders' rows,
    // Settings ▸ Reminders, from a page's ⚙): named as it is there, a flat
    // link; pressed, the window opens it there, as a notice's
    // `sioul:settings/<key>` does (NoticeOpener.qml).
    Loader {
        active: field.setting.kind === "door"
        visible: active

        sourceComponent: Component {
            ToolButton {
                objectName: "door"
                flat: true
                text: field.theme.plain(field.setting.label) + " ↗"
                Accessible.name: field.setting.label
                onClicked: {
                    field.doorPressed()
                    field.sioul.reminderOpened("", "sioul:settings/" + String(field.value), "")
                }
            }
        }
    }

    // Nothing to change: a button that does one thing when pressed, never by
    // itself (the projects' file renamed, in Settings ▸ Your folder and
    // sharing); its sentence below it, as every setting's.
    Loader {
        active: field.setting.kind === "action"
        visible: active

        sourceComponent: Component {
            Button {
                implicitWidth: implicitContentWidth + leftPadding + rightPadding
                text: field.theme.plain(field.setting.kind === "action" ? field.setting.label : "")
                onClicked: field.save(field.setting.key, true, field.value)
            }
        }
    }

    // One of a few for each row, in a grid of round buttons: what Sioul's own
    // spam filter does with each of its verdicts (the rows) — move it into the
    // Junk folder, flag it, or nothing (the columns). Saved a row at a time.
    // On a screen too narrow for a row, its name stands above its buttons,
    // which wrap.
    Loader {
        active: field.setting.kind === "radios"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
                id: radios

                readonly property var rows: field.setting.rows || []
                readonly property var columns: field.setting.choices || []
                // Each row's cell asked and not read back yet laid over what the files hold
                // (review 11 R11-8: the radio sprang back to its old cell meanwhile).
                readonly property var chosen: {
                    const cells = (field.value || []).slice()
                    for (const row of radios.rows) {
                        const asked = field.askedOf(field.setting.key + "." + row.value)
                        if (!asked.has)
                            continue
                        const at = cells.findIndex(cell => String(cell).startsWith(row.value + ":"))
                        const cell = row.value + ":" + asked.value
                        if (at >= 0)
                            cells[at] = cell
                        else
                            cells.push(cell)
                    }
                    return cells
                }
                // The rows' names as wide as the widest, each button as wide as
                // the widest: the buttons line up in columns when they fit.
                readonly property real nameWidth: {
                    let width = 40
                    for (let i = 0; i < radioNames.count; i++) {
                        const name = radioNames.itemAt(i)
                        if (name)
                            width = Math.max(width, name.implicitWidth + 12)
                    }
                    return width
                }
                readonly property real choiceWidth: {
                    let width = 40
                    for (let i = 0; i < radioChoices.count; i++) {
                        const choice = radioChoices.itemAt(i)
                        if (choice)
                            width = Math.max(width, choice.implicitWidth + 8)
                    }
                    return width
                }
                readonly property bool narrow: radios.width > 0 && radios.nameWidth + radios.columns.length * radios.choiceWidth > radios.width

                spacing: 2

                // Measured once each, for the widths above.
                Repeater {
                    id: radioNames

                    model: radios.rows

                    delegate: Label {
                        required property var modelData

                        visible: false
                        text: modelData.label
                        textFormat: Text.PlainText
                    }
                }
                Repeater {
                    id: radioChoices

                    model: radios.columns

                    delegate: RadioButton {
                        required property var modelData

                        visible: false
                        text: field.theme.plain(modelData.label)
                    }
                }
                Repeater {
                    model: radios.rows

                    delegate: GridLayout {
                        id: radioRow

                        required property var modelData

                        Layout.fillWidth: true
                        columns: radios.narrow ? 1 : 2
                        columnSpacing: 8
                        rowSpacing: 0

                        // Stacked, the name takes the row's width and wraps: a name longer than a
                        // phone's line (a person's own project) never widens the column, which a
                        // layout's fixed-width part does to every row beside it (review 40 R40-4).
                        Label {
                            Layout.preferredWidth: radios.narrow ? -1 : radios.nameWidth
                            Layout.fillWidth: radios.narrow
                            Layout.topMargin: radios.narrow ? 6 : 0
                            text: radioRow.modelData.label
                            textFormat: Text.PlainText
                            wrapMode: radios.narrow ? Text.Wrap : Text.NoWrap
                            color: field.theme.text
                        }
                        Flow {
                            Layout.fillWidth: true
                            spacing: 0

                            Repeater {
                                model: radios.columns

                                delegate: RadioButton {
                                    id: radio

                                    required property var modelData
                                    readonly property string cell: radioRow.modelData.value + ":" + radio.modelData.value

                                    width: radios.narrow ? implicitWidth : radios.choiceWidth
                                    text: field.theme.plain(radio.modelData.label)
                                    checked: radios.chosen.indexOf(radio.cell) >= 0
                                    Accessible.name: radioRow.modelData.label + ", " + radio.modelData.label
                                    onClicked: {
                                        if (radios.chosen.indexOf(radio.cell) < 0)
                                            field.save(field.setting.key + "." + radioRow.modelData.value, radio.modelData.value, field.value)
                                        radio.checked = Qt.binding(() => radios.chosen.indexOf(radio.cell) >= 0)
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Sioul's own spam filter: its training on a computer, where its table
    // comes from on a phone (SpamFilter.qml); its sentence said first there.
    Loader {
        active: field.setting.kind === "spam"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            SpamFilter {
                sioul: field.sioul
                theme: field.theme
                about: field.hint
            }
        }
    }

    // Leaving the lists of the mail you called spam (LeaveSpam.qml): a row when there are
    // some, and with no list left yet the section's title, which the panel then shows none of.
    Loader {
        id: leaveSpam

        // What it holds, once made.
        readonly property var made: leaveSpam.item

        active: field.setting.kind === "leavespam"
        visible: active && !!leaveSpam.made && leaveSpam.made.found.count > 0
        Layout.fillWidth: true

        sourceComponent: Component {
            LeaveSpam {
                sioul: field.sioul
                theme: field.theme
                about: field.hint
                title: field.setting.group === "" ? field.sioul.text("unsubscribed-group") : ""
                onEnded: field.changedElsewhere()
            }
        }
    }

    // Settings ▸ Hours' usual meals, naps and night (NeedsSection.qml), under their own
    // heading: every page reads the time now. Its sentence said first there.
    Loader {
        active: field.setting.kind === "needs"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            NeedsSection {
                sioul: field.sioul
                theme: field.theme
                about: field.hint
            }
        }
    }

    // Settings ▸ Hours ▸ Time for you (ForYouSettings.qml): its sentence and reason first, then each one's card.
    Loader {
        active: field.setting.kind === "foryou"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ForYouSettings {
                // Its list as asked while written, never the files' older one (R10-4).
                setting: Object.assign({}, field.setting, { value: field.value })
                sioul: field.sioul
                theme: field.theme
                onSave: (key, value, shown) => field.save(key, value, shown)
            }
        }
    }

    // The Texts page's ⚙: the multimedia messages sent from here (TextsSending.qml), its own
    // title. Made by its file, not its type: it draws a SettingRow of its own.
    Loader {
        visible: field.setting.kind === "textssending"
        Layout.fillWidth: true
        Component.onCompleted: {
            if (field.setting.kind === "textssending")
                setSource("TextsSending.qml", { sioul: field.sioul, theme: field.theme })
        }
    }

    // Settings ▸ Invoices (InvoiceSettings.qml): the preset first, then what it asks, the rest under More.
    Loader {
        active: field.setting.kind === "invoicing"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            InvoiceSettings {
                sioul: field.sioul
                theme: field.theme
                about: field.hint
            }
        }
    }

    // Your own window envelopes (EnvelopesSettings.qml): Letters ⚙.
    Loader {
        active: field.setting.kind === "envelopes"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            EnvelopesSettings {
                sioul: field.sioul
                theme: field.theme
                about: field.hint
            }
        }
    }

    // A type's tags with their icons and colours (TagLooksSettings.qml, docs/looks.md):
    // Tasks ⚙ and Agenda ⚙'s categories.
    Loader {
        active: field.setting.kind === "taglooks"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            TagLooksSettings {
                sioul: field.sioul
                theme: field.theme
                kind: field.value
                about: field.hint
            }
        }
    }

    // Mail's topics (TopicsSettings.qml): the list, their seeds and rules, the groups Sioul noticed.
    Loader {
        active: field.setting.kind === "topics"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            TopicsSettings {
                sioul: field.sioul
                theme: field.theme
                about: field.hint
            }
        }
    }

    // The agendas (AgendasSetup.qml) and the matrix of conflicts (ConflictMatrix.qml), Agenda ⚙'s
    // own blocks (several agendas); their sentence said first there, once.
    Loader {
        active: field.setting.kind === "agendas"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            AgendasSetup {
                sioul: field.sioul
                theme: field.theme
                about: field.hint
                onAvailabilityAsked: field.goTo("availability")
                onGoAsked: (address, hint) => {
                    field.doorPressed()
                    field.sioul.reminderOpened("", address, hint)
                }
            }
        }
    }
    // The lists that take tasks alone (TaskListsSetup.qml), Tasks ⚙'s own block, each with its properties.
    Loader {
        active: field.setting.kind === "tasklists"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            TaskListsSetup {
                sioul: field.sioul
                theme: field.theme
                about: field.hint
                onGoAsked: (address, hint) => {
                    field.doorPressed()
                    field.sioul.reminderOpened("", address, hint)
                }
            }
        }
    }
    // The address books (AddressBooksSetup.qml), Contacts ⚙'s own block (wave D): its sentence said first there, once.
    Loader {
        active: field.setting.kind === "addressbooks"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            AddressBooksSetup {
                sioul: field.sioul
                theme: field.theme
                about: field.hint
            }
        }
    }
    // The map's search service, Contacts ⚙'s own block under its heading (mapsearch.rs): what it
    // does said first, then what is asked now, then its address in a field, OpenStreetMap's and
    // None after it. One setting for the contacts' map and the lookups alike; it travels with the settings.
    Loader {
        active: field.setting.kind === "mapsearch"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
                id: search

                readonly property string value: field.setting.kind === "mapsearch" ? String(field.value) : ""
                readonly property bool off: search.value.toLowerCase() === "none"
                readonly property string host: search.value.replace(/^https:\/\//, "").split(/[\/?#]/)[0]

                spacing: 8

                Label {
                    visible: text !== ""
                    Layout.fillWidth: true
                    text: field.hint
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: field.theme.text
                }
                Label {
                    objectName: "mapSearchNow"
                    Layout.fillWidth: true
                    text: search.off ? field.sioul.text("map-search-off-now") : field.sioul.textWith("map-search-now", "host", search.host)
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.weight: Font.DemiBold
                    color: field.theme.text
                }
                FormField {
                    // Saved when left (`editingFinished`): its words never hold the page (PageKeeper.qml).
                    readonly property bool typedKept: true

                    objectName: "mapSearchField"
                    Layout.fillWidth: true
                    given: [search.off ? "" : search.value]
                    placeholderText: "https://…"
                    inputMethodHints: Qt.ImhUrlCharactersOnly | Qt.ImhNoAutoUppercase
                    Accessible.name: field.setting.label
                    onEditingFinished: {
                        const typed = text.trim()
                        if (typed !== "" && typed !== search.value)
                            field.save(field.setting.key, typed, field.value)
                    }
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: 6

                    Repeater {
                        model: field.setting.kind === "mapsearch" ? field.setting.choices : []

                        delegate: Button {
                            required property var modelData
                            required property int index

                            objectName: "mapSearchChoice" + index
                            text: field.theme.plain(modelData.label)
                            enabled: !field.same(modelData.value, field.value)
                            onClicked: field.save(field.setting.key, modelData.value, field.value)
                        }
                    }
                }
            }
        }
    }
    // The changes to many contacts of the last thirty days (ContactBatches.qml), under their own heading.
    Loader {
        active: field.setting.kind === "contactbatches"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ContactBatches {
                sioul: field.sioul
                theme: field.theme
            }
        }
    }
    // Your availability (AvailabilitySetup.qml), below your agendas: its sentence said first there, once.
    Loader {
        active: field.setting.kind === "availability"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            AvailabilitySetup {
                sioul: field.sioul
                theme: field.theme
                about: field.hint
            }
        }
    }
    // Children's events (ChildrenEvents.qml), once an agenda is a child's, under their own heading.
    Loader {
        id: childrenEvents

        // What it holds, once made.
        readonly property var made: childrenEvents.item

        active: field.setting.kind === "childrenevents"
        visible: active && !!childrenEvents.made && childrenEvents.made.any
        Layout.fillWidth: true

        sourceComponent: Component {
            ChildrenEvents {
                sioul: field.sioul
                theme: field.theme
            }
        }
    }
    // The copies set aside before each removal (RemovedCopies.qml), while one is kept, under their own heading.
    Loader {
        id: removedCopies

        // What it holds, once made.
        readonly property var made: removedCopies.item

        active: field.setting.kind === "removedcopies"
        visible: active && !!removedCopies.made && removedCopies.made.any
        Layout.fillWidth: true

        sourceComponent: Component {
            RemovedCopies {
                sioul: field.sioul
                theme: field.theme
            }
        }
    }
    Loader {
        active: field.setting.kind === "conflicts"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ConflictMatrix {
                sioul: field.sioul
                theme: field.theme
                about: field.hint
            }
        }
    }

    // The mail filters: the list, each in words, its editor (MailFilters.qml); their sentence said first there.
    Loader {
        active: field.setting.kind === "filters"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            MailFilters {
                sioul: field.sioul
                theme: field.theme
                about: field.hint
            }
        }
    }

    // On or off. Saved, the rows are read again; refused, the switch says the
    // setting as it stayed (a click leaves its own tick otherwise).
    Loader {
        active: field.setting.kind === "bool"
        visible: active

        sourceComponent: Component {
            Switch {
                id: onOff

                objectName: "settingSwitch"
                checked: field.value === true
                Accessible.name: field.setting.label
                onToggled: {
                    field.save(field.setting.key, checked, field.value)
                    onOff.checked = Qt.binding(() => field.value === true)
                }
            }
        }
    }

    // A number.
    Loader {
        active: field.setting.kind === "int"
        visible: active

        sourceComponent: Component {
            RowLayout {
                spacing: 6

                SpinBox {
                    from: field.setting.min
                    to: field.setting.max
                    stepSize: field.setting.step
                    editable: true
                    value: field.setting.kind === "int" ? field.value : 0
                    Accessible.name: field.setting.label
                    onValueModified: field.save(field.setting.key, value, field.value)
                }
                Label {
                    text: field.setting.unit
                    textFormat: Text.PlainText
                    color: field.theme.muted
                }
            }
        }
    }

    // A number with decimals.
    Loader {
        active: field.setting.kind === "float"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            RowLayout {
                spacing: 8

                Slider {
                    id: slider

                    Layout.fillWidth: true
                    from: field.setting.min
                    to: field.setting.max
                    stepSize: field.setting.step
                    snapMode: Slider.SnapAlways
                    value: field.setting.kind === "float" ? field.value : 0
                    Accessible.name: field.setting.label
                    onPressedChanged: {
                        if (!pressed)
                            field.save(field.setting.key, Math.round(value * 100) / 100, field.value)
                    }
                    Keys.onReleased: field.save(field.setting.key, Math.round(value * 100) / 100, field.value)
                }
                // A share as a percentage ("95%", "95 %"), else the number and its unit.
                Label {
                    text: field.setting.unit === "%" ? field.sioul.textWith("spam-percent", "n", String(Math.round(slider.value * 100))) : slider.value.toLocaleString(Qt.locale(field.sioul.text("qt-locale")), "f", field.setting.step < 1 ? 1 : 0) + " " + field.setting.unit
                    textFormat: Text.PlainText
                    color: field.theme.text
                }
            }
        }
    }

    // What a source is for: work, your admin, leisure; any of them together,
    // on more lines when the screen is narrow.
    Loader {
        active: field.setting.kind === "areas"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            AreaSwitches {
                sioul: field.sioul
                value: field.setting.kind === "areas" ? String(field.value) : ""
                onPicked: value => field.save(field.setting.key, value, field.value)
            }
        }
    }

    // Some of a list, each ticked or not: the projects the Porch shows, one
    // per line; the words' languages and countries, side by side.
    Loader {
        active: field.setting.kind === "picks"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            Flow {
                id: picks

                readonly property var on: field.setting.kind === "picks" ? field.value : []
                readonly property bool lines: field.setting.key === "porch.projects"

                spacing: picks.lines ? 0 : 12

                Repeater {
                    model: field.setting.kind === "picks" ? field.setting.choices : []

                    delegate: CheckBox {
                        id: pick

                        required property var modelData

                        width: picks.lines ? picks.width : implicitWidth
                        text: field.theme.plain(pick.modelData.label)
                        checked: picks.on.indexOf(pick.modelData.value) >= 0
                        onToggled: {
                            field.save(field.setting.key, field.setting.choices.map(c => c.value).filter(v => v === pick.modelData.value ? pick.checked : picks.on.indexOf(v) >= 0), field.value)
                            pick.checked = Qt.binding(() => picks.on.indexOf(pick.modelData.value) >= 0)
                        }
                    }
                }
            }
        }
    }

    // A few choices as buttons side by side: a preset that sets several settings at once
    // (« Sobre », « Détaillé »), the one the value names lit, none once one of them changed.
    Loader {
        active: field.setting.kind === "segments"
        visible: active

        sourceComponent: Component {
            Row {
                spacing: 4

                Repeater {
                    model: field.setting.kind === "segments" ? field.setting.choices : []

                    delegate: Button {
                        id: segment

                        required property var modelData

                        objectName: "segment:" + segment.modelData.value
                        text: field.theme.plain(segment.modelData.label)
                        checkable: true
                        checked: field.same(segment.modelData.value, field.value)
                        Accessible.name: field.setting.label + ", " + segment.text
                        onClicked: {
                            field.save(field.setting.key, segment.modelData.value, field.value)
                            segment.checked = Qt.binding(() => field.same(segment.modelData.value, field.value))
                        }
                    }
                }
            }
        }
    }

    // One of a few.
    Loader {
        active: field.setting.kind === "choice"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            PlainComboBox {
                model: field.setting.kind === "choice" ? field.setting.choices.map(c => field.theme.plain(c.label)) : []
                currentIndex: field.setting.kind === "choice" ? Math.max(0, field.setting.choices.findIndex(c => field.same(c.value, field.value))) : -1
                // Calendars, lists and address books: where each is kept, its icon beside it.
                whereKept: field.setting.places || []
                Accessible.name: field.setting.label
                onActivated: index => field.save(field.setting.key, field.setting.choices[index].value, field.value)
            }
        }
    }

    // Text, a line or several.
    Loader {
        active: field.setting.kind === "text"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            FormField {
                // Saved when left (`editingFinished`): its words never hold the page (PageKeeper.qml).
                readonly property bool typedKept: true

                given: [field.setting.kind === "text" ? field.value : ""]
                Accessible.name: field.setting.label
                onEditingFinished: {
                    if (text !== field.value)
                        field.save(field.setting.key, text, field.value)
                }
            }
        }
    }
    Loader {
        active: field.setting.kind === "long"
        visible: active
        Layout.fillWidth: true
        Layout.preferredHeight: 90

        sourceComponent: Component {
            ScrollView {
                FormArea {
                    id: longText

                    // Saved when left (`editingFinished`): its words never hold the page (PageKeeper.qml).
                    readonly property bool typedKept: true

                    given: [field.setting.kind === "long" ? field.value : ""]
                    wrapMode: TextArea.Wrap
                    Accessible.name: field.setting.label

                    // A field shows where it is: a border, darker when it has the focus.
                    background: Rectangle {
                        color: field.theme.field
                        radius: field.theme.radius
                        border.color: longText.activeFocus ? field.theme.focusEdge : field.theme.edge
                        border.width: longText.activeFocus ? 2 : 1
                    }
                    onEditingFinished: {
                        if (text !== field.value)
                            field.save(field.setting.key, text, field.value)
                    }
                }
            }
        }
    }

    // A folder; or, for a row that offers a few named places beside a folder (`choices`:
    // where care invoices go, « as the others » or « nowhere »), one of them or a folder of
    // yours, the folder's line shown only then.
    Loader {
        active: field.setting.kind === "folder"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
            spacing: 6

            PlainComboBox {
                id: folderPick

                // The named places, and which one the value is (-1: a folder of yours).
                readonly property var named: field.setting.kind === "folder" ? field.setting.choices || [] : []
                readonly property int at: folderPick.named.findIndex(c => field.same(c.value, field.value))

                objectName: "settingFolderChoice"
                visible: folderPick.named.length > 0
                Layout.fillWidth: true
                model: folderPick.named.map(c => field.theme.plain(c.label)).concat([field.sioul.text("set-folder-yours")])
                currentIndex: folderPick.at >= 0 ? folderPick.at : folderPick.named.length
                Accessible.name: field.setting.label
                onActivated: index => {
                    if (index < folderPick.named.length) {
                        field.save(field.setting.key, folderPick.named[index].value, field.value)
                        return
                    }
                    // A folder of yours: chosen in the system's chooser; cancelled, the row says what it said.
                    folderPick.currentIndex = Qt.binding(() => folderPick.at >= 0 ? folderPick.at : folderPick.named.length)
                    folderRow.choose()
                }
            }
            RowLayout {
                id: folderRow

                // A folder chosen in Sioul's own browser (FolderBrowser.qml), on Android.
                function browse() {
                    if (browser.item === null)
                        browser.setSource("FolderBrowser.qml", { sioul: field.sioul, theme: field.theme })
                    browser.made.begin(folderField.text)
                }
                // The system's chooser, or on Android Sioul's own.
                function choose() {
                    if (Qt.platform.os === "android")
                        folderRow.browse()
                    else
                        folderDialog.open()
                }

                objectName: "settingFolderLine"
                visible: folderPick.named.length === 0 || folderPick.at < 0
                Layout.fillWidth: true
                spacing: 6

                FormField {
                    id: folderField

                    // Saved when left (`editingFinished`): its words never hold the page (PageKeeper.qml).
                    readonly property bool typedKept: true

                    Layout.fillWidth: true
                    given: [field.setting.kind === "folder" ? field.value : ""]
                    Accessible.name: field.setting.label
                    onEditingFinished: {
                        if (text !== field.value)
                            field.save(field.setting.key, text, field.value)
                    }
                }
                Button {
                    implicitWidth: implicitContentWidth + leftPadding + rightPadding
                    text: field.sioul.text("ui-choose")
                    onClicked: folderRow.choose()

                    // On Android, Sioul's own browser (FolderBrowser.qml): the system's picker refuses the phone's storage.
                    Loader {
                        id: browser

                        // What it holds, once made.
                        readonly property var made: browser.item
                    }
                    Connections {
                        target: browser.item

                        function onChosen(path) {
                            field.save(field.setting.key, path, field.value)
                        }
                    }

                    FolderDialog {
                        id: folderDialog

                        // On Windows the address is file:///C:/…: its path is C:/…, not /C:/…;
                        // on Android, a folder of the phone's storage (Theme.localPath).
                        onAccepted: {
                            const path = field.theme.localPath(selectedFolder)
                            if (path === "")
                                field.sioul.status = field.sioul.text("folder-not-on-device")
                            else
                                field.save(field.setting.key, path, field.value)
                        }
                    }
                }
            }
            // A folder of yours inside Sioul's own: sealed with the rest, which other programs
            // no longer read; what is gained and what is lost (docs/store.md, "Your folders inside Sioul's").
            Label {
                objectName: "settingFolderSealed"
                readonly property string said: field.setting.kind === "folder" && typeof field.sioul.folderSealed === "function" ? field.sioul.folderSealed(field.value) : ""

                visible: said !== ""
                Layout.fillWidth: true
                text: said
                textFormat: Text.PlainText
                wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                lineHeight: 1.25
                color: field.theme.text
            }
            }
        }
    }

    // A time zone: this device's own, followed, or another found by its name.
    Loader {
        active: field.setting.kind === "zone"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
                id: zoneRow

                // "Another time zone…" chosen and none picked yet; or one picked.
                property bool asked: false
                readonly property bool other: zoneRow.asked || field.setting.kind === "zone" && field.value !== ""

                spacing: 4

                PlainComboBox {
                    objectName: "settingZone"
                    Layout.fillWidth: true
                    model: field.setting.kind === "zone" ? [field.setting.choices[0].label, field.sioul.text("zone-other")].map(t => field.theme.plain(t)) : []
                    currentIndex: zoneRow.other ? 1 : 0
                    Accessible.name: field.setting.label
                    onActivated: index => {
                        zoneRow.asked = index === 1
                        if (index === 0 && field.value !== "")
                            field.save(field.setting.key, "", field.value)
                    }
                }
                ZonePicker {
                    visible: zoneRow.other
                    Layout.fillWidth: true
                    sioul: field.sioul
                    theme: field.theme
                    zone: field.setting.kind === "zone" ? field.value : ""
                    onPicked: name => field.save(field.setting.key, name, field.value)
                }
            }
        }
    }

    // A font family: the desktop's first.
    Loader {
        active: field.setting.kind === "font"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            PlainComboBox {
                readonly property var families: [""].concat(Qt.fontFamilies())

                model: field.setting.kind === "font" ? families.map(f => f === "" ? field.sioul.text("set-font-desktop") : field.theme.plain(f)) : []
                currentIndex: field.setting.kind === "font" ? Math.max(0, families.indexOf(field.value)) : -1
                Accessible.name: field.setting.label
                onActivated: index => field.save(field.setting.key, families[index], field.value)
            }
        }
    }

    // Minutes per weekday.
    Loader {
        active: field.setting.kind === "week"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            GridLayout {
                columns: 2
                columnSpacing: 10
                rowSpacing: 2

                Repeater {
                    model: field.setting.kind === "week" ? 7 : 0

                    delegate: RowLayout {
                        id: day

                        required property int index

                        spacing: 6

                        Label {
                            Layout.preferredWidth: 46
                            text: field.sioul.text("weekday-" + (day.index + 1))
                            elide: Text.ElideRight
                            color: field.theme.muted
                        }
                        SpinBox {
                            from: 0
                            to: 600
                            stepSize: 15
                            editable: true
                            value: field.value[day.index]
                            Accessible.name: field.sioul.text("weekday-" + (day.index + 1))
                            onValueModified: {
                                const week = field.value.slice()
                                week[day.index] = value
                                field.save(field.setting.key, week, field.value)
                            }
                        }
                    }
                }
            }
        }
    }

    // A week of hours: each day on or off, with one range of hours or
    // several (09:00–12:00 and 14:00–17:00, a lunch between), each changed or
    // taken away on its own; the other days and ranges are always kept.
    Loader {
        active: field.setting.kind === "windows"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            GridLayout {
                id: week

                // The day's ranges as saved, in order, each with its place in the list.
                function rangesOf(day) {
                    if (field.setting.kind !== "windows")
                        return []
                    return field.value.map((w, at) => ({ at: at, day: w.day.toLowerCase(), start: w.start, end: w.end || "", place: w.place || "" })).filter(w => w.day === day).sort((a, b) => a.start.localeCompare(b.start))
                }

                function sorted(all) {
                    return all.sort((a, b) => field.weekdays.indexOf(a.day.toLowerCase()) - field.weekdays.indexOf(b.day.toLowerCase()) || a.start.localeCompare(b.start))
                }

                // A day switched on (09:00–17:00) or off (every range of it goes).
                function setDay(day, on) {
                    const rest = field.value.filter(w => w.day.toLowerCase() !== day)
                    field.save(field.setting.key, week.sorted(on ? rest.concat([{ day: day, start: "09:00", end: "17:00", minutes: 0 }]) : rest), field.value)
                }

                // What each range is known by while its times change, as {said, name}: its row
                // follows it when its new start puts it after another one, and the end typed next
                // is its own.
                readonly property var names: []
                property int named: 0
                function saidOf(range) {
                    return range.day.toLowerCase() + " " + range.start + " " + (range.end || "")
                }
                function nameOf(range) {
                    const said = week.saidOf(range)
                    let one = week.names.find(n => n.said === said)
                    if (one === undefined) {
                        one = { said: said, name: ++week.named }
                        week.names.push(one)
                    }
                    return one.name
                }

                // One range changed, the day's others kept.
                function setRange(at, start, end) {
                    const all = field.value.slice()
                    const one = week.names.find(n => n.said === week.saidOf(all[at]))
                    const said = week.saidOf({ day: all[at].day, start: start, end: end })
                    if (one !== undefined && week.names.every(n => n.said !== said))
                        one.said = said
                    all[at] = Object.assign({}, all[at], { start: start, end: end, minutes: 0 })
                    field.save(field.setting.key, week.sorted(all), field.value)
                }

                // Where one range is usually spent ("" unsaid), offered once a place is declared.
                readonly property var places: field.setting.kind === "windows" ? field.setting.choices || [] : []
                function setPlace(at, place) {
                    const all = field.value.slice()
                    all[at] = Object.assign({}, all[at], { place: place })
                    field.save(field.setting.key, all, field.value)
                }

                // What an hour's field says: "24:00" ends a day; "" when it does not read, never written.
                function hourOf(entry): string {
                    return entry.clock !== "" ? entry.clock : entry.end && /^\s*24\D?00\s*$/.test(entry.text) ? "24:00" : ""
                }

                // Another range, an hour after the day's last one ends.
                function addRange(day) {
                    const ranges = week.rangesOf(day)
                    const last = ranges.length > 0 && ranges[ranges.length - 1].end.length === 5 ? ranges[ranges.length - 1].end : "12:00"
                    const hour = Math.min(Number(last.slice(0, 2)) + 1, 21)
                    const pad = n => (n < 10 ? "0" : "") + n
                    field.save(field.setting.key, week.sorted(field.value.concat([{ day: day, start: pad(hour) + last.slice(2), end: pad(hour + 2) + last.slice(2), minutes: 0 }])), field.value)
                }

                function removeRange(at) {
                    field.save(field.setting.key, field.value.filter((w, i) => i !== at), field.value)
                }

                columns: 4
                columnSpacing: 8
                rowSpacing: 2

                Repeater {
                    model: field.setting.kind === "windows" ? field.weekdays : []

                    delegate: RowLayout {
                        id: weekday

                        required property string modelData
                        required property int index
                        readonly property var ranges: week.rangesOf(weekday.modelData)

                        Layout.columnSpan: 4
                        spacing: 8

                        CheckBox {
                            // Narrower on a phone: a day's two times and its « + » keep within the screen
                            // (the real profile's review of 24 December 2026: the end time cut at the edge).
                            Layout.preferredWidth: field.theme.compact ? 104 : 130
                            Layout.alignment: Qt.AlignTop
                            text: field.sioul.text("weekday-" + (weekday.index + 1))
                            checked: weekday.ranges.length > 0
                            onToggled: week.setDay(weekday.modelData, checked)
                        }
                        Flow {
                            Layout.fillWidth: true
                            spacing: 12

                            KeptRows {
                                id: rangeRows

                                list: weekday.ranges
                                keyOf: range => week.nameOf(range)

                                delegate: Column {
                                    id: range

                                    required property int rowKey
                                    readonly property var modelData: rangeRows.entry(range.rowKey)

                                    spacing: 2

                                    Row {
                                        id: bounds

                                        spacing: 4

                                        ClockField {
                                            id: from

                                            theme: field.theme
                                            sioul: field.sioul
                                            given: [range.modelData.start]
                                            Accessible.name: field.sioul.text("weekday-" + (weekday.index + 1))
                                            onEditingFinished: {
                                                const start = week.hourOf(from)
                                                if (start !== "" && start !== range.modelData.start)
                                                    week.setRange(range.modelData.at, start, week.hourOf(to) || range.modelData.end)
                                            }
                                        }
                                        Label {
                                            anchors.verticalCenter: parent.verticalCenter
                                            text: "–"
                                            color: field.theme.muted
                                        }
                                        ClockField {
                                            id: to
                                            // An end: Up stops at 23:55 (ClockField's `end`).
                                            end: true

                                            theme: field.theme
                                            sioul: field.sioul
                                            given: [range.modelData.end]
                                            Accessible.name: field.sioul.text("weekday-" + (weekday.index + 1))
                                            onEditingFinished: {
                                                const end = week.hourOf(to)
                                                if (end !== "" && end !== range.modelData.end)
                                                    week.setRange(range.modelData.at, week.hourOf(from) || range.modelData.start, end)
                                            }
                                        }
                                        RemoveButton {
                                            visible: weekday.ranges.length > 1
                                            what: field.sioul.text("hours-range-remove")
                                            onClicked: week.removeRange(range.modelData.at)
                                        }
                                    }
                                    ClockWrong {
                                        width: Math.min(implicitWidth, bounds.width)
                                        fields: [from, to]
                                        theme: field.theme
                                    }
                                    // Where it is usually spent (docs/tasks.md, "Where a task can be done").
                                    PlainComboBox {
                                        id: spent

                                        readonly property int at: week.places.findIndex(c => c.value === range.modelData.place)

                                        objectName: "hoursPlace"
                                        visible: week.places.length > 0
                                        width: Math.max(bounds.width, 160)
                                        model: week.places.map(c => field.theme.plain(c.label))
                                        currentIndex: spent.at
                                        displayText: spent.at < 0 ? range.modelData.place : spent.currentText
                                        Accessible.name: field.sioul.text("hours-range-place")
                                        onActivated: index => {
                                            if (week.places[index].value !== range.modelData.place)
                                                week.setPlace(range.modelData.at, week.places[index].value)
                                        }
                                    }
                                }
                            }
                            ToolButton {
                                visible: weekday.ranges.length > 0
                                text: "+"
                                Accessible.name: field.sioul.text("hours-range-add")
                                ToolTip.visible: hovered
                                ToolTip.text: field.sioul.text("hours-range-add")
                                onClicked: week.addRange(weekday.modelData)
                            }
                        }
                    }
                }
            }
        }
    }

    // Names, each renamed in place or taken away: kinds of task (new ones
    // added below), categories (taken off every task, after a second word).
    Loader {
        active: field.setting.kind === "kinds" || field.setting.kind === "categories"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
                spacing: 2

                KeptRows {
                    id: nameRows

                    keyOf: one => one.id
                    list: field.setting.kind === "kinds" || field.setting.kind === "categories" ? field.value : []

                    delegate: RowLayout {
                        id: named

                        required property int rowKey
                        readonly property var modelData: nameRows.entry(named.rowKey)
                        property bool asking: false

                        Layout.fillWidth: true
                        spacing: 6

                        FormField {
                            // Saved when left (`editingFinished`): its words never hold the page (PageKeeper.qml).
                            readonly property bool typedKept: true

                            Layout.fillWidth: true
                            given: [named.modelData.label]
                            // A name that cannot change (its `locked`, said): greyed, with why.
                            enabled: !named.modelData.locked
                            ToolTip.visible: !enabled && hovered
                            ToolTip.text: field.theme.plain(named.modelData.locked || "")
                            Accessible.name: field.setting.label
                            onEditingFinished: {
                                const name = text.trim()
                                if (name !== "" && name !== named.modelData.label)
                                    field.save(field.setting.key, { from: named.modelData.id, to: name }, field.value)
                            }
                        }
                        Label {
                            visible: (named.modelData.detail || "") !== ""
                            text: named.modelData.detail || ""
                            textFormat: Text.PlainText
                            font.pixelSize: 12
                            color: field.theme.muted
                        }
                        RemoveButton {
                            visible: !named.asking
                            enabled: !named.modelData.locked
                            what: field.sioul.text("ui-delete")
                            onClicked: {
                                if (field.setting.kind === "kinds")
                                    field.save(field.setting.key, { from: named.modelData.id, to: "" }, field.value)
                                else
                                    named.asking = true
                            }
                        }
                        Button {
                            visible: named.asking
                            text: field.sioul.text("set-task-categories-remove")
                            onClicked: field.save(field.setting.key, { from: named.modelData.id, to: "" }, field.value)
                        }
                        Button {
                            visible: named.asking
                            flat: true
                            text: field.sioul.text("ui-cancel")
                            onClicked: named.asking = false
                        }
                    }
                }
                RowLayout {
                    visible: field.setting.kind === "kinds"
                    Layout.fillWidth: true
                    spacing: 6

                    TextField {
                        id: newName

                        Layout.fillWidth: true
                        placeholderText: field.sioul.text("set-task-kinds-new")
                        onAccepted: addName.clicked()
                    }
                    Button {
                        id: addName

                        enabled: newName.text.trim() !== ""
                        text: field.sioul.text("ui-add")
                        onClicked: {
                            field.save(field.setting.key, { from: "", to: newName.text.trim() }, field.value)
                            newName.clear()
                        }
                    }
                }
            }
        }
    }

    // Vacations and holidays (18 November 2026): your vacations, from a day to another, a
    // word and a kind on them (vacation, sick leave, other); then each calendar of holidays
    // with its switch, and a door to subscribe to one (VacationsCalendars.qml).
    Loader {
        active: field.setting.kind === "timeoff"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
                id: vacations

                readonly property var kinds: ["vacation", "sick", "other"]

                spacing: 4

                Repeater {
                    model: field.setting.kind === "timeoff" ? field.value : []

                    delegate: RowLayout {
                        id: off

                        required property var modelData
                        required property int index

                        Layout.fillWidth: true
                        spacing: 6

                        // On a phone its word goes to the next line rather than out of sight.
                        Label {
                            objectName: "vacationLine"
                            Layout.fillWidth: true
                            Layout.preferredWidth: 0
                            text: off.modelData.from + " → " + off.modelData.until + "  ·  " + field.sioul.text("vacations-kind-" + (vacations.kinds.indexOf(off.modelData.kind || "") > 0 ? off.modelData.kind : "vacation")) + (off.modelData.label ? "  ·  " + off.modelData.label : "")
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: field.theme.text
                        }
                        RemoveButton {
                            what: field.sioul.text("ui-delete")
                            onClicked: field.save(field.setting.key, field.value.filter((w, i) => i !== off.index), field.value)
                        }
                    }
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: 6

                    DateField {
                        id: offFrom

                        objectName: "vacationFrom"
                        theme: field.theme
                        sioul: field.sioul
                        pickLabel: field.sioul.text("things-from")
                    }
                    Label {
                        height: offFrom.height
                        verticalAlignment: Text.AlignVCenter
                        text: "→"
                        color: field.theme.muted
                    }
                    DateField {
                        id: offUntil

                        objectName: "vacationUntil"
                        theme: field.theme
                        sioul: field.sioul
                        pickLabel: field.sioul.text("things-to")
                    }
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: 6

                    TextField {
                        id: offLabel

                        objectName: "vacationLabel"
                        width: Math.min(260, vacations.width)
                        placeholderText: field.sioul.text("set-time-off-label")
                    }
                    PlainComboBox {
                        id: offKind

                        objectName: "vacationKind"
                        width: 170
                        model: vacations.kinds.map(k => field.sioul.text("vacations-kind-" + k))
                        Accessible.name: field.sioul.text("vacations-kind")
                    }
                    Button {
                        objectName: "vacationAdd"
                        text: field.sioul.text("set-time-off-add")
                        enabled: offFrom.date !== "" && offFrom.settled() && offUntil.date !== "" && offUntil.settled()
                        onClicked: {
                            const kind = vacations.kinds[offKind.currentIndex]
                            field.save(field.setting.key, field.value.concat([{ from: offFrom.date, until: offUntil.date, label: offLabel.text, kind: kind === "vacation" ? "" : kind }]), field.value)
                            offFrom.date = ""
                            offUntil.date = ""
                            offLabel.text = ""
                            offKind.currentIndex = 0
                        }
                    }
                }
                VacationsCalendars {
                    Layout.fillWidth: true
                    Layout.topMargin: 8
                    sioul: field.sioul
                    theme: field.theme
                }
            }
        }
    }

    // Addresses and @domains, or words: side by side, each with its ×.
    Loader {
        active: field.setting.kind === "senders" || field.setting.kind === "words"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
                spacing: 6

                Flow {
                    Layout.fillWidth: true
                    spacing: 6

                    Repeater {
                        model: field.setting.kind === "senders" || field.setting.kind === "words" ? field.value : []

                        delegate: Rectangle {
                            id: entry

                            required property string modelData

                            implicitWidth: Math.min(entryRow.implicitWidth + 10, field.width)
                            implicitHeight: entryRow.implicitHeight
                            radius: field.theme.radius
                            color: field.theme.button

                            RowLayout {
                                id: entryRow

                                anchors.fill: parent
                                anchors.leftMargin: 10
                                spacing: 0

                                // An address or a domain, as a message gave it: plain text.
                                Label {
                                    Layout.fillWidth: true
                                    Layout.maximumWidth: field.width - 50
                                    text: entry.modelData
                                    textFormat: Text.PlainText
                                    elide: Text.ElideMiddle
                                    color: field.theme.text
                                }
                                RemoveButton {
                                    implicitHeight: 28
                                    implicitWidth: 28
                                    what: field.sioul.text("ui-delete") + " " + entry.modelData
                                    onClicked: field.save(field.setting.key, field.value.filter(e => e !== entry.modelData), field.value)
                                }
                            }
                        }
                    }
                }
                TextField {
                    // The addresses named as your contacts are read and removed, never added to (review C1);
                    // so are the senders whose pictures load, added from a message they signed (review S8).
                    visible: field.setting.key !== "neutral" && field.setting.key !== "mail.images_from"
                    Layout.fillWidth: true
                    // The four lists take numbers too; the senders you let in, addresses only. The gathered notices' times are times.
                    placeholderText: field.sioul.text(field.setting.key === "reminders.gathered" ? "set-times-add" : field.setting.kind === "words" ? "set-words-add" : field.setting.key === "known" ? "set-senders-add" : "set-senders-add-number")
                    onAccepted: {
                        if (text.trim() === "")
                            return
                        field.save(field.setting.key, field.value.concat([text.trim()]), field.value)
                        clear()
                    }
                }
            }
        }
    }

    // A secret for the keyring: typed, never shown again.
    Loader {
        active: field.setting.kind === "secret"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
                id: secretBox

                // Its words: the AI's key.
                readonly property string words: "set-ai-key"

                spacing: 4

                Label {
                    Layout.fillWidth: true
                    text: field.value === true ? field.sioul.text(secretBox.words + "-kept") : field.sioul.text(secretBox.words + "-none")
                    wrapMode: Text.Wrap
                    color: field.value === true ? field.theme.accent : field.theme.muted
                }
                RowLayout {
                    Layout.fillWidth: true

                    PasswordField {
                        id: secretField

                        Layout.fillWidth: true
                        sioul: field.sioul
                        placeholderText: field.theme.plain(field.setting.label)
                        Accessible.name: field.setting.label
                        onAccepted: if (keepSecret.enabled) keepSecret.clicked()
                    }
                    Button {
                        id: keepSecret

                        text: field.sioul.text("set-ai-key-keep")
                        enabled: secretField.text.trim() !== ""
                        onClicked: {
                            field.save(field.setting.key, secretField.text, field.value)
                            secretField.clear()
                        }
                    }
                }
                Button {
                    visible: field.value === true
                    implicitWidth: implicitContentWidth + leftPadding + rightPadding
                    flat: true
                    text: field.sioul.text(secretBox.words + "-forget")
                    onClicked: field.save(field.setting.key, "", field.value)
                }
            }
        }
    }

    // A project's mail: its rules as blocks (ProjectMail.qml), edited here and on the Rules page alike.
    Loader {
        active: field.setting.kind === "routes"
        visible: active
        Layout.fillWidth: true

        sourceComponent: ProjectMail {
            sioul: field.sioul
            theme: field.theme
            project: field.setting.key.replace(/^project\./, "").replace(/\.routes$/, "")
        }
    }

    Label {
        // The blocks say their sentence first themselves.
        visible: text !== "" && field.setting.kind !== "routes" && field.setting.kind !== "spam" && field.setting.kind !== "filters" && field.setting.kind !== "agendas" && field.setting.kind !== "tasklists" && field.setting.kind !== "childrenevents" && field.setting.kind !== "removedcopies" && field.setting.kind !== "addressbooks" && field.setting.kind !== "availability" && field.setting.kind !== "conflicts" && field.setting.kind !== "topics" && field.setting.kind !== "taglooks" && field.setting.kind !== "envelopes" && field.setting.kind !== "leavespam" && field.setting.kind !== "invoicing" && field.setting.kind !== "needs" && field.setting.kind !== "foryou" && field.setting.kind !== "textssending" && field.setting.kind !== "mapsearch"
        Layout.fillWidth: true
        text: field.setting.kind === "note" ? "" : field.hint
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.pixelSize: 13
        lineHeight: 1.25
        color: field.theme.muted
    }
}
