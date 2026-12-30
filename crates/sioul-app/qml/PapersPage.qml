// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The papers wallet: the papers asked again and again, by family (identity,
// health, home, money, warranties), each with where it stands in words (valid
// until, time to renew, older than what is usually asked), its file one click
// away, its renewal planned as a task. No red, no count. A paper opens on the
// one side card beside the page (ThingCard.qml), a new one where you are.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Item {
    id: page

    required property var sioul
    required property var theme
    required property var window

    property var shown: ({ store: false, problem: "", kinds: [], families: [], choices: [], chips: [] })
    // The persons whose papers are shown, ticked together (a paper of any one of them);
    // none: everyone's (review 5, R5-4: persons never exclude each other as a filter).
    property var forIds: []
    // Words typed in the head's search: the papers whose title or holder hold them all.
    property string query: ""

    // The page's ⚙, open at one of its settings (the palette, SettingDoor.qml), or closed.
    function openSettings(open, key) {
        papersSettings.show(open)
        if (open && key)
            Qt.callLater(() => papersSettings.scrollTo(key))
    }

    function matches(paper) {
        const fold = text => (text || "").normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase()
        const words = fold(page.query).split(/\s+/).filter(w => w !== "")
        const text = fold((paper.title || "") + " " + (paper.holder || "") + " " + (paper.kind || ""))
        return words.every(w => text.indexOf(w) >= 0)
    }

    // A paper added, renewed or taken out: the page keeps its place (ListPlace.qml).
    ListPlace {
        id: papersPlace

        view: scroll
    }
    property string problem: ""
    // A narrow screen (a phone): a paper's buttons under it.
    readonly property bool narrow: page.width < 560
    // The paper to show once the page is read: its id.
    property string wanted: ""

    // A paper's renewal planned as a task, made by the forms' thread, never the window's
    // (`datedAct("plan-renewal")`, `dated::act`): each asked and not yet answered, by its token,
    // its paper. A press while its paper is asked makes nothing more; the answer's problem is
    // said, and the papers are read again.
    property var renewalPending: ({})
    // Let go after a while unseen (PageKeeper.qml): never while a renewal asked waits for its
    // answer; made again, the persons ticked, the words searched and the place in the page given
    // back, held in the keeper's memory (never written).
    readonly property bool keepMade: Object.keys(page.renewalPending).length > 0
    function keptState() {
        return { persons: page.forIds, query: page.query, scroll: papersScroll.place() }
    }
    function restoreState(state) {
        if (!state)
            return
        page.forIds = state.persons || []
        page.query = state.query || ""
        papersScroll.restore(state.scroll)
    }
    KeptScroll {
        id: papersScroll

        sioul: page.sioul
        writes: false
        view: scroll
    }
    function planRenewal(id) {
        if (Object.keys(page.renewalPending).some(token => page.renewalPending[token] === id))
            return
        const token = "plan-renewal " + id + " " + Date.now()
        const pending = Object.assign({}, page.renewalPending)
        pending[token] = id
        page.renewalPending = pending
        page.sioul.datedAct(token, "plan-renewal", JSON.stringify({ id: id }))
    }
    function renewalHeard(token, answer) {
        if (!Object.prototype.hasOwnProperty.call(page.renewalPending, token))
            return
        const pending = Object.assign({}, page.renewalPending)
        delete pending[token]
        page.renewalPending = pending
        page.problem = JSON.parse(answer || "{}").problem || ""
        page.reload()
    }

    // The wallet read off the window's thread (`ask("papers-view")`): the page shows what it
    // has at once and fills in on the answer, its place kept.
    readonly property Asked papersAsk: Asked {
        sioul: page.sioul
        kind: "papers-view"
        direct: () => typeof page.sioul.papers === "function" ? page.sioul.papers() : ""
        onArrived: text => papersPlace.keep(() => {
            page.shown = JSON.parse(text)
            const known = (page.shown.chips || []).map(c => c.id)
            if (page.forIds.some(id => known.indexOf(id) < 0))
                page.forIds = page.forIds.filter(id => known.indexOf(id) >= 0)
        })
    }

    function reload() {
        page.papersAsk.again()
        if (page.wanted !== "") {
            const id = page.wanted
            page.wanted = ""
            page.open(id)
        }
    }

    // A new paper on its side card where you are; from Add… (`fill`, `work::add_fill`), its title and its tie.
    function startNew(fill) {
        page.window.openCard({ kind: "paper", making: true, fill: { title: fill ? fill.title || "" : "", tie: fill ? fill.tie || "" : "" } })
    }

    // A paper made from a file kept (an attachment): its card, the file, its title and kind
    // given; tied to `tie` (its message) once made.
    function startFrom(file, title, kind, tie) {
        page.window.openCard({ kind: "paper", making: true, fill: { file: file, title: title || "", kind: kind || "other", tie: tie || "" } })
    }

    // A paper of the wallet, on its side card beside the page.
    function open(id) {
        page.window.openCard({ kind: "paper", itemId: id })
    }

    onVisibleChanged: if (visible) page.reload()
    Component.onCompleted: page.reload()

    // Papers come from your other devices: shown at once when this page is.
    Connections {
        target: page.sioul

        function onSharedIn(stores) {
            if (page.visible && (stores.indexOf("files/papers/") >= 0 || stores.indexOf("notes/sioul-papers.toml") >= 0))
                page.reload()
        }

        // Whom each paper is for, and the persons to choose.
        function onPersonsChanged() {
            if (page.visible)
                page.reload()
        }

        // A paper saved, renewed or taken out, here or elsewhere.
        function onPapersChanged() {
            if (page.visible)
                page.reload()
        }

        // A paper changed, made or taken out on its side card.
        function onThingWritten(token, answer) {
            page.renewalHeard(token, answer)
            if (page.visible && JSON.parse(answer || "{}").kind === "paper")
                page.reload()
        }
        function onThingMade(token, answer) {
            if (page.visible && JSON.parse(answer || "{}").kind === "paper")
                page.reload()
        }
    }

    ScrollView {
        id: scroll

        anchors.fill: parent
        anchors.margins: page.theme.gap
        contentWidth: availableWidth
        clip: true

        // A legible column, centred in the page (PageColumn.qml).
        PageColumn {
            theme: page.theme
            room: scroll.availableWidth
            spacing: 8

            // The one head (ViewHead.qml): Chercher, Personne; ⚙ at the right. No title (the
            // rail names the page), no sentence, no "new" button (« Nouveau » makes a paper).
            ViewHead {
                id: head

                objectName: "papersHead"
                Layout.fillWidth: true
                sioul: page.sioul
                theme: page.theme
                manual: "papers#in-short"
                manualAbout: page.sioul.text("ui-papers")
                searchText: page.query
                filtersSet: page.forIds.length > 0 ? 1 : 0
                onSearched: words => page.query = words
                onNewAsked: page.window.showNewMenu(head.toolsLine)
                onShowAll: {
                    forDrop.cleared = false
                    page.forIds = []
                }
                // The papers' folder, this device's own (`papers.folder`).
                settings: SettingsButton {
                    id: papersSettings

                    sioul: page.sioul
                    theme: page.theme
                    view: "papers"
                }

                // Whose papers: everyone's, or one person's (docs/persons.md).
                FilterDrop {
                    id: forDrop

                    // « Tout » unticked: every box empty, to tick from, everyone's still shown;
                    // never ticked again under the hand (review 6, R6-7).
                    property bool cleared: false

                    objectName: "papersFor"
                    visible: (page.shown.chips || []).length > 1
                    sioul: page.sioul
                    theme: page.theme
                    kind: "person"
                    name: page.sioul.text("view-filter-person")
                    options: (page.shown.chips || []).map(c => ({ id: c.id, text: c.name }))
                    usual: forDrop.cleared ? [] : (page.shown.chips || []).map(c => c.id)
                    // None ticked is everyone's, as every one ticked.
                    chosen: page.forIds.length > 0 ? page.forIds : forDrop.cleared ? [] : (page.shown.chips || []).map(c => c.id)
                    onPicked: ids => {
                        forDrop.cleared = ids.length === 0
                        page.forIds = ids.length === (page.shown.chips || []).length ? [] : ids
                    }
                }
            }
            Label {
                visible: page.shown.problem !== "" || page.problem !== ""
                Layout.fillWidth: true
                text: page.problem !== "" ? page.problem : page.shown.problem
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: page.theme.warm
            }
            Label {
                visible: page.shown.store && page.shown.families.length === 0 && page.shown.problem === ""
                Layout.fillWidth: true
                Layout.topMargin: 12
                text: page.sioul.text("papers-none")
                wrapMode: Text.Wrap
                color: page.theme.muted
            }

            Repeater {
                model: page.shown.families

                delegate: ColumnLayout {
                    id: family

                    required property var modelData
                    readonly property string placeKey: "family:" + family.modelData.label
                    // Its papers for the person chosen, or everyone's.
                    readonly property var papers: family.modelData.papers.filter(p => (page.forIds.length === 0 || (p.persons || []).some(id => page.forIds.indexOf(id) >= 0)) && page.matches(p))

                    visible: family.papers.length > 0
                    Layout.fillWidth: true
                    Layout.topMargin: 12
                    spacing: 6

                    Label {
                        text: family.modelData.label
                        textFormat: Text.PlainText
                        font.pixelSize: 17
                        font.weight: Font.DemiBold
                        color: page.theme.accent
                    }
                    Repeater {
                        model: family.papers

                        delegate: Rectangle {
                            id: row

                            required property var modelData
                            readonly property string placeKey: row.modelData.id
                            readonly property bool attention: ["renew", "ended", "old"].includes(row.modelData.standing)

                            Layout.fillWidth: true
                            implicitHeight: rowLayout.implicitHeight + 16
                            color: area.containsMouse ? page.theme.hover : page.theme.surface
                            border.color: page.theme.line
                            radius: 4

                            MouseArea {
                                id: area

                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                // Its card first, where you are (the unified agenda, part 4); Edit there opens its form.
                                onClicked: page.window.openCard({ kind: "dated", datedKind: "paper", srcKey: row.modelData.id, title: row.modelData.title })
                            }
                            // Its buttons beside it, or under it on a phone.
                            GridLayout {
                                id: rowLayout

                                anchors.fill: parent
                                anchors.margins: 8
                                columns: page.narrow ? 1 : 2
                                columnSpacing: 10
                                rowSpacing: 6

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 2

                                    Label {
                                        Layout.fillWidth: true
                                        text: row.modelData.holder === "" ? row.modelData.title : row.modelData.title + " · " + row.modelData.holder
                                        textFormat: Text.PlainText
                                        elide: Text.ElideRight
                                        color: page.theme.text
                                    }
                                    Label {
                                        Layout.fillWidth: true
                                        // The kind, unless the name says it already.
                                        readonly property string kind: row.modelData.title.toLowerCase().startsWith(row.modelData.kind_label.toLowerCase()) ? "" : row.modelData.kind_label

                                        text: [kind, row.modelData.line].filter(t => t !== "").join(" · ")
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        font.pixelSize: 13
                                        color: row.attention ? page.theme.warm : page.theme.muted
                                    }
                                    // Its tags, each with its icon and colour if given (TagChip.qml, docs/looks.md).
                                    Loader {
                                        active: (row.modelData.tags || []).length > 0
                                        visible: active
                                        Layout.fillWidth: true

                                        sourceComponent: Component {
                                            Flow {
                                                objectName: "paperTags"
                                                spacing: 6

                                                Repeater {
                                                    model: row.modelData.tags

                                                    delegate: TagChip {
                                                        required property string modelData

                                                        theme: page.theme
                                                        kind: "paper"
                                                        name: modelData
                                                        prefix: "#"
                                                        framed: false
                                                        quiet: true
                                                        pixelSize: 12
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    Label {
                                        // Kept by a rule where no antivirus could check it (a phone): said in plain words.
                                        visible: row.modelData.unchecked === true
                                        Layout.fillWidth: true
                                        text: page.sioul.text("papers-unchecked")
                                        wrapMode: Text.Wrap
                                        font.pixelSize: 13
                                        color: page.theme.warm
                                    }
                                    Label {
                                        visible: row.modelData.file !== "" && !row.modelData.file_there
                                        Layout.fillWidth: true
                                        text: page.sioul.text("papers-file-missing")
                                        wrapMode: Text.Wrap
                                        font.pixelSize: 13
                                        color: page.theme.muted
                                    }
                                }
                                RowLayout {
                                    visible: (row.modelData.can_renew && row.attention) || row.modelData.renewal !== "" || row.modelData.file_there
                                    Layout.alignment: Qt.AlignRight
                                    spacing: 10

                                    Button {
                                        objectName: "paperPlanRenewal"
                                        visible: row.modelData.can_renew && row.attention
                                        text: page.sioul.text("papers-plan-renewal")
                                        onClicked: page.planRenewal(row.modelData.id)
                                    }
                                    Button {
                                        visible: row.modelData.renewal !== ""
                                        flat: true
                                        text: page.sioul.text("papers-renewal-planned")
                                        onClicked: page.window.openTask(row.modelData.renewal)
                                    }
                                    Button {
                                        visible: row.modelData.file_there
                                        text: page.sioul.text("ui-open")
                                        // A program never, its folder instead (main.qml, `openFile`).
                                        onClicked: page.window.openFile(page.theme.fileUrl(row.modelData.file))
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
