// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What belongs to Sioul as a whole rather than to one page: language and
// colours, working hours, the usual meals and sleep and days off, what
// reaches you and when (ReachesTab.qml), the words Sioul looks for
// (WordsTab.qml), reminders, the pauses, your folder and sharing, your
// devices (DevicesTab.qml: each phone's card, with what sets it up),
// invoices, extensions (ExtensionsTab.qml). What one page alone reads is behind that page's ⚙ (SettingDoor.qml
// opens it by its key). Each setting says in a sentence what it changes and
// is saved at once.
//
// On a computer, the sections are tabs across the page (Tabs.qml), and each
// section's rows sit in a centred column of legible width (PageColumn.qml),
// grouped under their headings in frames (Section.qml); What reaches you and
// Devices, tables and grids, take the whole width. On a phone, the page
// opens on the list of its sections, each with a line saying what it holds;
// a tap opens one, and Back (the system's, or the arrow in the page's bar)
// returns to the list. A link to a setting opens its section, there as here.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Item {
    id: page

    required property var sioul
    required property var theme

    property var rows: []
    property string problem: ""
    // The sharing panel, made the first time its tab is shown, then kept.
    readonly property var share: shareLoader.item
    // The devices' tab, while it is shown.
    readonly property var devices: devicesLoader.item
    // Let go after a while unseen (PageKeeper.qml): never while this device joins your others,
    // the sharing asks you something or one of its acts waits for its answer (a version put
    // back, held notes put back, the server's start, « Send everything again », its acts off the
    // window's thread, the devices' « Remove its files »), nor while a setting changed here is
    // on its way to the files (its refusal is said by this page); made again, at the section that was shown.
    function keepMade() {
        const share = page.share
        if (share !== null && (share.joining === true || share.asking !== "" || share.puttingBack === true || share.bringingBack !== ""
                || share.starting === true || share.sending === true || share.shareActs.pending > 0))
            return true
        if (page.devices !== null && page.devices.shareActs.pending > 0)
            return true
        return page.pendingSettings.onItsWay()
    }
    function keptState() {
        return { section: page.section, list: page.listShown, scroll: page.listShown ? 0 : sectionScroll.place() }
    }
    function restoreState(state) {
        if (!state)
            return
        page.section = state.section || "look"
        page.listShown = state.list !== false
        sectionScroll.restore(state.scroll)
    }
    // The place in the section shown, given back as above (in memory only).
    KeptScroll {
        id: sectionScroll

        sioul: page.sioul
        writes: false
        view: scroll
    }
    property bool shareMade: page.section === "files"
    onSectionChanged: {
        if (page.section === "files")
            page.shareMade = true
        // A section asked for (a link, a step of the pictures) opens, on a phone too.
        page.listShown = false
        // Calls: the phone's card in Devices, its Calls unfolded; Back on a phone returns to the list.
        if (page.section === "calls")
            Qt.callLater(() => {
                page.showSetting("devices.calls")
                page.linked = false
            })
    }
    // The window's commands (Commands.qml), whose keys the tab Keys changes; null in a stand-in.
    property var commands: null
    // One tab at a time: how it looks, the hours, what reaches you, the words,
    // reminders, the pauses, your folder and sharing, your devices, invoices;
    // the keys of the window's commands, where a keyboard is attached; extensions (docs/extensions.md); what AI agents may use (each project
    // closed to them until opened). The texts a device without
    // telephony sends through the phone are the Texts page's ⚙.
    // What a phone sets up (its calls, what Android must allow, other apps'
    // notifications, its texts) is in its own card in Devices (design of 18
    // November 2026: the tab "This phone" merged into it).
    // Calls (the owner's word of 4 December 2026: easy to find): one step from the first page, it opens
    // the Calls of this phone's card, else of the first phone's, unfolded with its call screening
    // (`settings:devices.calls`); a place to reach them, no setting of its own.
    // No tab for the rules: they have their own place, the last of the menu (RulesPage.qml, the
    // owner's word of 5 December 2026), and a tab holding only a link to it would be a second door
    // that says where they went (the interface's rule 1); SettingDoor.qml sends `rules` there.
    // Features (docs/features.md): each optional part of Sioul, on or off; a tab of a feature
    // that is off (Invoices') leaves (`sioul.features`'s hidden sections; it fails open).
    readonly property var hiddenSections: {
        try {
            const hidden = JSON.parse(page.sioul.features || "{}").hidden
            return hidden && Array.isArray(hidden.sections) ? hidden.sections : []
        } catch (e) {
            return []
        }
    }
    readonly property var sections: ["look", "hours", "attention", "words", "reminders", "pauses", "files", "store", "calls", "devices", "invoices", "extensions", "ai", "keys", "issues", "features"].filter(s => page.hiddenSections.indexOf(s) < 0 && (s !== "keys" || page.sioul.keyboard !== false))
    // On Android. The system's; the layout test of the tabs sets it to
    // measure a phone's row (tst_settingstabs.qml).
    property bool android: Qt.platform.os === "android"
    // A tab's name's key.
    function tabKey(section) {
        return "settings-tab-" + section
    }
    // The guide's section about each (docs/manual.md).
    readonly property var places: ({
            "look": "settings#display",
            "hours": "settings#hours",
            "attention": "settings#what-reaches-you",
            "words": "settings#words",
            "reminders": "settings#reminders",
            "pauses": "settings#pauses",
            "files": "settings#your-folder-and-sharing",
            "store": "settings#sealing",
            "calls": "settings#calls",
            "devices": "settings#devices",
            "invoices": "settings#invoices",
            "extensions": "settings#extensions",
            "ai": "settings#ai-agents",
            "keys": "settings#keys",
            "issues": "settings#problems",
            "features": "settings#features"
        })
    // What the window's bar says on a phone: the section open, "Settings" over the list.
    readonly property string barTitle: page.phone && !page.listShown ? page.sioul.text(page.tabKey(page.section)) : ""
    readonly property string barManual: page.listShown ? "" : page.places[page.section] || ""
    // What a section holds, in one line, for the phone's list: each key written out, so that the
    // messages' check finds every one in each language.
    function about(section) {
        switch (section) {
        case "look":
            return page.sioul.text("settings-about-look")
        case "hours":
            return page.sioul.text("settings-about-hours")
        case "attention":
            return page.sioul.text("settings-about-attention")
        case "words":
            return page.sioul.text("settings-about-words")
        case "reminders":
            return page.sioul.text("settings-about-reminders")
        case "pauses":
            return page.sioul.text("settings-about-pauses")
        case "files":
            return page.sioul.text("settings-about-files")
        case "store":
            return page.sioul.text("settings-about-store")
        case "calls":
            return page.sioul.text("settings-about-calls")
        case "devices":
            return page.sioul.text("settings-about-devices")
        case "invoices":
            return page.sioul.text("settings-about-invoices")
        case "extensions":
            return page.sioul.text("settings-about-extensions")
        case "ai":
            return page.sioul.text("settings-about-ai")
        case "keys":
            return page.sioul.text("settings-about-keys")
        case "issues":
            return page.sioul.text("settings-about-issues")
        case "features":
            return page.sioul.text("settings-about-features")
        }
        return ""
    }
    // The pause's screen tried from its setup (main.qml shows it, nothing held).
    signal tryPause
    property string section: "look"
    // What reaches you, the words and AI agents draw their own rows (ReachesTab.qml, WordsTab.qml, AgentsTab.qml): none listed here.
    // On a phone's list, none: the section's rows are made when it is opened.
    readonly property var shown: page.listed || page.section === "attention" || page.section === "words" || page.section === "ai" ? [] : page.rows.filter(r => r.section === page.section)
    // A view of What reaches you asked for before its tab was made: shown once it is.
    property string reachesAsked: ""
    // A list of the words asked for ("words.voicemail.operators") before its tab was made: its line opened once it is.
    property string wordsAsked: ""
    // A phone: the sections as a list, one open at a time.
    readonly property bool phone: page.theme.compact
    // On a phone, the list of sections shows, rather than the one open.
    property bool listShown: true
    readonly property bool listed: page.phone && page.listShown
    // On a phone, the section open came from a link elsewhere (a notice, the Porch, another
    // page): Back returns where the link was, as from any page, not to the list.
    property bool linked: false
    // On a phone, a section opened from the list: Back returns to it (main.qml's `goBack`).
    readonly property bool canGoBack: page.phone && !page.listShown && !page.linked
    function back() {
        page.listShown = true
        page.linked = false
    }
    // The rows shown, gathered by heading, in their order: one frame each (Section.qml).
    readonly property var groups: {
        const groups = []
        for (const row of page.shown) {
            const last = groups.length > 0 ? groups[groups.length - 1] : null
            if (last !== null && last.group === row.group)
                last.rows.push(row)
            else
                groups.push({ group: row.group, rows: [row] })
        }
        return groups
    }

    // A section shown, from its tab or the phone's list: from its top.
    function open(section) {
        page.section = section
        page.listShown = false
        page.linked = false
        scroll.ScrollBar.vertical.position = 0
    }

    // The rows, made off the window's thread (Asked.qml; issue #4: on Windows the
    // reads behind them held the window grey for a minute): the page shows at once,
    // its rows when they come, a line saying they are being read meanwhile.
    // `said`: asked after a write this page waits on: the reading comes even unchanged.
    function reload(said) {
        rowsAsked.again(said === true)
    }
    Asked {
        id: rowsAsked

        sioul: page.sioul
        kind: "settings-parameters"
        direct: () => page.sioul.settings("parameters")
        onArrived: text => {
            page.rows = JSON.parse(text)
            // A value written that this reading does not hold: one more reading, at once (R12-5).
            if (page.pendingSettings.arrived(page.rows))
                page.reload(true)
            // A setting asked for before the rows came: shown now.
            if (page.settingAsked !== "") {
                const key = page.settingAsked
                page.settingAsked = ""
                page.showSetting(key)
            }
        }
    }
    readonly property bool rowsKnown: rowsAsked.known
    // A setting asked for (a link) before the rows came.
    property string settingAsked: ""

    // `shown`: the value the row showed: a list's change is set over the files as they are now.
    // Written by the settings' writer: read again once written, or its problem said.
    function save(key, value, shown) {
        page.pendingSettings.asked(key, value)
        page.problem = shown === undefined ? page.sioul.setSetting(key, JSON.stringify(value)) : page.sioul.changeSetting(key, JSON.stringify(shown), JSON.stringify(value))
        // Refused at once: never written, the files' value shown.
        if (page.problem !== "")
            page.pendingSettings.forget(key)
    }

    // What this page asked and has not read back yet: its rows show it meanwhile (review 10 R10-4).
    readonly property PendingSettings pendingSettings: PendingSettings {}

    // A change asked here, written: read again, or its problem said; another page's key is not
    // this page's (review 10 R10-14).
    Connections {
        target: page.sioul
        ignoreUnknownSignals: true

        function onSettingWritten(key, problem) {
            if (!page.pendingSettings.holds(key))
                return
            if (problem !== "")
                page.problem = problem
            if (page.pendingSettings.heard(key, problem) && page.visible)
                page.reload(true)
        }
    }

    // Left, on a phone: the list again at the next visit.
    onVisibleChanged: {
        if (visible)
            page.reload()
        else if (page.phone)
            page.back()
    }

    // An item of the page brought to the top of its view (the pictures' steps).
    function bringIntoView(item) {
        const flick = scroll.contentItem as Flickable
        if (item && flick)
            flick.contentY = Math.max(0, Math.min(item.mapToItem(column, 0, 0).y - 12, flick.contentHeight - flick.height))
    }

    // Further down by a part of the page.
    function scrollBy(part) {
        const bar = scroll.ScrollBar.vertical
        bar.position = Math.min(1 - bar.size, bar.position + part)
    }

    // What reaches you at one of its views ("attention.dnd"), times
    // ("attention.pause") or channels ("attention.calls"); the older screens'
    // keys lead there too ("notify", "dnd.people", "calls").
    function showReaches(key) {
        page.section = "attention"
        page.listShown = false
        page.linked = true
        scroll.ScrollBar.vertical.position = 0
        page.reachesAsked = key.startsWith("attention.") ? key.slice("attention.".length) : "time"
        if (reaches.item)
            page.showAsked()
    }

    // The line holding a list of the words, opened.
    function showWords() {
        const asked = page.wordsAsked
        page.wordsAsked = ""
        const words = wordsLoader.item as WordsTab
        if (words)
            words.show(asked)
    }

    // What reaches you's tab or part asked (ReachesTab.show): Your rules at a
    // part ("person", "people", a channel, "own", "exceptions", "circles",
    // "dnd", "calls"), What comes when for a time or a layer ("pause",
    // "sleep") and "table". "people" (Your people's line: a person's page, the
    // notice said once) and "circles" (Who is in which circle) are parts, never
    // times (review M3).
    function showAsked() {
        const asked = page.reachesAsked
        page.reachesAsked = ""
        const tab = reaches.item as ReachesTab
        if (!tab)
            return
        const parts = ["rules", "person", "people", "own", "exceptions", "circles", "dnd", "table"]
        if (parts.includes(asked))
            tab.show(asked, "")
        else if (["mail", "calls", "messages"].includes(asked))
            tab.show("rules", asked)
        else if (asked === "time" || asked === "")
            tab.show("rules", "")
        else
            tab.show("time", asked)
    }

    // One setting in view: where the Porch sends you for the hours. Once the
    // page is laid out, which takes a moment after it shows.
    function showSetting(key) {
        // What the tab "This phone" held is this device's card in Devices ("phone"); who rings
        // when, each phone's section Calls ("calls"); each app by time, a phone's card ("apps").
        // What this device is: that card too, its one place (no tab draws its row: section "device").
        // What Sioul keeps here: its own tab since 9 December 2026 ("store"; "devices.store" led to
        // this device's card in Devices before).
        const older = { "notify": "attention.own", "dnd": "attention.dnd", "dnd.button": "attention.dnd", "dnd.focus": "attention.dnd", "dnd.pauses": "attention.dnd", "dnd.sleep": "attention.dnd", "dnd.people": "attention.circles", "phone": "devices.here", "calls": "devices.calls", "apps": "devices.apps", "device_kind": "devices.here", "devices.store": "store" }
        key = older[key] || key
        if (key === "attention" || key.startsWith("attention.")) {
            page.showReaches(key)
            return
        }
        if (key.startsWith("words.")) {
            page.section = "words"
            page.listShown = false
            page.linked = true
            scroll.ScrollBar.vertical.position = 0
            page.wordsAsked = key
            if (wordsLoader.item)
                page.showWords()
            return
        }
        const row = page.rows.find(r => r.key === key)
        // Its section not known before the rows come: shown once they are.
        if (!row && !page.rowsKnown && !page.sections.includes(key.split(".")[0])) {
            page.settingAsked = key
            page.reload()
            return
        }
        if (row)
            page.section = row.section
        // A tab without settings of its own (Calls): the tab itself.
        else if (page.sections.includes(key))
            page.section = key
        // A part of a tab by its name ("devices.here", "devices.calls", "devices.apps"): the tab, the
        // part brought into view by it (DevicesTab.reveal: a card's Details, a phone's section).
        else if (page.sections.includes(key.split(".")[0]))
            page.section = key.split(".")[0]
        page.listShown = false
        page.linked = true
        toSetting.key = key
        toSetting.restart()
    }

    Timer {
        id: toSetting

        property string key: ""

        interval: 150
        onTriggered: {
            // A door into a device's card: its Details opened, its section unfolded, brought into
            // view by the tab once laid out (DevicesTab.reveal, `shown`); else the tab.
            const devices = devicesLoader.item as DevicesTab
            if (devices && (["devices.here", "devices.calls", "devices.apps", "devices.messages"].includes(toSetting.key) || toSetting.key.startsWith("devices.calls/"))) {
                devices.reveal(toSetting.key.slice("devices.".length))
                return
            }
            // Said in the clients' own list.
            const key = toSetting.key === "clients.protect.keep_tied" ? "client" : toSetting.key
            const item = page.rowItem(column, key)
            // A project's or a person's page leads to its choice: their list opened where it is.
            const agents = agentsLoader.item as AgentsTab
            if (item && agents && ["project", "person", "client"].includes(key))
                Qt.callLater(() => agents.openWord(key))
            const flick = scroll.contentItem as Flickable
            if (item && flick)
                flick.contentY = Math.max(0, Math.min(item.mapToItem(column, 0, 0).y - 12, flick.contentHeight - flick.height))
        }
    }

    // A setting's row, by its key, among the frames (`setting:<key>`).
    function rowItem(item, key) {
        if (item.objectName === "setting:" + key)
            return item
        for (let i = 0; i < item.children.length; i++) {
            const found = page.rowItem(item.children[i], key)
            if (found)
                return found
        }
        return null
    }

    // An item of the page by its name, scrolled to the top of the view (the window's pictures).
    function revealNamed(name) {
        const find = item => {
            if (item.objectName === name)
                return item
            for (let i = 0; i < item.children.length; i++) {
                const found = find(item.children[i])
                if (found)
                    return found
            }
            return null
        }
        const item = find(column)
        const flick = scroll.contentItem as Flickable
        if (item && flick)
            flick.contentY = Math.max(0, Math.min(item.mapToItem(column, 0, 0).y - 12, flick.contentHeight - flick.height))
    }

    // Sharing, at the end of the files' tab.
    function toEnd() {
        page.section = "files"
        page.listShown = false
        page.linked = true
        Qt.callLater(() => scroll.ScrollBar.vertical.position = 1 - scroll.ScrollBar.vertical.size)
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: page.theme.gap
        spacing: 6

        // "Settings"; on a phone, the window's bar says it, or the section open (`barTitle`).
        RowLayout {
            objectName: "settingsTitle"
            visible: !page.phone
            Layout.fillWidth: true
            spacing: 4

            Label {
                Layout.fillWidth: true
                text: page.sioul.text("ui-parameters")
                font.pixelSize: 22
                wrapMode: Text.Wrap
                color: page.theme.text
            }
            // The section open; on a phone, the window's bar holds it (`barManual`).
            ManualButton {
                sioul: page.sioul
                theme: page.theme
                about: page.sioul.text(page.tabKey(page.section))
                place: page.places[page.section] || "settings#in-short"
            }
        }
        // The sections, across the page (a computer's).
        Tabs {
            objectName: "settingsTabs"
            visible: !page.phone
            Layout.fillWidth: true
            theme: page.theme
            name: page.sioul.text("ui-parameters")
            // On a phone, none made: the list stands for them.
            model: page.phone ? [] : page.sections.map(s => ({ id: s, text: page.sioul.text(page.tabKey(s)) }))
            current: page.section
            onChosen: id => page.open(id)
        }

        // A phone's list of the sections: each its name and what it holds.
        ScrollView {
            id: list

            visible: page.listed
            Layout.fillWidth: true
            Layout.fillHeight: true
            contentWidth: availableWidth
            clip: true

            ColumnLayout {
                width: list.availableWidth
                spacing: 0

                Repeater {
                    model: page.listed ? page.sections : []

                    delegate: AbstractButton {
                        id: entry

                        required property string modelData

                        objectName: "settingsSection:" + entry.modelData
                        Layout.fillWidth: true
                        hoverEnabled: true
                        padding: 12
                        leftPadding: 4
                        rightPadding: 4
                        text: page.sioul.text(page.tabKey(entry.modelData))
                        Accessible.role: Accessible.Button
                        Accessible.name: entry.text
                        Accessible.description: page.about(entry.modelData)
                        onClicked: page.open(entry.modelData)

                        contentItem: RowLayout {
                            spacing: 10

                            ColumnLayout {
                                Layout.fillWidth: true
                                // What the row leaves it, its words wrapping: it never widens the row.
                                Layout.preferredWidth: 0
                                spacing: 2

                                Label {
                                    Layout.fillWidth: true
                                    text: entry.text
                                    textFormat: Text.PlainText
                                    font.pixelSize: 17
                                    wrapMode: Text.Wrap
                                    color: page.theme.text
                                }
                                Label {
                                    Layout.fillWidth: true
                                    text: page.about(entry.modelData)
                                    textFormat: Text.PlainText
                                    font.pixelSize: 13
                                    wrapMode: Text.Wrap
                                    color: page.theme.muted
                                }
                            }
                            Icon {
                                iconName: "go-next"
                                size: 16
                            }
                        }
                        background: Rectangle {
                            color: entry.down ? page.theme.hover : "transparent"
                            // The keyboard's focus (a narrow window on a computer): a ring.
                            radius: page.theme.radius
                            border.width: entry.visualFocus ? 2 : 0
                            border.color: page.theme.focus

                            Rectangle {
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.bottom: parent.bottom
                                height: 1
                                color: page.theme.line
                            }
                        }
                    }
                }
            }
        }

        ScrollView {
            id: scroll

            visible: !page.listed
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.topMargin: page.phone ? 0 : 6
            contentWidth: availableWidth
            clip: true

            // The section's rows in a legible column, centred; Devices, What reaches you's What
            // comes when, the whole width.
            PageColumn {
                id: column

                theme: page.theme
                room: scroll.availableWidth
                wide: page.section === "devices" || (page.section === "attention" && (reaches.item as ReachesTab) !== null && (reaches.item as ReachesTab).view === "table")
                spacing: 6

                // The rows not come yet (`rowsAsked`): said calmly, in their place.
                Label {
                    objectName: "settingsReading"
                    visible: !page.rowsKnown && !page.listed && page.section !== "attention" && page.section !== "words" && page.section !== "keys" && page.section !== "issues"
                    Layout.fillWidth: true
                    Layout.topMargin: 12
                    text: page.sioul.text("settings-reading")
                    wrapMode: Text.Wrap
                    color: page.theme.muted
                }
                Label {
                    visible: page.problem !== ""
                    Layout.fillWidth: true
                    text: page.problem
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: page.theme.warm
                }

                // A setting changed, here or on another device: the section keeps its place
                // (ListPlace.qml); another section, from its top.
                ListPlace {
                    id: settingsPlace

                    view: scroll
                    source: page.groups
                    scope: page.section
                }

                // Each heading's rows in a frame of their own.
                KeptRows {
                    id: groupRows

                    keyOf: group => group.group
                    list: settingsPlace.rows

                    delegate: Section {
                        id: group

                        required property int rowKey
                        readonly property var modelData: groupRows.entry(group.rowKey)
                        required property int index
                        readonly property string placeKey: "group:" + group.modelData.group
                        // A group with no heading of its own (Time zone): each row's « ? » stands
                        // beside its name, not alone above the frame.
                        readonly property bool heads: group.title !== "" || group.modelData.rows.some(row => page.theme.settingSilent(row))

                        Layout.fillWidth: true
                        Layout.topMargin: group.index === 0 ? 6 : 14
                        theme: page.theme
                        title: page.theme.plain(group.modelData.group)
                        sioul: page.sioul
                        notes: group.heads ? page.theme.settingNotes(group.modelData.rows) : []
                        headingOnly: group.modelData.rows.every(row => page.theme.settingSilent(row))
                        body.spacing: 14

                        KeptRows {
                            id: settingRows

                            keyOf: setting => setting.key
                            list: group.modelData.rows

                            delegate: SettingRow {
                                required property int rowKey
                                readonly property var modelData: settingRows.entry(rowKey)
                                readonly property string placeKey: modelData.key

                                objectName: "setting:" + modelData.key
                                explained: group.heads
                                visible: !page.theme.settingSilent(modelData)
                                Layout.fillWidth: true
                                setting: modelData
                                pending: page.pendingSettings.values
                                sioul: page.sioul
                                theme: page.theme
                                onSave: (key, value, shown) => page.save(key, value, shown)
                            }
                        }
                    }
                }

                // Every permission of AI agents, in words, each changed where it is read (docs/mcp.md).
                Loader {
                    id: agentsLoader

                    active: page.section === "ai" && !page.listed
                    visible: active
                    Layout.fillWidth: true

                    sourceComponent: Component {
                        AgentsTab {
                            sioul: page.sioul
                            theme: page.theme
                            rows: page.rows.filter(r => r.section === "ai")
                            pending: page.pendingSettings.values
                            onSave: (key, value, shown) => page.save(key, value, shown)
                        }
                    }
                }

                // What AI agents changed these 30 days, each with Undo while it can be (docs/mcp.md).
                Loader {
                    active: page.section === "ai"
                    visible: active
                    Layout.fillWidth: true
                    Layout.maximumWidth: implicitWidth

                    sourceComponent: Component {
                        Button {
                            id: agentChanges

                            readonly property AgentChangesPopup list: AgentChangesPopup {
                                anchor: agentChanges
                                below: true
                                sioul: page.sioul
                                theme: page.theme
                            }

                            objectName: "agentChanges"
                            text: page.sioul.text("agent-changes-open")
                            onClicked: agentChanges.list.open()
                        }
                    }
                }

                // The pauses' do-not-disturb, a try-out of the screen, the last pause forgotten (docs/pauses.md).
                Loader {
                    active: page.section === "pauses"
                    visible: active
                    Layout.fillWidth: true

                    sourceComponent: Component {
                        PauseSetup {
                            sioul: page.sioul
                            theme: page.theme
                            deviceShown: false
                            onTried: page.tryPause()
                        }
                    }
                }

                // What reaches you, and when: one place (docs/attention.md).
                Loader {
                    id: reaches

                    active: page.section === "attention"
                    visible: active
                    Layout.fillWidth: true
                    onLoaded: {
                        if (page.reachesAsked !== "")
                            page.showAsked()
                    }

                    sourceComponent: Component {
                        ReachesTab {
                            id: reachesTab

                            sioul: page.sioul
                            theme: page.theme
                            rows: page.rows.filter(r => r.section === "attention")
                            pending: page.pendingSettings.values
                            onSave: (key, value, shown) => {
                                page.save(key, value, shown)
                                reachesTab.reload()
                            }
                            onToTop: scroll.ScrollBar.vertical.position = 0
                            // A part asked for: its heading at the top of the page.
                            onReveal: item => {
                                const flick = scroll.contentItem as Flickable
                                if (item && flick)
                                    flick.contentY = Math.max(0, Math.min(item.mapToItem(column, 0, 0).y - 12, flick.contentHeight - flick.height))
                            }
                        }
                    }
                }

                // The words Sioul looks for (docs/words.md): the languages, then a line per thing recognised.
                Loader {
                    id: wordsLoader

                    active: page.section === "words"
                    visible: active
                    Layout.fillWidth: true
                    onLoaded: {
                        if (page.wordsAsked !== "")
                            page.showWords()
                    }

                    sourceComponent: Component {
                        WordsTab {
                            sioul: page.sioul
                            theme: page.theme
                            rows: page.rows.filter(r => r.section === "words")
                            pending: page.pendingSettings.values
                            onSave: (key, value, shown) => page.save(key, value, shown)
                            onToTop: scroll.ScrollBar.vertical.position = 0
                        }
                    }
                }

                Loader {
                    id: shareLoader

                    active: page.shareMade
                    visible: page.section === "files"
                    Layout.fillWidth: true
                    Layout.bottomMargin: 24

                    sourceComponent: Component {
                        SharePanel {
                            sioul: page.sioul
                            theme: page.theme
                            onStoreAsked: page.showSetting("store")
                        }
                    }
                }

                // What Sioul keeps on this device: sealed or in clear, how it opens, its ways back,
                // a copy in clear, the check (StorePage.qml, docs/store.md, "Its settings").
                Loader {
                    active: page.section === "store"
                    visible: active
                    Layout.fillWidth: true
                    Layout.bottomMargin: 24

                    sourceComponent: Component {
                        StorePage {
                            sioul: page.sioul
                            theme: page.theme
                        }
                    }
                }

                // Extensions: what the signed list offers, each enabled, signed in,
                // disabled or removed here (ExtensionsTab.qml, docs/extensions.md).
                Loader {
                    active: page.section === "extensions"
                    visible: active
                    Layout.fillWidth: true

                    sourceComponent: Component {
                        ExtensionsTab {
                            sioul: page.sioul
                            theme: page.theme
                        }
                    }
                }

                // The keys of the window's commands (KeysTab.qml), where a keyboard is attached.
                Loader {
                    active: page.section === "keys" && page.commands !== null
                    visible: active
                    Layout.fillWidth: true
                    Layout.bottomMargin: 24

                    sourceComponent: Component {
                        KeysTab {
                            sioul: page.sioul
                            theme: page.theme
                            commands: page.commands
                            onWanted: (key, value) => page.save(key, value)
                        }
                    }
                }

                // What does not work and needs fixing, on this device and the others (docs/issues.md).
                Loader {
                    active: page.section === "issues"
                    visible: active
                    Layout.fillWidth: true
                    Layout.bottomMargin: 24

                    sourceComponent: Component {
                        IssuesTab {
                            sioul: page.sioul
                            theme: page.theme
                            onAgentsAsked: page.showSetting("mcp.reach")
                        }
                    }
                }

                // Your devices: what each is, when it last opened and shared, what you
                // say it is for (docs/database.md, "Devices").
                Loader {
                    id: devicesLoader

                    active: page.section === "devices"
                    visible: active
                    Layout.fillWidth: true

                    sourceComponent: Component {
                        DevicesTab {
                            sioul: page.sioul
                            theme: page.theme
                            kindRow: page.rows.find(r => r.key === "device_kind") || null
                            pending: page.pendingSettings.values
                            onSave: (key, value, shown) => page.save(key, value, shown)
                            onSharingAsked: page.showSetting("files")
                            onStoreAsked: page.showSetting("store")
                            // What a door opened in a card, laid out: at the top of the page.
                            onShown: item => page.bringIntoView(item)
                        }
                    }
                }
            }
        }
    }
}
