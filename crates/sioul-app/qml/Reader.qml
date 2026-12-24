// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// One message, read: what you can do with it on top (reply, forward, file it
// away), then who wrote to whom apart from the text, its attachments folded,
// its text with quoted messages and repeated headers set off. Moving,
// deleting and junking happen at once, with "Undo" in the status line for ten
// seconds; nothing asks "are you sure?".
//
// Each action has one place (docs/client.md, "A message's menus"): Add… makes
// something new from the message (a task, a contract, a payment, its sender
// as a contact…), ⋮ acts on the message itself (mark, flag, move, its
// sender's contact and sheet, its source) and holds "For future mail like
// this one…", the one door to a rule. Each entry is named by its act
// (`objectName` "act:…", Add…'s "add:<kind>"), which tst_mailopen.qml checks
// appears once.

pragma ComponentBehavior: Bound

import QtQml.Models
import QtQuick
import QtQuick.Effects
import QtQuick.Controls.Basic
import QtQuick.Layouts

Panel {
    id: reader

    // The cards' one geometry, as the task's and the event's (card-unity, 24 December 2026;
    // Theme.qml): no padding of the card's own, so that its links' bar runs edge to edge at its
    // very bottom; its bar from the top, `cardBar` high, its buttons `cardBarInset` nearer the
    // edges than `pad`; its text, its foot and the link's line `pad` from each side. The Mail
    // page keeps no margin around it (MailPage.qml): its ground, and its line where it meets
    // the list, are the card's.
    readonly property int pad: reader.theme.cardPadding
    // « Noir et blanc » chosen in the Sites page's ⚙ (15cb): a message's HTML shown in grey too.
    readonly property bool blackAndWhite: {
        const said = typeof reader.sioul.reading === "string" && reader.sioul.reading !== "" ? JSON.parse(reader.sioul.reading) : {}
        return said.calmer_colours === "grey"
    }
    padding: 0

    background: Item {
        Rectangle {
            anchors.fill: parent
            color: reader.theme.background
        }
        Rectangle {
            objectName: "cardLine"
            visible: !reader.theme.compact
            width: 1
            height: parent.height
            color: reader.theme.line
        }
    }

    // Sioul's backend (backend.rs): its words in your language and what it does.
    required property var sioul
    // The main window (main.qml), which opens what is asked of it. Drafts, tasks and
    // notes made from the message open there.
    required property var window
    // The message, by its file; empty when none is open.
    property string key: ""
    // Its entry in the list: trust, and on the Porch the reasons and the screener.
    property var item: null
    // The message as the backend read it (`readMessage`): its headers, text,
    // attachments and what it is tied to; null while none is read.
    property var reading: null
    // The message is being read off the window's thread (`readMessage`): the pane says so meanwhile.
    property bool opening: false
    // The message asked for does not read here (moved, deleted, not on this
    // device yet): the pane says so in its place, never a blank page.
    property bool missing: false
    // Its topic in words: "Chorale · given by you"; "" for none (`mailbox::Row::topic`).
    readonly property string topicWords: {
        if (!reader.item || !reader.item.topic)
            return ""
        const why = reader.item.topic_why
        const said = why === "folder" || why === "category" ? reader.sioul.textWith("topic-why-" + why, "name", reader.item.topic_from || "") : why ? reader.sioul.text("topic-why-" + why) : ""
        return said ? reader.item.topic + "  ·  " + said : reader.item.topic
    }
    // The topic its menu ticks: the one given (by you, a rule, a folder, a category or the
    // model sure of it), never a guess said "maybe", which a click there would take off
    // (B81) instead of giving; as the mailbox's menu reads it (MailPage.qml, `sharedTopic`).
    readonly property string sureTopic: reader.item && reader.item.topic_why !== "maybe" ? (reader.item.topic_id || "") : ""
    // What the window's one opener found (`window.openMail`, openmail.rs), when
    // the message was asked for from elsewhere: {state, place, reused}; null
    // for one opened from its list. Until a copy is found, the reader's place
    // says where things stand ("Opening the message…", "Looking for it on
    // your servers…") or why it does not open (gone, unreachable, not here):
    // never a blank page.
    property var answer: null
    readonly property string answerWords: {
        const state = reader.answer ? reader.answer.state : ""
        if (state === "opening")
            return reader.sioul.text("reader-opening")
        if (state === "asking")
            return reader.sioul.text("reader-looking")
        if (state === "gone")
            return reader.sioul.text("mail-find-gone")
        if (state === "unreachable")
            return reader.sioul.text("mail-find-unreachable")
        if (state === "not-here")
            return reader.sioul.text("reader-not-here")
        if (state === "no-invitation")
            return reader.sioul.text("reader-no-invitation")
        // Moved without the server saying where: its folder, until its copy comes.
        if (state === "on-its-way")
            return reader.answer.said || ""
        return ""
    }
    // No file yet: the opener's sentence alone.
    readonly property bool waiting: reader.key === "" && reader.answerWords !== ""
    // Something to show: the message, that it is opening, that it is not here, or the opener's sentence.
    readonly property bool showing: reader.reading !== null || reader.opening || reader.missing || reader.waiting
    // Who wrote, its name apart from its address (`view::PersonView`): "" for a name that
    // only repeats the address. A reading of before has no `sender`: its name and address then.
    readonly property var sender: {
        const read = reader.reading
        if (!read)
            return { name: "", address: "" }
        if (read.sender)
            return read.sender
        const same = (read.from_name || "").toLowerCase() === (read.from_address || "").toLowerCase()
        return { name: same ? "" : read.from_name || "", address: read.from_address || "" }
    }
    // The recipients, each name apart from its address; from the joined words where none are given.
    readonly property var toPeople: reader.reading ? reader.reading.to_people || reader.reading.to.map(t => ({ name: "", address: t })) : []
    readonly property var ccPeople: reader.reading ? reader.reading.cc_people || reader.reading.cc.map(t => ({ name: "", address: t })) : []
    // The header on two lines, the date and the recipients at the right of the sender's:
    // on a computer whose reader has the room; a phone, and a narrow window, stack them.
    readonly property bool wideHeader: !reader.theme.touch && !reader.theme.compact && headerColumn.width >= 560
    // The topic chooser (TopicMenu.qml) under the control pressed, for this message or every copy of its row.
    function chooseTopic(from) {
        readerTopics.openAt(from, JSON.stringify([reader.item && reader.item.keys ? reader.item.keys.split("\n") : [reader.key]]), reader.key, reader.sureTopic)
    }
    // What the shield says: the check's word, then what each check found (`view::checks`).
    // The full head (the cards' design, accepted 16 December 2026): a press on the sender's line
    // opens it, a second folds it; every message opens with its minimal head (subject, sender's
    // line, the quiet line), the full head closing again at the next message.
    property bool fullHead: false
    // The quiet line's site: none for a usurped message nor after a failed check (it would vouch for it).
    readonly property bool siteOffered: reader.announces !== null && reader.signKind !== "usurped" && !(reader.item && reader.item.unconfirmed)
    // What the message is now (`view::StandingView`): "legitimate", "usurped", "spam"; "" until read.
    readonly property string standingNow: reader.reading && reader.reading.standing && reader.reading.standing.now ? reader.reading.standing.now : ""
    // Its sign in the picture's place on the sender's line: usurped, or spam.
    readonly property string signKind: reader.standingNow === "usurped" || reader.standingNow === "spam" ? reader.standingNow : ""
    readonly property string shieldWords: [reader.item && reader.item.trust ? reader.item.trust : "", reader.reading ? reader.reading.checks || "" : ""].filter(w => w !== "").join("\n")
    // The invitation the message carries, if any.
    property var invite: null
    // The sender's contact, by file; empty when the sender is not one.
    property string senderContact: ""
    // The site this message announces ("a new item in your secure mailbox"), when it is one of yours.
    readonly property var announces: reader.reading && reader.reading.from_address ? JSON.parse(reader.sioul.siteForSender(reader.reading.from_address) || "null") : null
    // The message, as what new things are tied to.
    readonly property var source: ({
            uri: reader.reading && reader.reading.uri ? reader.reading.uri : "",
            kind: "mail",
            key: reader.key,
            title: reader.reading ? reader.reading.subject : "",
            name: reader.reading ? reader.reading.from_name : "",
            address: reader.reading && reader.reading.from_address ? reader.reading.from_address : "",
            known: reader.senderContact !== "",
            // How far its sender is proven: a payment from it says to check it first when not.
            trust: reader.item ? reader.item.trust_level || "" : ""
        })
    // Read and flagged, as last done here: the server follows.
    property bool unread: false
    // Opened on a device that is not for its address: read here only, new on
    // the device it is for (docs/areas.md, "Opened elsewhere"); "Mark as
    // read" marks it read everywhere.
    property bool readHereOnly: false
    // Flagged, as last done here: the server follows.
    property bool flagged: false
    // Why it is in its lane on the Porch, unfolded.
    property alias reasonsShown: reasonsFold.open
    // Attachments stay folded until asked for.
    property bool attachmentsShown: false
    // The quoted history of an HTML message, folded.
    property bool historyShown: false
    // The link under the pointer, said in full before anyone clicks it.
    property string hoveredLink: ""
    // Its pictures of the network are being brought (`loadImages`), until the message is read again with them.
    property bool imagesLoading: false
    // Its pictures of the network not shown: each address once, tracking pictures never among them (reading.rs).
    readonly property var remoteImages: reader.reading && reader.reading.html ? reader.reading.html.remote || [] : []
    // Settings ▸ Mail says none loads: the line says how many, and offers nothing.
    readonly property bool imagesNever: reader.reading !== null && reader.reading.images === "never"
    // A forged message's link pressed once: said where it really goes; a second press opens it.
    property string linkWarned: ""
    // What the message is tied to (tasks made from it, notes), read when it opens.
    // A message set aside as hostile shows nothing of itself until you choose to read it.
    property bool revealed: false
    // Set aside as hostile and not yet asked for: nothing of it shows.
    readonly property bool gated: reader.item !== null && reader.item.hidden === true && !reader.revealed
    // A rule can start from the message open (its menu asked as it opens; the Porch never holds it).
    property bool ruleOffered: false
    // Its folder's purpose ("inbox", "trash", "junk", "archive", "all"…), for the
    // actions that fit there.
    readonly property string role: reading && reading.role ? reading.role : ""
    // Choosing Usurped while its account has no folder for usurped mail: the question shows
    // (UsurpedFolder.qml), and once a folder is set the message is read again and moved.
    property bool askingFolder: false
    // The actions keep their words. On a phone those the row has no room for wait in
    // its ⋮, with their words too (ActionFolds.qml), the least used first: Reply,
    // Archive and Delete stay in the row. On a computer each stays one press away:
    // a row too narrow wraps them onto a second line.
    readonly property ActionFolds folds: ActionFolds {
        // One bar, one line, on a computer too (the cards' design, 16 December 2026): what has no room waits in ⋮.
        folding: true
        actions: [replyButton, replyAllButton, forwardButton, addButton, linkButton, archiveButton, trashButton, unsubscribeButton]
        // Less ⋮, the two gaps around the space between the two groups, and the card's ✕ beside the row.
        room: reader.availableWidth - 2 * reader.pad - moreButton.implicitWidth - 2 * actionRow.spacing - (readerClose.visible ? readerClose.implicitWidth : 0) - readerTop.spacing - typeMark.implicitWidth - readerTop.spacing
        spacing: actionRow.spacing
    }

    // The message is done with here (filed away, deleted, Escape): its page closes the
    // reader.
    signal closeRequested

    // The colour of a sender's check: the accent when verified, the forged colour when
    // forged, else muted.
    function trustColor(level) {
        return level === "verified" ? reader.theme.accent : level === "forged" ? reader.theme.forged : reader.theme.muted
    }

    // The icon of a sender's check, by its level.
    function trustIcon(level) {
        return level === "verified" ? "security-high" : level === "forged" ? "security-low" : "security-medium"
    }

    // Its pictures brought (docs/client.md, "Pictures"): this message's, or always its sender's too.
    function loadImages(always) {
        reader.imagesLoading = true
        reader.sioul.loadImages(reader.key, always)
    }

    // A message's pictures (reading.rs writes each `<img src="data:…" width="W" height="H">`)
    // never wider than `room`, their height in proportion.
    function fitted(html, room) {
        return html.replace(/<img src="([^"]*)" width="(\d+)" height="(\d+)">/g, (all, src, width, height) => {
            const shown = Math.min(Number(width), Math.max(40, Math.floor(room)))
            return '<img src="' + src + '" width="' + shown + '" height="' + Math.round(Number(height) * shown / Math.max(1, Number(width))) + '">'
        })
    }

    // Links in the theme's colour: rich text would draw them pure blue, unreadable on a dark theme.
    function withLinks(html) {
        return html.replace(/<a href=/g, '<a style="color:' + reader.theme.accent + '" href=')
    }

    // A link of the message is followed only to the web or to an address, and
    // only once its address shows below: under the pointer, or after a first tap.
    // An address is written to here, in Sioul, without what the link would fill in.
    function follow(link) {
        if (!/^(https?|mailto):/i.test(link))
            return
        if (reader.hoveredLink !== link) {
            reader.hoveredLink = link
            return
        }
        // Forged (docs/porch.md, "Forged mail"): a first press says where the link really goes, the second opens it.
        if (reader.reading && reader.reading.forged && reader.linkWarned !== link) {
            reader.linkWarned = link
            return
        }
        if (/^mailto:/i.test(link))
            reader.window.writeTo(reader.linkHost(link))
        else
            Qt.openUrlExternally(link)
    }

    // Where a link goes: its host, after any "name@" put before it to mislead.
    function linkHost(link) {
        const web = /^[a-z][a-z0-9+.-]*:\/\/(?:[^\/?#]*@)?(\[[^\]\/?#]*\]|[^\/?#:]*)/i.exec(link)
        if (web)
            return web[1]
        const mail = /^mailto:([^?]*)/i.exec(link)
        if (!mail)
            return ""
        try {
            return decodeURIComponent(mail[1])
        } catch (malformed) {
            return mail[1]
        }
    }

    // The attachments unfolded, and the reading scrolled to its end, where they are (the window's images).
    function showAttachments() {
        reader.attachmentsShown = true
        const flick = readingScroll.contentItem as Flickable
        if (flick !== null)
            flick.contentY = Math.max(0, flick.contentHeight - flick.height)
    }

    // An attachment's icon, by its kind.
    function attachmentIcon(kind) {
        return { "pdf": "application-pdf", "image": "image-x-generic", "text": "text-x-generic", "document": "x-office-document",
                 "archive": "package-x-generic", "calendar": "view-calendar-day" }[kind] || "mail-attachment"
    }

    // A mailbox row held by several addresses: each one's copy, as one message.
    readonly property var rowKeys: {
        if (!reader.item || !reader.item.keys)
            return null
        const keys = Array.isArray(reader.item.keys) ? reader.item.keys : reader.item.keys.split("\n")
        return keys.length > 1 ? keys : null
    }

    // Legitimate, usurped or spam (docs/porch.md, "Spam, usurped or legitimate"): the act
    // its card's control names for that choice (`standing::act`), none when it is that
    // already and lies where it says. Usurped with no folder chosen asks for one first.
    function choose(state) {
        const standing = reader.reading ? reader.reading.standing : null
        const action = standing && standing.acts ? standing.acts[state] || "" : ""
        if (action === "")
            return
        if (action === "forged" && standing.folder === "") {
            reader.askingFolder = true
            return
        }
        // "It is forged" and "It is genuine" are said of this copy; Spam and Not spam of every copy of a row.
        if (action === "forged" || action === "genuine") {
            reader.sioul.act(reader.key, action, "")
            reader.closeRequested()
        } else {
            reader.act(action)
        }
    }

    // Filed away, the message leaves the list: the reader closes on it.
    function act(action, target) {
        if (reader.rowKeys && !target)
            reader.sioul.actMany(JSON.stringify([reader.rowKeys]), action)
        else
            reader.sioul.act(reader.key, action, target || "")
        if (["read", "unread", "flag", "unflag"].indexOf(action) < 0)
            reader.closeRequested()
        else if (action === "read" || action === "unread") {
            reader.unread = action === "unread"
            reader.readHereOnly = false
        }
        else
            reader.flagged = action === "flag"
    }

    onKeyChanged: {
        keyBand.reset()
        reader.fullHead = false
        reader.revealed = false
        reader.reasonsShown = false
        reader.attachmentsShown = false
        reader.historyShown = false
        reader.hoveredLink = ""
        reader.imagesLoading = false
        reader.linkWarned = ""
        reader.askingFolder = false
        // Read off the window's thread, so that a large or hostile message
        // never holds the window: `messageRead` brings it.
        reader.reading = null
        reader.invite = null
        reader.senderContact = ""
        reader.unread = false
        reader.readHereOnly = false
        reader.flagged = false
        reader.missing = false
        reader.opening = reader.key !== ""
        if (reader.key)
            reader.sioul.readMessage(reader.key)
    }

    Connections {
        target: reader.sioul

        // The message read (`readMessage`): shown if it is still the one asked
        // for; read again (opened with the security key), its words only change.
        function onMessageRead(key, reading, invitation) {
            if (key !== reader.key)
                return
            const first = reader.opening
            reader.opening = false
            reader.reading = JSON.parse(reading || "null")
            reader.missing = reader.reading === null
            reader.invite = JSON.parse(invitation || "null")
            // Read again once the folder for usurped mail was set while choosing Usurped: the move
            // asked is under way, with Undo, and the message leaves the list.
            if (reader.askingFolder && reader.reading && reader.reading.standing && reader.reading.standing.folder !== "") {
                reader.askingFolder = false
                reader.closeRequested()
                return
            }
            // Read again with its pictures, or opened with them coming by themselves (`images_auto`).
            reader.imagesLoading = first && reader.reading !== null && reader.reading.images_auto === true && reader.remoteImages.length > 0
            if (!first)
                return
            // Found with the message, off the window's thread (every address book is read for it).
            reader.senderContact = reader.reading && reader.reading.sender_contact ? reader.reading.sender_contact : ""
            reader.flagged = reader.reading ? reader.reading.flagged : false
            if (reader.reading) {
                reader.readHereOnly = reader.sioul.opened(reader.key) === true
                reader.unread = reader.readHereOnly
            }
        }
    }

    Shortcut {
        sequence: "Escape"
        // A card open over the page takes Escape first (main.qml).
        enabled: reader.visible && !reader.window.cardRef && (reader.key !== "" || reader.waiting)
        onActivated: reader.closeRequested()
    }
    Shortcut {
        sequence: "Ctrl+R"
        enabled: reader.visible && reader.reading !== null
        onActivated: reader.window.compose("reply", reader.key)
    }
    Shortcut {
        sequence: "Ctrl+Shift+R"
        enabled: reader.visible && reader.reading !== null && reader.reading.others
        onActivated: reader.window.compose("reply-all", reader.key)
    }
    Shortcut {
        sequence: "Ctrl+L"
        enabled: reader.visible && reader.reading !== null
        onActivated: reader.window.compose("forward", reader.key)
    }
    Shortcut {
        sequence: "Delete"
        enabled: reader.visible && reader.reading !== null
        onActivated: reader.act("trash")
    }

    // The frame's own gaps (CardFrame.qml, review 38 R38-3): the bar, its line right under it, the
    // subject `cardTitleGap` under the line.
    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // What you can do with it: replying at the left, filing at the right, on one line
        // while they fit, else wrapped onto a second (a computer; a phone folds into ⋮).
        // Its width never widens the column: the text below keeps the panel's width. The
        // flow sits in a place of no width of its own: its space between the two groups
        // follows the width it is given, and that width must never follow the flow back
        // (a panel sized by what it holds would narrow a pixel at a time, without end).
        // The card's ✕ closes it, at the top right (CardClose.qml), beside them.
        RowLayout {
            id: readerTop

            objectName: "readerTop"
            Layout.fillWidth: true
            Layout.minimumHeight: reader.theme.cardBar
            Layout.leftMargin: reader.pad - reader.theme.cardBarInset
            Layout.rightMargin: reader.pad - reader.theme.cardBarInset
            spacing: 4

            // The type's mark, first on the bar (the cards' design, 16 December 2026): what tells a
            // message from a task when both are open. Its word goes first when the card is narrow.
            RowLayout {
                id: typeMark

                objectName: "cardType"
                Layout.alignment: Qt.AlignVCenter
                spacing: 6
                Accessible.role: Accessible.StaticText
                Accessible.name: reader.sioul.text("chain-kind-mail")

                Icon {
                    iconName: reader.theme.kindIcons.mail
                    size: 16
                    opacity: 0.7
                }
                Label {
                    objectName: "cardTypeWord"
                    visible: !reader.theme.compact && reader.width >= 560
                    text: reader.sioul.text("chain-kind-mail")
                    textFormat: Text.PlainText
                    font.pixelSize: 13
                    color: reader.theme.muted
                }
            }

            Item {
                // A message not here has nothing to do with it (review of 1017fa4, L6).
                visible: !reader.missing && !reader.waiting
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignTop
                implicitWidth: 0
                implicitHeight: actionRow.implicitHeight

                Flow {
                    id: actionRow

                    // The actions shown, side by side, ⋮ included: the space between the two
                    // groups takes the rest of a line they fit on, nothing once they wrap.
                    readonly property real used: {
                        const shown = [replyButton, replyAllButton, forwardButton, addButton, linkButton, archiveButton, trashButton, unsubscribeButton, moreButton].filter(b => b.visible)
                        return shown.reduce((sum, b) => sum + b.implicitWidth, 0) + shown.length * actionRow.spacing
                    }

                    objectName: "readerActions"
                    width: parent.width
                    spacing: 4

                    ActionButton {
                        id: replyButton

                        objectName: "act:reply"
                        theme: reader.theme
                        folds: reader.folds
                        rank: 0
                        iconName: "mail-reply-sender"
                        label: reader.sioul.text("ui-reply")
                        onClicked: reader.window.compose("reply", reader.key)
                    }
                    ActionButton {
                        id: replyAllButton

                        objectName: "act:reply-all"
                        theme: reader.theme
                        folds: reader.folds
                        rank: 4
                        offered: reader.reading !== null && reader.reading.others
                        iconName: "mail-reply-all"
                        label: reader.sioul.text("ui-reply-all")
                        onClicked: reader.window.compose("reply-all", reader.key)
                    }
                    ActionButton {
                        id: forwardButton

                        objectName: "act:forward"
                        theme: reader.theme
                        folds: reader.folds
                        rank: 3
                        iconName: "mail-forward"
                        label: reader.sioul.text("ui-forward")
                        onClicked: reader.window.compose("forward", reader.key)
                    }
                    // Something new tied to it, of any kind a person makes (AddMenu.qml):
                    // a task for what it asks, its sender as a contact, its attachment as a
                    // paper, a contract, a payment… Only there: ⋮ makes nothing. Since the
                    // light cards (15 December 2026) it is the links toolbar's, at the card's
                    // bottom: kept here unseen, for its menu and the keys that open it.
                    ActionButton {
                        id: addButton

                        objectName: "act:add"
                        theme: reader.theme
                        folds: reader.folds
                        rank: 5
                        offered: false
                        iconName: "list-add"
                        label: reader.sioul.text("ui-add-new")
                        // From ⋮ when it waits there: its menu opens under ⋮.
                        onClicked: {
                            const at = addButton.visible ? addButton : moreButton
                            addMenu.now().popup(at, 0, at.height)
                        }
                    }
                    // Tied to what is there already, of any kind: the picker, as on every card
                    // (the links toolbar's, at the card's bottom, since the light cards).
                    ActionButton {
                        id: linkButton

                        objectName: "act:link"
                        theme: reader.theme
                        folds: reader.folds
                        rank: 6
                        offered: false
                        enabled: reader.source.uri !== ""
                        iconName: "insert-link"
                        label: reader.sioul.text("ui-link-existing")
                        onClicked: reader.window.linkFrom(reader.source)
                    }
                    Item {
                        objectName: "readerActionsGap"
                        width: Math.max(0, actionRow.width - actionRow.used - 1)
                        height: 1
                    }
                    ActionButton {
                        id: archiveButton

                        objectName: "act:archive"
                        theme: reader.theme
                        folds: reader.folds
                        rank: 1
                        offered: reader.role !== "archive" && reader.role !== "all"
                        iconName: "archive-insert"
                        label: reader.sioul.text("ui-archive")
                        onClicked: reader.act("archive")
                    }
                    // To the trash (for good, from the trash): the links toolbar's Delete, at the
                    // card's bottom, since the light cards.
                    ActionButton {
                        id: trashButton

                        objectName: "act:trash"
                        theme: reader.theme
                        folds: reader.folds
                        rank: 2
                        offered: false
                        iconName: "user-trash"
                        label: reader.role === "trash" ? reader.sioul.text("ui-delete-for-good") : reader.sioul.text("ui-trash")
                        onClicked: reader.act("trash")
                    }
                    // Leaving the list this message comes from, in one click (docs/client.md,
                    // "Unsubscribing"): only for mail that names a way out. When nothing
                    // may be contacted (forged, spam, nothing proven) it rests dimmed,
                    // and its tip (a tap, on a phone) says why. How text reads is in
                    // the page's ⚙.
                    ActionButton {
                        id: unsubscribeButton

                        readonly property var offer: reader.reading && reader.reading.unsubscribe ? reader.reading.unsubscribe : null

                        objectName: "act:unsubscribe"
                        theme: reader.theme
                        folds: reader.folds
                        rank: 7
                        offered: unsubscribeButton.offer !== null
                        opacity: unsubscribeButton.offer !== null && unsubscribeButton.offer.offered ? 1 : 0.5
                        iconName: "dialog-cancel"
                        label: unsubscribeButton.offer !== null ? unsubscribeButton.offer.label : ""
                        ToolTip.visible: unsubscribeButton.hovered
                        ToolTip.text: reader.theme.plain(unsubscribeButton.offer !== null ? unsubscribeButton.offer.tip : "")
                        Accessible.description: unsubscribeButton.offer !== null ? unsubscribeButton.offer.tip : ""
                        onClicked: {
                            const page = reader.sioul.unsubscribe(reader.key)
                            if (page !== "")
                                Qt.openUrlExternally(page)
                        }
                    }
                    ActionButton {
                        id: moreButton

                        objectName: "readerMore"
                        theme: reader.theme
                        compact: true
                        iconName: "overflow-menu"
                        label: reader.sioul.text("ui-more")
                        display: AbstractButton.IconOnly
                        ToolTip.visible: moreButton.hovered
                        onClicked: more.popup(moreButton, 0, moreButton.height)
                    }
                }
            }
            // Nothing to do with a message not here: the ✕ alone, at the right still.
            Item {
                visible: reader.missing || reader.waiting
                Layout.fillWidth: true
            }
            // On a phone the window's bar holds « ‹ », which closes the message: no ✕ beside it
            // (one way back, as every card; card-unity).
            CardClose {
                id: readerClose

                visible: reader.window.compact !== true
                Layout.alignment: Qt.AlignTop
                sioul: reader.sioul
                theme: reader.theme
                onClicked: reader.closeRequested()
            }
        }
        // The line under the bar, edge to edge, as every card's.
        Rectangle {
            objectName: "readerBarLine"
            Layout.fillWidth: true
            Layout.preferredHeight: 1
            color: reader.theme.line
        }

        Later {
            id: addMenu

            sourceComponent: Component {
                AddMenu {
                    id: addMenuForm

                    sioul: reader.sioul
                    window: reader.window
                    kindIcons: reader.theme.kindIcons
                    source: reader.source
                    // The sender made a contact here: ⋮ opens it from now on, and Add… offers a blank one.
                    onMade: kind => {
                        if (kind === "contact" && reader.senderContact === "" && reader.reading && reader.reading.from_address)
                            reader.senderContact = reader.sioul.contactFor(reader.reading.from_address)
                    }
                }
            }
        }

        // What acts on the message itself, and on mail like it to come: never
        // something new made of it, which is Add…'s alone (docs/client.md, "A
        // message's menus"; 13 December 2026: "Keep as a contract…", "A
        // payment…", "Add to contacts" and "Make a rule from this…" stood here
        // and in Add… both).
        SioulMenu {
            id: more

            // Whether a rule can start from the message: the engine's own judgement, once per opening.
            onAboutToShow: reader.ruleOffered = reader.reading !== null && reader.sioul.ruleOffered(reader.key)

            // What the message is comes first (the cards' design, 16 December 2026): Légitime,
            // Usurpé, Indésirable, the current one ticked, as a row's menu has them; the full
            // head's « État » holds the same control. Its button on the card is gone.
            Instantiator {
                id: stateItems

                model: reader.reading !== null && reader.reading.standing && reader.reading.standing.now ? ["legitimate", "usurped", "spam"] : []

                delegate: MenuItem {
                    required property string modelData

                    objectName: "act:state-" + modelData
                    text: reader.sioul.text("standing-" + modelData)
                    icon.name: modelData === "usurped" ? "view-private" : modelData === "spam" ? "mail-mark-junk" : "mail-mark-notjunk"
                    checkable: true
                    checked: reader.standingNow === modelData
                    onTriggered: {
                        checked = Qt.binding(() => reader.standingNow === modelData)
                        reader.choose(modelData)
                    }
                }
                onObjectAdded: (index, item) => more.insertItem(index, item)
                onObjectRemoved: (index, item) => more.removeItem(item)
            }
            // First, with their words, the actions the row has no room for (each named by its act).
            Instantiator {
                model: reader.folds.folded

                delegate: MenuItem {
                    required property var modelData

                    objectName: modelData.objectName
                    text: reader.theme.plain(modelData.label)
                    icon.name: modelData.iconName
                    icon.color: reader.theme.text
                    enabled: modelData.enabled
                    // Unsubscribe while nothing may be contacted: dimmed, as in the row, and
                    // still pressable: the press says why in the status line.
                    opacity: modelData.opacity
                    Accessible.description: modelData === unsubscribeButton && unsubscribeButton.offer !== null ? unsubscribeButton.offer.tip : ""
                    onTriggered: modelData.clicked()
                }
                onObjectAdded: (index, item) => more.insertItem(stateItems.count + index, item)
                onObjectRemoved: (index, item) => more.removeItem(item)
            }
            MenuItem {
                objectName: "act:read"
                text: reader.unread ? reader.sioul.text("ui-mark-read") : reader.sioul.text("ui-mark-unread")
                onTriggered: reader.act(reader.unread ? "read" : "unread")
            }
            MenuItem {
                objectName: "act:flag"
                text: reader.flagged ? reader.sioul.text("ui-unflag") : reader.sioul.text("ui-flag")
                onTriggered: reader.act(reader.flagged ? "unflag" : "flag")
            }
            MenuItem {
                objectName: "act:move"
                text: reader.sioul.text("ui-move-to")
                onTriggered: moveDialog.now().open()
            }
            // Mail like this one, from now on: one rule, its editor filled from this message
            // (its sender's proven domain, what Sioul recognises in it, its project;
            // docs/rules.md), where it is told what to do: tie it to a project, give it a topic,
            // keep its attachments in Papers, make a task of each (what "Make a task of mail like
            // this…" did, RouteTask.qml, until 13 December 2026), tell you. Never from mail the
            // Porch holds (`wiring::engine::held`), which no rule sees: asked as the menu opens.
            MenuSeparator {
                visible: reader.reading !== null && reader.ruleOffered
                height: visible ? implicitHeight : 0
            }
            MenuItem {
                objectName: "act:rule"
                visible: reader.reading !== null && reader.ruleOffered
                height: visible ? implicitHeight : 0
                text: reader.sioul.text("mail-rule-like-this")
                onTriggered: reader.window.ruleFromMail(reader.key)
            }
            MenuSeparator {}
            // The sender's own contact, when they are one (one not yet is Add… ▸ The sender, to your contacts).
            MenuItem {
                objectName: "act:contact"
                visible: reader.reading !== null && reader.senderContact !== ""
                height: visible ? implicitHeight : 0
                text: reader.sioul.text("ui-open-contact")
                onTriggered: reader.window.openContact(reader.senderContact)
            }
            // How the sender reaches you (PersonSheet.qml): their list and why, the
            // list chosen for them, Always through, Blocked, each channel at each time. A
            // sender nothing proves is theirs is weighed as a stranger: said, not offered.
            MenuItem {
                objectName: "act:sheet"
                enabled: reader.reading !== null && !!reader.reading.block_address && reader.reading.sender_judgeable
                text: reader.reading && !reader.reading.sender_judgeable ? reader.sioul.text("attention-sheet-sender") + " · " + reader.sioul.text("sender-unverified-short") : reader.sioul.text("attention-sheet-sender")
                onTriggered: reader.window.openPersonSheet(reader.senderContact || "", JSON.stringify([reader.reading.from_address]))
            }
            MenuItem {
                objectName: "act:source"
                text: reader.sioul.text("ui-show-source")
                onTriggered: sourceDialog.now().open()
            }
        }

        // Hostile: what it is, and what you can do, without a word of it.
        ColumnLayout {
            visible: reader.gated
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.leftMargin: reader.pad
            Layout.rightMargin: reader.pad
            Layout.topMargin: reader.theme.cardTitleGap
            spacing: 12

            Label {
                Layout.fillWidth: true
                text: reader.sioul.text("hostile-gate")
                wrapMode: Text.Wrap
                font.pixelSize: 17
                color: reader.theme.text
            }
            Label {
                Layout.fillWidth: true
                text: reader.sioul.text("hostile-gate-help")
                wrapMode: Text.Wrap
                lineHeight: 1.3
                color: reader.theme.muted
            }
            Flow {
                Layout.fillWidth: true
                spacing: 8

                Button {
                    text: reader.sioul.text("hostile-forward")
                    icon.name: "mail-forward"
                    icon.color: reader.theme.text
                    onClicked: reader.window.compose("forward", reader.key)
                }
                Button {
                    text: reader.sioul.text("ui-block")
                    onClicked: blockDialog.now().open()
                }
                Button {
                    text: reader.sioul.text("ui-trash")
                    onClicked: reader.act("trash")
                }
                Button {
                    flat: true
                    text: reader.sioul.text("hostile-read")
                    onClicked: reader.revealed = true
                }
            }
            Item {
                Layout.fillHeight: true
            }
        }

        ScrollView {
            id: readingScroll

            objectName: "readerBody"
            visible: !reader.gated
            Layout.fillWidth: true
            Layout.fillHeight: true
            contentWidth: availableWidth
            // Its last block a padding above the links' bar, as every card's.
            contentHeight: readingColumn.y + readingColumn.implicitHeight + reader.pad

            ColumnLayout {
                id: readingColumn

                x: reader.pad
                // Its subject (the card's title) `cardTitleGap` under the bar's line, as every card's.
                y: reader.theme.cardTitleGap
                width: readingScroll.availableWidth - 2 * reader.pad
                spacing: 12

                // While the message is being read: it never takes long, unless it is very large.
                Label {
                    visible: reader.opening
                    Layout.fillWidth: true
                    text: reader.sioul.text("reader-opening")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: reader.theme.muted
                }

                // The opener's sentence, while no copy is found, or why none opens.
                Label {
                    objectName: "readerAnswer"
                    visible: reader.waiting
                    Layout.fillWidth: true
                    text: reader.answerWords
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: reader.theme.muted
                }
                // Where the opener found it, when not in an inbox ("In Archive ·
                // work@example.org"), and another message carrying the same id.
                Label {
                    objectName: "readerPlace"
                    visible: !reader.waiting && reader.answer !== null && (reader.answer.place || "") !== ""
                    Layout.fillWidth: true
                    text: reader.answer ? reader.answer.place || "" : ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: reader.theme.muted
                }
                Label {
                    objectName: "readerReused"
                    visible: !reader.waiting && reader.answer !== null && reader.answer.reused === true
                    Layout.fillWidth: true
                    text: reader.sioul.text("mail-find-reused")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: reader.theme.text
                }
                // Read here only: this device is not for its address.
                Label {
                    objectName: "readerReadHereOnly"
                    visible: reader.readHereOnly && !reader.missing
                    Layout.fillWidth: true
                    text: reader.sioul.text("reader-read-here-only")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: reader.theme.muted
                }
                // A message that does not read here: said calmly in its place.
                Label {
                    objectName: "readerNotHere"
                    visible: reader.missing
                    Layout.fillWidth: true
                    text: reader.sioul.text("reader-not-here")
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: reader.theme.muted
                }


                // Who wrote to whom, apart from the text; nothing to say of a message not here.
                // The box around the head is gone (the cards' design, 16 December 2026): the card's
                // own ground, the subject as its title, the sender's line, the quiet line.
                Item {
                    objectName: "readerHeader"
                    visible: !reader.missing && !reader.waiting
                    Layout.fillWidth: true
                    implicitHeight: headerColumn.implicitHeight

                    ColumnLayout {
                        id: headerColumn

                        anchors.fill: parent
                        spacing: 4

                        // The subject first, the line the eye finds first: the largest of the card,
                        // semi-bold, in the text's colour. Plain text: a "<" opens no tag. Selected
                        // and copied as the people below (CopyText.qml).
                        // The cards' one title (CardTitle.qml: 19 points, semi-bold; card-unity), still in
                        // the scrolling body until the message stands on CardFrame.
                        CardTitle {
                            objectName: "readerSubject"
                            visible: text !== ""
                            Layout.fillWidth: true
                            Layout.preferredHeight: implicitHeight
                            Layout.bottomMargin: 4
                            sioul: reader.sioul
                            theme: reader.theme
                            words: reader.reading ? reader.reading.subject : ""
                        }
                        // Who wrote, on the first line: their picture, the shield, their name (their
                        // address when they give none), and on a computer with room, when at the right.
                        RowLayout {
                            objectName: "readerSenderLine"
                            Layout.fillWidth: true
                            spacing: 8

                            // One press anywhere on the line opens the full head, a second folds it.
                            TapHandler {
                                onTapped: reader.fullHead = !reader.fullHead
                            }

                            // Who wrote, by their picture (`faces`), else their initials, as the rows'
                            // settings draw them (in colour, in black and white, hidden); usurped or
                            // unwanted, its sign in the picture's place (the mail rows' design, 16 December 2026).
                            Face {
                                objectName: "readerFace"
                                visible: reader.theme.rows.pictures !== "hidden" && reader.signKind === ""
                                theme: reader.theme
                                size: 32
                                grey: reader.theme.rows.pictures === "grey"
                                opacity: reader.theme.rows.opacity
                                source: reader.reading && reader.reading.face ? reader.reading.face : ""
                                name: reader.reading ? reader.reading.from_name || reader.reading.from_address.split("@")[0] : ""
                            }
                            RowSign {
                                objectName: "readerSign"
                                visible: reader.signKind !== ""
                                theme: reader.theme
                                size: 24
                                kind: reader.signKind
                            }
                            // What the message says of itself is plain text: a "<" opens no tag.
                            // Selectable, and copied by its menu (PersonText.qml). A name that only
                            // repeats the address is no name: the address shows once.
                            PersonText {
                                id: senderName

                                objectName: "readerSender"
                                Layout.fillWidth: true
                                sioul: reader.sioul
                                theme: reader.theme
                                name: reader.sender.name
                                address: reader.sender.address
                                text: reader.sender.name || reader.sender.address
                                font.pixelSize: 16
                                font.weight: Font.DemiBold
                            }
                            // How far its origin is proven, after the name: the confidence ladder's shield,
                            // one muted ink, never green; struck with « Non confirmé » after a failed check;
                            // none when usurped; a lock when encrypted (TrustShield.qml).
                            TrustShield {
                                objectName: "readerShield"
                                visible: reader.item !== null && reader.item.trust_level !== "own" && !shieldUsurped && (origin !== "" || unconfirmed !== "")
                                readonly property bool shieldUsurped: reader.signKind === "usurped"
                                sioul: reader.sioul
                                theme: reader.theme
                                origin: reader.reading && reader.reading.protection && reader.reading.protection.author ? "author" : reader.item && reader.item.origin ? reader.item.origin : ""
                                unconfirmed: reader.item && reader.item.unconfirmed ? reader.item.unconfirmed : ""
                                encrypted: reader.reading !== null && reader.reading.protection !== null && reader.reading.protection !== undefined && reader.reading.protection.encrypted === true
                                usurped: shieldUsurped
                            }
                            // Its state after the shield: what is ordinary is a mark alone, what is not carries its word.
                            Icon {
                                objectName: "readerStateMark"
                                visible: reader.standingNow === "legitimate"
                                iconName: "mail-mark-notjunk"
                                size: 14
                                opacity: 0.6
                                tip: reader.sioul.text("standing-legitimate")
                            }
                            Label {
                                objectName: "readerStateWord"
                                visible: reader.standingNow === "usurped" || reader.standingNow === "spam"
                                text: reader.standingNow !== "" ? reader.sioul.text("standing-" + reader.standingNow) : ""
                                textFormat: Text.PlainText
                                font.pixelSize: 13
                                color: reader.standingNow === "usurped" ? reader.theme.warm : reader.theme.muted
                            }
                            Icon {
                                visible: reader.flagged
                                iconName: "mail-flag"
                                size: 16
                                tip: reader.sioul.text("ui-flagged")
                            }
                            CopyText {
                                objectName: "readerDateBeside"
                                visible: reader.wideHeader
                                sioul: reader.sioul
                                theme: reader.theme
                                kind: "date"
                                copyButton: false
                                text: reader.reading ? reader.reading.date : ""
                                color: reader.theme.muted
                                font.pixelSize: 13
                            }
                            // The full head, by the keyboard too (Tab, then Enter or Space); never a letter key.
                            ToolButton {
                                objectName: "readerHeadToggle"
                                text: reader.fullHead ? "▴" : "▾"
                                flat: true
                                padding: 2
                                Accessible.name: reader.sioul.text(reader.fullHead ? "reader-head-fold" : "reader-head-full")
                                ToolTip.visible: hovered
                                ToolTip.text: Accessible.name
                                ToolTip.delay: 400
                                onClicked: reader.fullHead = !reader.fullHead
                            }
                        }
                        // The quiet line (the cards' design, 16 December 2026): the site as a flat link, then
                        // the pictures' count and their two links, in the place of a filled button, a sentence
                        // and two buttons. No line for a message with neither.
                        Flow {
                            objectName: "readerQuietLine"
                            visible: reader.siteOffered
                            Layout.fillWidth: true
                            spacing: 8

                            Button {
                                objectName: "readerSiteLink"
                                flat: true
                                padding: 2
                                font.pixelSize: 13
                                palette.buttonText: reader.theme.accent
                                icon.name: "internet-web-browser"
                                icon.width: 14
                                icon.height: 14
                                text: reader.theme.plain(reader.announces ? reader.sioul.textWith("site-open", "site", reader.announces.name) : "")
                                onClicked: reader.window.openSite(reader.announces.id)
                            }
                        }
                        // The full head: how far its origin is proven in words, under the sender.
                        TrustShield {
                            objectName: "readerShieldWords"
                            visible: reader.fullHead && reader.item !== null && reader.item.trust_level !== "own" && reader.signKind !== "usurped" && (origin !== "" || unconfirmed !== "")
                            Layout.leftMargin: senderName.x
                            sioul: reader.sioul
                            theme: reader.theme
                            words: true
                            origin: reader.reading && reader.reading.protection && reader.reading.protection.author ? "author" : reader.item && reader.item.origin ? reader.item.origin : ""
                            unconfirmed: reader.item && reader.item.unconfirmed ? reader.item.unconfirmed : ""
                            encrypted: reader.reading !== null && reader.reading.protection !== null && reader.reading.protection !== undefined && reader.reading.protection.encrypted === true
                        }
                        // The full head: the address of yours that received it, whoever it was written to.
                        RowLayout {
                            objectName: "readerReceivedAt"
                            visible: reader.fullHead && reader.reading !== null && !!reader.reading.received_at
                            Layout.fillWidth: true
                            Layout.leftMargin: senderName.x
                            spacing: 8

                            Label {
                                text: reader.sioul.text("reader-received-at")
                                textFormat: Text.PlainText
                                font.pixelSize: 13
                                color: reader.theme.muted
                            }
                            Label {
                                Layout.fillWidth: true
                                text: reader.reading ? reader.reading.received_at || "" : ""
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                font.pixelSize: 13
                                color: reader.theme.text
                            }
                        }
                        // Under the name: the address, in the colour of its check (the shield says
                        // the check itself, in its tip and to a screen reader); on a computer with
                        // room, to whom at the right, the first ones and "+N" (PeopleLine.qml).
                        RowLayout {
                            id: secondLine

                            objectName: "readerSecondLine"
                            // The full head alone: « À <your name> » is no information (the owner's message of 16 December 2026).
                            visible: reader.fullHead && (reader.sender.name !== "" || (reader.wideHeader && reader.toPeople.length + reader.ccPeople.length > 0))
                            Layout.fillWidth: true
                            Layout.leftMargin: senderName.x
                            spacing: 12

                            PersonText {
                                objectName: "readerAddress"
                                visible: reader.sender.name !== ""
                                Layout.fillWidth: true
                                sioul: reader.sioul
                                theme: reader.theme
                                name: reader.sender.name
                                address: reader.sender.address
                                text: reader.sender.address
                                // Never in the colour of its check (16 December 2026): the shield says how far it is proven.
                                color: reader.theme.muted
                                // The size it had before CopyText gave labels' 15.
                                font.pixelSize: 13
                            }
                            Item {
                                visible: reader.sender.name === ""
                                Layout.fillWidth: true
                            }
                            PeopleLine {
                                id: toBeside

                                objectName: "readerToBeside"
                                visible: reader.wideHeader && reader.toPeople.length > 0
                                Layout.maximumWidth: toBeside.maxWidth
                                sioul: reader.sioul
                                theme: reader.theme
                                title: reader.sioul.text("ui-to")
                                people: reader.toPeople
                                shown: 1
                                pixelSize: 13
                                maxWidth: Math.round(secondLine.width * (reader.ccPeople.length > 0 ? 0.35 : 0.5))
                            }
                            PeopleLine {
                                id: ccBeside

                                objectName: "readerCcBeside"
                                visible: reader.wideHeader && reader.ccPeople.length > 0
                                Layout.maximumWidth: ccBeside.maxWidth
                                sioul: reader.sioul
                                theme: reader.theme
                                title: reader.sioul.text("ui-cc")
                                people: reader.ccPeople
                                shown: 1
                                pixelSize: 13
                                maxWidth: Math.round(secondLine.width * 0.3)
                            }
                        }
                        // Sent and not delivered (9 December 2026): the delivery report tied to it
                        // (the preset "A delivery report is said on the message sent"), one tap away.
                        RowLayout {
                            objectName: "readerUndelivered"
                            visible: reader.reading !== null && !!reader.reading.undelivered
                            Layout.fillWidth: true
                            spacing: 6

                            Label {
                                text: reader.sioul.text("mail-undelivered")
                                textFormat: Text.PlainText
                                font.weight: Font.DemiBold
                                color: reader.theme.forged
                                ToolTip.visible: undeliveredHover.hovered
                                ToolTip.text: reader.sioul.text("mail-undelivered-tip")
                                ToolTip.delay: 400

                                HoverHandler {
                                    id: undeliveredHover
                                }
                            }
                            Button {
                                objectName: "readerUndeliveredOpen"
                                flat: true
                                font.pixelSize: 13
                                text: reader.sioul.text("mail-undelivered-open")
                                Accessible.description: reader.sioul.text("mail-undelivered-tip")
                                onClicked: reader.window.openThing({ kind: "mail", uri: reader.reading.undelivered })
                            }
                            Item {
                                Layout.fillWidth: true
                            }
                        }
                        // Its topic, quietly, and why; a small control to give one, change it or take it off.
                        RowLayout {
                            objectName: "readerTopic"
                            // The category, its reason and the state's control: the full head's.
                            visible: reader.fullHead && reader.key !== "" && !reader.missing
                            Layout.fillWidth: true
                            spacing: 6

                            // Its icon and colour, as every list shows the topic (docs/looks.md).
                            TagChip {
                                id: readerTopicChip

                                objectName: "readerTopicChip"
                                visible: reader.topicWords !== "" && readerTopicChip.look !== null && readerTopicChip.look.icon !== ""
                                theme: reader.theme
                                kind: "topic"
                                key: reader.item ? reader.item.topic_id || "" : ""
                                framed: false
                                quiet: true
                            }
                            // As wide as its words, cut when the line is narrower: its control follows it.
                            Label {
                                id: topicLabel

                                visible: text !== ""
                                Layout.fillWidth: true
                                Layout.preferredWidth: 0
                                Layout.maximumWidth: topicLabel.implicitWidth
                                text: reader.topicWords
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                font.pixelSize: 13
                                color: reader.theme.muted
                            }
                            // The chooser, as Topic… opened it: from a small control on the line itself,
                            // a flat icon the line's height with a tip and a name, or, with no topic yet,
                            // a small "Choose a topic" link.
                            Button {
                                id: topicButton

                                objectName: "readerTopicButton"
                                visible: reader.topicWords !== ""
                                flat: true
                                display: AbstractButton.IconOnly
                                padding: 2
                                implicitWidth: reader.theme.touch ? 36 : 22
                                implicitHeight: reader.theme.touch ? 36 : 22
                                icon.source: "qrc:/tags/tag-edit.svg"
                                icon.width: 16
                                icon.height: 16
                                icon.color: reader.theme.muted
                                text: reader.sioul.text("topic-change")
                                Accessible.name: reader.sioul.text("topic-change")
                                ToolTip.visible: topicButton.hovered
                                ToolTip.text: reader.sioul.text("topic-change")
                                ToolTip.delay: 400
                                onClicked: reader.chooseTopic(topicButton)
                            }
                            Button {
                                id: topicChoose

                                objectName: "readerTopicChoose"
                                visible: reader.topicWords === ""
                                flat: true
                                padding: 2
                                leftPadding: 0
                                rightPadding: 4
                                font.pixelSize: 13
                                palette.buttonText: reader.theme.accent
                                text: reader.sioul.text("topic-choose")
                                onClicked: reader.chooseTopic(topicChoose)
                            }
                            Item {
                                Layout.fillWidth: true
                            }
                            // Legitimate, usurped or spam: one quiet control at the line's end
                            // (the words of 15 December 2026: three exclusive states, an unobtrusive spot).
                            StandingControl {
                                sioul: reader.sioul
                                theme: reader.theme
                                standing: reader.reading ? reader.reading.standing || null : null
                                onChosen: state => reader.choose(state)
                            }
                            TopicMenu {
                                id: readerTopics

                                sioul: reader.sioul
                                theme: reader.theme
                            }
                        }
                        // Encrypted or signed with OpenPGP, and what came of it: the full head's, but for
                        // a message waiting for your security key, whose button must stay one press away.
                        RowLayout {
                            objectName: "readerProtection"
                            visible: reader.reading !== null && !!reader.reading.protection && (reader.fullHead || reader.reading.protection.security_key)
                            Layout.fillWidth: true
                            spacing: 6

                            Icon {
                                iconName: reader.reading && reader.reading.protection && reader.reading.protection.encrypted ? "document-encrypted" : "document-sign"
                                size: 16
                            }
                            Label {
                                Layout.fillWidth: true
                                text: reader.reading && reader.reading.protection ? reader.reading.protection.line : ""
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                color: reader.reading && reader.reading.protection && reader.reading.protection.fine ? reader.theme.accent : reader.theme.warm
                            }
                            // Encrypted to your security key: opened only when you ask, never because it is shown.
                            Button {
                                visible: reader.reading !== null && !!reader.reading.protection && reader.reading.protection.security_key && !keyBand.active
                                text: reader.sioul.text("seckey-open-with")
                                onClicked: keyBand.start()
                            }
                        }
                        SecurityKeyBand {
                            id: keyBand

                            Layout.fillWidth: true
                            sioul: reader.sioul
                            theme: reader.theme
                            context: reader.key
                            purpose: "open"
                            onGo: pin => reader.sioul.openWithSecurityKey(reader.key, pin)
                            // Opened: its session key stays in memory, the message reads as any other.
                            onDone: {
                                reader.sioul.readMessage(reader.key)
                                keyBand.reset()
                            }
                        }
                        // A phone, or a computer's narrow window: to whom and when, a row each.
                        GridLayout {
                            objectName: "readerRows"
                            visible: reader.fullHead && !reader.wideHeader
                            Layout.fillWidth: true
                            Layout.topMargin: 4
                            columns: 2
                            columnSpacing: 12
                            rowSpacing: 2

                            Label {
                                text: reader.sioul.text("ui-to")
                                color: reader.theme.muted
                            }
                            PeopleLine {
                                objectName: "readerTo"
                                Layout.fillWidth: true
                                sioul: reader.sioul
                                theme: reader.theme
                                people: reader.toPeople
                                shown: 2
                                maxWidth: headerColumn.width - 60
                            }
                            Label {
                                visible: reader.reading !== null && reader.reading.cc.length > 0
                                text: reader.sioul.text("ui-cc")
                                color: reader.theme.muted
                            }
                            PeopleLine {
                                objectName: "readerCc"
                                visible: reader.reading !== null && reader.reading.cc.length > 0
                                Layout.fillWidth: true
                                sioul: reader.sioul
                                theme: reader.theme
                                people: reader.ccPeople
                                shown: 2
                                maxWidth: headerColumn.width - 60
                            }
                            Label {
                                text: reader.sioul.text("compose-date")
                                color: reader.theme.muted
                            }
                            Label {
                                Layout.fillWidth: true
                                text: reader.reading ? reader.reading.date : ""
                                textFormat: Text.PlainText
                                color: reader.theme.text
                            }
                        }
                        // Not from who it claims to be: said before its text (docs/porch.md, "Forged mail").
                        ForgedBanner {
                            Layout.fillWidth: true
                            Layout.topMargin: 8
                            sioul: reader.sioul
                            theme: reader.theme
                            forged: reader.reading ? (reader.reading.forged || null) : null
                            onBlocked: {
                                reader.sioul.blockFrom(reader.reading.forged.block, reader.key)
                                reader.closeRequested()
                            }
                        }
                        // Usurped chosen, its account with no folder for it yet: where it goes.
                        UsurpedFolder {
                            Layout.fillWidth: true
                            Layout.topMargin: 8
                            visible: reader.askingFolder
                            sioul: reader.sioul
                            theme: reader.theme
                            standing: reader.reading ? reader.reading.standing || null : null
                            messageKey: reader.key
                            onCancelled: reader.askingFolder = false
                        }
                    }
                }

                // Why it is where it is, on the Porch: folded, on request, made when unfolded (Fold.qml).
                Fold {
                    id: reasonsFold

                    objectName: "reasonsFold"
                    // « Pourquoi il est ici, et les vérifications »: the full head's.
                    visible: reader.fullHead && reader.item !== null && !!reader.item.reasons
                    Layout.fillWidth: true
                    theme: reader.theme
                    title: reader.sioul.text("ui-reasons")

                    ColumnLayout {
                        spacing: 2

                        Repeater {
                            model: reader.item && reader.item.reasons ? reader.item.reasons : []

                            delegate: Label {
                                id: reason

                                required property string modelData

                                Layout.fillWidth: true
                                text: "· " + reason.modelData
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                color: reader.theme.muted
                                font.pixelSize: 13
                            }
                        }
                    }
                }

                // The attachments, apart.
                Rectangle {
                    visible: reader.reading !== null && reader.reading.attachments.length > 0
                    Layout.fillWidth: true
                    implicitHeight: attachmentColumn.implicitHeight + 2 * reader.pad
                    color: "transparent"
                    radius: reader.theme.radius
                    border.color: reader.theme.line

                    ColumnLayout {
                        id: attachmentColumn

                        anchors.fill: parent
                        anchors.margins: reader.pad
                        spacing: 6

                        BareButton {
                            id: attachmentsTitle

                            Layout.fillWidth: true
                            flat: true
                            text: (reader.attachmentsShown ? "▾  " : "▸  ") + reader.sioul.text("ui-attachments-title") + (reader.reading ? "  (" + reader.reading.attachments.length + ")" : "")
                            onClicked: reader.attachmentsShown = !reader.attachmentsShown

                            contentItem: RowLayout {
                                spacing: 8

                                // The arrow drawn from Sioul's arrows, never a font (Caret.qml); `text` keeps it.
                                Caret {
                                    text: reader.attachmentsShown ? "▾" : "▸"
                                    font: attachmentsTitle.font
                                    color: reader.theme.text
                                }
                                Icon {
                                    iconName: "mail-attachment"
                                }
                                Label {
                                    Layout.fillWidth: true
                                    text: attachmentsTitle.caret !== null ? attachmentsTitle.caret.rest : attachmentsTitle.text
                                    textFormat: Text.PlainText
                                    font.weight: Font.DemiBold
                                    elide: Text.ElideRight
                                    color: reader.theme.text
                                }
                            }
                        }
                        Label {
                            visible: reader.attachmentsShown && reader.reading !== null && reader.reading.can_open
                            Layout.fillWidth: true
                            // The system's antivirus by its name, or that none is there; a
                            // phone has none Sioul can call: said, never a scan claimed.
                            text: reader.sioul.attachmentsScanWords()
                            // The antivirus's name is Windows' words: drawn as they are.
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: reader.theme.muted
                            font.pixelSize: 13
                        }
                        Repeater {
                            model: reader.attachmentsShown && reader.reading ? reader.reading.attachments : []

                            delegate: RowLayout {
                                id: attached

                                required property var modelData

                                Layout.fillWidth: true
                                spacing: 8

                                Icon {
                                    iconName: reader.attachmentIcon(attached.modelData.kind)
                                    size: 22
                                }
                                Label {
                                    Layout.fillWidth: true
                                    text: attached.modelData.name
                                    textFormat: Text.PlainText
                                    elide: Text.ElideMiddle
                                    color: reader.theme.text
                                }
                                Label {
                                    text: attached.modelData.size
                                    textFormat: Text.PlainText
                                    color: reader.theme.muted
                                    font.pixelSize: 13
                                }
                                Button {
                                    visible: reader.reading !== null && reader.reading.can_open
                                    text: reader.sioul.text("ui-open")
                                    onClicked: reader.sioul.openAttachment(reader.key, attached.modelData.index)
                                }
                                Button {
                                    visible: reader.reading !== null && reader.reading.can_open
                                    // On a phone, Android asks where.
                                    text: reader.sioul.attachmentsUnscanned() ? reader.sioul.text("ui-save-as") : reader.sioul.text("ui-save")
                                    onClicked: reader.sioul.saveAttachment(reader.key, attached.modelData.index)
                                }
                                Button {
                                    visible: reader.reading !== null && reader.reading.can_open
                                    text: reader.sioul.text("papers-keep")
                                    Accessible.description: reader.sioul.attachmentsUnscanned() ? reader.sioul.text("papers-keep-help-phone") : reader.sioul.text("papers-keep-help")
                                    onClicked: reader.sioul.keepAttachmentAsPaper(reader.key, attached.modelData.index)
                                }
                            }
                        }
                        Label {
                            visible: reader.attachmentsShown && reader.reading !== null && !reader.reading.can_open
                            Layout.fillWidth: true
                            text: reader.sioul.text("ui-attachments-closed")
                            wrapMode: Text.Wrap
                            color: reader.theme.forged
                        }
                    }
                }

                // An invitation: what, when, where, and the answers in view.
                Rectangle {
                    visible: reader.invite !== null
                    Layout.fillWidth: true
                    implicitHeight: inviteColumn.implicitHeight + 2 * reader.pad
                    color: reader.theme.background
                    radius: reader.theme.radius
                    border.color: reader.theme.accent

                    ColumnLayout {
                        id: inviteColumn

                        anchors.fill: parent
                        anchors.margins: reader.pad
                        spacing: 6

                        RowLayout {
                            spacing: 8

                            Icon {
                                iconName: "view-calendar-day"
                            }
                            Label {
                                Layout.fillWidth: true
                                text: reader.invite ? (reader.invite.method === "CANCEL" ? reader.sioul.textWith("invite-cancelled", "summary", reader.invite.summary) : reader.invite.summary) : ""
                                textFormat: Text.PlainText
                                font.weight: Font.DemiBold
                                wrapMode: Text.Wrap
                                color: reader.theme.text
                            }
                        }
                        Label {
                            Layout.fillWidth: true
                            text: reader.invite ? [reader.invite.when, reader.invite.location].filter(t => t).join("  ·  ") : ""
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: reader.theme.text
                        }
                        Label {
                            visible: reader.invite !== null && reader.invite.organizer !== ""
                            Layout.fillWidth: true
                            text: reader.invite ? reader.sioul.textWith("agenda-organizer", "name", reader.invite.organizer) : ""
                            textFormat: Text.PlainText
                            color: reader.theme.muted
                        }
                        Label {
                            visible: reader.invite !== null && reader.invite.known && reader.invite.method !== "CANCEL"
                            text: reader.sioul.text("invite-known")
                            color: reader.theme.muted
                        }
                        // Cancelled or changed by a later message, or an answer whose meeting is gone:
                        // said, and nothing left to answer or add (`pim::invitation`'s note).
                        Label {
                            visible: reader.invite !== null && (reader.invite.note || "") !== ""
                            Layout.fillWidth: true
                            text: reader.invite ? (reader.invite.note || "") : ""
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: reader.theme.text
                        }
                        Flow {
                            Layout.fillWidth: true
                            spacing: 6

                            Button {
                                visible: reader.invite !== null && reader.invite.method === "REQUEST" && !reader.invite.note
                                text: reader.sioul.text("invite-accept")
                                onClicked: reader.sioul.answerInvitation(reader.key, "accepted")
                            }
                            Button {
                                visible: reader.invite !== null && reader.invite.method === "REQUEST" && !reader.invite.note
                                text: reader.sioul.text("invite-maybe")
                                onClicked: reader.sioul.answerInvitation(reader.key, "tentative")
                            }
                            Button {
                                visible: reader.invite !== null && reader.invite.method === "REQUEST" && !reader.invite.note
                                text: reader.sioul.text("invite-decline")
                                onClicked: reader.sioul.answerInvitation(reader.key, "declined")
                            }
                            Button {
                                visible: reader.invite !== null && reader.invite.method === "PUBLISH" && !reader.invite.known && !reader.invite.note
                                text: reader.sioul.text("invite-add")
                                onClicked: reader.sioul.answerInvitation(reader.key, "add")
                            }
                            Button {
                                visible: reader.invite !== null && reader.invite.method === "CANCEL" && reader.invite.known
                                text: reader.sioul.text("invite-remove")
                                onClicked: reader.sioul.answerInvitation(reader.key, "remove")
                            }
                        }
                    }
                }

                // Its pictures of the network, not loaded until asked (docs/client.md, "Pictures"): how
                // many, then Load them (this message) and Always for this sender (one that can be
                // judged); with Settings ▸ Mail's "never", how many alone. A tracking picture is never counted.
                ColumnLayout {
                    objectName: "readerImages"
                    visible: reader.remoteImages.length > 0
                    Layout.fillWidth: true
                    spacing: 2

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        Icon {
                            iconName: "image-x-generic"
                            size: 14
                        }
                        Label {
                            objectName: "readerImagesSaid"
                            Layout.fillWidth: true
                            text: reader.imagesLoading ? reader.sioul.text("images-loading") : reader.sioul.textCounted("images-remote", reader.remoteImages.length) + (reader.imagesNever ? " " + reader.sioul.text("images-never") : "")
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: reader.theme.muted
                            font.pixelSize: 13
                        }
                    }
                    Flow {
                        visible: !reader.imagesNever && !reader.imagesLoading
                        Layout.fillWidth: true
                        Layout.leftMargin: 24
                        spacing: 4

                        Button {
                            objectName: "readerImagesLoad"
                            flat: true
                            font.pixelSize: 13
                            text: reader.sioul.textCounted("images-load", reader.remoteImages.length)
                            onClicked: reader.loadImages(false)
                        }
                        Button {
                            objectName: "readerImagesAlways"
                            // Offered for a proven sender alone (`images_sender`): an address anyone may write asks each time.
                            visible: reader.reading !== null && reader.reading.images_sender === true
                            flat: true
                            font.pixelSize: 13
                            text: reader.sioul.text("images-always-sender")
                            onClicked: reader.loadImages(true)
                        }
                    }
                }

                // HTML mail, made safe: formatted, its history folded.
                TextEdit {
                    id: htmlBody

                    objectName: "readerHtml"
                    visible: reader.reading !== null && reader.reading.html !== null
                    Layout.fillWidth: true
                    Layout.topMargin: 4
                    // rich on purpose: the message's HTML made safe in Rust (reading::safe_html_with): no style or script, links to the web or to an address only, pictures only as data: addresses Rust wrote (nothing is asked of the network here).
                    // Its pictures fitted to the reading's width, never to its own: its own width is what
                    // its pictures make it (« Binding loop detected » in a log of 24 December 2026).
                    text: reader.reading && reader.reading.html ? reader.theme.spaced(reader.withLinks(reader.fitted(reader.reading.html.main, readingColumn.width))) : ""
                    textFormat: TextEdit.RichText
                    readOnly: true
                    // « Noir et blanc » (15cb, the Sites page's ⚙): the message's pictures and colours in grey,
                    // through the part of it on screen alone (review 28 R28-12): one layer as tall as a long
                    // newsletter is past a phone's largest texture, blurred or not drawn at all. The text itself
                    // stays where it is, hidden from drawing alone: links, selection and the screen reader keep it.
                    readonly property real seenTop: {
                        readingScroll.contentItem.contentY
                        htmlBody.y
                        htmlBody.height
                        const flick = readingScroll.contentItem
                        const top = flick.contentItem ? htmlBody.mapToItem(flick.contentItem, 0, 0).y : 0
                        return Math.max(0, Math.min(htmlBody.height, flick.contentY - top))
                    }
                    readonly property real seenHeight: Math.max(0, Math.min(readingScroll.height, htmlBody.height - htmlBody.seenTop))

                    ShaderEffectSource {
                        id: greySource

                        objectName: "readerHtmlSeen"
                        sourceItem: reader.blackAndWhite ? htmlBody : null
                        hideSource: reader.blackAndWhite
                        live: true
                        visible: false
                        sourceRect: Qt.rect(0, htmlBody.seenTop, htmlBody.width, htmlBody.seenHeight)
                        width: htmlBody.width
                        height: htmlBody.seenHeight
                    }
                    MultiEffect {
                        objectName: "readerHtmlGrey"
                        // Drawn beside the text, not inside it: a hidden source hides its children too.
                        parent: htmlBody.parent
                        visible: reader.blackAndWhite
                        source: greySource
                        saturation: -1.0
                        x: htmlBody.x
                        y: htmlBody.y + htmlBody.seenTop
                        z: 1
                        width: htmlBody.width
                        height: htmlBody.seenHeight
                    }
                    // Reached by Tab and named for a screen reader, which read nothing of it before (accessibility pass 1).
                    activeFocusOnTab: true
                    Accessible.name: reader.sioul.text("mail-body-name")
                    Accessible.readOnly: true
                    selectByMouse: true
                    wrapMode: TextEdit.Wrap
                    color: reader.theme.text
                    font.family: reader.theme.readingFamily || reader.window.font.family
                    font.pixelSize: reader.theme.readingSize
                    onLinkActivated: link => reader.follow(link)
                    onLinkHovered: link => reader.hoveredLink = link
                }
                BareButton {
                    visible: reader.reading !== null && reader.reading.html !== null && !!reader.reading.html.quoted
                    flat: true
                    text: (reader.historyShown ? "▾  " : "▸  ") + (reader.historyShown ? reader.sioul.text("ui-quote-hide") : reader.sioul.text("ui-quote-history"))
                    onClicked: reader.historyShown = !reader.historyShown
                }
                RowLayout {
                    visible: reader.historyShown && reader.reading !== null && reader.reading.html !== null && !!reader.reading.html.quoted
                    Layout.fillWidth: true
                    spacing: 10

                    Rectangle {
                        Layout.fillHeight: true
                        Layout.preferredWidth: 3
                        radius: 1
                        color: reader.theme.accent
                    }
                    TextEdit {
                        id: historyBody

                        Layout.fillWidth: true
                        // rich on purpose: the message's HTML made safe in Rust (reading::safe_html_with): no style or script, links to the web or to an address only, pictures only as data: addresses Rust wrote.
                        text: reader.historyShown && reader.reading && reader.reading.html && reader.reading.html.quoted ? reader.theme.spaced(reader.withLinks(reader.fitted(reader.reading.html.quoted, historyBody.width))) : ""
                        textFormat: TextEdit.RichText
                        readOnly: true
                        // Reached by Tab and named for a screen reader, which read nothing of it before (accessibility pass 1).
                        activeFocusOnTab: true
                        Accessible.name: reader.sioul.text("mail-quote-name")
                        Accessible.readOnly: true
                        selectByMouse: true
                        wrapMode: TextEdit.Wrap
                        color: reader.theme.muted
                        font.family: reader.theme.readingFamily || reader.window.font.family
                        font.pixelSize: reader.theme.readingSize
                        onLinkActivated: link => reader.follow(link)
                        onLinkHovered: link => reader.hoveredLink = link
                    }
                }

                // Plain text: what this message says, then what it quotes or forwards.
                Repeater {
                    model: reader.reading && reader.reading.html === null ? reader.reading.parts : []

                    delegate: ColumnLayout {
                        id: part

                        required property var modelData
                        readonly property int lines: part.modelData.text ? part.modelData.text.split("\n").length : 0
                        property bool unfolded: part.lines <= 8

                        Layout.fillWidth: true
                        spacing: 4

                        TextEdit {
                            visible: part.modelData.kind === "text"
                            Layout.fillWidth: true
                            // rich on purpose: plain text escaped in Rust, its web links made (reading::linkify).
                            text: part.modelData.kind === "text" ? reader.theme.spaced(reader.withLinks(part.modelData.rich)) : ""
                            readOnly: true
                            // Reached by Tab and named for a screen reader, which read nothing of it before (accessibility pass 1).
                            activeFocusOnTab: true
                            Accessible.name: reader.sioul.text("mail-body-name")
                            Accessible.readOnly: true
                            selectByMouse: true
                            wrapMode: TextEdit.Wrap
                            textFormat: TextEdit.RichText
                            color: reader.theme.text
                            font.family: reader.theme.readingFamily || reader.window.font.family
                            font.pixelSize: reader.theme.readingSize
                            onLinkActivated: link => reader.follow(link)
                            onLinkHovered: link => reader.hoveredLink = link
                        }

                        RowLayout {
                            visible: part.modelData.kind === "attribution"
                            Layout.fillWidth: true
                            Layout.topMargin: 6
                            spacing: 8

                            Icon {
                                iconName: "mail-reply-sender"
                                size: 16
                            }
                            Label {
                                Layout.fillWidth: true
                                text: part.modelData.kind === "attribution" ? part.modelData.text : ""
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                color: reader.theme.muted
                                font.pixelSize: 13
                            }
                        }

                        // A quoted message: set off by a bar, folded when long.
                        RowLayout {
                            visible: part.modelData.kind === "quote"
                            Layout.fillWidth: true
                            Layout.leftMargin: Math.max(0, (part.modelData.depth || 1) - 1) * 12
                            spacing: 10

                            Rectangle {
                                Layout.fillHeight: true
                                Layout.preferredWidth: 3
                                radius: 1
                                color: (part.modelData.depth || 1) % 2 === 1 ? reader.theme.accent : reader.theme.warm
                            }
                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 2

                                TextEdit {
                                    Layout.fillWidth: true
                                    // rich on purpose: plain text escaped in Rust, its web links made (reading::linkify).
                                    text: part.modelData.kind !== "quote" ? "" : reader.theme.spaced(reader.withLinks(part.unfolded ? part.modelData.rich : part.modelData.rich.split("<br>").slice(0, 4).join("<br>") + " …"))
                                    readOnly: true
                                    // Reached by Tab and named for a screen reader, which read nothing of it before (accessibility pass 1).
                                    activeFocusOnTab: true
                                    Accessible.name: reader.sioul.text("mail-quote-name")
                                    Accessible.readOnly: true
                                    selectByMouse: true
                                    wrapMode: TextEdit.Wrap
                                    textFormat: TextEdit.RichText
                                    color: reader.theme.muted
                                    font.family: reader.theme.readingFamily || reader.window.font.family
                                    font.pixelSize: reader.theme.readingSize
                                    onLinkActivated: link => reader.follow(link)
                                    onLinkHovered: link => reader.hoveredLink = link
                                }
                                BareButton {
                                    visible: part.lines > 8
                                    flat: true
                                    text: reader.theme.plain(part.unfolded ? reader.sioul.text("ui-quote-hide") : reader.sioul.textWith("ui-quote-show", "n", String(part.lines)))
                                    onClicked: part.unfolded = !part.unfolded
                                }
                            }
                        }

                        // The headers of a forwarded or answered message.
                        Rectangle {
                            visible: part.modelData.kind === "headers"
                            Layout.fillWidth: true
                            Layout.topMargin: 8
                            implicitHeight: fieldsGrid.implicitHeight + 2 * reader.pad
                            color: reader.theme.background
                            radius: reader.theme.radius
                            border.color: reader.theme.line

                            RowLayout {
                                anchors.fill: parent
                                anchors.margins: reader.pad
                                spacing: 10

                                Icon {
                                    Layout.alignment: Qt.AlignTop
                                    iconName: "mail-forward"
                                    size: 16
                                }
                                GridLayout {
                                    id: fieldsGrid

                                    Layout.fillWidth: true
                                    columns: 2
                                    columnSpacing: 10
                                    rowSpacing: 1

                                    // Name, value, name, value: one row per header.
                                    Repeater {
                                        model: part.modelData.kind === "headers" ? part.modelData.fields : []

                                        delegate: Label {
                                            id: field

                                            required property var modelData
                                            required property int index

                                            Layout.fillWidth: field.index % 2 === 1
                                            text: field.modelData
                                            textFormat: Text.PlainText
                                            wrapMode: Text.Wrap
                                            color: field.index % 2 === 0 ? reader.theme.muted : reader.theme.text
                                            font.pixelSize: 13
                                        }
                                    }
                                }
                            }
                        }

                        Label {
                            visible: part.modelData.kind === "signature"
                            Layout.fillWidth: true
                            text: part.modelData.kind === "signature" ? part.modelData.text : ""
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: reader.theme.muted
                            font.pixelSize: 13
                        }
                    }
                }

                Label {
                    visible: reader.reading !== null && reader.reading.html === null && reader.reading.parts.length === 0
                    text: reader.sioul.text("ui-no-text")
                    color: reader.theme.muted
                }

                // What this message is tied to: the task it became, a note, an event.
                RelatedList {
                    Layout.fillWidth: true
                    Layout.topMargin: reader.theme.rowGap
                    sioul: reader.sioul
                    theme: reader.theme
                    title: reader.sioul.text("related-title")
                    uri: reader.reading && reader.reading.uri ? reader.reading.uri : ""
                    onOpenThing: item => reader.window.openThing(item)
                }
            }
        }

        // The link under the pointer, in full, before anyone clicks it; nothing
        // otherwise (a phone has no pointer: the message keeps the room).
        // Its host first, cut from the left if it must be: the end of a host
        // says whose it is, and a long address cut in its middle could hide it.
        RowLayout {
            id: linkLine

            objectName: "readerLinkLine"
            visible: reader.hoveredLink !== ""
            Layout.fillWidth: true
            Layout.leftMargin: reader.pad
            Layout.rightMargin: reader.pad
            spacing: 6

            Label {
                visible: text !== ""
                Layout.maximumWidth: Math.round(linkLine.width * 0.45)
                text: reader.linkHost(reader.hoveredLink)
                textFormat: Text.PlainText
                elide: Text.ElideLeft
                font.pixelSize: 12
                font.weight: Font.DemiBold
                color: reader.theme.text
            }
            // A forged message's link: where it really goes, said before it opens.
            Label {
                objectName: "readerLinkForged"
                visible: reader.reading !== null && !!reader.reading.forged
                text: reader.reading && reader.reading.forged ? reader.sioul.textWith("forged-link", "host", reader.linkHost(reader.hoveredLink)) : ""
                textFormat: Text.PlainText
                font.pixelSize: 12
                color: reader.theme.warm
            }
            // The whole address on one line, cut in its middle.
            Label {
                objectName: "readerLink"
                Layout.fillWidth: true
                Layout.preferredWidth: 0
                text: reader.hoveredLink ? reader.sioul.textWith("ui-link", "url", reader.hoveredLink) : ""
                textFormat: Text.PlainText
                wrapMode: Text.NoWrap
                elide: Text.ElideMiddle
                color: reader.theme.text
                font.pixelSize: 12
            }
        }

        // Letting in someone new; nothing else waits there, the row is gone and the
        // message reaches the card's bottom. Spam and Not spam are the card's one control
        // (StandingControl.qml).
        Flow {
            id: readerFoot

            objectName: "readerFoot"
            visible: reader.item !== null && !!reader.item.screener && reader.item.address !== ""
            Layout.fillWidth: true
            Layout.preferredWidth: 0
            Layout.leftMargin: reader.pad
            Layout.rightMargin: reader.pad
            spacing: reader.theme.gap

            Button {
                objectName: "act:let-in"
                visible: reader.item !== null && !!reader.item.screener && reader.item.address !== ""
                text: reader.sioul.text("ui-let-in")
                onClicked: reader.sioul.letIn(reader.item.address)
            }
        }
        // The links toolbar, fixed at the card's bottom (the light cards, 15 December 2026):
        // Add, Link to…, Links, and Delete, which puts the message in the trash (for good,
        // from the trash), as Trash did, with Undo. A message not here has nothing to tie.
        ThingActions {
            visible: !reader.missing && !reader.waiting && reader.reading !== null
            Layout.fillWidth: true
            sioul: reader.sioul
            theme: reader.theme
            window: reader.window
            source: reader.source
            deletable: reader.key !== "" || !!reader.rowKeys
            // In the Trash it deletes for good, and says so (the review of the light cards, 10).
            deleteWord: reader.role === "trash" ? reader.sioul.text("ui-delete-for-good") : reader.sioul.text("ui-delete")
            onDeleteAsked: reader.act("trash")
        }
    }

    // Blocking: the address, or everyone at its domain; said before it is done.
    Later {
        id: blockDialog

        sourceComponent: Component {
            SafeDialog {
                id: blockDialogForm

                parent: Overlay.overlay
                anchors.centerIn: parent
                modal: true
                width: Math.min(520, Math.min(reader.window.width, blockDialogForm.roomWidth) - 2 * reader.theme.gap)
                title: reader.sioul.text("ui-block-title")

                ColumnLayout {
                    width: parent.width
                    spacing: 10

                    Label {
                        Layout.fillWidth: true
                        text: reader.sioul.text("ui-block-text")
                        wrapMode: Text.Wrap
                        color: reader.theme.text
                    }
                    Button {
                        Layout.fillWidth: true
                        text: reader.reading && reader.reading.block_address ? reader.theme.plain(reader.sioul.textWith("ui-block-address", "address", reader.reading.block_address)) : ""
                        onClicked: {
                            reader.sioul.blockFrom(reader.reading.block_address, reader.key)
                            blockDialogForm.close()
                            reader.closeRequested()
                        }
                    }
                    Button {
                        Layout.fillWidth: true
                        visible: reader.reading !== null && !!reader.reading.block_domain
                        text: reader.reading && reader.reading.block_domain ? reader.theme.plain(reader.sioul.textWith("ui-block-domain", "domain", reader.reading.block_domain)) : ""
                        onClicked: {
                            reader.sioul.blockFrom(reader.reading.block_domain, reader.key)
                            blockDialogForm.close()
                            reader.closeRequested()
                        }
                    }
                    Button {
                        Layout.alignment: Qt.AlignRight
                        text: reader.sioul.text("ui-cancel")
                        onClicked: blockDialogForm.close()
                    }
                }
            }
        }
    }

    // Moving: every account's folders, this one's included.
    Later {
        id: moveDialog

        sourceComponent: Component {
            MoveDialog {
                id: moveDialogForm

                sioul: reader.sioul
                theme: reader.theme
                onAboutToShow: {
                    const place = JSON.parse(reader.sioul.place(reader.key) || "{}")
                    moveDialogForm.fromAccount = place.account || ""
                    moveDialogForm.fromFolder = place.folder || ""
                }
                onChosen: (account, folder) => reader.sioul.moveMessages(JSON.stringify([reader.rowKeys || reader.key]), account, folder)
            }
        }
    }

    // The message as it came: headers, parts, encodings.
    Later {
        id: sourceDialog

        sourceComponent: Component {
            SafeDialog {
                id: sourceDialogForm

                parent: Overlay.overlay
                anchors.centerIn: parent
                modal: true
                width: Math.min(reader.window.width * 0.8, sourceDialogForm.roomWidth - 2 * sourceDialogForm.safeGap)
                height: Math.min(reader.window.height * 0.8, sourceDialogForm.roomHeight - 2 * sourceDialogForm.safeGap)
                title: reader.sioul.text("ui-show-source")

                // Sioul's own button, in your language: Qt's standard ones are not translated.
                footer: DialogButtonBox {
                    Button {
                        text: reader.sioul.text("ui-close")
                        DialogButtonBox.buttonRole: DialogButtonBox.RejectRole
                    }
                }

                ScrollView {
                    anchors.fill: parent

                    TextArea {
                        text: sourceDialogForm.visible ? reader.sioul.source(reader.key) : ""
                        readOnly: true
                        selectByMouse: true
                        wrapMode: TextArea.WrapAnywhere
                        font.family: reader.theme.mono
                        font.pixelSize: 12
                        color: reader.theme.text
                    }
                }
            }
        }
    }
}
