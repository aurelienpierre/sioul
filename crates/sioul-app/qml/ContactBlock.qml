// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// What a contact's side card shows under its fields (card-unity step 13e), made by
// ThingCard.qml for a contact, on the Contacts page and wherever its card opens: their picture
// (one the card names on the web loaded only when asked); an office's opening hours, changed by
// hand or looked up; « Disponibilités », the card's agendas; their websites and their
// conversations of texts, each a link; the person of your household the
// card is, or one to make of it; how they reach you, its list a word on the button; as a client,
// its profile line, « Facturer » and its client's card; where they live, when placed. Each part
// only when it holds something. « Écrire » and « Appeler » are the bar's (`write`, `call`): at
// once with one address or number, a list with several. Its fields (name, book, categories,
// addresses and numbers, organisation, birthday, notes) are the card's own.
//
// Read off the window's thread (`ask`: the card's agendas, its client's profile, the person it
// is, the household, how they reach you, where they live), each again when what it shows
// changes: nothing of it is read on the window's thread.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

ColumnLayout {
    id: block

    required property var sioul
    required property var theme
    required property var window
    // The card's file, as the Contacts page names it, and its record (`contactcard::read`).
    property string contactKey: ""
    property var record: ({})
    readonly property string uid: block.record.uid || ""
    readonly property string name: block.record.name || ""
    readonly property var emails: (block.record.emails || []).filter(e => e && (e.value || "") !== "")
    readonly property var phones: (block.record.phones || []).filter(e => e && (e.value || "") !== "")
    readonly property bool readOnly: block.record.read_only === true
    readonly property string uri: block.uid !== "" ? "sioul:contact/" + block.uid : ""

    // A person of your household to open (their page in Contacts).
    signal openPerson(string id)
    // Something written here the card shows (the office's mark): its card read again.
    signal changed

    spacing: block.theme.rowGap

    // The optional parts switched off (Settings ▸ Features: `hidden.parts`): Clients', Invoices'.
    readonly property var partsOff: {
        try {
            const hidden = JSON.parse(block.sioul.features || "{}").hidden
            return hidden && Array.isArray(hidden.parts) ? hidden.parts : []
        } catch (e) {
            return []
        }
    }

    // ---------------------------------------------------------------- the bar's acts

    // « Écrire »: the one address at once, else a list of them. The name without what would cut
    // the recipient in two ("Doe, Jane").
    function write(anchor) {
        if (block.emails.length === 1)
            block.writeTo(block.emails[0].value)
        else if (block.emails.length > 1)
            block.openChoices(anchor, block.emails, "write")
    }
    function writeTo(address) {
        const name = block.name.replace(/[,;<>"]+/g, " ").replace(/\s+/g, " ").trim()
        block.window.writeTo(name !== "" ? name + " <" + address + ">" : address)
    }
    // « Appeler »: the one number at once, else a list (the desktop's or the phone's telephone).
    function call(anchor) {
        if (block.phones.length === 1)
            block.callTo(block.phones[0].value)
        else if (block.phones.length > 1)
            block.openChoices(anchor, block.phones, "call")
    }
    function callTo(number) {
        Qt.openUrlExternally("tel:" + number.replace(/[^+0-9]/g, ""))
    }
    function openChoices(anchor, list, act) {
        choices.act = act
        choices.list = list
        choices.popup(anchor, 0, anchor ? anchor.height : 0)
    }

    SioulMenu {
        id: choices

        objectName: "contactChoices"
        property string act: ""
        property var list: []

        Instantiator {
            model: choices.list

            delegate: MenuItem {
                required property var modelData

                text: block.theme.plain(modelData.value + (modelData.label ? "  ·  " + block.labelText(modelData.label) : ""))
                onTriggered: choices.act === "write" ? block.writeTo(modelData.value) : block.callTo(modelData.value)
            }
            onObjectAdded: (index, object) => choices.insertItem(index, object)
            onObjectRemoved: (index, object) => choices.removeItem(object)
        }
    }

    // What an address or a number is for, in your language; a word of the person's own as written.
    function labelText(label) {
        const kind = String(label).split(",")[0].trim()
        const said = block.sioul.text("label-" + kind)
        return said === "label-" + kind ? kind : said
    }

    // ---------------------------------------------------------------- what it reads

    readonly property Asked calendarsAsk: Asked {
        sioul: block.sioul
        kind: "card-agendas"
        args: block.uid !== "" ? JSON.stringify({ uid: block.uid }) : ""
    }
    readonly property var calendars: block.calendarsAsk.text !== "" && block.uid !== "" ? JSON.parse(block.calendarsAsk.text) : ({ lines: [], agendas: [] })

    readonly property Asked clientAsk: Asked {
        sioul: block.sioul
        kind: "client-profile"
        args: block.uri !== "" ? JSON.stringify({ reference: block.uri }) : ""
    }
    readonly property var clientProfile: block.clientAsk.text !== "" && block.uri !== "" ? JSON.parse(block.clientAsk.text) : null
    readonly property bool clientsShown: block.partsOff.indexOf("clients") < 0
    readonly property bool invoicesShown: block.partsOff.indexOf("invoices") < 0

    readonly property Asked personAsk: Asked {
        sioul: block.sioul
        kind: "person-of-card"
        args: JSON.stringify({ uid: block.uid })
    }
    readonly property var cardPerson: block.personAsk.text !== "" && block.uid !== "" ? JSON.parse(block.personAsk.text) : null

    readonly property Asked householdAsk: Asked {
        sioul: block.sioul
        kind: "household"
    }

    // Who they are to you, and their list (`senders::person_json`): {list, said, …}, by the
    // card's file; another card's answer is never this one's.
    readonly property Asked mailAsk: Asked {
        sioul: block.sioul
        kind: "contact-mail"
        args: block.contactKey !== "" ? JSON.stringify({ key: block.contactKey }) : ""
    }
    readonly property var mail: block.contactKey !== "" && block.mailAsk.text !== "" && block.mailAsk.textKey === block.mailAsk.kind + " " + block.mailAsk.args ? (JSON.parse(block.mailAsk.text) || ({})) : ({})

    // Where they live (`map::first_placed`): their card's own point for its first address, with
    // nothing sent, else the first of their addresses the map placed.
    readonly property var addressValues: (block.record.addresses || []).map(a => a.value || "").filter(v => v.trim() !== "")
    readonly property string ownPoint: String(block.record.geo || "")
    readonly property Asked placeAsk: Asked {
        sioul: block.sioul
        kind: "contact-place"
        args: block.addressValues.length > 0 ? JSON.stringify(Object.assign({ addresses: block.addressValues }, block.ownPoint !== "" ? { geo: block.ownPoint } : {})) : ""
        onArgsChanged: Qt.callLater(block.askPlace)
    }
    function askPlace() {
        if (block.placeAsk.args !== "")
            block.placeAsk.again()
    }

    // How they reach you read again (their sheet changed their list or Always through).
    function readMail() {
        if (block.contactKey !== "")
            block.mailAsk.again()
    }

    // Their conversations of texts, by the numbers of the card as it is now (texts.rs
    // `of_contact`): worked out, never a tie made by hand.
    readonly property Asked talksAsk: Asked {
        sioul: block.sioul
        kind: "contact-texts"
        args: block.uid !== "" ? JSON.stringify({ uid: block.uid }) : ""
    }
    readonly property var talks: block.uid !== "" && block.talksAsk.text !== "" && block.talksAsk.textKey === block.talksAsk.kind + " " + block.talksAsk.args ? (JSON.parse(block.talksAsk.text).talks || []) : []
    // The first ones listed, until the others are asked for.
    readonly property int talksFirst: 3
    property bool talksWhole: false
    function readTalks() {
        if (block.uid !== "")
            block.talksAsk.again()
    }
    // A number of the card written, added or taken away.
    readonly property string numbers: block.phones.map(p => p.value).join("\n")
    onNumbersChanged: Qt.callLater(block.readTalks)

    // Read again: each part asked.
    function reload() {
        block.talksWhole = false
        block.readTalks()
        if (block.uid !== "") {
            block.calendarsAsk.again()
            block.clientAsk.againSaid()
            block.personAsk.again()
        }
        if (block.contactKey !== "")
            block.mailAsk.again()
        block.askPlace()
    }
    // Once for each card shown, however many of these change at once.
    onContactKeyChanged: Qt.callLater(block.reload)
    onUidChanged: Qt.callLater(block.reload)
    Component.onCompleted: Qt.callLater(block.reload)

    Connections {
        target: block.sioul
        ignoreUnknownSignals: true

        // A client written or made on its card: its line read again; a person, the person it is.
        function onThingWritten(token, answer) {
            block.heard(token, answer)
        }
        function onThingMade(token, answer) {
            block.heard("", answer)
        }
        function onContactsChanged() {
            block.readTalks()
        }
        function onSharedIn(stores) {
            if (stores.indexOf("data/texts/") >= 0)
                block.readTalks()
        }
        // Addresses placed on the map meanwhile: where they live asked again.
        function onPlacesChanged() {
            block.askPlace()
        }
        // « Facturer »'s draft made.
        function onInvoiceDraftMade(token, answer) {
            block.billMade(token, answer)
        }
    }
    property string linkAsked: ""
    // « Facturer » asked, until its draft's answer (`invoiceDraftMade`).
    property string billAsked: ""
    property string problem: ""
    function billMade(token, answer) {
        if (token === "" || token !== block.billAsked)
            return
        block.billAsked = ""
        const made = JSON.parse(answer || "{}")
        if (made.error)
            block.problem = made.error
        else if (made.draft)
            block.window.openInvoiceDraft(made.draft)
    }
    function heard(token, answer) {
        const read = JSON.parse(answer || "{}")
        if (token !== "" && token === block.linkAsked) {
            block.linkAsked = ""
            block.problem = read.problem || ""
        }
        if (read.kind === "client")
            block.clientAsk.againSaid()
        if (read.kind === "person")
            block.personAsk.againSaid()
    }

    // ---------------------------------------------------------------- hours, for the window's pictures

    readonly property bool hasHours: block.record.hours !== undefined && block.record.hours !== null && (block.record.hours.open || block.record.hours.phone || (block.record.hours.note || "") !== "")
    readonly property bool hoursShown: block.record.office === true || block.hasHours

    // The hours as their section shows them (OpeningHours.qml's `shown`), never read again here
    // on the window's thread (review 66 R66-7); a tour that gives none takes the section's.
    function hoursHeld(shown) {
        return shown !== undefined ? shown : hoursPart.made ? hoursPart.made.shown : null
    }
    function changeHours(shown) {
        (hoursForm.now() as OpeningHoursForm).edit(block.contactKey, block.hoursHeld(shown))
    }
    function lookUpHours(shown) {
        (hoursLookup.now() as OpeningHoursLookup).begin(block.contactKey, block.hoursHeld(shown))
    }
    function lookUpAsk() {
        (hoursLookup.now() as OpeningHoursLookup).ask()
    }
    function closeHours() {
        hoursForm.close()
        hoursLookup.close()
    }

    // ---------------------------------------------------------------- the parts

    // Their picture, and one the card names on another server, loaded only when you ask (decided
    // 3 November 2026): nothing remote loads by itself.
    RowLayout {
        visible: (block.record.photo || "") !== "" || (block.record.photo_web || "") !== ""
        Layout.fillWidth: true
        spacing: 10

        Avatar {
            visible: (block.record.photo || "") !== ""
            theme: block.theme
            source: block.record.photo || ""
            name: block.name
            size: block.theme.compact ? 48 : 72
        }
        Button {
            objectName: "contactPhotoLoad"
            visible: (block.record.photo_web || "") !== ""
            Layout.maximumWidth: block.width
            flat: true
            icon.name: "image-x-generic"
            icon.color: block.theme.text
            text: (block.record.photo_web || "") !== "" ? block.theme.plain(block.sioul.textWith("contact-photo-load", "host", block.photoHost(block.record.photo_web))) : ""
            ToolTip.visible: hovered
            ToolTip.text: block.sioul.text("contact-photo-load-help")
            ToolTip.delay: 400
            onClicked: block.sioul.loadContactPhoto(block.record.photo_web)
        }
    }
    function photoHost(url) {
        const found = /^https:\/\/([^\/?#@:]+)/i.exec(url || "")
        return found ? found[1] : ""
    }

    // An office's hours (an organisation's card, or one that has hours): changed by hand, looked
    // up, « Rappeler… » a task that follows them.
    Loader {
        id: hoursPart

        // What it holds, once made.
        readonly property var made: hoursPart.item

        objectName: "contactHours"
        active: block.hoursShown && block.contactKey !== ""
        visible: active
        Layout.fillWidth: true

        sourceComponent: Component {
            OpeningHours {
                sioul: block.sioul
                theme: block.theme
                window: block.window
                key: block.contactKey
                onChangeAsked: shown => block.changeHours(shown)
                onLookUpAsked: shown => block.lookUpHours(shown)
                onCalledBack: answer => block.problem = answer.error || ""
                onMarked: answer => {
                    block.problem = answer.error || ""
                    block.changed()
                }
            }
        }
    }

    // « Disponibilités » (shared availability §3.2): each calendar line of the card; one an agenda
    // here reads opens it, another shows its domain with « Lire ».
    Label {
        objectName: "contactCalendarsTitle"
        visible: block.calendars.lines.length > 0
        Layout.fillWidth: true
        text: block.sioul.text("together-card-title")
        font.weight: Font.DemiBold
        color: block.theme.muted
        Accessible.role: Accessible.Heading
    }
    Repeater {
        model: block.calendars.lines

        delegate: RowLayout {
            id: line

            required property var modelData

            objectName: "contactCalendar:" + line.modelData.domain
            Layout.fillWidth: true
            spacing: 8

            Icon {
                iconName: "view-calendar"
                size: 16
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 0

                Label {
                    Layout.fillWidth: true
                    text: line.modelData.name !== "" ? line.modelData.name : line.modelData.domain
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    color: block.theme.text
                }
                Label {
                    Layout.fillWidth: true
                    visible: text !== ""
                    text: [line.modelData.name !== "" ? line.modelData.domain : "", line.modelData.said].filter(t => t !== "").join("  ·  ")
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    font.pixelSize: 12
                    color: block.theme.muted
                }
            }
            Button {
                objectName: "contactCalendarOpen"
                visible: line.modelData.place !== ""
                flat: true
                icon.name: "go-next"
                icon.color: block.theme.text
                display: AbstractButton.IconOnly
                Accessible.name: line.modelData.name
                onClicked: block.window.openAgendaSetup(line.modelData.place)
            }
            Button {
                objectName: "contactCalendarRead"
                visible: line.modelData.place === ""
                text: block.sioul.text("together-read")
                onClicked: block.window.subscribeTo(line.modelData.url, block.name, "sioul:contact/" + block.uid)
            }
        }
    }

    // Their websites, each opened in the browser.
    Flow {
        id: websites

        objectName: "contactWebsites"
        readonly property var sites: (block.record.urls || []).filter(u => String(u).trim() !== "")

        visible: websites.sites.length > 0
        Layout.fillWidth: true
        spacing: 10

        Label {
            text: block.sioul.text("contact-websites")
            textFormat: Text.PlainText
            font.pixelSize: 13
            color: block.theme.muted
        }
        Repeater {
            model: websites.sites

            delegate: Link {
                required property var modelData

                // Where it leads; "" for words that are no address, shown as words.
                readonly property string address: block.window.webAddress(modelData)
                // The site it leads to, after any "name@" put before it to mislead.
                readonly property string misled: (/^https?:\/\/[^\/?#]*@([^\/?#]*)/i.exec(address) || ["", ""])[1]

                objectName: "contactWebsite"
                enabled: address !== ""
                font.underline: enabled
                width: Math.min(implicitWidth, block.width)
                theme: block.theme
                text: misled !== "" ? misled : String(modelData)
                font.pixelSize: 13
                wrapMode: Text.NoWrap
                elide: Text.ElideMiddle
                onActivated: block.window.openOutside(address)
            }
        }
    }

    // Their texts: each conversation with them, a group's said as one, opened in Texts.
    Label {
        objectName: "contactTalksTitle"
        visible: block.talks.length > 0
        Layout.fillWidth: true
        text: block.sioul.text("contact-texts")
        font.weight: Font.DemiBold
        color: block.theme.muted
        Accessible.role: Accessible.Heading
    }
    Repeater {
        model: block.talksWhole ? block.talks : block.talks.slice(0, block.talksFirst)

        delegate: ColumnLayout {
            id: talk

            required property var modelData

            Layout.fillWidth: true
            spacing: 0

            Link {
                objectName: "contactTalk"
                Layout.fillWidth: true
                theme: block.theme
                text: talk.modelData.group ? block.sioul.textWith("contact-texts-group", "names", talk.modelData.title) : talk.modelData.title
                elide: Text.ElideRight
                maximumLineCount: 2
                onActivated: block.window.openTalk(talk.modelData.id, "")
            }
            Label {
                Layout.fillWidth: true
                Layout.preferredWidth: 0
                text: [talk.modelData.when, String(talk.modelData.last || "").replace(/\s+/g, " ")].filter(t => !!t).join("  ·  ")
                textFormat: Text.PlainText
                elide: Text.ElideRight
                maximumLineCount: 1
                font.pixelSize: 12
                color: block.theme.muted
            }
        }
    }
    Button {
        objectName: "contactTalksAll"
        visible: !block.talksWhole && block.talks.length > block.talksFirst
        flat: true
        text: block.sioul.text("view-show-all")
        onClicked: block.talksWhole = true
    }

    // The person of your household this card is, or one to make of it; then how they reach you:
    // their list a word on the button, why in its tooltip and to a screen reader (no notice row).
    Flow {
        Layout.fillWidth: true
        spacing: 6

        Button {
            objectName: "cardPersonButton"
            visible: block.uid !== ""
            width: Math.min(implicitWidth, block.width)
            flat: true
            icon.name: block.cardPerson ? "go-next" : "list-add"
            icon.color: block.theme.text
            text: block.cardPerson ? block.theme.plain(block.sioul.textWith("person-of-card", "name", block.cardPerson.name)) : block.sioul.text("person-card-link")
            onClicked: {
                if (block.cardPerson) {
                    block.openPerson(block.cardPerson.id)
                    return
                }
                block.householdAsk.again()
                cardLink.popup()
            }
        }
        Button {
            objectName: "personSheetButton"
            width: Math.min(implicitWidth, block.width)
            flat: true
            text: block.theme.plain(block.sioul.textWith("attention-sheet-title", "name", block.name || block.sioul.text("attention-sheet-them")) + ((block.mail.list || "") !== "" ? " · " + block.mail.list : ""))
            icon.name: "go-next"
            icon.color: block.theme.text
            Accessible.description: block.mail.said || ""
            ToolTip.visible: hovered && (block.mail.said || "") !== ""
            ToolTip.text: block.theme.plain(block.mail.said || "")
            ToolTip.delay: 400
            onClicked: block.window.openPersonSheet(block.contactKey, "")
        }
    }
    Label {
        objectName: "contactProblem"
        visible: block.problem !== ""
        Layout.fillWidth: true
        text: block.problem
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: block.theme.warm
    }

    // As a client: its profile, what its invoices print; a draft invoice for it; its client's card.
    Label {
        objectName: "contactClientProfile"
        visible: block.clientsShown && block.clientProfile !== null && block.clientProfile.exists === true
        Layout.fillWidth: true
        text: block.clientProfile && block.clientProfile.exists ? block.sioul.textWith("clients-profile-line", "profile", block.clientProfile.summary) : ""
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        font.pixelSize: 13
        color: block.theme.muted
    }
    Flow {
        visible: block.clientsShown && block.uri !== ""
        Layout.fillWidth: true
        spacing: 6

        // A draft for it made by the forms' thread (`makeInvoiceDraft`, review 66 R66-7), opened
        // on its answer; a second press while it is made makes none.
        Button {
            objectName: "contactBill"
            visible: block.invoicesShown
            enabled: block.billAsked === ""
            text: block.sioul.text("clients-bill")
            icon.name: "document-new"
            icon.color: block.theme.text
            onClicked: {
                block.billAsked = "contact-bill " + block.uri + " " + Date.now()
                block.sioul.makeInvoiceDraft(block.billAsked, JSON.stringify({ client: block.uri }))
            }
        }
        Button {
            objectName: "contactProfile"
            flat: true
            text: block.sioul.text(block.clientProfile && block.clientProfile.exists ? "clients-profile-change" : "clients-profile-make")
            // Its client's side card, or a new client's filled from the card (card-unity step 13c).
            onClicked: block.window.openClient(block.clientProfile)
        }
    }

    // ---------------------------------------------------------------- their postal addresses

    // Each postal address offers its way there and its two copies, on one line and as a block (the
    // card's `thingAddressActs`, by its addresses' heading), as AddressLine.qml did in the pane:
    // the owner's word of 6 November 2026, "geo: links should also be implemented for contact's
    // address". The way there is the event card's (Directions.qml): the point the map placed the
    // address at when it is that address (`pin`, asked off the window's thread), else its words.
    property Directions way: Directions {
        sioul: block.sioul
    }
    function directions(address) {
        const at = block.pin !== null && block.pin.address === address ? { lat: block.pin.lat, lon: block.pin.lon } : null
        return block.way.open(at, address)
    }
    // An address's lines: those it is written on, else its parts between commas (CopyText.qml's).
    function addressLines(address) {
        const byLine = String(address).split(/\r?\n/).map(line => line.trim().replace(/,$/, "").trim()).filter(line => line !== "")
        return byLine.length > 1 ? byLine : String(address).split(",").map(part => part.trim()).filter(part => part !== "")
    }
    function copy(words) {
        if (block.sioul.copyText(words))
            block.sioul.status = block.sioul.text("ui-copied")
    }
    function addressActs(anchor) {
        addressMenu.popup(anchor, 0, anchor ? anchor.height : 0)
    }
    // Three lines a postal address: its way there (named by its first line when there are
    // several), its two copies, then a letter to write to it (the letters' editor, docs/letters.md).
    readonly property var addressLinesMenu: block.addressValues.reduce((out, address) => out.concat(["way", "line", "block", "letter"].map(act => ({ act: act, address: address }))), [])

    SioulMenu {
        id: addressMenu

        objectName: "contactAddressActs"

        Instantiator {
            model: block.addressLinesMenu

            delegate: MenuItem {
                required property var modelData

                objectName: "contactAddress-" + modelData.act
                text: modelData.act === "way" ? block.theme.plain(block.sioul.text("map-directions") + (block.addressValues.length > 1 ? "  ·  " + block.addressLines(modelData.address)[0] : "")) : block.sioul.text(({ line: "copy-one-line", block: "copy-block", letter: "contact-write-letter" })[modelData.act])
                onTriggered: {
                    if (modelData.act === "way")
                        block.directions(modelData.address)
                    else if (modelData.act === "letter")
                        block.window.writeLetterTo({ to_name: block.name, to_address: block.addressLines(modelData.address).join("\n"), to_contact: block.uri })
                    else
                        block.copy(block.addressLines(modelData.address).join(modelData.act === "line" ? ", " : "\n"))
                }
            }
            onObjectAdded: (index, object) => addressMenu.insertItem(index, object)
            onObjectRemoved: (index, object) => addressMenu.removeItem(object)
        }
    }

    // Where they live, when one of their addresses is placed: its answer, for these addresses alone.
    function pinOf(answer) {
        const p = JSON.parse(answer || "null")
        return p ? { key: block.contactKey, name: block.name, address: p.address, lat: p.lat, lon: p.lon, tiles: p.tiles || "", map: p.map !== false } : null
    }
    readonly property var pin: block.placeAsk.args !== "" && block.placeAsk.textKey === block.placeAsk.kind + " " + block.placeAsk.args ? block.pinOf(block.placeAsk.text) : null
    // Drawn only where maps are allowed (`map::first_placed`'s `map`: a card's own point asks no
    // tiles otherwise) and once this device's relay runs (its `tiles`); the point still gives
    // « Itinéraire » its way.
    Loader {
        objectName: "contactPlace"
        visible: block.pin !== null && block.pin.map && block.pin.tiles !== ""
        active: block.pin !== null && block.pin.map && block.pin.tiles !== ""
        Layout.fillWidth: true
        Layout.preferredHeight: 240

        // Its tiles through the relay from the server set (Settings ▸ Contacts), as the Map tab's (`map::first_placed`).
        sourceComponent: ContactMap {
            theme: block.theme
            tiles: block.pin ? block.pin.tiles : ""
            pins: block.pin ? [block.pin] : []
        }
    }

    // "This is a person in your household…": one of them, or a new person with this card; the
    // link asked of the forms' thread (`personAct`), its answer by its token.
    SioulMenu {
        id: cardLink

        objectName: "cardLinkMenu"
        readonly property var choices: (block.householdAsk.text !== "" ? (JSON.parse(block.householdAsk.text).persons || []) : []).filter(p => p.id !== "me")

        Instantiator {
            model: cardLink.choices

            delegate: MenuItem {
                required property var modelData

                text: block.theme.plain(modelData.name)
                onTriggered: {
                    block.linkAsked = "contact-block-link " + block.uid + " " + modelData.id
                    block.sioul.personAct(block.linkAsked, "link-card", JSON.stringify({ id: modelData.id, uid: block.uid, linked: true }))
                }
            }
            onObjectAdded: (index, object) => cardLink.insertItem(index, object)
            onObjectRemoved: (index, object) => cardLink.removeItem(object)
        }
        MenuSeparator {
            visible: cardLink.choices.length > 0
        }
        MenuItem {
            text: block.sioul.text("person-card-new")
            onTriggered: block.window.cardHost.startNew("person", { name: block.name, cards: block.uid })
        }
    }

    // An office's hours changed by hand (OpeningHoursForm.qml), looked up (OpeningHoursLookup.qml).
    Later {
        id: hoursForm

        sourceComponent: Component {
            OpeningHoursForm {
                sioul: block.sioul
                theme: block.theme
            }
        }
    }
    Later {
        id: hoursLookup

        sourceComponent: Component {
            OpeningHoursLookup {
                sioul: block.sioul
                theme: block.theme
            }
        }
    }
}
