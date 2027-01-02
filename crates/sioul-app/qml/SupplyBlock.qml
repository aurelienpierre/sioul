// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A supply's own block on its side card (ThingCard.qml, the table's `supply-lots`,
// `supply-planned`, `supply-history`; card-unity step 14): what a code read from the Stocks page
// says and what it can fill; In stock (the number, « Reçu… », « Recompter… », and « Arrivé » for
// a task to resupply done elsewhere, each asked in place); its lots, first expired first, each
// with its day in, its expiry, its batch, its order, the order's mail and its own count, the used
// up folded; the open tasks that will use it and its task to resupply, as links; its history,
// newest first, each line saying why, the whole of it one press away; « Chercher » and «
// Comparer » once it has an EAN; « Archiver »; a field for every supply. Its fields are the
// card's own.
//
// A medicine's supply (the health list, `health`): its stock in boxes and units, how many doses
// it holds and until when, in Rust's words; « Par boîte », « Par prise », « Médicament suivi »;
// « Reçu… » counts full boxes, its fold « Boîte entamée » asks what is left in the box or what
// is missing from it; « Recompter… » takes full boxes and loose units; a box's serial in its
// details; a box read again is said, never added twice; « Lire une autre boîte » after an add.
// Never « Chercher » nor « Comparer » there. Without `health` the block is as it was.
//
// Read off the window's thread (`ask("supply-card")`, `supplies::card`); its acts made by the
// forms' thread (`supplyAct`, `supplies::act`), each answered by `thingWritten` with its token.
// No colour of alarm: "low" and "none left" are quiet words. The supply's name, its lots' words
// and the tasks' titles are the person's own, drawn plain.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: block

    required property var sioul
    required property var theme
    property var window: null
    property string supplyId: ""
    // A code read from the Stocks page, given by the card's host at each opening ({read,
    // lookUp, made}: `made` when the card made the supply from it), null between two: taken
    // once for each time it is given.
    property var asked: null
    property var taken: null
    // What a code read says (`supplies::code_read`), until used or left; null none.
    property var reading: null
    // Made from that code: its EAN, its count or its link were the new card's already.
    property bool readingMade: false
    // The lookup the code asked for, once the card says its EAN.
    property bool lookUpWanted: false
    property string problem: ""
    property bool historyAll: false
    readonly property int historyShort: 10
    // The movement asked in place: "received", "count", "arrived" (a task to resupply done
    // elsewhere), or "".
    property string asking: ""
    // The lots opened for their details, by id; the used up shown.
    property var itemsOpen: ({})
    property bool usedUpShown: false
    // « Chercher »: asked and not answered yet; then its line.
    property bool lookingUp: false
    property string lookedUp: ""
    // A field for every supply, asked in place.
    property bool addingField: false
    readonly property bool narrow: block.width < 420

    // Its card (`supplies::card`), read off the window's thread; null before it comes and for
    // one gone. Another supply's answer is never this one's.
    readonly property Asked cardAsk: Asked {
        sioul: block.sioul
        kind: "supply-card"
        args: block.supplyId !== "" ? JSON.stringify({ id: block.supplyId }) : ""
    }
    readonly property var shown: {
        if (block.supplyId === "" || block.cardAsk.text === "" || block.cardAsk.textKey !== block.cardAsk.kind + " " + block.cardAsk.args)
            return null
        const read = JSON.parse(block.cardAsk.text)
        return read && read.id === block.supplyId ? read : null
    }
    readonly property string ean: block.shown ? block.shown.ean || "" : ""
    // A medicine's code never leaves: no « Chercher », no « Comparer » (supplies.rs, `medicine`).
    readonly property bool medicine: block.shown ? block.shown.medicine === true : false
    // A supply of the health list (`healthsupplies::Shelves`): a medicine's stock, counted in boxes.
    readonly property bool health: block.shown ? block.shown.health === true : false
    // Its stock in words, its doses left ({words, doses, expired, note}); null for any other supply.
    readonly property var dosesLeft: block.health && block.shown.left ? block.shown.left : null
    // Units in a full box, as typed; "" not said: then nothing is counted in boxes.
    readonly property string perPack: block.health ? String(block.shown.per_pack || "") : ""
    readonly property bool boxed: block.perPack !== ""
    // Health's medicines this supply may follow ([{id, name}]); null when the card does not say.
    readonly property var medicines: block.health && Array.isArray(block.shown.medicines) ? block.shown.medicines : null
    readonly property string followed: block.health && block.shown.followed ? block.shown.followed.id || "" : ""
    // « Boîte entamée », open in « Reçu… »: what is left in the box, or what is missing from it.
    property bool started: false
    property bool startedMissing: false
    // The serial of the box a code filled « Reçu… » with; "" none.
    property string serialRead: ""
    // A box was just added: « Lire une autre boîte » is offered.
    property bool boxAdded: false

    // A field of the side card to change (a code's link or note kept): the card writes it,
    // said with « Annuler ».
    signal fieldAsked(string field, var value)
    // A lookup found nothing: the card's name is to be typed, its field ready for it.
    signal nameWanted
    // A field for every supply added or taken off: the card reads its own fields again.
    signal changed

    function reload() {
        if (block.supplyId !== "" && block.sioul)
            block.cardAsk.again()
    }

    onSupplyIdChanged: {
        block.problem = ""
        block.asking = ""
        block.historyAll = false
        block.itemsOpen = {}
        block.usedUpShown = false
        block.lookingUp = false
        block.lookedUp = ""
        block.addingField = false
        block.started = false
        block.boxAdded = false
        Qt.callLater(block.reload)
    }
    Component.onCompleted: {
        Qt.callLater(block.reload)
        block.takeAsked()
    }
    onAskedChanged: {
        if (block.asked === null)
            block.taken = null
        else
            block.takeAsked()
    }
    onShownChanged: block.lookUpIfWanted()

    // ---------------------------------------------------------------- the acts

    // The acts asked and not answered yet, by token: {act, id, then}.
    property var pending: ({})
    property int acts: 0
    function busy(names) {
        return Object.keys(block.pending).some(token => names.indexOf(block.pending[token].act) >= 0 && block.pending[token].id === block.supplyId)
    }
    function act(name, args, then) {
        if (block.supplyId === "" && name !== "field" && name !== "compare")
            return
        block.acts += 1
        const token = "supply-" + name + " " + block.supplyId + " " + Date.now() + " " + block.acts
        const next = Object.assign({}, block.pending)
        next[token] = { act: name, id: block.supplyId, then: then || null }
        block.pending = next
        block.sioul.supplyAct(token, name, JSON.stringify(Object.assign({ id: block.supplyId }, args)))
    }
    function heard(token, text) {
        if (token === "" || !Object.prototype.hasOwnProperty.call(block.pending, token))
            return
        const asked = block.pending[token]
        const next = Object.assign({}, block.pending)
        delete next[token]
        block.pending = next
        const answer = JSON.parse(text || "{}")
        const problem = answer.problem || ""
        // The card shows another supply now: its problem in the status line, nothing else.
        if (asked.id !== block.supplyId) {
            if (problem !== "")
                block.sioul.status = problem
            return
        }
        block.problem = problem
        if (asked.then)
            asked.then(answer)
        if (problem === "")
            block.cardAsk.againSaid()
    }
    // Put away while an act is asked (its card closed: a phone unloads it): each answer left to
    // the window's card host, which says its problem in the status line.
    Component.onDestruction: {
        const left = Object.keys(block.pending)
        const host = block.window ? block.window.cardHost : null
        if (left.length > 0 && host && typeof host.actsLeft === "function")
            host.actsLeft(left)
    }

    // « Reçu… », « Recompter… » or « Arrivé », asked in place: its field first.
    function ask(what) {
        block.asking = what
        block.problem = ""
        block.started = false
        block.startedMissing = false
        block.serialRead = ""
        looseField.text = ""
        movedField.text = ""
        itemExpiry.date = ""
        itemBatch.text = ""
        movedField.forceActiveFocus()
    }

    // The number asked said: a lot come in, a count, a task's arrival. A second press while one
    // is asked makes nothing (two presses, one lot).
    function moved() {
        if (block.asking === "" || block.shown === null || block.busy(["received", "count", "arrived"]))
            return
        const done = answer => {
            if ((answer.problem || "") === "")
                block.asking = ""
        }
        if (block.asking === "arrived") {
            if (!block.shown.resupplied)
                return
            block.act("arrived", { task: block.shown.resupplied.uid, quantity: movedField.text }, done)
        } else if (block.asking === "received") {
            // A lot of its own: how many, and its expiry and batch when said.
            const known = {}
            if (itemExpiry.date !== "")
                known.expiry = itemExpiry.date
            if (itemBatch.text.trim() !== "")
                known.batch = itemBatch.text
            if (block.health && block.serialRead !== "")
                known.serial = block.serialRead
            // A medicine's: full boxes, or one box started (what is left in it, or what is missing).
            const asked = { quantity: movedField.text, known: known }
            if (block.health && block.started) {
                asked.quantity = ""
                asked[block.startedMissing && block.boxed ? "missing" : "left"] = movedField.text
            } else if (block.boxed) {
                asked.quantity = ""
                asked.boxes = movedField.text
            }
            block.act("received", asked, answer => {
                if ((answer.problem || "") === "") {
                    block.reading = null
                    block.boxAdded = block.health
                }
                done(answer)
            })
        } else if (block.boxed) {
            block.act("count", { quantity: "", boxes: movedField.text, loose: looseField.text }, done)
        } else {
            block.act("count", { quantity: movedField.text }, done)
        }
    }

    // « Par boîte », « Par prise », « Médicament suivi »: one field of the supply, written as typed.
    function setOwn(field, value) {
        const change = {}
        change[field] = value
        block.act("save", { change: change })
    }

    // « Lire une autre boîte »: the scan; what it read is this supply's next box, or another
    // medicine's, whose card opens with it.
    function readAnother() {
        block.anotherScan().begin()
    }
    // The scan's card, made at its first asking.
    function anotherScan() {
        return boxScan.now()
    }
    function anotherRead(codes) {
        block.act("code-read", { codes: codes }, answer => {
            const read = answer.read || null
            if ((answer.problem || "") !== "")
                return
            if (read === null || read.nothing) {
                block.problem = block.sioul.text("supplies-code-none")
                return
            }
            if (read.product && read.product.id !== block.supplyId) {
                if (block.window)
                    block.window.openCard({ kind: "supply", itemId: read.product.id, title: read.product.title, code: { read: read, lookUp: false } })
                return
            }
            block.boxAdded = false
            block.take(read, false)
        })
    }

    // What is known of a lot changed, one field at a time.
    function itemChange(id, field, value) {
        const change = {}
        change[field] = value
        block.act("lot", { lot: id, change: change })
    }

    // A lot counted again, alone: the supply's total follows.
    function countItem(id, quantity) {
        block.act("lot-count", { lot: id, quantity: quantity })
    }

    function toggleItem(id) {
        const open = Object.assign({}, block.itemsOpen)
        open[id] = !open[id]
        block.itemsOpen = open
    }

    // A lot's order mail chosen among your mail (« Lier à… » in its choosing mode).
    function chooseMail(id) {
        const picker = mailPicker.now()
        picker.chosenFor = id
        picker.show({ uri: "", title: block.shown ? block.shown.name : "" }, "mail")
    }

    function archive() {
        if (block.shown !== null)
            block.act("save", { change: { archived: !block.shown.archived } })
    }

    // A field for every supply: a name and a type of the clients' records.
    function addField() {
        const name = newFieldName.text.trim()
        if (name === "" || block.busy(["field"]))
            return
        block.act("field", { action: "add", field: "", name: name, type: newFieldType.types[newFieldType.currentIndex] }, answer => {
            if ((answer.problem || "") !== "")
                return
            newFieldName.text = ""
            block.addingField = false
            block.changed()
        })
    }
    function removeField(id) {
        block.act("field", { action: "remove", field: id }, answer => {
            if ((answer.problem || "") === "")
                block.changed()
        })
    }

    // ---------------------------------------------------------------- a code, « Chercher », « Comparer »

    // The code given by the host, taken once: what it says shown, the lookup it asked for made
    // once the card says its EAN.
    function takeAsked() {
        const asked = block.asked
        if (!asked || !asked.read || asked === block.taken)
            return
        block.taken = asked
        block.take(asked.read, asked.made === true)
        block.lookUpWanted = asked.lookUp === true && asked.read.can_look_up === true
        block.lookUpIfWanted()
    }
    // What a code says, shown; a box already here (its serial read before) opens on its row.
    function take(read, made) {
        block.reading = read
        block.readingMade = made
        block.lookedUp = ""
        if (read.box_known && read.box_known.item) {
            const open = Object.assign({}, block.itemsOpen)
            open[read.box_known.item] = true
            block.itemsOpen = open
        }
    }
    function lookUpIfWanted() {
        if (!block.lookUpWanted || block.shown === null || block.reading === null)
            return
        block.lookUpWanted = false
        // The lookup sends the card's EAN: only when it is the code's.
        if (block.sameGtin(block.ean, block.reading.reading.gtin))
            block.lookUp()
    }

    // Whether two GTINs as typed or read name the same product (an EAN-13 and its GTIN-14 with a 0 before it).
    function sameGtin(a, b) {
        const da = String(a || "").replace(/[^0-9]/g, "")
        const db = String(b || "").replace(/[^0-9]/g, "")
        return da !== "" && db !== "" && da.padStart(14, "0") === db.padStart(14, "0")
    }

    // A lot may be added from what the code read says: its product is this one (or none yet), and
    // the code did not make this supply (its count, expiry and batch were its first lot then:
    // review 85 R85-1).
    readonly property bool codeLot: block.reading !== null && block.reading.reading.gtin !== "" && (block.reading.product === null || block.reading.product.id === block.supplyId) && !block.readingMade && !block.boxKnown
    // The box read is at home already (the same serial): said, and nothing offered to add.
    readonly property bool boxKnown: block.reading !== null && !!block.reading.box_known
    readonly property bool codeLink: block.reading !== null && block.reading.reading.link !== "" && block.shown !== null && block.shown.link !== block.reading.reading.link
    readonly property bool codeNote: block.reading !== null && block.reading.reading.text !== "" && block.shown !== null && block.shown.note !== block.reading.reading.text

    // « Ajouter un lot » from what the code said: the lot's fields filled.
    function itemFromCode() {
        const r = block.reading.reading
        block.ask("received")
        // A medicine's box: one box, with its serial.
        movedField.text = block.boxed ? "1" : block.reading.count
        block.serialRead = block.health ? r.serial || "" : ""
        itemExpiry.date = r.expiry
        itemBatch.text = r.batch
    }

    // « Chercher », on a press: asked of Open Food Facts and its sisters (on a thread of its own).
    function lookUp() {
        if (block.ean === "" || block.lookingUp || block.medicine || block.health)
            return
        block.lookingUp = true
        block.lookedUp = ""
        block.sioul.supplyLookUp(block.ean)
    }

    // What the lookup found fills what is empty; nothing written by the person is replaced.
    function found(ean, text) {
        if (!block.lookingUp || ean !== block.ean)
            return
        block.lookingUp = false
        const f = JSON.parse(text)
        if (f.error || f.none) {
            block.lookedUp = f.error || f.line
            // Nothing found for a product with no name yet: its name is to be typed, the field ready
            // for it; one that has its name keeps its title as it is.
            if (f.none && String(block.shown ? block.shown.name || "" : "").trim() === "")
                block.nameWanted()
            return
        }
        block.lookedUp = block.sioul.textWith("supplies-look-up-found", "source", f.source)
        if (block.shown === null)
            return
        const change = {}
        if (String(block.shown.name || "").trim() === "" && f.name)
            change.name = f.name
        if (String(block.shown.packaging || "").trim() === "" && f.packaging)
            change.packaging = f.packaging
        if ((block.shown.picture || "") === "" && f.picture)
            change.picture = f.picture
        if (Object.keys(change).length > 0)
            block.act("save", { change: change })
    }

    // « Comparer »: the browser on a web search for the EAN (Settings ▸ Supplies says which).
    function compare() {
        if (block.ean !== "" && !block.medicine && !block.health)
            block.act("compare", { ean: block.ean }, answer => {
                if ((answer.address || "") !== "")
                    Qt.openUrlExternally(answer.address)
            })
    }

    spacing: 4

    Label {
        objectName: "supplyProblem"
        visible: block.problem !== ""
        Layout.fillWidth: true
        text: block.problem
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: block.theme.warm
    }

    // ---------------------------------------------------------------- what a code says

    ColumnLayout {
        objectName: "supplyFromCode"
        visible: block.reading !== null && (block.codeLot || block.codeLink || block.codeNote || block.boxKnown)
        Layout.fillWidth: true
        spacing: 4

        DetailHead {
            theme: block.theme
            text: block.sioul.text("supplies-card-code")
        }
        CopyText {
            sioul: block.sioul
            theme: block.theme
            activeFocusOnTab: false
            copyButton: false
            Layout.fillWidth: true
            text: block.reading ? block.reading.line : ""
            wrapMode: TextEdit.Wrap
            color: block.theme.text
        }
        // « Boîte déjà enregistrée le 30 décembre »: its row is open below.
        CopyText {
            objectName: "supplyBoxKnown"
            sioul: block.sioul
            theme: block.theme
            activeFocusOnTab: false
            copyButton: false
            visible: block.boxKnown
            Layout.fillWidth: true
            text: block.boxKnown ? block.reading.box_known.words || "" : ""
            wrapMode: TextEdit.Wrap
            color: block.theme.text
        }
        Flow {
            Layout.fillWidth: true
            spacing: 6

            WrapButton {
                objectName: "supplyCodeItem"
                visible: block.codeLot
                width: Math.min(implicitWidth, parent.width)
                // A medicine's box: « Ajouter cette boîte »; with no serial and the lot and expiry
                // of a box at home, « Ajouter une autre boîte de ce lot ». Else a lot, the place
                // for an expiry: said so when the code holds one or a batch.
                text: block.health ? block.sioul.text(block.reading && block.reading.same_lot === true ? "supplies-box-add-same-lot" : "supplies-box-add") : block.reading && (block.reading.reading.expiry !== "" || block.reading.reading.batch !== "") ? block.sioul.text("supplies-code-add-item-with") : block.sioul.text("supplies-code-add-item")
                highlighted: true
                onClicked: block.itemFromCode()
            }
            WrapButton {
                objectName: "supplyCodeLink"
                width: Math.min(implicitWidth, parent.width)
                visible: block.codeLink
                text: block.sioul.text("supplies-code-keep-link")
                onClicked: {
                    block.fieldAsked("link", block.reading.reading.link)
                    block.reading = null
                }
            }
            WrapButton {
                objectName: "supplyCodeNote"
                width: Math.min(implicitWidth, parent.width)
                visible: block.codeNote
                text: block.sioul.text("supplies-code-keep-note")
                onClicked: {
                    block.fieldAsked("note", block.reading.reading.text)
                    block.reading = null
                }
            }
            WrapButton {
                objectName: "supplyCodeLeave"
                width: Math.min(implicitWidth, parent.width)
                flat: true
                text: block.sioul.text("supplies-code-leave")
                onClicked: block.reading = null
            }
        }
    }

    // ---------------------------------------------------------------- in stock

    DetailHead {
        visible: block.shown !== null
        theme: block.theme
        text: block.sioul.text("supplies-card-stock")
    }
    Label {
        objectName: "supplyStock"
        visible: block.shown !== null
        Layout.fillWidth: true
        // A medicine's: « 2 boîtes et 12 comprimés ».
        text: block.dosesLeft && (block.dosesLeft.words || "") !== "" ? block.dosesLeft.words : block.shown ? block.shown.stock_text : ""
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.pixelSize: 22
        color: block.theme.text
    }
    // « 42 prises · jusqu’au 14 février », « à recompter », « 1 boîte périmée », « baisse à chaque
    // prise notée »: Rust's words, each a quiet line; no colour, no count of days.
    Repeater {
        model: block.dosesLeft ? [block.dosesLeft.doses || "", block.dosesLeft.expired || "", block.dosesLeft.note || ""].filter(words => words !== "") : []

        delegate: CopyText {
            required property string modelData

            objectName: "supplyDosesLeft"
            sioul: block.sioul
            theme: block.theme
            activeFocusOnTab: false
            copyButton: false
            Layout.fillWidth: true
            text: modelData
            wrapMode: TextEdit.Wrap
            color: block.theme.muted
        }
    }
    CopyText {
        sioul: block.sioul
        theme: block.theme
        activeFocusOnTab: false
        copyButton: false
        visible: block.shown !== null && (block.shown.line || "") !== ""
        Layout.fillWidth: true
        text: block.shown ? block.shown.line : ""
        wrapMode: TextEdit.Wrap
        color: block.theme.muted
    }
    // A stock under zero, said as it is: counting again sets it right.
    Label {
        visible: block.shown !== null && block.shown.under_zero === true
        Layout.fillWidth: true
        text: block.sioul.text("supplies-under-zero")
        wrapMode: Text.Wrap
        color: block.theme.muted
    }
    // A task to resupply done elsewhere, its arrival not said: asked here, once.
    CopyText {
        sioul: block.sioul
        theme: block.theme
        activeFocusOnTab: false
        copyButton: false
        visible: block.shown !== null && block.shown.resupplied !== null && block.shown.resupplied !== undefined
        Layout.fillWidth: true
        text: block.shown && block.shown.resupplied ? block.sioul.textArgs("supplies-resupplied", JSON.stringify({ title: block.shown.resupplied.title, day: block.shown.resupplied.day })) : ""
        wrapMode: TextEdit.Wrap
        color: block.theme.text
    }
    Flow {
        visible: block.shown !== null
        Layout.fillWidth: true
        spacing: 6

        WrapButton {
            objectName: "supplyReceived"
            width: Math.min(implicitWidth, parent.width)
            text: block.sioul.text("supplies-received")
            onClicked: block.ask("received")
        }
        WrapButton {
            objectName: "supplyCountAgain"
            width: Math.min(implicitWidth, parent.width)
            text: block.sioul.text("supplies-count-again")
            onClicked: block.ask("count")
        }
        WrapButton {
            objectName: "supplyArrived"
            width: Math.min(implicitWidth, parent.width)
            visible: block.shown !== null && block.shown.resupplied !== null && block.shown.resupplied !== undefined
            text: block.sioul.text("supplies-arrived-title")
            onClicked: block.ask("arrived")
        }
        // After a box added: the next one, read at once.
        WrapButton {
            objectName: "supplyReadAnother"
            width: Math.min(implicitWidth, parent.width)
            visible: block.health && block.boxAdded
            text: block.sioul.text("supplies-box-read-another")
            onClicked: block.readAnother()
        }
    }
    // A medicine's box received already started: one line, closed until pressed.
    WrapCheckBox {
        objectName: "supplyBoxStarted"
        Layout.fillWidth: true
        visible: block.asking === "received" && block.health
        text: block.sioul.text("supplies-box-started")
        checked: block.started
        onToggled: {
            block.started = checked
            block.startedMissing = false
            movedField.text = ""
        }
    }
    // The number asked in place.
    RowLayout {
        visible: block.asking !== ""
        Layout.fillWidth: true
        spacing: 6

        Label {
            objectName: "supplyMovedAsk"
            visible: !startedWhich.visible
            Layout.fillWidth: true
            // A medicine's whose full box is not said: its units, never its boxes.
            text: block.asking === "count" ? block.sioul.text(block.boxed ? "supplies-count-boxes-ask" : block.health ? "supplies-count-units-ask" : "supplies-count-ask") : block.asking === "received" && block.started ? block.sioul.text("supplies-box-left") : block.sioul.text(block.asking !== "received" ? "supplies-received-ask" : block.boxed ? "supplies-received-boxes-ask" : block.health ? "supplies-received-units-ask" : "supplies-received-ask")
            wrapMode: Text.Wrap
            color: block.theme.muted
        }
        // Whichever number is at hand: what is left in the box, or what is missing from a full
        // one (only when a full box's count is said).
        PlainComboBox {
            id: startedWhich

            objectName: "supplyBoxWhich"
            visible: block.asking === "received" && block.started && block.boxed
            Layout.fillWidth: true
            model: [block.sioul.text("supplies-box-left"), block.sioul.text("supplies-box-missing")]
            currentIndex: block.startedMissing ? 1 : 0
            onActivated: index => block.startedMissing = index === 1
        }
        TextField {
            id: movedField

            objectName: "supplyMovedField"
            Layout.preferredWidth: 90
            inputMethodHints: Qt.ImhFormattedNumbersOnly
            horizontalAlignment: Text.AlignRight
            onAccepted: block.moved()
        }
        Button {
            objectName: "supplyMovedOk"
            text: block.sioul.text("ui-ok")
            highlighted: true
            onClicked: block.moved()
        }
    }
    // A medicine's counted again: the full boxes above, and what the started ones hold.
    RowLayout {
        visible: block.asking === "count" && block.boxed
        Layout.fillWidth: true
        spacing: 6

        Label {
            Layout.fillWidth: true
            text: block.sioul.text("supplies-count-loose-ask")
            wrapMode: Text.Wrap
            color: block.theme.muted
        }
        TextField {
            id: looseField

            objectName: "supplyLooseField"
            Layout.preferredWidth: 90
            inputMethodHints: Qt.ImhFormattedNumbersOnly
            horizontalAlignment: Text.AlignRight
            onAccepted: block.moved()
        }
    }
    // A new lot's expiry and batch, when known (a code fills them).
    GridLayout {
        visible: block.asking === "received"
        Layout.fillWidth: true
        columns: block.narrow ? 1 : 2
        columnSpacing: 10
        rowSpacing: 6

        Label {
            text: block.sioul.text("supplies-item-expiry")
            color: block.theme.muted
        }
        DateField {
            id: itemExpiry

            objectName: "supplyItemExpiry"
            Layout.fillWidth: true
            theme: block.theme
            sioul: block.sioul
            pickLabel: block.sioul.text("supplies-item-expiry")
        }
        Label {
            text: block.sioul.text("supplies-item-batch-label")
            color: block.theme.muted
        }
        TextField {
            id: itemBatch

            objectName: "supplyItemBatch"
            Layout.fillWidth: true
            placeholderText: block.sioul.text("supplies-field-optional")
        }
    }

    // ---------------------------------------------------------------- a medicine's own

    // What a full box holds, what a take uses, and the medicine whose doses lower this stock.
    GridLayout {
        objectName: "supplyMedicine"
        visible: block.health
        Layout.fillWidth: true
        Layout.topMargin: block.theme.cardHeadGap
        columns: block.narrow ? 1 : 2
        columnSpacing: 10
        rowSpacing: 6

        Label {
            text: block.sioul.text("supplies-per-pack")
            color: block.theme.muted
        }
        FormField {
            objectName: "supplyPerPack"
            Layout.fillWidth: true
            inputMethodHints: Qt.ImhFormattedNumbersOnly
            given: [block.perPack]
            placeholderText: block.theme.plain(block.shown ? block.shown.unit || "" : "")
            Accessible.name: block.sioul.text("supplies-per-pack")
            onEditingFinished: {
                if (text.trim() !== block.perPack)
                    block.setOwn("per_pack", text.trim())
            }
        }
        Label {
            text: block.sioul.text("supplies-per-take")
            color: block.theme.muted
        }
        // Unsaid, read from the take's amount: what Sioul reckons with is its hint, put right here.
        FormField {
            objectName: "supplyPerTake"
            Layout.fillWidth: true
            inputMethodHints: Qt.ImhFormattedNumbersOnly
            given: [block.health ? String(block.shown.per_take || "") : ""]
            placeholderText: block.theme.plain(block.health ? block.shown.per_take_reckoned || "" : "")
            Accessible.name: block.sioul.text("supplies-per-take")
            onEditingFinished: {
                if (text.trim() !== String(block.shown.per_take || ""))
                    block.setOwn("per_take", text.trim())
            }
        }
        Label {
            visible: followedChoice.visible
            text: block.sioul.text("supplies-medicine-followed")
            color: block.theme.muted
        }
        PlainComboBox {
            id: followedChoice

            objectName: "supplyFollowed"
            visible: block.medicines !== null
            Layout.fillWidth: true
            model: [block.sioul.text("supplies-medicine-none")].concat((block.medicines || []).map(m => block.theme.plain(m.name)))
            currentIndex: Math.max(0, (block.medicines || []).findIndex(m => m.id === block.followed) + 1)
            Accessible.name: block.sioul.text("supplies-medicine-followed")
            onActivated: index => {
                const id = index > 0 ? block.medicines[index - 1].id : ""
                if (id !== block.followed)
                    block.setOwn("medicine", id)
            }
        }
    }

    // ---------------------------------------------------------------- its lots

    ColumnLayout {
        objectName: "supplyItems"
        visible: block.shown !== null && ((block.shown.items || []).length > 0 || (block.shown.used_up || []).length > 0)
        Layout.fillWidth: true
        spacing: 4

        DetailHead {
            theme: block.theme
            text: block.sioul.text("supplies-card-items")
        }
        KeptRows {
            id: lotRows

            keyOf: lot => lot.id
            list: block.shown ? (block.shown.items || []).concat(block.usedUpShown ? block.shown.used_up || [] : []) : []

            delegate: ColumnLayout {
                id: lot

                required property int rowKey
                readonly property var modelData: lotRows.entry(lot.rowKey)
                readonly property bool opened: block.itemsOpen[lot.modelData.id] === true

                Layout.fillWidth: true
                spacing: 4

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6

                    CopyText {
                        sioul: block.sioul
                        theme: block.theme
                        activeFocusOnTab: false
                        copyButton: false
                        Layout.fillWidth: true
                        text: lot.modelData.line
                        wrapMode: TextEdit.Wrap
                        color: lot.modelData.quantity > 0 ? block.theme.text : block.theme.muted
                    }
                    // Opened today, in one press; the day is changed or taken off in its details.
                    Button {
                        objectName: "supplyLotOpenToday:" + lot.modelData.id
                        visible: !(block.health) && lot.modelData.quantity > 0 && (lot.modelData.opened || "") === ""
                        flat: true
                        text: block.sioul.text("supplies-open-today")
                        onClicked: block.itemChange(lot.modelData.id, "opened", Qt.formatDate(new Date(), "yyyy-MM-dd"))
                    }
                    Button {
                        objectName: "supplyLotDetails:" + lot.modelData.id
                        flat: true
                        text: lot.opened ? block.sioul.text("supplies-item-less") : block.sioul.text("supplies-item-details")
                        onClicked: block.toggleItem(lot.modelData.id)
                    }
                }
                GridLayout {
                    visible: lot.opened
                    Layout.fillWidth: true
                    Layout.leftMargin: 12
                    columns: block.narrow ? 1 : 2
                    columnSpacing: 10
                    rowSpacing: 6

                    Label {
                        text: block.sioul.text("supplies-item-in-label")
                        color: block.theme.muted
                    }
                    DateField {
                        Layout.fillWidth: true
                        theme: block.theme
                        sioul: block.sioul
                        given: [lot.modelData.came_in]
                        pickLabel: block.sioul.text("supplies-item-in-label")
                        onEdited: {
                            if (settled())
                                block.itemChange(lot.modelData.id, "in", date)
                        }
                    }
                    Label {
                        text: block.sioul.text("supplies-item-expiry")
                        color: block.theme.muted
                    }
                    DateField {
                        objectName: "supplyLotExpiry:" + lot.modelData.id
                        Layout.fillWidth: true
                        theme: block.theme
                        sioul: block.sioul
                        given: [lot.modelData.expiry]
                        pickLabel: block.sioul.text("supplies-item-expiry")
                        onEdited: {
                            if (settled())
                                block.itemChange(lot.modelData.id, "expiry", date)
                        }
                    }
                    // Once opened, and how long it keeps then: a medicine's box has neither.
                    Label {
                        visible: !block.health
                        text: block.sioul.text("supplies-item-opened-label")
                        color: block.theme.muted
                    }
                    DateField {
                        objectName: "supplyLotOpened:" + lot.modelData.id
                        visible: !block.health
                        Layout.fillWidth: true
                        theme: block.theme
                        sioul: block.sioul
                        given: [lot.modelData.opened || ""]
                        pickLabel: block.sioul.text("supplies-item-opened-label")
                        onEdited: {
                            if (settled())
                                block.itemChange(lot.modelData.id, "opened", date)
                        }
                    }
                    Label {
                        visible: !block.health
                        text: block.sioul.text("supplies-item-keeps-label")
                        color: block.theme.muted
                    }
                    FormField {
                        objectName: "supplyLotKeeps:" + lot.modelData.id
                        visible: !block.health
                        Layout.fillWidth: true
                        given: [lot.modelData.keeps_months || ""]
                        // What its supply says for every lot.
                        placeholderText: block.theme.plain(block.shown ? block.shown.keeps_months || "" : "")
                        onEditingFinished: {
                            if (text !== (lot.modelData.keeps_months || ""))
                                block.itemChange(lot.modelData.id, "keeps_months", text)
                        }
                    }
                    Label {
                        objectName: "supplyLotLimit:" + lot.modelData.id
                        visible: (lot.modelData.limit || "") !== ""
                        Layout.fillWidth: true
                        Layout.columnSpan: block.narrow ? 1 : 2
                        text: visible ? block.sioul.textWith("supplies-item-limit", "day", lot.modelData.limit_text || "") : ""
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: block.theme.text
                    }
                    Label {
                        text: block.sioul.text("supplies-item-batch-label")
                        color: block.theme.muted
                    }
                    FormField {
                        objectName: "supplyLotBatch:" + lot.modelData.id
                        Layout.fillWidth: true
                        given: [lot.modelData.batch]
                        onEditingFinished: {
                            if (text !== lot.modelData.batch)
                                block.itemChange(lot.modelData.id, "batch", text)
                        }
                    }
                    Label {
                        text: block.sioul.text("supplies-item-order")
                        color: block.theme.muted
                    }
                    FormField {
                        objectName: "supplyLotOrder:" + lot.modelData.id
                        Layout.fillWidth: true
                        given: [lot.modelData.order]
                        placeholderText: block.sioul.text("supplies-item-order-hint")
                        onEditingFinished: {
                            if (text !== lot.modelData.order)
                                block.itemChange(lot.modelData.id, "order", text)
                        }
                    }
                    Label {
                        text: block.sioul.text("supplies-item-order-mail")
                        color: block.theme.muted
                    }
                    Flow {
                        Layout.fillWidth: true
                        spacing: 4

                        WrapButton {
                            width: Math.min(implicitWidth, parent.width)
                            visible: lot.modelData.order_mail !== ""
                            flat: true
                            text: block.theme.plain(lot.modelData.order_mail_title !== "" ? lot.modelData.order_mail_title : block.sioul.text("supplies-item-order-mail-one"))
                            onClicked: {
                                if (block.window)
                                    block.window.openThing({ kind: "mail", uri: lot.modelData.order_mail, title: lot.modelData.order_mail_title })
                            }
                        }
                        WrapButton {
                            objectName: "supplyLotMail:" + lot.modelData.id
                            width: Math.min(implicitWidth, parent.width)
                            flat: true
                            text: lot.modelData.order_mail === "" ? block.sioul.text("supplies-item-order-mail-choose") : block.sioul.text("supplies-item-order-mail-other")
                            onClicked: block.chooseMail(lot.modelData.id)
                        }
                        WrapButton {
                            width: Math.min(implicitWidth, parent.width)
                            visible: lot.modelData.order_mail !== ""
                            flat: true
                            text: block.sioul.text("supplies-item-order-mail-off")
                            onClicked: block.itemChange(lot.modelData.id, "order_mail", "")
                        }
                    }
                    // A medicine's box: its serial, as its code said it. Never typed, never sent.
                    Label {
                        visible: (lot.modelData.serial || "") !== ""
                        text: block.sioul.text("supplies-item-serial")
                        color: block.theme.muted
                    }
                    CopyText {
                        objectName: "supplyLotSerial:" + lot.modelData.id
                        visible: (lot.modelData.serial || "") !== ""
                        Layout.fillWidth: true
                        sioul: block.sioul
                        theme: block.theme
                        activeFocusOnTab: false
                        copyButton: false
                        text: lot.modelData.serial || ""
                        wrapMode: TextEdit.WrapAnywhere
                        color: block.theme.text
                    }
                    // Counted again, this lot alone: the supply's total follows.
                    Label {
                        text: block.sioul.text("supplies-item-count-label")
                        color: block.theme.muted
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6

                        TextField {
                            id: lotCount

                            objectName: "supplyLotCount:" + lot.modelData.id
                            Layout.preferredWidth: 90
                            inputMethodHints: Qt.ImhFormattedNumbersOnly
                            horizontalAlignment: Text.AlignRight
                            placeholderText: block.theme.plain(lot.modelData.quantity_text)
                            onAccepted: block.countItem(lot.modelData.id, lotCount.text)
                        }
                        Button {
                            text: block.sioul.text("supplies-item-count")
                            onClicked: block.countItem(lot.modelData.id, lotCount.text)
                        }
                    }
                }
            }
        }
        WrapButton {
            objectName: "supplyUsedUp"
            Layout.maximumWidth: block.width
            visible: block.shown !== null && (block.shown.used_up || []).length > 0
            flat: true
            text: block.usedUpShown ? block.sioul.text("supplies-items-used-up-hide") : block.sioul.textArgs("supplies-items-used-up", JSON.stringify({ n: block.shown ? (block.shown.used_up || []).length : 0 }))
            onClicked: block.usedUpShown = !block.usedUpShown
        }
    }

    // ---------------------------------------------------------------- planned

    // The open tasks that will use it, and its task to resupply: a flat list of links, only when
    // there is one (a card shows what a thing has).
    ColumnLayout {
        objectName: "supplyPlanned"
        visible: block.shown !== null && ((block.shown.planned_tasks || []).length > 0 || !!block.shown.resupply)
        Layout.fillWidth: true
        spacing: 2

        DetailHead {
            theme: block.theme
            text: block.sioul.text("supplies-card-planned")
        }
        Repeater {
            model: block.shown ? block.shown.planned_tasks || [] : []

            delegate: WrapButton {
                required property var modelData

                Layout.fillWidth: true
                flat: true
                text: block.theme.plain(modelData.title + " · " + modelData.quantity)
                onClicked: {
                    if (block.window)
                        block.window.openTask(modelData.uid)
                }
            }
        }
        WrapButton {
            visible: block.shown !== null && !!block.shown.resupply
            Layout.fillWidth: true
            flat: true
            text: block.shown && block.shown.resupply ? block.theme.plain(block.shown.resupply.title) : ""
            onClicked: {
                if (block.window)
                    block.window.openTask(block.shown.resupply.uid)
            }
        }
    }

    // ---------------------------------------------------------------- history

    // Its movements, newest first, each saying why; the whole of it one press away.
    ColumnLayout {
        objectName: "supplyHistory"
        visible: block.shown !== null && (block.shown.history || []).length > 0
        Layout.fillWidth: true
        spacing: 2

        DetailHead {
            theme: block.theme
            text: block.sioul.text("supplies-card-history")
        }
        Repeater {
            model: block.shown ? (block.historyAll ? block.shown.history || [] : (block.shown.history || []).slice(0, block.historyShort)) : []

            delegate: ColumnLayout {
                id: line

                required property var modelData

                Layout.fillWidth: true
                spacing: 0

                CopyText {
                    sioul: block.sioul
                    theme: block.theme
                    activeFocusOnTab: false
                    copyButton: false
                    Layout.fillWidth: true
                    text: line.modelData.when + " · " + line.modelData.line + " → " + line.modelData.after
                    wrapMode: TextEdit.Wrap
                    color: block.theme.text
                }
                Button {
                    visible: line.modelData.task !== "" && line.modelData.task_title !== ""
                    flat: true
                    font.pixelSize: 12
                    text: block.theme.plain(line.modelData.task_title)
                    onClicked: {
                        if (block.window)
                            block.window.openTask(line.modelData.task)
                    }
                }
                // A client's record used it: in words that name nobody, opened on their page.
                Button {
                    objectName: "supplyHistoryRecord"
                    visible: (line.modelData.record || "") !== ""
                    flat: true
                    font.pixelSize: 12
                    text: block.sioul.text("supplies-moved-record")
                    onClicked: {
                        if (block.window)
                            block.window.showClientRecord(line.modelData.client, line.modelData.record)
                    }
                }
            }
        }
        WrapButton {
            objectName: "supplyHistoryAll"
            Layout.maximumWidth: block.width
            visible: block.shown !== null && !block.historyAll && (block.shown.history || []).length > block.historyShort
            flat: true
            text: block.sioul.text("supplies-history-all")
            onClicked: block.historyAll = true
        }
    }

    // ---------------------------------------------------------------- its foot

    // « Chercher » and « Comparer » once it has an EAN, each only on a press, never for a
    // medicine's; « Archiver »; a field for every supply, asked in place.
    Flow {
        visible: block.shown !== null
        Layout.fillWidth: true
        Layout.topMargin: block.theme.cardHeadGap
        spacing: 4

        Button {
            objectName: "supplyLookUp"
            visible: block.ean !== "" && !block.medicine && !block.health
            flat: true
            enabled: !block.lookingUp
            text: block.lookingUp ? block.sioul.text("supplies-look-up-asking") : block.sioul.text("supplies-look-up")
            icon.name: "edit-find"
            icon.color: block.theme.text
            ToolTip.visible: hovered
            ToolTip.delay: 300
            ToolTip.text: block.sioul.text("supplies-look-up-help")
            onClicked: block.lookUp()
        }
        Button {
            objectName: "supplyCompare"
            visible: block.ean !== "" && !block.medicine && !block.health
            flat: true
            text: block.sioul.text("supplies-compare")
            icon.name: "internet-web-browser"
            icon.color: block.theme.text
            onClicked: block.compare()
        }
        Button {
            objectName: "supplyArchive"
            flat: true
            text: block.shown && block.shown.archived ? block.sioul.text("supplies-unarchive") : block.sioul.text("supplies-archive")
            icon.name: "archive-insert"
            icon.color: block.theme.text
            onClicked: block.archive()
        }
        Button {
            objectName: "supplyFieldAdd"
            width: Math.min(implicitWidth, parent.width)
            flat: true
            text: block.sioul.text("supplies-field-add")
            icon.name: "list-add"
            icon.color: block.theme.text
            onClicked: {
                block.addingField = !block.addingField
                if (block.addingField)
                    newFieldName.forceActiveFocus()
            }
        }
    }
    CopyText {
        sioul: block.sioul
        theme: block.theme
        activeFocusOnTab: false
        copyButton: false
        visible: block.lookedUp !== ""
        Layout.fillWidth: true
        text: block.lookedUp
        wrapMode: TextEdit.Wrap
        color: block.theme.muted
    }
    // A field for every supply: its name and its type, and the fields there with their ✕
    // (taken off, a field hides; what was written in it stays).
    RowLayout {
        visible: block.addingField
        Layout.fillWidth: true
        spacing: 6

        TextField {
            id: newFieldName

            objectName: "supplyFieldName"
            Layout.fillWidth: true
            placeholderText: block.sioul.text("supplies-field-add-name")
            onAccepted: block.addField()
        }
        PlainComboBox {
            id: newFieldType

            readonly property var types: ["line", "text", "number", "amount", "day", "choice", "yes-no"]

            Layout.maximumWidth: block.narrow ? 120 : 200
            model: newFieldType.types.map(t => block.sioul.text("supplies-field-type-" + t))
        }
        Button {
            objectName: "supplyFieldOk"
            text: block.sioul.text("ui-ok")
            highlighted: true
            onClicked: block.addField()
        }
    }
    Repeater {
        model: block.addingField && block.shown ? block.shown.field_defs || [] : []

        delegate: RowLayout {
            id: own

            required property var modelData

            Layout.fillWidth: true
            spacing: 6

            Label {
                Layout.fillWidth: true
                text: own.modelData.name
                textFormat: Text.PlainText
                elide: Text.ElideRight
                color: block.theme.muted
            }
            ToolButton {
                objectName: "supplyFieldRemove:" + own.modelData.id
                icon.name: "edit-delete-remove"
                icon.color: block.theme.muted
                display: AbstractButton.IconOnly
                ToolTip.visible: hovered
                ToolTip.text: block.sioul.text("supplies-field-remove")
                Accessible.name: ToolTip.text
                onClicked: block.removeField(own.modelData.id)
            }
        }
    }

    // A lot's order mail, chosen among your mail: « Lier à… » choosing, tying nothing.
    Later {
        id: mailPicker

        sourceComponent: Component {
            LinkPicker {
                property string chosenFor: ""

                sioul: block.sioul
                theme: block.theme
                chooseOnly: true
                onChosen: item => block.itemChange(chosenFor, "order_mail", item.uri)
            }
        }
    }

    // « Lire une autre boîte »: the scan's card, made at its first press.
    Later {
        id: boxScan

        sourceComponent: Component {
            CodeScan {
                sioul: block.sioul
                theme: block.theme
                onRead: codes => block.anotherRead(codes)
            }
        }
    }

    Connections {
        target: block.sioul
        ignoreUnknownSignals: true

        function onThingWritten(token, answer) {
            block.heard(token, answer)
        }
        // « Chercher » answered.
        function onSupplyFound(ean, found) {
            block.found(ean, found)
        }
        // A supply changed here or on another device, a task done or planned: shown at once.
        function onSuppliesChanged() {
            block.reload()
        }
        function onTasksChanged() {
            block.reload()
        }
    }
}
