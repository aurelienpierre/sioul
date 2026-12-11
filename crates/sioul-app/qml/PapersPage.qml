// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The papers wallet: the papers asked again and again, by family (identity,
// health, home, money, warranties), each with where it stands in words (valid
// until, time to renew, older than what is usually asked), its file one click
// away, its renewal planned as a task. No red, no count.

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
    // The person whose papers are shown (a chip), "" everyone's.
    property string forId: ""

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
    property alias dialog: paperDialog

    function reload() {
        papersPlace.keep(() => {
            page.shown = JSON.parse(page.sioul.papers())
            if (page.forId !== "" && !(page.shown.chips || []).some(c => c.id === page.forId))
                page.forId = ""
        })
        if (page.wanted !== "") {
            const id = page.wanted
            page.wanted = ""
            page.open(id)
        }
    }

    // A new paper, from nothing; from Add… (`fill`, `work::add_fill`), its title and its tie.
    function startNew(fill) {
        page.reload()
        paperDialog.now().begin("", fill ? fill.title : "", "other", undefined, fill ? fill.tie : "")
    }

    // A paper made from a file kept (an attachment): what it is, asked; tied to `tie` (its message) once saved.
    function startFrom(file, title, kind, tie) {
        page.reload()
        paperDialog.now().begin(file, title, kind, undefined, tie || "")
    }

    // A paper of the wallet, its form open.
    function open(id) {
        for (const family of page.shown.families)
            for (const paper of family.papers)
                if (paper.id === id) {
                    paperDialog.now().edit(paper)
                    return
                }
        page.wanted = id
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

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Label {
                    Layout.fillWidth: true
                    text: page.sioul.text("ui-papers")
                    font.pixelSize: 22
                    color: page.theme.text
                }
                Button {
                    enabled: page.shown.store
                    text: page.sioul.text("papers-add")
                    icon.name: "list-add"
                    onClicked: page.startNew()
                }
                // The papers' folder, this device's own (`papers.folder`).
                SettingsButton {
                    sioul: page.sioul
                    theme: page.theme
                    view: "papers"
                }
            }
            Label {
                Layout.fillWidth: true
                text: page.sioul.text("papers-help")
                wrapMode: Text.Wrap
                font.pixelSize: 13
                color: page.theme.muted
            }
            // Whose papers: everyone's, or one person's (docs/persons.md).
            Flow {
                objectName: "papersFor"
                visible: (page.shown.chips || []).length > 1
                Layout.fillWidth: true
                spacing: 6

                Repeater {
                    model: [{ id: "", name: page.sioul.text("papers-everyone") }].concat(page.shown.chips || [])

                    delegate: Button {
                        id: forChip

                        required property var modelData

                        implicitWidth: Math.min(implicitContentWidth + leftPadding + rightPadding, 220)
                        objectName: "papersFor:" + forChip.modelData.name
                        // The one shown: a firmer border and its name in bold, never the style's filled button.
                        readonly property bool chosen: page.forId === forChip.modelData.id

                        flat: true
                        text: page.theme.plain(forChip.modelData.name)
                        font.pixelSize: 13
                        font.weight: forChip.chosen ? Font.DemiBold : Font.Normal
                        background: Rectangle {
                            radius: height / 2
                            color: forChip.chosen || forChip.hovered ? page.theme.surface : "transparent"
                            border.color: forChip.visualFocus ? page.theme.focus : forChip.chosen ? page.theme.accent : page.theme.line
                        }
                        onClicked: page.forId = forChip.modelData.id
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
                    readonly property var papers: family.modelData.papers.filter(p => page.forId === "" || (p.persons || []).indexOf(page.forId) >= 0)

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
                                        visible: row.modelData.can_renew && row.attention
                                        text: page.sioul.text("papers-plan-renewal")
                                        onClicked: {
                                            page.problem = page.sioul.planRenewal(row.modelData.id)
                                            page.reload()
                                        }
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

    Later {
        id: paperDialog

        sourceComponent: Component {
            PaperDialog {
                id: paperDialogForm

                sioul: page.sioul
                theme: page.theme
                window: page.window
                kinds: page.shown.kinds
                onSaved: page.reload()
            }
        }
    }
}
