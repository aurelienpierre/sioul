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
    // Sioul's backend (backend.rs): its words in your language and what it does.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The days of a week, in the order the office hours and windows are listed.
    readonly property var weekdays: ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"]

    // `shown`: the value the row showed, what its change is set over the files
    // from (`changeSetting`), so that what another device added meanwhile stays.
    signal save(string key, var value, var shown)
    // Another row of the panel asked for (a calendar of busy blocks opens Your availability).
    signal goTo(string key)
    // A project's route asks for its form of a task made of each message
    // (RouteTask.qml): its switch turned on, or its Change… (`route` as its row has it).
    signal routeTask(var route)
    // What the panel shows changed behind its back (lists left, the vault locked): its rows read again.
    signal changedElsewhere()
    // The vault's state as the card that holds a "vault" row reads it ("locked", "unlocked"),
    // read again by the card at each change; "" where no card says it.
    property string vaultState: ""
    // The vault's Unlock pressed: the card that shows it opens its dialog (VaultCard.qml).
    signal unlockAsked()

    // Nothing drawn at all: the row that leaves the lists of the mail you called spam while
    // there are none (its panel then shows no frame for it, SettingsPanel.qml).
    readonly property bool blank: field.setting.kind === "leavespam" && !(leaveSpam.item !== null && leaveSpam.item.found.count > 0)

    // Whether two values are the same, compared as JSON.
    function same(a, b) {
        return JSON.stringify(a) === JSON.stringify(b)
    }

    spacing: 3

    Label {
        // A block under a heading of its own (the panel's Section) says no title again.
        visible: field.setting.kind !== "note" && field.setting.kind !== "filters" && field.setting.kind !== "action" && field.setting.kind !== "leavespam" && field.setting.kind !== "invoicing" && field.setting.kind !== "needs" && field.setting.kind !== "textssending" && field.setting.kind !== "addressbooks" && field.setting.kind !== "contactbatches" && field.setting.kind !== "mapsearch"
        Layout.fillWidth: true
        text: field.setting.label
        textFormat: Text.PlainText
        font.weight: Font.DemiBold
        wrapMode: Text.Wrap
        color: field.theme.text
    }

    // Nothing to change: what a lane holds, then how mail lands there.
    Label {
        visible: field.setting.kind === "note"
        Layout.fillWidth: true
        text: field.setting.label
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
                onClicked: field.save(field.setting.key, true, field.setting.value)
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
                readonly property var chosen: field.setting.value || []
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

                        Label {
                            Layout.preferredWidth: radios.narrow ? -1 : radios.nameWidth
                            Layout.topMargin: radios.narrow ? 6 : 0
                            text: radioRow.modelData.label
                            textFormat: Text.PlainText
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
                                            field.save(field.setting.key + "." + radioRow.modelData.value, radio.modelData.value, field.setting.value)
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
                about: field.setting.help
            }
        }
    }

    // Leaving the lists of the mail you called spam (LeaveSpam.qml): a row when there are
    // some, and with no list left yet the section's title, which the panel then shows none of.
    Loader {
        id: leaveSpam

        active: field.setting.kind === "leavespam"
        visible: active && item !== null && item.found.count > 0
        Layout.fillWidth: true

        sourceComponent: Component {
            LeaveSpam {
                sioul: field.sioul
                theme: field.theme
                about: field.setting.help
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
                about: field.setting.help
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
                about: field.setting.help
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
                kind: field.setting.value
                about: field.setting.help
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
                about: field.setting.help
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
                about: field.setting.help
                onAvailabilityAsked: field.goTo("availability")
            }
        }
    }
    // The lists that hold only tasks (TaskListsSetup.qml), Tasks ⚙'s own block: each renamed or
    // removed there, as Your agendas did it before (24 November 2026).
    Loader {
        active: field.setting.kind === "tasklists"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            TaskListsSetup {
                sioul: field.sioul
                theme: field.theme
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
                about: field.setting.help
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

                readonly property string value: field.setting.kind === "mapsearch" ? String(field.setting.value) : ""
                readonly property bool off: search.value.toLowerCase() === "none"
                readonly property string host: search.value.replace(/^https:\/\//, "").split(/[\/?#]/)[0]

                spacing: 8

                Label {
                    Layout.fillWidth: true
                    text: field.setting.help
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
                TextField {
                    objectName: "mapSearchField"
                    Layout.fillWidth: true
                    text: search.off ? "" : search.value
                    placeholderText: "https://…"
                    inputMethodHints: Qt.ImhUrlCharactersOnly | Qt.ImhNoAutoUppercase
                    Accessible.name: field.setting.label
                    onEditingFinished: {
                        const typed = text.trim()
                        if (typed !== "" && typed !== search.value)
                            field.save(field.setting.key, typed, field.setting.value)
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
                            enabled: !field.same(modelData.value, field.setting.value)
                            onClicked: field.save(field.setting.key, modelData.value, field.setting.value)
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
                about: field.setting.help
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
                about: field.setting.help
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
                about: field.setting.help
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

                checked: field.setting.value === true
                Accessible.name: field.setting.label
                onToggled: {
                    field.save(field.setting.key, checked, field.setting.value)
                    onOff.checked = Qt.binding(() => field.setting.value === true)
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
                    value: field.setting.kind === "int" ? field.setting.value : 0
                    Accessible.name: field.setting.label
                    onValueModified: field.save(field.setting.key, value, field.setting.value)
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
                    value: field.setting.kind === "float" ? field.setting.value : 0
                    Accessible.name: field.setting.label
                    onPressedChanged: {
                        if (!pressed)
                            field.save(field.setting.key, Math.round(value * 100) / 100, field.setting.value)
                    }
                    Keys.onReleased: field.save(field.setting.key, Math.round(value * 100) / 100, field.setting.value)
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
                value: field.setting.kind === "areas" ? String(field.setting.value) : ""
                onPicked: value => field.save(field.setting.key, value, field.setting.value)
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

                readonly property var on: field.setting.kind === "picks" ? field.setting.value : []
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
                            field.save(field.setting.key, field.setting.choices.map(c => c.value).filter(v => v === pick.modelData.value ? pick.checked : picks.on.indexOf(v) >= 0), field.setting.value)
                            pick.checked = Qt.binding(() => picks.on.indexOf(pick.modelData.value) >= 0)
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
                currentIndex: field.setting.kind === "choice" ? Math.max(0, field.setting.choices.findIndex(c => field.same(c.value, field.setting.value))) : -1
                // Calendars, lists and address books: where each is kept, its icon beside it.
                whereKept: field.setting.places || []
                Accessible.name: field.setting.label
                onActivated: index => field.save(field.setting.key, field.setting.choices[index].value, field.setting.value)
            }
        }
    }

    // Text, a line or several.
    Loader {
        active: field.setting.kind === "text"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            TextField {
                text: field.setting.kind === "text" ? field.setting.value : ""
                Accessible.name: field.setting.label
                onEditingFinished: {
                    if (text !== field.setting.value)
                        field.save(field.setting.key, text, field.setting.value)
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
                TextArea {
                    id: longText

                    text: field.setting.kind === "long" ? field.setting.value : ""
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
                        if (text !== field.setting.value)
                            field.save(field.setting.key, text, field.setting.value)
                    }
                }
            }
        }
    }

    // A folder.
    Loader {
        active: field.setting.kind === "folder"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
            spacing: 6

            RowLayout {
                id: folderRow

                // A folder chosen in Sioul's own browser (FolderBrowser.qml), on Android.
                function browse() {
                    if (browser.item === null)
                        browser.setSource("FolderBrowser.qml", { sioul: field.sioul, theme: field.theme })
                    browser.item.begin(folderField.text)
                }

                Layout.fillWidth: true
                spacing: 6

                TextField {
                    id: folderField

                    Layout.fillWidth: true
                    text: field.setting.kind === "folder" ? field.setting.value : ""
                    Accessible.name: field.setting.label
                    onEditingFinished: {
                        if (text !== field.setting.value)
                            field.save(field.setting.key, text, field.setting.value)
                    }
                }
                Button {
                    implicitWidth: implicitContentWidth + leftPadding + rightPadding
                    text: field.sioul.text("ui-choose")
                    onClicked: Qt.platform.os === "android" ? folderRow.browse() : folderDialog.open()

                    // On Android, Sioul's own browser (FolderBrowser.qml): the system's picker refuses the phone's storage.
                    Loader {
                        id: browser
                    }
                    Connections {
                        target: browser.item

                        function onChosen(path) {
                            field.save(field.setting.key, path, field.setting.value)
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
                                field.save(field.setting.key, path, field.setting.value)
                        }
                    }
                }
            }
            // A folder of yours inside Sioul's own: sealed with the rest, which other programs
            // no longer read; what is gained and what is lost (docs/store.md, "Your folders inside Sioul's").
            Label {
                objectName: "settingFolderSealed"
                readonly property string said: field.setting.kind === "folder" && typeof field.sioul.folderSealed === "function" ? field.sioul.folderSealed(field.setting.value) : ""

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
                readonly property bool other: zoneRow.asked || field.setting.kind === "zone" && field.setting.value !== ""

                spacing: 4

                PlainComboBox {
                    objectName: "settingZone"
                    Layout.fillWidth: true
                    model: field.setting.kind === "zone" ? [field.setting.choices[0].label, field.sioul.text("zone-other")].map(t => field.theme.plain(t)) : []
                    currentIndex: zoneRow.other ? 1 : 0
                    Accessible.name: field.setting.label
                    onActivated: index => {
                        zoneRow.asked = index === 1
                        if (index === 0 && field.setting.value !== "")
                            field.save(field.setting.key, "", field.setting.value)
                    }
                }
                ZonePicker {
                    visible: zoneRow.other
                    Layout.fillWidth: true
                    sioul: field.sioul
                    theme: field.theme
                    zone: field.setting.kind === "zone" ? field.setting.value : ""
                    onPicked: name => field.save(field.setting.key, name, field.setting.value)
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
                currentIndex: field.setting.kind === "font" ? Math.max(0, families.indexOf(field.setting.value)) : -1
                Accessible.name: field.setting.label
                onActivated: index => field.save(field.setting.key, families[index], field.setting.value)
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
                            value: field.setting.value[day.index]
                            Accessible.name: field.sioul.text("weekday-" + (day.index + 1))
                            onValueModified: {
                                const week = field.setting.value.slice()
                                week[day.index] = value
                                field.save(field.setting.key, week, field.setting.value)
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
                    return field.setting.value.map((w, at) => ({ at: at, day: w.day.toLowerCase(), start: w.start, end: w.end || "" })).filter(w => w.day === day).sort((a, b) => a.start.localeCompare(b.start))
                }

                function sorted(all) {
                    return all.sort((a, b) => field.weekdays.indexOf(a.day.toLowerCase()) - field.weekdays.indexOf(b.day.toLowerCase()) || a.start.localeCompare(b.start))
                }

                // A day switched on (09:00–17:00) or off (every range of it goes).
                function setDay(day, on) {
                    const rest = field.setting.value.filter(w => w.day.toLowerCase() !== day)
                    field.save(field.setting.key, week.sorted(on ? rest.concat([{ day: day, start: "09:00", end: "17:00", minutes: 0 }]) : rest), field.setting.value)
                }

                // One range changed, the day's others kept.
                function setRange(at, start, end) {
                    const all = field.setting.value.slice()
                    all[at] = { day: all[at].day, start: start, end: end, minutes: 0 }
                    field.save(field.setting.key, week.sorted(all), field.setting.value)
                }

                // Another range, an hour after the day's last one ends.
                function addRange(day) {
                    const ranges = week.rangesOf(day)
                    const last = ranges.length > 0 && ranges[ranges.length - 1].end.length === 5 ? ranges[ranges.length - 1].end : "12:00"
                    const hour = Math.min(Number(last.slice(0, 2)) + 1, 21)
                    const pad = n => (n < 10 ? "0" : "") + n
                    field.save(field.setting.key, week.sorted(field.setting.value.concat([{ day: day, start: pad(hour) + last.slice(2), end: pad(hour + 2) + last.slice(2), minutes: 0 }])), field.setting.value)
                }

                function removeRange(at) {
                    field.save(field.setting.key, field.setting.value.filter((w, i) => i !== at), field.setting.value)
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
                            Layout.preferredWidth: 130
                            Layout.alignment: Qt.AlignTop
                            text: field.sioul.text("weekday-" + (weekday.index + 1))
                            checked: weekday.ranges.length > 0
                            onToggled: week.setDay(weekday.modelData, checked)
                        }
                        Flow {
                            Layout.fillWidth: true
                            spacing: 12

                            Repeater {
                                model: weekday.ranges

                                delegate: Row {
                                    id: range

                                    required property var modelData

                                    spacing: 4

                                    ClockField {
                                        id: from

                                        theme: field.theme
                                        sioul: field.sioul
                                        text: range.modelData.start
                                        Accessible.name: field.sioul.text("weekday-" + (weekday.index + 1))
                                        onEditingFinished: if (from.text !== range.modelData.start) week.setRange(range.modelData.at, from.text, to.text)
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
                                        text: range.modelData.end
                                        Accessible.name: field.sioul.text("weekday-" + (weekday.index + 1))
                                        onEditingFinished: if (to.text !== range.modelData.end) week.setRange(range.modelData.at, from.text, to.text)
                                    }
                                    ToolButton {
                                        visible: weekday.ranges.length > 1
                                        text: "×"
                                        Accessible.name: field.sioul.text("hours-range-remove")
                                        ToolTip.visible: hovered
                                        ToolTip.text: field.sioul.text("hours-range-remove")
                                        onClicked: week.removeRange(range.modelData.at)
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

                Repeater {
                    model: field.setting.kind === "kinds" || field.setting.kind === "categories" ? field.setting.value : []

                    delegate: RowLayout {
                        id: named

                        required property var modelData
                        property bool asking: false

                        Layout.fillWidth: true
                        spacing: 6

                        TextField {
                            Layout.fillWidth: true
                            text: named.modelData.label
                            // A name that cannot change (its `locked`, said): greyed, with why.
                            enabled: !named.modelData.locked
                            ToolTip.visible: !enabled && hovered
                            ToolTip.text: field.theme.plain(named.modelData.locked || "")
                            Accessible.name: field.setting.label
                            onEditingFinished: {
                                const name = text.trim()
                                if (name !== "" && name !== named.modelData.label)
                                    field.save(field.setting.key, { from: named.modelData.id, to: name }, field.setting.value)
                            }
                        }
                        Label {
                            visible: (named.modelData.detail || "") !== ""
                            text: named.modelData.detail || ""
                            textFormat: Text.PlainText
                            font.pixelSize: 12
                            color: field.theme.muted
                        }
                        ToolButton {
                            visible: !named.asking
                            enabled: !named.modelData.locked
                            text: "×"
                            Accessible.name: field.sioul.text("ui-delete")
                            onClicked: {
                                if (field.setting.kind === "kinds")
                                    field.save(field.setting.key, { from: named.modelData.id, to: "" }, field.setting.value)
                                else
                                    named.asking = true
                            }
                        }
                        Button {
                            visible: named.asking
                            text: field.sioul.text("set-task-categories-remove")
                            onClicked: field.save(field.setting.key, { from: named.modelData.id, to: "" }, field.setting.value)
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
                            field.save(field.setting.key, { from: "", to: newName.text.trim() }, field.setting.value)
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
                    model: field.setting.kind === "timeoff" ? field.setting.value : []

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
                        ToolButton {
                            text: "×"
                            Accessible.name: field.sioul.text("ui-delete")
                            onClicked: field.save(field.setting.key, field.setting.value.filter((w, i) => i !== off.index), field.setting.value)
                        }
                    }
                }
                RowLayout {
                    spacing: 6

                    TextField {
                        id: offFrom

                        Layout.preferredWidth: 110
                        placeholderText: "2026-12-24"
                        inputMask: "9999-99-99;_"
                    }
                    Label {
                        text: "→"
                        color: field.theme.muted
                    }
                    TextField {
                        id: offUntil

                        Layout.preferredWidth: 110
                        placeholderText: "2027-01-02"
                        inputMask: "9999-99-99;_"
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
                        enabled: /^\d{4}-\d\d-\d\d$/.test(offFrom.text) && /^\d{4}-\d\d-\d\d$/.test(offUntil.text)
                        onClicked: {
                            const kind = vacations.kinds[offKind.currentIndex]
                            field.save(field.setting.key, field.setting.value.concat([{ from: offFrom.text, until: offUntil.text, label: offLabel.text, kind: kind === "vacation" ? "" : kind }]), field.setting.value)
                            offFrom.text = ""
                            offUntil.text = ""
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
                        model: field.setting.kind === "senders" || field.setting.kind === "words" ? field.setting.value : []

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
                                ToolButton {
                                    implicitHeight: 28
                                    implicitWidth: 28
                                    text: "×"
                                    Accessible.name: field.sioul.text("ui-delete") + " " + entry.modelData
                                    onClicked: field.save(field.setting.key, field.setting.value.filter(e => e !== entry.modelData), field.setting.value)
                                }
                            }
                        }
                    }
                }
                TextField {
                    // The addresses named as your contacts are read and removed, never added to (review C1).
                    visible: field.setting.key !== "neutral"
                    Layout.fillWidth: true
                    // The four lists take numbers too; the senders you let in, addresses only.
                    placeholderText: field.sioul.text(field.setting.kind === "words" ? "set-words-add" : field.setting.key === "known" ? "set-senders-add" : "set-senders-add-number")
                    onAccepted: {
                        if (text.trim() === "")
                            return
                        field.save(field.setting.key, field.setting.value.concat([text.trim()]), field.setting.value)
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
                    text: field.setting.value === true ? field.sioul.text(secretBox.words + "-kept") : field.sioul.text(secretBox.words + "-none")
                    wrapMode: Text.Wrap
                    color: field.setting.value === true ? field.theme.accent : field.theme.muted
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
                            field.save(field.setting.key, secretField.text, field.setting.value)
                            secretField.clear()
                        }
                    }
                }
                Button {
                    visible: field.setting.value === true
                    implicitWidth: implicitContentWidth + leftPadding + rightPadding
                    flat: true
                    text: field.sioul.text(secretBox.words + "-forget")
                    onClicked: field.save(field.setting.key, "", field.setting.value)
                }
            }
        }
    }

    // A project's routes: each a few lines, comma-separated words.
    Loader {
        active: field.setting.kind === "routes"
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            ColumnLayout {
                id: routesColumn

                // The project's models of task, each in one line (`routetasks::models`), by id.
                readonly property string projectId: field.setting.key.replace(/^project\./, "").replace(/\.routes$/, "")
                readonly property var models: field.setting.kind === "routes" && field.sioul.routeModels !== undefined ? JSON.parse(field.sioul.routeModels(routesColumn.projectId) || "[]") : []

                spacing: 8

                Repeater {
                    model: field.setting.kind === "routes" ? field.setting.value : []

                    delegate: Rectangle {
                        id: route

                        required property var modelData
                        required property int index

                        // The model it makes, when it makes tasks: {id, name, summary, missing}; null for none.
                        readonly property var makes: (route.modelData.makes || "") === "" ? null : (routesColumn.models.find(m => m.id === route.modelData.makes) || { id: route.modelData.makes, name: "", summary: "", missing: false })

                        function changed(part, text) {
                            const all = JSON.parse(JSON.stringify(field.setting.value))
                            all[route.index][part] = text.split(",").map(t => t.trim()).filter(t => t !== "")
                            field.save(field.setting.key, all, field.setting.value)
                        }

                        // It takes mail only, makes no task any more: its model stays on the project.
                        function unmake() {
                            const all = JSON.parse(JSON.stringify(field.setting.value))
                            all[route.index].makes = ""
                            field.save(field.setting.key, all, field.setting.value)
                        }

                        Layout.fillWidth: true
                        implicitHeight: routeColumn.implicitHeight + 16
                        radius: field.theme.radius
                        color: "transparent"
                        border.color: field.theme.line

                        ColumnLayout {
                            id: routeColumn

                            anchors.fill: parent
                            anchors.margins: 8
                            spacing: 4

                            RowLayout {
                                Layout.fillWidth: true

                                Label {
                                    Layout.fillWidth: true
                                    text: field.sioul.text("set-route") + " " + (route.index + 1)
                                    color: field.theme.muted
                                }
                                ToolButton {
                                    visible: route.modelData.retired !== true
                                    text: "×"
                                    Accessible.name: field.sioul.text("ui-delete")
                                    onClicked: field.save(field.setting.key, field.setting.value.filter((r, i) => i !== route.index), field.setting.value)
                                }
                            }
                            // A rule does its work now: changed there, its words shown here only.
                            Label {
                                objectName: "routeRetired"
                                visible: route.modelData.retired === true
                                Layout.fillWidth: true
                                text: field.sioul.text("set-route-retired")
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                color: field.theme.muted
                            }
                            Link {
                                objectName: "routeOpenRule"
                                visible: route.modelData.retired === true
                                Layout.fillWidth: true
                                theme: field.theme
                                text: field.sioul.text("set-route-open-rule")
                                // The Rules page at this project's rules (`project.<id>.routes`), not the whole list.
                                onActivated: field.sioul.reminderOpened("settings:rules.project:" + field.setting.key.replace(/^project\./, "").replace(/\.routes$/, ""), "", "")
                            }
                            Repeater {
                                model: [["from_domains", "set-route-domains"], ["from_addresses", "set-route-addresses"], ["subject_contains", "set-route-subject"], ["text_contains", "set-route-text"], ["attachment_contains", "set-route-attachments"]]

                                delegate: ColumnLayout {
                                    id: part

                                    required property var modelData

                                    // Read-only where a rule does the route's work.
                                    enabled: route.modelData.retired !== true
                                    Layout.fillWidth: true
                                    spacing: 1

                                    Label {
                                        text: field.sioul.text(part.modelData[1])
                                        font.pixelSize: 12
                                        color: field.theme.muted
                                    }
                                    TextField {
                                        Layout.fillWidth: true
                                        text: (route.modelData[part.modelData[0]] || []).join(", ")
                                        placeholderText: field.sioul.text("set-route-comma")
                                        onEditingFinished: {
                                            if (text !== (route.modelData[part.modelData[0]] || []).join(", "))
                                                route.changed(part.modelData[0], text)
                                        }
                                    }
                                }
                            }
                            // Make a task of each message (docs/notes-folder.md, "Routes that make tasks"):
                            // on, its form opens; made, what each task is in one line, Change… beside.
                            WrapCheckBox {
                                id: makesBox

                                objectName: "routeMakes:" + route.index
                                Layout.fillWidth: true
                                text: field.sioul.text("routetasks-switch")
                                checked: route.makes !== null
                                onClicked: {
                                    makesBox.checked = Qt.binding(() => route.makes !== null)
                                    if (route.makes === null)
                                        field.routeTask(route.modelData)
                                    else
                                        route.unmake()
                                }
                            }
                            RowLayout {
                                visible: route.makes !== null
                                Layout.fillWidth: true
                                spacing: 6

                                Label {
                                    objectName: "routeMakesLine:" + route.index
                                    Layout.fillWidth: true
                                    text: route.makes ? [route.makes.name, route.makes.summary].filter(t => t !== "").join(" · ") : ""
                                    textFormat: Text.PlainText
                                    wrapMode: Text.Wrap
                                    font.pixelSize: 13
                                    color: field.theme.text
                                }
                                Button {
                                    objectName: "routeMakesChange:" + route.index
                                    flat: true
                                    text: field.sioul.text("supplies-change")
                                    onClicked: field.routeTask(route.modelData)
                                }
                            }
                            Label {
                                objectName: "routeMakesMissing:" + route.index
                                visible: route.makes !== null && route.makes.missing === true
                                Layout.fillWidth: true
                                text: field.sioul.text("routetasks-days-missing-line")
                                wrapMode: Text.Wrap
                                font.pixelSize: 13
                                color: field.theme.muted
                            }
                        }
                    }
                }
                Button {
                    implicitWidth: implicitContentWidth + leftPadding + rightPadding
                    flat: true
                    text: "+  " + field.sioul.text("set-route-add")
                    onClicked: field.save(field.setting.key, field.setting.value.concat([{ from_domains: [], from_addresses: [], subject_contains: [], text_contains: [], attachment_contains: [] }]), field.setting.value)
                }
            }
        }
    }

    Label {
        // The blocks say their sentence first themselves.
        visible: text !== "" && field.setting.kind !== "spam" && field.setting.kind !== "filters" && field.setting.kind !== "agendas" && field.setting.kind !== "addressbooks" && field.setting.kind !== "availability" && field.setting.kind !== "conflicts" && field.setting.kind !== "topics" && field.setting.kind !== "taglooks" && field.setting.kind !== "leavespam" && field.setting.kind !== "invoicing" && field.setting.kind !== "needs" && field.setting.kind !== "textssending" && field.setting.kind !== "mapsearch"
        Layout.fillWidth: true
        text: field.setting.kind === "note" ? field.setting.help.split("\n").filter(line => line !== "").map(line => "•  " + line).join("\n") : field.setting.help
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.pixelSize: 13
        lineHeight: 1.25
        color: field.theme.muted
    }
}
