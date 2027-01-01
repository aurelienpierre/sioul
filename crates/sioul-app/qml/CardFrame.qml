// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Every card's three parts (the unified agenda, part 3): the head, kept in
// view while the card scrolls (its mark, its title as plain text with Edit
// beside it, when, where it comes from, one quiet line of its state, and the
// reason in Edit's place where nothing can be changed here), its ✕ at the
// top right (CardClose.qml); the body, the kind's own; the foot, the kind's
// own actions, gone when none applies, the body taking its room. A card
// opened from another says so at its top, "‹ Doctor", which goes back to it.
// The head's words can be selected and copied (CopyText.qml).
//
// A card made light (`light`, the light cards of 15 December 2026: an
// appointment's, a date asked's, a call's) keeps only its title in the head,
// whole at the top and two lines at most once its body scrolls; its own
// actions go to its top, beside "‹ Doctor"; when, where it comes from and its
// state scroll with the body; and the links toolbar (ThingActions.qml: Add,
// Link to…, Links, Delete) stays fixed at its bottom (`toolSource`).
//
// A card on the task card's anatomy (`pilled`, the event card's design, part
// 2): the title alone under the bar, written in place by a tap where the kind
// says (`titleWritable`, `titleWritten`), no dot, no Edit and no line under the
// title: the kind's pills say them.
//
// One geometry for every card (card-unity, 24 December 2026; Theme.qml): no
// padding of the card's own; the bar from its top, `cardBar` high, its buttons
// `cardBarInset` nearer the edges than `pad`, the line under it; the title,
// the lines under it, the body and the foot `pad` from each side; the links'
// bar edge to edge at the very bottom, on every card that has a thing to tie.
// `pilled` says only what the head shows, `light` only where the kind's
// actions go. tests/qml/cardunity.js measures it.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Panel {
    id: frame

    required property var sioul
    required property var host

    // The kind's mark: an icon's name, or a colour dot when there is none.
    property string iconName: ""
    // The type's word on the bar (`chain-kind-<kind>`: « Événement », « Appel », « SMS »…), the
    // cards' one frame (16 December 2026): what tells two open cards apart. "" for none.
    property string typeKind: ""
    // The guide's section its « ? » opens (docs/manual.md).
    property string manual: frame.theme.cardPlaces[frame.typeKind] || ""
    // Its word on the bar when it says more than the type (« Nouvel événement »).
    property string typeWord: ""
    property color dot: "transparent"
    property string title: ""
    property bool struck: false
    // Edit offered (its kind's own form); else `why` says why not, in its place.
    property bool editable: false
    property string why: ""
    property string when: ""
    property string from: ""
    property string stateLine: ""
    // The kind's body, under the head; the kind's actions, in the foot (at the top, `light`).
    default property alias body: bodyColumn.data
    property alias actions: actionsRow.data
    // The light cards: the title alone fixed, the actions at the top, the toolbar at the bottom.
    property bool light: false
    // The task card's anatomy: pills in the place of the dot, Edit and the lines under the title.
    property bool pilled: false
    readonly property int pad: frame.theme.cardPadding
    // The title written in place by a tap (`pilled`), or in the kind's form (`editable`).
    property bool titleWritable: false
    property bool titleEditing: false
    // The thing the links toolbar acts on ({uri, kind, key, title}); null: no toolbar.
    property var toolSource: null
    // The links toolbar's name, where a kind's tests know it by its own ("" keeps "thingActions");
    // the same for its ✕, its title and its line (the note's « noteClose », « noteTitle »).
    property string toolbarName: ""
    property string closeName: "cardClose"
    property string titleName: "cardTitle"
    property string lineName: ""
    // The bar's and the scrolling body's names, where a kind's tests know them (the message's
    // « readerTop », « readerBody »: card-unity step 9).
    property string barName: "cardBar"
    property string bodyName: "cardBody"
    // The bar's type's icon alone, its word gone: a phone, or a card too narrow for both (a message's).
    property bool barCompact: frame.host.window.compact === true
    // The title's row shown: a kind with no title to show yet (a message being read) gives no room.
    property bool titleShown: true
    // The first three ties of the thing (RelatedList), drawn by the frame at the body's end, then
    // « and 2 others », which opens the chain of ties; "" for none. Its name as the kind's tests
    // know it, a heading when the kind has one (a message's), the kinds of ties its own rows say
    // already (a task's steps), and whether a tie opens as from a card (« ‹ » back to this one).
    property string tiesUri: ""
    property string tiesName: "cardTies"
    property string tiesTitle: ""
    property var tiesLeaveOut: []
    property bool tiesBack: true
    // The kind's own row above the links' bar (a message's « Laisser entrer », the link under the
    // pointer): `pad` from each side, gone while nothing in it shows.
    property alias foot: footColumn.data
    // The links' bar's Delete in other words (« Supprimer définitivement » in the Trash).
    property string deleteWord: ""
    // Its ✕ shown: not on a phone, where the window's « ‹ » closes the card (one way back); a kind
    // may hide it more (a task being made keeps its way back alone).
    property bool closeShown: frame.host.window.compact !== true
    // The type's icon on the bar: the type's own, or the kind's (a routine's two arrows).
    property string barIcon: frame.theme.kindIcons[frame.typeKind] || frame.iconName
    // The kind's own parts on the bar, between the type's mark and ✕, at their width (a task's
    // Start, Done, Put off): a card that is not light keeps its foot for `actions`.
    property alias barParts: bar.actions
    // What the bar's parts need at their full width, when they give way below it (the task's
    // words); -1: their laid width (CardBar's `actionsNeed`).
    property real barNeed: -1
    // A light card's actions side by side, each at its own width, and the widest of them: never
    // their row's width, which is the whole room it is given (no light card said its type's word,
    // nor most their « ? », until 30 December 2026).
    readonly property var actionWidths: frame.light ? Array.from(actionsRow.children).filter(a => a.visible && a.implicitWidth > 0).map(a => a.implicitWidth) : []
    readonly property real actionsWide: frame.actionWidths.reduce((sum, w) => sum + w, 0) + Math.max(0, frame.actionWidths.length - 1) * actionsRow.spacing
    // The room the bar leaves its parts, the type's mark and ✕ kept (CardBar's `actionsRoom`).
    readonly property real barRoom: bar.actionsRoom
    // The kind's own title, in the title's place (`pad` from each side, `cardTitleGap` under the
    // line and above the body), the frame's title and its field then hidden: a task's, with its
    // time spent after it and its new line read as it is typed (card-unity step 8).
    property alias head: headSlot.data
    readonly property bool ownTitle: headSlot.children.length > 0
    // The links' bar shown while it is made: a kind may put it away a moment (a phone's keyboard
    // writing the task's notes takes its place).
    property bool toolbarShown: true
    // The links' bar kept made though it has no thing yet (a task just made, not read again yet):
    // the same bar goes on, never made anew.
    property bool toolbarKept: false
    // Its body scrolls as one (true), or holds parts that scroll each on their own, the body as
    // high as the card leaves it (a note's text and its ties, side by side: card-unity step 10).
    property bool scrolls: true
    // A thing being made (creation design §2): its title a field from the first second, kept
    // open while nothing is typed; the toolbar there already, « Lier à… » holding its ties
    // (`linkAsked`), « Liens » counting them (`heldCount`), « Supprimer » greyed.
    property bool making: false
    property int heldCount: 0
    property string titlePlaceholder: ""
    // Delete offered on the toolbar; else greyed, `deleteWhy` saying why.
    property bool deletable: false
    property string deleteWhy: ""
    // "‹ Doctor": the card it was opened from, on a computer.
    readonly property bool backShown: frame.host.previous !== null && !frame.host.window.compact
    // The body scrolled: the title on two lines at most.
    readonly property bool scrolled: (scroll.contentItem as Flickable) !== null && (scroll.contentItem as Flickable).contentY > 2
    // Its parts, as the cards' one geometry is measured (tests/qml/cardunity.js): the bar, the
    // title, the scrolling column, the links' bar (null while there is none).
    readonly property Item barItem: bar
    readonly property Item lineItem: barLine
    readonly property Item titleItem: frame.ownTitle ? headSlot : titleRow
    readonly property Item bodyItem: bodyColumn
    readonly property Item toolbarItem: toolbar.item as Item
    // The first ties' list, once made.
    readonly property Item tiesItem: ties.item as Item
    // The scrolling body itself, for a kind that reads where it is scrolled (a message's HTML).
    readonly property Item scrollItem: scroll
    // What the title's field holds as it is typed, before Enter (a new movement's line read as typed).
    readonly property string titleTyping: titleField.text

    signal editAsked
    // The title written in place, when it changed.
    signal titleWritten(string title)
    // Being made, its title's field emptied (by hand or Escape): the title it had is forgotten.
    signal titleCleared()
    // Delete pressed on the links toolbar: the kind deletes, with Undo.
    signal deleteAsked
    // Enter pressed in the title (after `titleWritten`): a thing being made is made by it.
    signal titleAccepted
    // « Lier à… » pressed on a thing being made.
    signal linkAsked

    // Words typed in the card and its open pop-ups end, while it still shows their thing
    // (TypingEnds.qml): called by CardHost.qml before any card shows another one or closes, and by a
    // card that goes to another thing by itself.
    readonly property TypingEnds typingEnds: TypingEnds {
        of: frame
    }
    function endTyping(): void {
        frame.typingEnds.end()
    }

    // What is being typed in the title, kept: the card goes elsewhere.
    function endTitle() {
        if (!frame.titleEditing)
            return
        const typed = titleField.text.trim()
        // A thing being made keeps its title's field while nothing is typed in it, and forgets
        // the title it had: emptied, closing the card makes nothing (review 9 R9-3).
        if (frame.making && typed === "") {
            frame.titleCleared()
            return
        }
        frame.titleEditing = false
        if (typed !== "" && typed !== frame.title)
            frame.titleWritten(typed)
    }

    function writeTitle() {
        if (!frame.titleWritable)
            return
        // Changed through the kind's form only (a meeting you organize).
        if (frame.editable) {
            frame.editAsked()
            return
        }
        titleField.text = frame.title
        frame.titleEditing = true
        titleField.forceActiveFocus()
    }

    // The ties after every part of the kind's body: they were made first, with the frame.
    Component.onCompleted: {
        ties.parent = null
        ties.parent = bodyColumn
    }

    padding: 0
    // Named by its title: the card takes the focus as it opens, and a screen reader said an
    // empty panel (accessibility pass 1).
    Accessible.name: frame.title
    // No surface, no border, no rounded corner (the cards' design, 16 December 2026): the card
    // stands on the window's ground, which the card's place draws with its line (CardHost.qml).
    background: Item {}

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // The bar (the cards' one frame, 16 December 2026): « ‹ » back to the card it came from,
        // the type's mark, a light card's actions, and ✕ last, at the same place on every card.
        CardBar {
            id: bar

            objectName: frame.barName
            Layout.fillWidth: true
            // `cardBar` high; a light card's actions that wrap make it higher (a message's).
            Layout.preferredHeight: Math.max(frame.theme.cardBar, bar.implicitHeight)
            // The card's width, never what its parts would like: a bar's buttons give way inside it
            // (a task's Start says its time alone), never widen the card (a phone's 412 points).
            Layout.minimumWidth: 0
            Layout.leftMargin: frame.pad - frame.theme.cardBarInset
            Layout.rightMargin: frame.pad - frame.theme.cardBarInset
            spacing: 8
            sioul: frame.sioul
            theme: frame.theme
            typeKind: frame.typeKind
            manual: frame.manual
            typeWord: frame.typeWord
            iconName: frame.barIcon
            compact: frame.barCompact
            backShown: frame.backShown
            backText: frame.host.previous ? frame.host.previous.title || "" : ""
            actionsFill: frame.light
            actionsNeed: frame.barNeed >= 0 ? frame.barNeed : frame.light ? frame.actionsWide : bar.actionsSlot.childrenRect.width
            actionsWidest: frame.barNeed < 0 ? Math.max(0, ...frame.actionWidths) : 0
            // On a phone the window's bar holds « ‹ », which closes the card: no ✕ beside it (one
            // way back; the real profile's review of 24 December 2026 found both).
            closeShown: frame.closeShown
            closeName: frame.closeName
            onBackAsked: frame.host.back()
            onCloseAsked: frame.host.close()
        }
        Rectangle {
            id: barLine

            objectName: frame.lineName
            Layout.fillWidth: true
            Layout.preferredHeight: 1
            color: frame.theme.line
        }
        // The kind's own title (`head`), in the title's place: its margins the title's, one layout
        // deep as the title's row (a second level of layout lagged a frame behind its height).
        Item {
            id: headSlot

            visible: frame.ownTitle
            Layout.fillWidth: true
            Layout.leftMargin: frame.pad
            Layout.rightMargin: frame.pad
            Layout.topMargin: frame.theme.cardTitleGap
            Layout.bottomMargin: frame.theme.cardTitleGap
            // Its first part's height, followed as it changes (its `childrenRect` lagged behind a
            // title that took two lines once scrolled).
            Layout.preferredHeight: frame.ownTitle ? headSlot.children[0].height : 0
        }
        RowLayout {
            id: titleRow

            visible: frame.titleShown && !frame.ownTitle
            Layout.fillWidth: true
            Layout.leftMargin: frame.pad
            Layout.rightMargin: frame.pad
            Layout.topMargin: frame.theme.cardTitleGap
            Layout.bottomMargin: frame.theme.cardTitleGap
            spacing: 8

            Icon {
                // Its type's mark stands on the bar: never a second time beside the title.
                visible: frame.iconName !== "" && !frame.pilled && frame.typeKind === ""
                Layout.alignment: Qt.AlignTop
                iconName: frame.iconName || "view-calendar"
                size: 18
            }
            Rectangle {
                visible: frame.iconName === "" && !frame.pilled
                Layout.alignment: Qt.AlignTop
                Layout.topMargin: 6
                Layout.preferredWidth: 10
                Layout.preferredHeight: 10
                radius: 5
                color: frame.dot
            }
            // Selectable and copied, as every value of a card; one size on every card.
            CardTitle {
                id: cardTitle

                objectName: frame.titleName
                visible: !frame.titleEditing && !frame.ownTitle
                writable: frame.titleWritable
                onWriteAsked: frame.writeTitle()
                Layout.fillWidth: true
                Layout.preferredHeight: cardTitle.shownHeight
                sioul: frame.sioul
                theme: frame.theme
                words: frame.title
                struck: frame.struck
                // Whole at the top; two lines at most once the body scrolls (a light card).
                scrolled: frame.light && frame.scrolled
            }
            // The title written in place: Enter or leaving it saves, Escape leaves it as it was.
            TextField {
                id: titleField

                objectName: "cardTitleField"
                visible: frame.titleEditing && !frame.ownTitle
                Layout.fillWidth: true
                font.pixelSize: 19
                wrapMode: TextInput.Wrap
                Accessible.name: frame.titlePlaceholder !== "" ? frame.titlePlaceholder : frame.sioul.text("event-title")
                placeholderText: frame.theme.plain(frame.titlePlaceholder)
                background: Rectangle {
                    color: frame.theme.field
                    radius: frame.theme.radius
                    border.color: titleField.activeFocus ? frame.theme.focusEdge : frame.theme.edge
                    border.width: titleField.activeFocus ? 2 : 1
                }
                onAccepted: {
                    frame.endTitle()
                    frame.titleAccepted()
                }
                onEditingFinished: frame.endTitle()
                // This Escape is the field's, before the card's or the page's beside it.
                Keys.onShortcutOverride: event => {
                    if (event.key === Qt.Key_Escape && !frame.making)
                        event.accepted = true
                }
                Keys.onEscapePressed: {
                    // Being made: what was typed goes, the field stays for a title.
                    if (frame.making) {
                        titleField.text = ""
                        frame.titleCleared()
                    } else
                        frame.titleEditing = false
                }
            }
            Button {
                objectName: "cardEdit"
                visible: frame.editable && !frame.pilled
                Layout.alignment: Qt.AlignTop
                text: frame.sioul.text("ui-edit")
                icon.name: "document-edit"
                icon.color: frame.theme.text
                onClicked: frame.editAsked()
            }
        }
        // When, where it comes from, its state, and why nothing can be changed here (in Edit's
        // place): in the head; on a light card, under its title in the body (`lightLines`).
        // Made in one place only: a card keeps its objects few.
        Loader {
            active: !frame.light && !frame.pilled
            visible: active
            Layout.fillWidth: true
            Layout.leftMargin: frame.pad
            Layout.rightMargin: frame.pad
            Layout.bottomMargin: frame.theme.rowGap
            sourceComponent: lines
        }
        ScrollView {
            id: scroll

            objectName: "cardBody"
            Layout.fillWidth: true
            Layout.fillHeight: true
            // As wide as the card, never as wide as what it holds: a control's own width would
            // keep a card that narrowed (a phone's) at its earlier width, or follow a wide picture.
            Layout.minimumWidth: 0
            Layout.preferredWidth: 0
            implicitWidth: 0
            contentWidth: availableWidth
            // A body of parts that scroll on their own: as high as the card leaves it, still.
            contentHeight: frame.scrolls ? bodyColumn.implicitHeight + frame.pad : scroll.availableHeight
            ScrollBar.vertical.policy: frame.scrolls ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff
            clip: true

            Binding {
                target: scroll.contentItem
                property: "interactive"
                value: frame.scrolls
            }
            // The scrolling area named as a kind's tests know it, where they read how far it is
            // scrolled (`contentY`): the Flickable itself (a task's « taskScroll »).
            Binding {
                target: scroll.contentItem
                property: "objectName"
                value: frame.bodyName
                when: frame.bodyName !== "cardBody"
            }

            ColumnLayout {
                id: bodyColumn

                x: frame.pad
                y: frame.pad / 2
                width: scroll.availableWidth - 2 * frame.pad
                // Not scrolling as one: as high as the card leaves it, `pad / 2` above the links' bar
                // as a scrolling body ends (review 39 R39-6: the note's ended flush on it).
                height: frame.scrolls ? bodyColumn.implicitHeight : scroll.availableHeight - frame.pad
                spacing: 8

                // A light card's when, where it comes from, its state and why nothing changes
                // here: under its title, scrolling with the body, before the kind's own body.
                Loader {
                    active: frame.light && !frame.pilled
                    visible: active
                    Layout.fillWidth: true
                    sourceComponent: lines
                }
                // The first three ties, after the kind's body (moved to its end once the kind's parts
                // are in: `Component.onCompleted`), `rowGap` under what precedes, as every card's.
                Loader {
                    id: ties

                    active: frame.tiesUri !== ""
                    visible: active
                    Layout.fillWidth: true
                    Layout.topMargin: frame.theme.rowGap

                    sourceComponent: Component {
                        RelatedList {
                            id: tiesList

                            objectName: frame.tiesName
                            sioul: frame.sioul
                            theme: frame.theme
                            title: frame.tiesTitle
                            uri: frame.tiesUri
                            atMost: 3
                            moreOnlyWhenCut: true
                            typed: true
                            moreWord: frame.sioul.textCounted("task-links-more", Math.max(0, tiesList.items.length - 3))
                            leaveOut: frame.tiesLeaveOut
                            onOpenThing: item => frame.host.window.openThing(item, frame.tiesBack)
                        }
                    }
                }
            }
        }
        // The kind's own row above the links' bar; no height while nothing in it shows.
        ColumnLayout {
            id: footColumn

            Layout.fillWidth: true
            Layout.leftMargin: frame.pad
            Layout.rightMargin: frame.pad
            spacing: frame.theme.rowGap
        }
        // The kind's actions' place in the foot: no height when none applies, or on a light card.
        Item {
            id: footSlot

            readonly property bool holds: !frame.light && actionsRow.implicitHeight > 0

            Layout.fillWidth: true
            Layout.leftMargin: frame.pad
            Layout.rightMargin: frame.pad
            Layout.bottomMargin: footSlot.holds ? frame.pad : 0
            Layout.preferredHeight: frame.light ? 0 : actionsRow.implicitHeight
        }
        // The links toolbar, fixed at the bottom: Add, Link to…, Links, Delete. Made only on a
        // card that has a thing to tie: the other cards keep their objects few.
        Loader {
            id: toolbar

            objectName: "cardToolbar"
            active: frame.toolSource !== null || frame.making || frame.toolbarKept
            visible: active && frame.toolbarShown
            Layout.fillWidth: true

            sourceComponent: Component {
                ThingActions {
                    objectName: frame.toolbarName !== "" ? frame.toolbarName : "thingActions"
                    sioul: frame.sioul
                    theme: frame.theme
                    window: frame.host.window
                    source: frame.toolSource
                    holding: frame.making
                    heldCount: frame.heldCount
                    deletable: frame.deletable
                    deleteWord: frame.deleteWord !== "" ? frame.deleteWord : frame.sioul.text("ui-delete")
                    deleteWhy: frame.making ? frame.sioul.text("ui-actions-not-made") : frame.deleteWhy
                    onDeleteAsked: frame.deleteAsked()
                    onLinkAsked: frame.linkAsked()
                }
            }
        }
    }

    // The kind's actions: none applying, the row has no height and the
    // body reaches the card's bottom. Never hidden itself: a hidden row
    // tells nothing of its actions coming back, and would stay hidden.
    // A light card shows them at its top (CardBar's `actionsSlot`).
    Flow {
        id: actionsRow

        objectName: "cardActions"
        // In the foot, or at the top of a light card (its foot then empty).
        parent: frame.light ? bar.actionsSlot : footSlot
        width: parent ? parent.width : 0
        spacing: 6
        layoutDirection: frame.light ? Qt.RightToLeft : Qt.LeftToRight
    }

    // The lines under the title (`when`, `from`, `stateLine`, `why`), each shown when it says something.
    Component {
        id: lines

        ColumnLayout {
            spacing: 8

                CopyText {
                    objectName: "cardWhen"
                    visible: frame.when !== ""
                    Layout.fillWidth: true
                    sioul: frame.sioul
                    theme: frame.theme
                    kind: "date"
                    text: frame.when
                    wrapMode: TextEdit.Wrap
                }
                CopyText {
                    visible: frame.from !== ""
                    Layout.fillWidth: true
                    sioul: frame.sioul
                    theme: frame.theme
                    text: frame.from
                    wrapMode: TextEdit.Wrap
                    color: frame.theme.muted
                }
                CopyText {
                    objectName: "cardState"
                    visible: frame.stateLine !== ""
                    Layout.fillWidth: true
                    sioul: frame.sioul
                    theme: frame.theme
                    copyButton: false
                    text: frame.stateLine
                    wrapMode: TextEdit.Wrap
                    color: frame.theme.muted
                }
                // Where nothing can be changed here, why, in Edit's place.
                CopyText {
                    objectName: "cardWhy"
                    visible: !frame.editable && frame.why !== ""
                    Layout.fillWidth: true
                    sioul: frame.sioul
                    theme: frame.theme
                    copyButton: false
                    text: frame.why
                    wrapMode: TextEdit.Wrap
                    color: frame.theme.muted
                }
        }
    }
}
