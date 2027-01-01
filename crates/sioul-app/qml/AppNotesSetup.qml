// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Other apps' notifications, on a phone (docs/android.md, "Notifications
// from other apps"), in two parts (`part`). This phone ("phone"): what Sioul
// does with other apps' notifications and what it never does; Android's
// notification access and its two steps for an app installed from a file;
// when automatons come back (the switches for holding, people's messages
// and the line in the shade are in Settings ▸ What reaches you ▸ Other apps
// on your phones); what rang before Sioul held it,
// each with Android's page to make it silent, or made silent by Sioul itself
// once Android links it to your computer (what it made silent, each app's
// sound given back, Stop). The lists
// ("lists"): each app and conversation by time, a row of the matrix of what
// reaches you (AttentionGrid.qml: as usual, at once, gathered or held at each
// time), then each app, conversation and site seen, with its choice. On a
// computer, one sentence: this is the phone's; in Exceptions, the rows by
// time set on the phone, by name, changed here as there.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: setup

    // Sioul's backend (backend.rs): its words in your language and what it does.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // appnotes.rs's `setup`: {android, access, restricted, contacts, hold, people, shade, times, heard, rang, link, silenced, apps, conversations, sites, grid, more}.
    property var shown: ({ android: false, access: false, restricted: false, contacts: false, hold: null, people: null, shade: null, times: "", heard: "", rang: [], link: { available: false, linked: false, on: false, giving_back: false, given_back: false }, silenced: [], apps: [], conversations: [], sites: [], grid: { columns: [], marks: [], rows: [] }, more: false })
    // Holding is on: people's messages may be held too (`shown.people`, under it).
    readonly property bool holding: setup.shown.hold !== null && setup.shown.hold !== undefined && setup.shown.hold.value === true
    // Sioul makes the gathered apps silent itself: linked to your computer, and asked.
    readonly property bool silencing: setup.shown.link !== undefined && setup.shown.link.linked && setup.shown.link.on

    // "phone" (this phone's setup), "lists" (each app, conversation, site), or "all".
    property string part: "all"
    // This phone's part shown: on a phone, with `part` "phone" or "all".
    readonly property bool phonePart: setup.shown.android && (setup.part === "all" || setup.part === "phone")
    // The lists' part shown: on a phone, with `part` "lists" or "all".
    readonly property bool listsPart: setup.shown.android && (setup.part === "all" || setup.part === "lists")
    // A computer, in Exceptions: the rows by time set on the phone, when there are some.
    readonly property bool computerPart: !setup.shown.android && setup.part === "lists" && setup.shown.grid !== undefined && setup.shown.grid.rows.length > 0
    // The rows by time shown: the lists' part, or a computer's rows set on the phone.
    readonly property bool byTime: setup.listsPart || setup.computerPart

    // What is shown read again from the backend (`appNotesSetup`).
    // Off the window's thread (Asked.qml, issue #4).
    function reload() {
        shownAsked.again()
    }
    readonly property Asked shownAsked: Asked {
        sioul: setup.sioul
        kind: "app-notes-setup"
        direct: () => setup.sioul.appNotesSetup()
        onArrived: text => setup.shown = JSON.parse(text || "null") || setup.shown
    }

    // A change asked of the backend (`appNotesChange`): `verb` and its arguments; its
    // answer shown.
    function act(verb, args) {
        const answer = JSON.parse(setup.sioul.appNotesChange(verb, JSON.stringify(args || {})) || "null")
        if (answer)
            setup.shown = answer
    }

    spacing: 6
    Component.onCompleted: setup.reload()
    onVisibleChanged: if (visible) setup.reload()

    // Back from Android's list of devices (the link to your computer): read again.
    Connections {
        target: Qt.application
        function onStateChanged() {
            if (Application.state === Qt.ApplicationActive && setup.visible)
                setup.reload()
        }
    }

    ManualHeading {
        visible: setup.part !== "lists"
        Layout.topMargin: 18
        sioul: setup.sioul
        theme: setup.theme
        text: setup.sioul.text("appnotes-title")
        manual: "notifications#other-apps-on-a-phone"
        notes: [
            !setup.shown.android && setup.part !== "lists" ? { text: setup.sioul.text("appnotes-computer") } : null,
            setup.phonePart ? { text: setup.sioul.text("appnotes-does") } : null,
            setup.phonePart ? { text: setup.sioul.text("appnotes-never") } : null,
            setup.phonePart ? { text: setup.sioul.text("appnotes-always") } : null,
            setup.phonePart ? { text: setup.sioul.text("appnotes-privacy") } : null
        ]
    }

    Label {
        visible: setup.phonePart
        Layout.fillWidth: true
        text: setup.sioul.text("appnotes-short")
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: setup.theme.text
    }

    // ---------------------------------------------------------------- the access
    ManualHeading {
        visible: setup.phonePart
        Layout.topMargin: 12
        sioul: setup.sioul
        theme: setup.theme
        text: setup.sioul.text(setup.shown.access ? "appnotes-access-on" : "appnotes-access-off")
        minor: true
        notes: [{ text: setup.sioul.text("appnotes-step-narrow") }]
    }
    Label {
        visible: setup.phonePart && setup.shown.access && setup.shown.heard !== ""
        text: setup.shown.heard
        Layout.fillWidth: true
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: setup.theme.muted
    }
    Label {
        visible: setup.phonePart && !setup.shown.access
        text: setup.sioul.text("appnotes-steps")
        Layout.fillWidth: true
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: setup.theme.muted
    }
    Label {
        visible: setup.phonePart && !setup.shown.access && setup.shown.restricted
        text: setup.sioul.text("appnotes-step-restricted")
        Layout.fillWidth: true
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: setup.theme.muted
    }
    Label {
        visible: setup.phonePart && !setup.shown.access
        text: setup.sioul.text("appnotes-step-access")
        Layout.fillWidth: true
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: setup.theme.muted
    }
    Flow {
        visible: setup.phonePart
        Layout.fillWidth: true
        spacing: 6

        Button {
            visible: !setup.shown.access && setup.shown.restricted
            width: Math.min(implicitWidth, parent ? parent.width : implicitWidth)
            text: setup.sioul.text("appnotes-open-info")
            onClicked: setup.act("open-info", {})
        }
        Button {
            width: Math.min(implicitWidth, parent ? parent.width : implicitWidth)
            text: setup.sioul.text("appnotes-open-access")
            onClicked: setup.act("open-access", {})
        }
    }
    Label {
        visible: setup.phonePart && !setup.shown.contacts
        text: setup.sioul.text("appnotes-contacts-off")
        Layout.fillWidth: true
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: setup.theme.muted
    }
    Button {
        visible: setup.phonePart && !setup.shown.contacts
        text: setup.sioul.text("appnotes-contacts-ask")
        onClicked: setup.act("contacts", {})
    }

    // ---------------------------------------------------------------- holding, and when
    // Holding, people's messages held too and the line in the shade are switched in Settings ▸ What
    // reaches you ▸ Other apps on your phones (the redesign of 24 November 2026), with the gathered times.
    ManualHeading {
        visible: setup.phonePart
        sioul: setup.sioul
        theme: setup.theme
        text: setup.shown.times
        minor: true
        notes: [{ text: setup.sioul.text("appnotes-sound") }]
    }
    Label {
        visible: setup.phonePart && setup.shown.rang.length > 0
        text: setup.sioul.text("appnotes-rang")
        Layout.fillWidth: true
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: setup.theme.text
    }
    Repeater {
        model: setup.phonePart ? setup.shown.rang : []

        delegate: RowLayout {
            id: rang

            required property var modelData

            Layout.fillWidth: true
            spacing: 6

            Label {
                Layout.fillWidth: true
                text: rang.modelData.line
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: setup.theme.text
            }
            Button {
                text: setup.sioul.text("appnotes-make-silent")
                onClicked: setup.silencing
                    ? setup.act("silence-channel", { package: rang.modelData.package, channel: rang.modelData.channel })
                    : setup.act("open-channel", { package: rang.modelData.package, channel: rang.modelData.channel })
            }
        }
    }

    // ---------------------------------------------------------------- made silent by Sioul
    // Linked to your computer (Android's companion-device link), Sioul makes the gathered
    // apps' channels silent itself (appnotes.rs, `channels`); each app's sound given back here.
    RowLayout {
        visible: setup.phonePart && setup.shown.link.available && !setup.silencing && !setup.shown.link.giving_back
        spacing: 4

        Button {
            Layout.fillWidth: true
            Layout.maximumWidth: implicitWidth
            text: setup.sioul.text("appnotes-link")
            onClicked: setup.act("link", {})
        }
        ManualButton {
            sioul: setup.sioul
            theme: setup.theme
            about: setup.sioul.text("appnotes-link")
            notes: [{ text: setup.sioul.text("appnotes-link-help") }]
        }
    }
    Label {
        visible: setup.phonePart && setup.silencing
        Layout.topMargin: 6
        text: setup.sioul.text("appnotes-linked")
        Layout.fillWidth: true
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: setup.theme.text
    }
    // Stopped: the sounds given back by the listener, whenever it is bound and linked; said until done.
    Label {
        visible: setup.phonePart && setup.shown.link.giving_back
        Layout.topMargin: 6
        text: setup.sioul.text(setup.shown.access ? "appnotes-giving-back" : "appnotes-giving-back-no-access")
        Layout.fillWidth: true
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: setup.shown.access ? setup.theme.text : setup.theme.warm
    }
    Label {
        visible: setup.phonePart && setup.shown.link.given_back
        Layout.topMargin: 6
        text: setup.sioul.text("appnotes-given-back")
        Layout.fillWidth: true
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: setup.theme.text
    }
    Label {
        visible: setup.phonePart && !setup.shown.link.linked && setup.shown.silenced.length > 0
        text: setup.sioul.text("appnotes-link-gone")
        Layout.fillWidth: true
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: setup.theme.warm
    }
    Label {
        visible: setup.phonePart && setup.shown.silenced.length > 0
        text: setup.sioul.text("appnotes-silenced")
        Layout.fillWidth: true
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: setup.theme.text
    }
    Repeater {
        model: setup.phonePart ? setup.shown.silenced : []

        delegate: RowLayout {
            id: quieted

            required property var modelData

            Layout.fillWidth: true
            spacing: 6

            Label {
                Layout.fillWidth: true
                text: quieted.modelData.line
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: setup.theme.text
            }
            Button {
                text: setup.sioul.text(setup.shown.link.linked ? "appnotes-give-sound" : "appnotes-open-app")
                onClicked: setup.shown.link.linked
                    ? setup.act("set", { key: "app." + quieted.modelData.package + ".sound", value: "keep" })
                    : setup.act("open-app", { package: quieted.modelData.package })
            }
        }
    }
    RowLayout {
        visible: setup.phonePart && setup.silencing
        spacing: 4

        Button {
            Layout.fillWidth: true
            Layout.maximumWidth: implicitWidth
            flat: true
            text: setup.sioul.text("appnotes-unlink")
            onClicked: setup.act("unlink", {})
        }
        ManualButton {
            sioul: setup.sioul
            theme: setup.theme
            about: setup.sioul.text("appnotes-unlink")
            notes: [{ text: setup.sioul.text("appnotes-uninstall") }]
        }
    }
    Label {
        visible: setup.phonePart && (setup.shown.link.linked || setup.shown.link.giving_back)
        text: setup.sioul.text("appnotes-uninstall-short")
        Layout.fillWidth: true
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.pixelSize: 13
        color: setup.theme.muted
    }

    // ---------------------------------------------------------------- by time
    // Each app and conversation a row of the matrix (attention.rs, its
    // sources' rows): a press on a mark opens its choices in words, saved at
    // once, the row whole ("attention.app.<package>").
    ManualHeading {
        visible: setup.byTime
        Layout.topMargin: 18
        sioul: setup.sioul
        theme: setup.theme
        text: setup.sioul.text("appnotes-by-time")
        notes: [
            { text: setup.sioul.text(setup.computerPart ? "appnotes-by-time-computer" : "appnotes-by-time-help") },
            setup.listsPart ? { text: setup.sioul.text("appnotes-by-time-limits") } : null,
            setup.listsPart && setup.shown.more === true ? { text: setup.sioul.text("appnotes-by-time-more") } : null
        ]
    }
    AttentionGrid {
        visible: setup.byTime && setup.shown.grid.rows.length > 0
        Layout.fillWidth: true
        // As wide as the page, never wider: on a phone the times' names stand upright.
        Layout.preferredWidth: 0
        setting: ({ grid: setup.shown.grid })
        sioul: setup.sioul
        theme: setup.theme
        onSave: (key, value, shown) => setup.act("row", { key: key, words: value, shown: shown })
    }

    // ---------------------------------------------------------------- apps, conversations, sites
    ManualHeading {
        visible: setup.listsPart
        Layout.topMargin: 18
        sioul: setup.sioul
        theme: setup.theme
        text: setup.sioul.text("appnotes-apps")
        notes: [{ text: setup.sioul.text("appnotes-apps-help") }]
    }
    Label {
        visible: setup.listsPart && setup.shown.apps.length === 0
        text: setup.sioul.text("appnotes-apps-none")
        Layout.fillWidth: true
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: setup.theme.muted
    }
    KeptRows {
        id: appRows

        list: setup.listsPart ? setup.shown.apps : []
        keyOf: app => app.package

        delegate: ColumnLayout {
            id: app

            required property int rowKey
            readonly property var modelData: appRows.entry(app.rowKey)

            Layout.fillWidth: true
            Layout.bottomMargin: 6
            spacing: 2

            SettingRow {
                Layout.fillWidth: true
                setting: app.modelData.kind
                sioul: setup.sioul
                theme: setup.theme
                heldUntilWritten: false
                onSave: (key, value) => setup.act("set", { key: key, value: value })
            }
            // Its row by time, in one sentence.
            Label {
                Layout.fillWidth: true
                text: app.modelData.times || ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: setup.theme.muted
            }
            SettingRow {
                Layout.fillWidth: true
                setting: app.modelData.area
                sioul: setup.sioul
                theme: setup.theme
                heldUntilWritten: false
                onSave: (key, value) => setup.act("set", { key: key, value: value })
            }
            Button {
                Layout.fillWidth: true
                Layout.maximumWidth: implicitWidth
                text: setup.sioul.text("appnotes-open-app")
                onClicked: setup.act("open-app", { package: app.modelData.package })
            }
        }
    }
    ManualHeading {
        visible: setup.listsPart && setup.shown.conversations.length > 0
        Layout.topMargin: 18
        sioul: setup.sioul
        theme: setup.theme
        text: setup.sioul.text("appnotes-conversations")
        notes: [{ text: setup.sioul.text("appnotes-conversations-help") }]
    }
    // Each conversation, its choice; Always through, a press to mark it Priority in Android,
    // without which the phone's own do-not-disturb (Sioul's modes) silences it.
    KeptRows {
        id: conversationRows

        list: setup.listsPart ? setup.shown.conversations : []
        keyOf: setting => setting.key

        delegate: ColumnLayout {
            id: talk

            required property int rowKey
            readonly property var modelData: conversationRows.entry(talk.rowKey)
            readonly property bool always: talk.modelData.value === "always"

            Layout.fillWidth: true
            spacing: 2

            SettingRow {
                Layout.fillWidth: true
                setting: talk.modelData
                sioul: setup.sioul
                theme: setup.theme
                heldUntilWritten: false
                onSave: (key, value) => setup.act("set", { key: key, value: value })
            }
            Label {
                visible: talk.modelData.important === true
                Layout.fillWidth: true
                text: setup.sioul.text(talk.always ? "appnotes-priority-on" : "appnotes-priority-warn")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: talk.always ? setup.theme.muted : setup.theme.warm
            }
            Button {
                Layout.fillWidth: true
                Layout.maximumWidth: implicitWidth
                visible: talk.always && talk.modelData.important !== true
                flat: true
                text: setup.sioul.text("appnotes-priority-open")
                onClicked: setup.act("open-conversation", { key: talk.modelData.talk })
            }
        }
    }
    ManualHeading {
        visible: setup.listsPart && setup.shown.sites.length > 0
        Layout.topMargin: 18
        sioul: setup.sioul
        theme: setup.theme
        text: setup.sioul.text("appnotes-sites")
    }
    KeptRows {
        id: siteRows

        list: setup.listsPart ? setup.shown.sites : []
        keyOf: setting => setting.key

        delegate: SettingRow {
            required property int rowKey
            readonly property var modelData: siteRows.entry(rowKey)

            Layout.fillWidth: true
            setting: modelData
            sioul: setup.sioul
            theme: setup.theme
            heldUntilWritten: false
            onSave: (key, value) => setup.act("set", { key: key, value: value })
        }
    }
}
