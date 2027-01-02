// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Settings ▸ AI agents (docs/mcp.md, "What reaches agents"): everything an
// agent may see and do, in words, on one page. Each type of thing stands
// under what agents do with it (read and change, read only, kept from
// them), the calls and your own health among them; then whose things, the
// special permissions and the protections. A word pressed opens its sentence
// and its choices; a choice made, the word goes under its heading, the
// keyboard with it. The core gives the rows (`settings::agents_rows`): a
// switch this page does not know is a special permission, any other kind a
// row under the words, so that none is left out.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: tab

    // Sioul's backend (backend.rs): its words in your language.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // The section's rows, as the core gives them (`settings::Setting`).
    required property var rows
    // What the page asked and has not read back yet (PendingSettings.qml's `values`).
    required property var pending

    // A change, as SettingRow.qml says it: `shown`, the value it is set over.
    signal save(string key, var value, var shown)

    // The word whose choices are open, by its key; "" for none.
    property string asked: ""
    // The word to give the keyboard back to once its choices close, where it stands then.
    property string moved: ""
    readonly property alias popupItem: popup
    property int movedBy: Qt.OtherFocusReason

    readonly property var general: tab.row("features.ai")
    readonly property bool on: tab.general === null || tab.valueOf(tab.general) === true
    readonly property var grid: tab.row("mcp.reach")
    readonly property var asThings: ["mcp.calls", "agents.own_health"]
    readonly property var asWhose: ["mcp.outside_projects", "mcp.open_unsaid", "mcp.work_accounts", "clients.protect.agents_files"]
    readonly property var asMasks: ["mcp.show_codes", "mcp.show_numbers"]
    // Said in the clients' own list.
    readonly property var inLists: ["clients.protect.keep_tied"]
    readonly property var lists: tab.rows.filter(r => r.kind === "radios" && r.key !== "mcp.reach")
    readonly property var switches: tab.rows.filter(r => r.kind === "bool" && r.key !== "features.ai" && tab.inLists.indexOf(r.key) < 0)
    readonly property var specials: tab.switches.filter(r => tab.asThings.indexOf(r.key) < 0 && tab.asWhose.indexOf(r.key) < 0 && tab.asMasks.indexOf(r.key) < 0)
    readonly property var specialsOff: tab.specials.filter(r => tab.valueOf(r) !== true)
    // Each type of thing, then the calls beside the texts and your health: {key, word, reach}.
    readonly property var things: {
        const out = []
        const own = key => {
            const row = tab.row(key)
            if (row !== null)
                out.push({ key: key, word: tab.wordOf(row), reach: tab.valueOf(row) === true ? "write" : "off" })
        }
        for (const type of tab.grid !== null ? tab.grid.rows || [] : []) {
            out.push({ key: "mcp.reach." + type.value, word: type.label, reach: tab.cellOf(tab.grid, type.value) })
            if (type.value === "texts")
                own("mcp.calls")
        }
        for (const key of tab.asThings)
            if (!out.some(t => t.key === key))
                own(key)
        return out
    }

    function row(key) {
        return tab.rows.find(r => r.key === key) || null
    }
    // A setting's value: what was asked of it and not read back yet, else the files'.
    function valueOf(row) {
        return Object.prototype.hasOwnProperty.call(tab.pending, row.key) ? tab.pending[row.key] : row.value
    }
    // A grid's cell, the same way.
    function cellOf(row, id) {
        const key = row.key + "." + id
        if (Object.prototype.hasOwnProperty.call(tab.pending, key))
            return tab.pending[key]
        const cell = (row.value || []).find(c => String(c).startsWith(id + ":"))
        return cell === undefined ? "off" : String(cell).slice(id.length + 1)
    }
    // The choice whose value a switch has, among its words or its choices.
    function choiceOf(row, choices) {
        const now = tab.valueOf(row) === true
        const found = (choices || []).find(c => c.value === now)
        return found ? found.label : ""
    }
    function wordOf(row) {
        return tab.choiceOf(row, row.rows) || row.label
    }
    // A list in words, counted: « Projects: 3 open of 8 ».
    function counted(row) {
        const cells = (row.rows || []).map(r => tab.cellOf(row, r.value))
        const numbers = { open: cells.filter(c => c !== "closed").length, all: cells.length, health: cells.filter(c => c === "health").length }
        const tied = tab.row("clients.protect.keep_tied")
        switch (row.key) {
        case "project":
            return tab.sioul.textArgs("set-ai-projects-open", JSON.stringify(numbers))
        case "person":
            return numbers.health > 0 ? tab.sioul.textArgs("set-ai-people-open-health", JSON.stringify(numbers)) : tab.sioul.textArgs("set-ai-people-open", JSON.stringify(numbers))
        case "client":
            return tied !== null && tab.valueOf(tied) === true ? tab.sioul.text("set-ai-clients-all-kept") : tab.sioul.textArgs("set-ai-clients-open", JSON.stringify(numbers))
        }
        return row.label
    }
    // The words of « Whose things », in the core's order: the lists counted, the switches as they are.
    readonly property var whose: tab.lists.map(r => ({ key: r.key, word: tab.counted(r), reach: "" })).concat(tab.switches.filter(r => tab.asWhose.indexOf(r.key) >= 0).map(r => ({ key: r.key, word: tab.wordOf(r), reach: "" })))

    // A word's choices opened (a link from a project's or a person's page asks it too).
    function openWord(key) {
        const item = tab.wordItem(tab, key)
        if (item === null)
            return
        tab.asked = key
        popup.opener = item
        popup.open()
    }
    function wordItem(item, key) {
        if (item.objectName === "setting:" + key && item.visible)
            return item
        for (let i = 0; i < item.children.length; i++) {
            const found = tab.wordItem(item.children[i], key)
            if (found !== null)
                return found
        }
        return null
    }
    // What follows something else until it is chosen: a choice pressed there is written though it
    // is the one shown, so that it no longer follows.
    function follows(key) {
        return key.startsWith("mcp.reach.") || tab.asThings.indexOf(key) >= 0 || key === "mcp.outside_projects" || key === "mcp.open_unsaid"
    }
    // A choice made in the pop-up: saved, unless it is the one it had.
    function choose(key, value, now, shown, reason) {
        tab.moved = key
        tab.movedBy = reason
        if (value !== now || tab.follows(key))
            tab.save(key, value, shown)
        popup.close()
    }

    spacing: 6

    // One heading's words, in lines that wrap.
    component Words: Flow {
        id: words

        property var list: []
        property string state: ""

        Layout.fillWidth: true
        spacing: 6

        KeptRows {
            id: kept

            keyOf: thing => thing.key
            list: words.list

            delegate: AgentWord {
                id: one

                required property int rowKey
                readonly property var thing: kept.entry(one.rowKey)

                objectName: "setting:" + one.thing.key
                width: Math.min(one.implicitWidth, words.width)
                theme: tab.theme
                text: one.thing.word
                reach: tab.on || one.thing.reach === "" ? one.thing.reach : "off"
                said: words.state
                onClicked: tab.openWord(one.thing.key)
            }
        }
    }
    component Line: Rectangle {
        Layout.fillWidth: true
        Layout.topMargin: 4
        Layout.bottomMargin: 4
        implicitHeight: 1
        color: tab.theme.line
    }
    component Heading: Label {
        Layout.fillWidth: true
        textFormat: Text.PlainText
        font.weight: Font.DemiBold
        wrapMode: Text.Wrap
        color: tab.theme.text
        Accessible.role: Accessible.Heading
        Accessible.name: text
    }

    // What holds for the whole page, in one line.
    Label {
        readonly property var about: tab.rows.find(r => r.kind === "note") || null

        objectName: "agentsAbout"
        Layout.fillWidth: true
        text: about !== null ? about.line || "" : ""
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: tab.theme.muted
    }

    Section {
        objectName: "agentsWords"
        visible: tab.grid !== null
        Layout.fillWidth: true
        Layout.topMargin: 6
        theme: tab.theme

        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2

                Label {
                    Layout.fillWidth: true
                    text: tab.sioul.text("set-ai-reach-group")
                    textFormat: Text.PlainText
                    font.pixelSize: 17
                    font.weight: Font.DemiBold
                    wrapMode: Text.Wrap
                    color: tab.theme.accent
                    Accessible.role: Accessible.Heading
                    Accessible.name: text
                }
                Label {
                    objectName: "agentsPress"
                    Layout.fillWidth: true
                    text: tab.on ? tab.sioul.text("set-ai-reach-press") : tab.sioul.text("set-ai-all-off")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: tab.on ? tab.theme.muted : tab.theme.warm
                }
            }
            // Each word's sentence, whole, and what never changes.
            ManualButton {
                sioul: tab.sioul
                theme: tab.theme
                about: tab.sioul.text("set-ai-reach-group")
                notes: tab.rows.filter(r => r.kind !== "copy").map(r => ({ title: r.kind === "note" ? "" : r.label, text: r.kind === "note" ? r.label : r.help }))
            }
            // The general switch.
            AbstractButton {
                id: whole

                objectName: "setting:features.ai"
                visible: tab.general !== null
                checkable: true
                checked: tab.on
                topInset: tab.theme.touch ? 6 : 2
                bottomInset: topInset
                topPadding: topInset + 5
                bottomPadding: topPadding
                leftPadding: 14
                rightPadding: 14
                hoverEnabled: true
                focusPolicy: Qt.StrongFocus
                text: tab.general !== null ? tab.wordOf(tab.general) : ""
                Accessible.role: Accessible.CheckBox
                Accessible.name: tab.general !== null ? tab.general.label : ""
                Accessible.checkable: true
                Accessible.checked: tab.on
                onToggled: {
                    tab.save("features.ai", checked, tab.valueOf(tab.general))
                    whole.checked = Qt.binding(() => tab.on)
                }

                background: Rectangle {
                    radius: height / 2
                    color: tab.on ? tab.theme.accent : tab.theme.surface
                    border.width: whole.visualFocus ? 3 : 1
                    border.color: whole.visualFocus ? tab.theme.focus : tab.on ? tab.theme.accent : tab.theme.edge
                }
                contentItem: Text {
                    text: whole.text
                    textFormat: Text.PlainText
                    font: whole.font
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                    color: tab.on ? tab.theme.accentText : tab.theme.text
                }
            }
        }

        // The three groups: read and change, read only, kept from agents.
        Repeater {
            model: ["write", "read", "off"]

            delegate: ColumnLayout {
                id: group

                required property string modelData
                readonly property var list: tab.things.filter(t => t.reach === group.modelData)
                readonly property string title: {
                    const choice = tab.grid !== null ? (tab.grid.choices || []).find(c => c.value === group.modelData) : undefined
                    return choice ? choice.label : ""
                }

                // "mcp.reach" (what does not work names it, IssuesTab.qml) leads to the first.
                objectName: group.modelData === "write" ? "setting:mcp.reach" : "agents:" + group.modelData
                Layout.fillWidth: true
                spacing: 4

                Line {}
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8

                    Rectangle {
                        implicitWidth: 12
                        implicitHeight: 12
                        radius: 6
                        color: group.modelData === "write" ? tab.theme.accents[1] : group.modelData === "read" ? tab.theme.accents[0] : tab.theme.pressed
                        Accessible.ignored: true
                    }
                    Heading {
                        text: group.title
                    }
                }
                Words {
                    visible: group.list.length > 0
                    list: group.list
                    state: group.title
                }
                Label {
                    visible: group.list.length === 0
                    text: tab.sioul.text("set-ai-none")
                    textFormat: Text.PlainText
                    color: tab.theme.muted
                }
            }
        }

        Line {}
        Heading {
            text: tab.sioul.text("set-ai-where-group")
        }
        Words {
            list: tab.whose
        }

        // The special permissions: those on first, then those off, each by its word.
        Line {}
        Heading {
            text: tab.sioul.text("set-ai-special-group")
        }
        Words {
            visible: list.length > 0
            list: tab.specials.filter(r => tab.valueOf(r) === true).map(r => ({ key: r.key, word: tab.wordOf(r), reach: "write" }))
            state: tab.sioul.text("set-ai-on")
        }
        Label {
            objectName: "agentsOthers"
            visible: tab.specialsOff.length > 0
            Layout.fillWidth: true
            text: tab.specialsOff.length === tab.specials.length ? tab.sioul.text("set-ai-special-none") : tab.sioul.textCounted("set-ai-special-others", tab.specialsOff.length)
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: tab.theme.muted
        }
        Words {
            visible: list.length > 0
            list: tab.specialsOff.map(r => ({ key: r.key, word: tab.wordOf(r), reach: "off" }))
            state: tab.sioul.text("set-ai-off")
        }

        // What is masked; shown, the word takes the tint of what is open.
        Line {}
        Heading {
            text: tab.sioul.text("set-ai-protect-group")
        }
        Words {
            list: tab.switches.filter(r => tab.asMasks.indexOf(r.key) >= 0).map(r => ({ key: r.key, word: tab.wordOf(r), reach: tab.valueOf(r) === true ? "write" : "" }))
        }

        // What never changes, in one line.
        Line {}
        Label {
            readonly property var notes: tab.rows.filter(r => r.kind === "note")

            objectName: "agentsLimits"
            Layout.fillWidth: true
            text: notes.length > 1 ? notes[notes.length - 1].line || "" : ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: tab.theme.muted
        }
    }

    // How a program connects, and those that did lately; whatever else the core gives.
    Section {
        id: connect

        readonly property var others: tab.rows.filter(r => ["bool", "radios", "note"].indexOf(r.kind) < 0)
        readonly property string lately: tab.general !== null ? tab.general.line || "" : ""

        objectName: "agentsConnect"
        visible: connect.others.length > 0 || connect.lately !== ""
        Layout.fillWidth: true
        Layout.topMargin: 14
        theme: tab.theme
        title: tab.sioul.text("set-ai-connect-group")
        sioul: tab.sioul
        notes: tab.theme.settingNotes(connect.others)
        body.spacing: 14

        Label {
            visible: connect.lately !== ""
            Layout.fillWidth: true
            text: connect.lately
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: tab.theme.muted
        }
        KeptRows {
            id: otherRows

            keyOf: setting => setting.key
            list: connect.others

            delegate: SettingRow {
                required property int rowKey

                objectName: "setting:" + setting.key
                Layout.fillWidth: true
                explained: true
                setting: otherRows.entry(rowKey)
                pending: tab.pending
                sioul: tab.sioul
                theme: tab.theme
                onSave: (key, value, shown) => tab.save(key, value, shown)
            }
        }
    }

    // A word's sentence and its choices, by the word.
    LinePopup {
        id: popup

        // The word pressed; gone to another heading, the pop-up keeps to the page.
        property Item opener: null
        // Its word made again elsewhere by another change: by it still, closed when it is gone.
        onOpenerChanged: {
            if (popup.opener === null && popup.opened)
                Qt.callLater(() => {
                    if (!popup.opened || popup.opener !== null)
                        return
                    const item = tab.wordItem(tab, tab.asked)
                    if (item !== null)
                        popup.opener = item
                    else
                        popup.close()
                })
        }
        // What is said before the choices, read with the one that has the keyboard first.
        readonly property string said: popup.setting === null || popup.listed ? "" : [popup.title, popup.setting.help || "", popup.note].filter(t => t !== "").join(" ")
        readonly property string title: popup.type !== "" ? tab.sioul.text("set-ai-type-" + popup.type) : popup.setting !== null ? popup.setting.label : ""
        // What a type opens besides itself: the settings, the list of problems; the texts, the calls not chosen yet.
        readonly property string note: {
            if (popup.type === "settings")
                return tab.sioul.text("set-ai-settings-note")
            const calls = popup.type === "texts" ? tab.row("mcp.calls") : null
            return calls !== null ? calls.line || "" : ""
        }
        readonly property string type: tab.grid !== null && tab.asked.startsWith("mcp.reach.") ? tab.asked.slice("mcp.reach.".length) : ""
        readonly property var setting: popup.type !== "" ? tab.grid : tab.row(tab.asked)
        readonly property bool listed: popup.setting !== null && popup.type === "" && popup.setting.kind === "radios"
        readonly property var now: popup.setting === null || popup.listed ? null : popup.type !== "" ? tab.cellOf(tab.grid, popup.type) : tab.valueOf(popup.setting) === true
        // A type's choices in the page's order, the most open first; a switch's as given.
        readonly property var choices: popup.setting === null || popup.listed ? [] : popup.type !== "" ? (popup.setting.choices || []).slice().reverse() : popup.setting.choices || []
        // A list's rows, each with its choices; the clients', after what holds for them all.
        readonly property var listRows: !popup.listed ? [] : popup.setting.key === "client" ? tab.rows.filter(r => tab.inLists.indexOf(r.key) >= 0).concat([popup.setting]) : [popup.setting]

        objectName: "agentWordPopup"
        theme: tab.theme
        anchor: popup.opener !== null ? popup.opener : tab
        below: true
        wanted: 440
        onOpened: {
            for (let i = 0; i < choiceButtons.count; i++) {
                const button = choiceButtons.itemAt(i)
                if (button && button.checked)
                    button.forceActiveFocus(Qt.PopupFocusReason)
            }
        }
        // Closed by a choice: the keyboard goes on from the word, under its heading now.
        onClosed: {
            const key = tab.moved
            tab.moved = ""
            tab.asked = ""
            popup.opener = null
            if (key !== "")
                Qt.callLater(() => {
                    const item = tab.wordItem(tab, key)
                    if (item !== null)
                        item.forceActiveFocus(tab.movedBy)
                })
        }

        Heading {
            objectName: "agentWordTitle"
            visible: !popup.listed
            text: popup.title
        }
        Label {
            objectName: "agentWordHelp"
            visible: !popup.listed
            Layout.fillWidth: true
            text: popup.setting !== null ? popup.setting.help || "" : ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: tab.theme.text
        }
        Label {
            objectName: "agentWordNote"
            visible: popup.note !== ""
            Layout.fillWidth: true
            text: popup.note
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: tab.theme.text
        }
        Repeater {
            id: choiceButtons

            model: popup.choices

            delegate: WrapRadioButton {
                id: choice

                required property var modelData

                objectName: "agentChoice:" + choice.modelData.value
                Layout.fillWidth: true
                text: choice.modelData.label
                checked: choice.modelData.value === popup.now
                Accessible.name: choice.modelData.label
                Accessible.description: choice.checked ? popup.said : ""
                onClicked: tab.choose(tab.asked, choice.modelData.value, popup.now, popup.setting.value, choice.visualFocus ? Qt.TabFocusReason : Qt.OtherFocusReason)
                Keys.onReturnPressed: choice.click()
                Keys.onEnterPressed: choice.click()
            }
        }
        KeptRows {
            id: listed

            keyOf: setting => setting.key
            list: popup.listRows

            delegate: SettingRow {
                required property int rowKey

                objectName: "agentList:" + setting.key
                Layout.fillWidth: true
                setting: listed.entry(rowKey)
                pending: tab.pending
                sioul: tab.sioul
                theme: tab.theme
                onSave: (key, value, shown) => tab.save(key, value, shown)
            }
        }
    }
}
