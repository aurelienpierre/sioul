// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The one head of every view (docs/qt-quick.md, rule 14, "One head for every
// view"): on the left what you look at, on the right what you do.
//
// - The line of views, where the page has tabs (`tabs`), the actions' group
//   at its right end: one action in words at most (`actions`), ⋮ (the rarer
//   acts in words, `moreActions`, and "Sélectionner"), ⚙ last (`settings`).
// - Then one line of display tools, in this order, a page skipping what it
//   lacks: the period's navigation (`navigation`), the search, then the
//   filters as the page lays them (État, Domaine, Catégorie, Projet, the
//   source, its own, "Plus de critères…": FilterDrop.qml), the sort a little
//   apart (`sort`: SortDrop.qml), and "Tout montrer" while a filter departs
//   from the page's usual state (`offersShowAll`). Without tabs, the actions'
//   group ends this line.
// - A selection (`selecting`) or a voice memo recording (`recording`) takes
//   the tools' line's place, at the same height: the list never moves.
// - On a phone, and wherever the line is wider than its room (`folded`), the
//   tools fold to the search, "Filtres (n)", "+" and ⋮; "Filtres" opens one
//   sheet holding the sort, every filter and "Tout montrer", and ⚙ becomes
//   ⋮'s line "Réglages de cette page".
//
// A door (Porche, Maintenant, Ce qui vient) has no tools' line: `tools: false`.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: head

    required property var sioul
    required property var theme

    // The tabs (Tabs.qml), across the first line.
    property alias tabs: tabsSlot.data
    // The page's one action in words ("Pas à pas", "Exporter", "Lire un code").
    property alias actions: actionsSlot.data
    // The page's ⚙ (SettingsButton.qml), last.
    property alias settings: settingsSlot.data
    // The page's « ? », before its ⚙ (ManualButton.qml): the guide's section about it.
    property string manual: ""
    property string manualAbout: ""
    property var notes: []
    // The period's navigation (Aujourd'hui ◂ ▸ and its name), first on the tools' line.
    property alias navigation: navigationSlot.data
    // The filters, in the paradigm's order (FilterDrop.qml, "Plus de critères…").
    default property alias filters: filtersBox.data
    // The sort (SortDrop.qml).
    property alias sort: sortBox.data
    // The selection's acts, at the right of its bar.
    property alias selectionActs: actsSlot.data
    // ⋮'s lines: Actions, in words.
    property list<Action> moreActions

    // A line of tools at all (a door has none).
    property bool tools: true
    // The tabs and the tools join on one line when both fit, the actions' group at its end
    // (rule 14, point 6: Temps, the Agenda's Jour, Semaine and Mois); never on a phone.
    property bool joinable: false
    // Joined now: one line.
    readonly property bool joined: head.joinable && !head.theme.compact && head.tabsCaught !== null && head.tools
        && head.tabsCaught.implicitWidth + head.naturalWidth + actionsGroup.implicitWidth + 2 * head.theme.labelGap <= toolsLine.width
    // The search field shown, and its words.
    property bool searchable: true
    property alias searchText: searchField.text
    // Filters departing from the page's usual state: their count, and "Tout montrer" offered.
    property int filtersSet: 0
    property bool offersShowAll: head.filtersSet > 0
    // "+" on the folded line (a phone): the main « Nouveau », at a fixed place.
    property bool offersNew: head.theme.compact
    // "Sélectionner" in ⋮: the page's list takes a selection.
    property bool selectable: false

    // A selection: how many rows, and how many are shown.
    property int selectionCount: 0
    property int selectionTotal: 0
    readonly property bool selecting: head.selectionCount > 0
    // A voice memo recording, and for how long (seconds).
    property bool recording: false
    property int recordingSeconds: 0

    // Folded by the room, or by a phone: only once the search has given its room (240 down to
    // 160). A page with no tools' line (a door) has nothing to fold: its ⚙ stays.
    readonly property bool folded: head.theme.compact || head.tools && head.naturalWidth - (head.searchable ? 80 : 0) > toolsLine.width + 0.5
    // The tools' width at their ease on one line, measured (`measure()`).
    property real naturalWidth: 0
    // The tabs given (Tabs.qml), wherever they are laid now.
    property Item tabsCaught: null
    readonly property bool hasTabs: head.tabsCaught !== null
    // The actions' group on the tabs' line (else at the end of the tools' line).
    readonly property bool actionsOnTabs: head.hasTabs && !head.joined
    // The line the list starts under: its y in the head, the same whatever it shows.
    readonly property alias toolsLine: toolsLine
    // What the selection's words leave to its acts (« Tout sélectionner » counted, there or not).
    readonly property real actsRoom: toolsLine.width - 8 - 4 * head.theme.labelGap - letGoButton.implicitWidth - selectedLabel.implicitWidth - selectAllButton.implicitWidth
    readonly property alias searchField: searchField
    // The page's search, which Ctrl+F goes to (WindowKeys.qml).
    readonly property Item pageSearch: searchField
    readonly property alias filtersSheet: sheet

    signal searched(string words)
    signal showAll
    signal newAsked
    signal selectAsked
    signal letGo
    signal selectEverything
    signal stopRecording

    // The keyboard to the first control after the head: the list's first row.
    function leave() {
        let at = searchField
        for (let i = 0; i < 100; ++i) {
            at = at.nextItemInFocusChain(true)
            if (!at || at === searchField)
                return
            let within = at
            while (within && within !== head)
                within = within.parent
            if (!within) {
                at.forceActiveFocus(Qt.TabFocusReason)
                return
            }
        }
    }

    spacing: 8

    // The tabs' line: the tabs, then the actions' group at its right end.
    RowLayout {
        id: tabsLine

        objectName: "viewHeadTabsLine"
        visible: head.hasTabs && !head.joined
        Layout.fillWidth: true
        spacing: head.theme.labelGap

        // The tabs at their own width, never wider than the line less the actions: narrower,
        // they scroll (Tabs.qml), and the head never asks a phone's page to be wider than it is.
        Item {
            id: tabsSlot

            Layout.fillWidth: true
            Layout.minimumWidth: 0
            // Their own width first: the empty room beside them takes only what they leave.
            Layout.preferredWidth: head.tabsCaught ? head.tabsCaught.implicitWidth : 0
            Layout.maximumWidth: head.tabsCaught ? head.tabsCaught.implicitWidth : 0
            implicitHeight: head.tabsCaught ? head.tabsCaught.implicitHeight : 0
            onChildrenChanged: {
                if (head.tabsCaught === null && tabsSlot.children.length > 0) {
                    const tabs = tabsSlot.children[0]
                    head.tabsCaught = tabs
                    tabs.width = Qt.binding(() => head.joined ? tabs.implicitWidth : tabsSlot.width)
                    tabs.parent = Qt.binding(() => head.joined ? joinedTabs : tabsSlot)
                }
            }
        }
        Item {
            Layout.fillWidth: true
            Layout.preferredWidth: 0
            Layout.horizontalStretchFactor: 1
        }
        Item {
            id: tabsActionsHolder

            Layout.preferredWidth: head.actionsOnTabs ? actionsGroup.implicitWidth : 0
            Layout.preferredHeight: actionsGroup.implicitHeight
        }
    }

    // The tools' line, or what takes its place: always the same height.
    Item {
        id: toolsLine

        objectName: "viewHeadToolsLine"
        visible: head.tools
        Layout.fillWidth: true
        Layout.preferredHeight: 40
        onWidthChanged: head.measureLater()
        // Shown again (a door's tab left for a list's): its parts are measured at once.
        onVisibleChanged: head.measure()

        RowLayout {
            id: toolsRow

            objectName: "viewHeadTools"
            anchors.fill: parent
            visible: !head.selecting && !head.recording
            spacing: head.theme.labelGap

            // The tabs, here while the two lines join.
            Item {
                id: joinedTabs

                objectName: "viewJoinedTabs"
                visible: head.joined
                Layout.preferredWidth: head.joined && head.tabsCaught ? head.tabsCaught.implicitWidth : 0
                Layout.preferredHeight: head.tabsCaught ? head.tabsCaught.implicitHeight : 0
            }
            Row {
                id: navigationSlot

                objectName: "viewHeadNavigation"
                visible: navigationSlot.children.length > 0
                // Holding nothing shown (a tree in its own column), it leaves no gap before the search.
                Layout.rightMargin: navigationSlot.implicitWidth > 0 ? 0 : -toolsRow.spacing
                spacing: head.theme.labelGap
                onImplicitWidthChanged: head.measureLater()
                onChildrenChanged: head.fit(navigationSlot.children)
            }
            TextField {
                id: searchField

                objectName: "viewSearch"
                visible: head.searchable
                // 240 at ease; the first to give its room, down to 160. On a phone it takes what
                // the line leaves; folded in a narrow column (a list beside an open object), at
                // most 160, giving its room down to 80.
                Layout.preferredWidth: head.folded ? -1 : Math.max(160, Math.min(240, toolsLine.width - (head.naturalWidth - 240)))
                Layout.fillWidth: head.folded
                Layout.maximumWidth: head.folded && !head.theme.compact ? 160 : Number.POSITIVE_INFINITY
                Layout.minimumWidth: head.folded ? 80 : 120
                placeholderText: head.sioul.text("ui-search")
                leftPadding: 32
                Accessible.name: head.sioul.text("ui-search")
                onTextEdited: head.searched(searchField.text)
                // Down: out of the head, into what was searched.
                Keys.onDownPressed: head.leave()
                // This Escape is the field's, before the card's or the page's beside it.
                Keys.onShortcutOverride: event => {
                    if (event.key === Qt.Key_Escape && searchField.text !== "")
                        event.accepted = true
                }
                Keys.onEscapePressed: event => {
                    if (searchField.text !== "") {
                        searchField.text = ""
                        head.searched("")
                        event.accepted = true
                    } else {
                        event.accepted = false
                    }
                }

                Icon {
                    x: 10
                    anchors.verticalCenter: parent.verticalCenter
                    iconName: "system-search"
                    size: 16
                    opacity: 0.7
                }
            }
            // The filters, where the line has room. Folded, they stay here unseen (no room, no
            // focus) until the sheet opens, so that the line is measured the same whether it
            // is folded or not (`measure`).
            Item {
                id: filtersHolder

                opacity: head.folded ? 0 : 1
                clip: true
                Layout.preferredWidth: head.folded ? 0 : filtersBox.implicitWidth
                // The line's one height: the filters at the search's centre.
                Layout.preferredHeight: head.theme.controlHeight
            }
            Button {
                id: showAllButton

                objectName: "viewShowAll"
                visible: !head.folded && head.offersShowAll
                text: head.sioul.text("view-show-all")
                onClicked: head.showAll()
            }
            // The fold: every filter and the sort behind one button, with what is set.
            Button {
                id: filtersButton

                objectName: "viewFilters"
                // A filter: square corners (Theme.qml's `corners`); heard as a button.
                property bool chooses: true
                visible: head.folded && (filtersBox.children.length > 0 || sortBox.children.length > 0)
                icon.name: "view-filter"
                text: head.sioul.textCounted("ui-filters", head.filtersSet)
                Accessible.name: head.sioul.textCounted("ui-filters", head.filtersSet) || head.sioul.text("ui-filters")
                onClicked: sheet.opened ? sheet.close() : head.openSheet()
            }
            Item {
                Layout.fillWidth: true
            }
            // The sort at the end of the line, apart from the filters: it narrows nothing.
            Item {
                id: sortHolder

                visible: sortBox.children.length > 0
                opacity: head.folded ? 0 : 1
                clip: true
                Layout.preferredWidth: head.folded ? 0 : sortBox.implicitWidth
                Layout.preferredHeight: head.theme.controlHeight
            }
            Button {
                objectName: "viewNew"
                visible: head.folded && head.offersNew
                icon.name: "list-add"
                display: AbstractButton.IconOnly
                ToolTip.visible: hovered
                ToolTip.text: head.sioul.text("ui-new")
                Accessible.name: head.sioul.text("ui-new")
                onClicked: head.newAsked()
            }
            Item {
                id: toolsActionsHolder

                Layout.preferredWidth: head.actionsOnTabs ? 0 : actionsGroup.implicitWidth
                Layout.preferredHeight: actionsGroup.implicitHeight
            }
        }

        // The selection's bar, in the tools' place.
        Rectangle {
            id: selectionBar

            objectName: "viewSelectionBar"
            anchors.fill: parent
            visible: head.selecting && !head.recording
            radius: head.theme.radius
            color: head.theme.chosenTint

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 4
                anchors.rightMargin: 4
                spacing: head.theme.labelGap

                ToolButton {
                    id: letGoButton

                    objectName: "viewLetGo"
                    icon.name: "window-close"
                    display: AbstractButton.IconOnly
                    ToolTip.visible: hovered
                    ToolTip.text: head.sioul.text("view-let-go")
                    Accessible.name: head.sioul.text("view-let-go")
                    onClicked: head.letGo()
                }
                Label {
                    id: selectedLabel

                    objectName: "viewSelected"
                    text: head.sioul.textCounted("ui-selected", head.selectionCount)
                    font.bold: true
                }
                Button {
                    id: selectAllButton

                    objectName: "viewSelectAll"
                    visible: head.selectionCount < head.selectionTotal
                    text: head.theme.plain(head.sioul.textArgs("view-select-all-counted", JSON.stringify({ n: head.selectionTotal })))
                    onClicked: head.selectEverything()
                }
                Item {
                    Layout.fillWidth: true
                }
                Row {
                    id: actsSlot

                    objectName: "viewSelectionActs"
                    spacing: head.theme.labelGap
                }
            }
        }

        // A voice memo recording, in the tools' place: a warm dot, its name, and Stop with the focus.
        RowLayout {
            id: recordingLine

            objectName: "viewRecording"
            anchors.fill: parent
            visible: head.recording
            spacing: head.theme.labelGap

            Rectangle {
                Layout.leftMargin: 8
                implicitWidth: 10
                implicitHeight: 10
                radius: 5
                color: head.theme.warm
            }
            Label {
                text: head.sioul.text("view-memo-recording")
                font.bold: true
            }
            Item {
                Layout.fillWidth: true
            }
            Button {
                id: stopButton

                objectName: "viewStopRecording"
                focus: head.recording
                text: head.theme.plain(head.sioul.textWith("note-memo-stop", "time", head.clock(head.recordingSeconds)))
                onClicked: head.stopRecording()
                Keys.onReturnPressed: head.stopRecording()
                Keys.onEnterPressed: head.stopRecording()
            }
        }
    }

    // The filters and the sort, laid where the line has room, or in the sheet.
    Grid {
        id: filtersBox

        objectName: "viewHeadFilters"
        parent: head.folded && sheet.opened ? sheetFilters : filtersHolder
        columns: head.folded && sheet.opened ? 1 : 64
        enabled: !head.folded || sheet.opened
        spacing: head.theme.labelGap
        verticalItemAlignment: Grid.AlignVCenter
        onImplicitWidthChanged: head.measureLater()
        onChildrenChanged: {
            head.fit(filtersBox.children)
            head.measureLater()
        }
    }
    Row {
        id: sortBox

        objectName: "viewHeadSort"
        parent: head.folded && sheet.opened ? sheetSort : sortHolder
        enabled: !head.folded || sheet.opened
        spacing: head.theme.labelGap
        onImplicitWidthChanged: head.measureLater()
        onChildrenChanged: head.fit(sortBox.children)
    }

    // ⋮, ⚙ and the one action in words: the top-right corner of the page, on the tabs'
    // line, or at the end of the tools' line on a page without tabs.
    Row {
        id: actionsGroup

        objectName: "viewActions"
        parent: head.actionsOnTabs ? tabsActionsHolder : toolsActionsHolder
        anchors.verticalCenter: parent ? parent.verticalCenter : undefined
        spacing: head.theme.labelGap

        Row {
            id: actionsSlot

            objectName: "viewActionsSlot"
            anchors.verticalCenter: parent.verticalCenter
            spacing: head.theme.labelGap
            onChildrenChanged: head.fit(actionsSlot.children)
        }
        ToolButton {
            id: moreButton

            objectName: "viewMore"
            anchors.verticalCenter: parent.verticalCenter
            visible: head.moreActions.length > 0 || head.selectable || (head.folded && settingsSlot.children.length > 0)
            icon.name: "overflow-menu"
            display: AbstractButton.IconOnly
            ToolTip.visible: hovered
            ToolTip.text: head.sioul.text("view-more-actions")
            Accessible.name: head.sioul.text("view-more-actions")
            onClicked: head.openMore(moreButton)
        }
        ManualButton {
            id: manualButton

            anchors.verticalCenter: parent.verticalCenter
            // On a phone the window's bar holds it (main.qml).
            visible: manualButton.explains && !head.theme.compact
            sioul: head.sioul
            theme: head.theme
            about: head.manualAbout
            place: head.manual
            notes: head.notes
        }
        Row {
            id: settingsSlot

            objectName: "viewSettingsSlot"
            anchors.verticalCenter: parent.verticalCenter
            visible: !head.folded
            onChildrenChanged: head.fit(settingsSlot.children)
        }
    }

    SioulMenu {
        id: moreMenu

        objectName: "viewMoreMenu"

        Instantiator {
            model: head.moreActions
            delegate: MenuItem {
                required property var modelData

                action: modelData
            }
            onObjectAdded: (index, item) => moreMenu.insertItem(index, item)
            onObjectRemoved: (index, item) => moreMenu.removeItem(item)
        }
        MenuItem {
            objectName: "viewMoreSelect"
            visible: head.selectable
            height: visible ? implicitHeight : 0
            text: head.sioul.text("ui-select")
            onTriggered: head.selectAsked()
        }
        MenuItem {
            objectName: "viewMoreSettings"
            visible: head.folded && settingsSlot.children.length > 0
            height: visible ? implicitHeight : 0
            text: head.sioul.text("ui-settings")
            onTriggered: head.openSettings()
        }
    }

    // One sheet for the folded tools: the sort first, then the filters, then "Tout montrer".
    SafePopup {
        id: sheet

        objectName: "viewFiltersSheet"
        parent: Overlay.overlay
        modal: head.theme.compact
        focus: true
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        padding: 12
        width: Math.min(Math.max(sheetLines.implicitWidth + 2 * sheet.padding, 280), (sheet.parent ? sheet.roomWidth : 412) - 2 * sheet.safeGap)

        background: PopupGround {
            theme: head.theme
        }

        contentItem: ColumnLayout {
            id: sheetLines

            spacing: head.theme.rowGap

            Item {
                id: sheetSort

                visible: sortBox.children.length > 0
                implicitWidth: sortBox.implicitWidth
                implicitHeight: sortBox.implicitHeight
            }
            Item {
                id: sheetFilters

                implicitWidth: filtersBox.implicitWidth
                implicitHeight: filtersBox.implicitHeight
            }
            Button {
                objectName: "viewSheetShowAll"
                visible: head.offersShowAll
                text: head.sioul.text("view-show-all")
                onClicked: head.showAll()
            }
        }
    }

    // "0:12", "1:05:00".
    function clock(seconds) {
        const s = Math.max(0, Math.floor(seconds))
        const h = Math.floor(s / 3600), m = Math.floor(s % 3600 / 60), r = s % 60
        const two = n => (n < 10 ? "0" : "") + n
        return h > 0 ? h + ":" + two(m) + ":" + two(r) : m + ":" + two(r)
    }

    function openSheet() {
        const at = filtersButton.mapToItem(sheet.parent, 0, filtersButton.height)
        sheet.x = Math.max(sheet.leftMargin, Math.min(at.x, sheet.parent.width - sheet.width - sheet.rightMargin))
        sheet.y = at.y + 2
        sheet.open()
        return sheet
    }

    function openMore(button) {
        moreMenu.parent = button
        moreMenu.y = button.height
        moreMenu.open()
        return moreMenu
    }

    // The page's ⚙ opened, from ⋮ on a folded line.
    function openSettings() {
        for (let i = 0; i < settingsSlot.children.length; i++) {
            const one = settingsSlot.children[i]
            if (typeof one.show === "function") {
                one.show(true)
                return
            }
        }
    }

    function measureLater() {
        measuring.restart()
    }

    Timer {
        id: measuring

        interval: 0
        onTriggered: head.measure()
    }

    // The tools at their ease on one line: what decides the fold. No theme (a head being made
    // or taken down, its bindings undone): nothing to measure (a TypeError in a log of 24 December).
    function measure() {
        if (!head.theme)
            return
        let width = 0
        let parts = 0
        const add = w => {
            if (w > 0) {
                width += w
                parts += 1
            }
        }
        add(navigationSlot.visible ? navigationSlot.implicitWidth : 0)
        add(head.searchable ? 240 : 0)
        for (let i = 0; i < filtersBox.children.length; i++) {
            const one = filtersBox.children[i]
            if (one.visible)
                add(one.implicitWidth)
        }
        add(sortBox.implicitWidth > 0 ? sortBox.implicitWidth + 12 : 0)
        add(head.offersShowAll ? showAllButton.implicitWidth : 0)
        if (!head.hasTabs) {
            // As they show unfolded: ⋮ only where it has something to offer.
            for (const one of [actionsSlot, head.moreActions.length > 0 || head.selectable ? moreButton : null, manualButton.visible ? manualButton : null, settingsSlot])
                add(one ? one.implicitWidth : 0)
        }
        head.naturalWidth = width + Math.max(0, parts - 1) * head.theme.labelGap
    }

    // What sits on the head's lines at their one height (Theme.qml's `controlHeight`, `fitHead`).
    function fit(items) {
        if (head.theme)
            head.theme.fitHead(items)
    }

    Component.onCompleted: {
        head.fit(toolsRow.children)
        head.fit([moreButton, manualButton])
        head.fit(navigationSlot.children)
        head.fit(filtersBox.children)
        head.fit(sortBox.children)
        head.fit(actionsSlot.children)
        head.fit(settingsSlot.children)
        head.measureLater()
    }
    onOffersShowAllChanged: head.measureLater()
}
