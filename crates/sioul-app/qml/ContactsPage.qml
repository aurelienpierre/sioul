// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Contacts, names first: the list is names with one line under each, of one
// category when chosen; a contact opens on the right with its categories, its
// addresses and numbers, "Write" and "Call" next to each; the rest (postal
// addresses, birthday, notes, web sites) folded under "More"; its address
// book in sight when there are several, under More when there is one. Editing
// happens in place; deleting (Delete beside Edit under the card, or the row's
// menu) waits ten seconds with "Undo". A new card's form asks its address
// book when more than one can take it. "Duplicates" opens in the
// place of a card. Right click on a name for what is not in view. At the
// head, the household (« Proches », docs/persons.md): a person's page opens
// in the place of a card too, as their side card (PersonPage.qml); a new person's card where you are. A contact you bill shows its client profile
// (what its invoices print; changed on the client's side card, ThingCard.qml) and "Bill this client".
// Above the list, the views' one head (ViewHead.qml): the tabs Liste and
// Carte, ⋮ (Chercher les doublons, Importer…, Sélectionner) and ⚙; then
// Chercher, Carnets, Groupe, « Plus de critères… » (has or lacks a number,
// an e-mail address, a postal address, a title) and the order (by name, by
// last change), all kept on this device (`contactfilter`); folded to Chercher
// and « Filtres » on a phone or beside a card. The selection bar acts on many
// at once (ContactSelection.qml; one row on a phone); "Import…" reads a vCard or
// a CSV file (ContactImport.qml, in the window). A card of an address book
// you only read says so wherever it would be written (wave D). An office's
// card shows its opening hours beside its numbers (OpeningHours.qml), any
// other under More: changed by hand (OpeningHoursForm.qml), looked up when
// asked on an office's card alone (OpeningHoursLookup.qml), "Call back…" a
// task that follows them.

pragma ComponentBehavior: Bound

import QtQml.Models
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts
import com.aurelienpierre.sioul

Item {
    id: page

    required property var sioul
    // The optional features' parts of this page switched off (Settings ▸ Features,
    // docs/features.md: `hidden.parts`): Clients' and Invoices'. It fails open: only a part
    // listed is hidden.
    readonly property var partsOff: {
        try {
            const hidden = JSON.parse(page.sioul.features || "{}").hidden
            return hidden && Array.isArray(hidden.parts) ? hidden.parts : []
        } catch (e) {
            return []
        }
    }
    readonly property bool clientsShown: page.partsOff.indexOf("clients") < 0
    readonly property bool invoicesShown: page.partsOff.indexOf("invoices") < 0
    required property var theme
    required property var window

    // Read while shown: a page out of sight keeps what it showed, and reads
    // again when it comes back; results landing meanwhile cost nothing.
    property string contactsText: ""
    readonly property var shown: page.contactsText ? JSON.parse(page.contactsText) : ({ contacts: [], sentence: "", can_add: false, categories: [], category: "", filter: {}, books: [], counted: "", shown: 0, total: 0 })

    // A row menu's copy: on the clipboard, said in the status line ("Copied.").
    function copyFromRow(words) {
        if (page.sioul.copyText(words))
            page.sioul.status = page.sioul.text("ui-copied")
    }

    function takeShown() {
        if (page.visible) {
            page.contactsText = page.sioul.contacts
            // The search as this device kept it, once, while it is not being typed.
            if (!page.searchTaken && page.shown.filter && listHead.searchText === "" && !listHead.searchField.activeFocus) {
                listHead.searchText = page.shown.filter.name || ""
                page.searchTaken = true
            }
        }
    }
    property bool searchTaken: false

    // The filters as the core keeps them on this device (`contactfilter`): {books, group,
    // ungrouped, phone, email, address, title, name, sort, reverse}; each change goes back whole.
    readonly property var contactFilter: page.shown.filter || ({})
    readonly property var contactBooks: page.shown.books || []
    readonly property var wants: ["any", "has", "lacks"]
    // Has or lacks, set away from "any": « Plus de critères (n) ».
    readonly property int wantsSet: ["phone", "email", "address", "title"].filter(k => (page.contactFilter[k] || "any") !== "any").length
    // The filters set: the books, the group, then « Plus de critères ».
    readonly property int filtersSet: ((page.contactFilter.books || []).length > 0 ? 1 : 0) + ((page.contactFilter.groups || []).length > 0 || page.contactFilter.ungrouped === true ? 1 : 0) + page.wantsSet

    // The filter with one change, the words searched kept.
    function editFilter(change) {
        const next = Object.assign({ books: [], groups: [], ungrouped: false, phone: "any", email: "any", address: "any", title: "any", name: "", sort: "name", reverse: false }, page.contactFilter)
        change(next)
        next.name = listHead.searchText
        page.sioul.setContactsFilter(JSON.stringify(next))
    }

    // "Select": each row a box; the keys ticked, by file.
    property bool selecting: false
    property var selected: ({})
    readonly property var selectedKeys: Object.keys(page.selected)

    function select(key, on) {
        const next = Object.assign({}, page.selected)
        if (on)
            next[key] = true
        else
            delete next[key]
        page.selected = next
    }

    // Contacts ⚙ opened (or closed), scrolled to a setting when one is named (the pictures' steps).
    function openSettings(open, key) {
        contactsSettings.show(open)
        if (open && key)
            Qt.callLater(() => contactsSettings.scrollTo(key))
    }

    // One of Contacts ⚙'s parts, by its objectName (the pictures' steps), or null.
    function settingsPart(name) {
        return contactsSettings.part(name, true)
    }

    // Every contact the filters show, ticked.
    function selectShown() {
        const next = {}
        for (const c of page.shown.contacts)
            next[c.key] = true
        page.selected = next
    }

    // The selection follows what is shown: another filter or search leaves
    // ticked only the cards still in sight, so "With them…" acts on what the
    // count says and the rows show (review F9).
    onShownChanged: {
        const ticked = Object.keys(page.selected)
        if (ticked.length === 0)
            return
        const inSight = {}
        for (const c of page.shown.contacts)
            inSight[c.key] = true
        const kept = ticked.filter(key => inSight[key] === true)
        if (kept.length === ticked.length)
            return
        const next = {}
        for (const key of kept)
            next[key] = true
        page.selected = next
    }

    // The address books a selection can move to: those that can be written.
    readonly property var writableBooks: (page.shown.books || []).filter(b => !b.read_only)
    // More than one address book: a card's own is in its main part, its chooser
    // in sight; with one, under More (a card's book, 20 November 2026).
    readonly property bool manyBooks: (page.shown.books || []).length > 1
    // The address books a card can go into ({id, name}, `addressBooks`): the
    // open card's chooser and a new card's form. Read for each card opened or
    // started, and again when the contacts change (a book made or removed since).
    property string booksText: "[]"
    readonly property var cardBooks: JSON.parse(page.booksText)
    // The open card's book among them; -1 when it is not one (a book you only read).
    readonly property int cardBookIndex: page.person ? page.cardBooks.findIndex(b => b.id === page.person.place) : -1

    function readBooks() {
        page.booksText = page.sioul.addressBooks() || "[]"
    }

    // A key on the card's book chooser opens its list, never moves the card by
    // itself: Basic's box takes an arrow, Home, End or a letter on a closed box
    // for a choice made, and a choice there moves the card.
    function keyOnBook(box, event) {
        const moves = [Qt.Key_Up, Qt.Key_Down, Qt.Key_Home, Qt.Key_End, Qt.Key_PageUp, Qt.Key_PageDown]
        if (box.popup.visible || (moves.indexOf(event.key) < 0 && event.text.trim() === ""))
            return
        box.popup.open()
        event.accepted = true
    }

    Connections {
        target: page.sioul

        function onContactsChanged() {
            page.takeShown()
            if (page.person !== null)
                page.readBooks()
        }
    }
    onVisibleChanged: {
        page.takeShown()
        // The household as it is now: persons come from your other devices too.
        if (page.visible)
            household.reload()
    }
    Component.onCompleted: page.takeShown()
    property string openKey: ""
    property var person: null
    // Its calendar lines and the agendas its « Lier à… » offers (`together::card_view`, shared
    // availability §3.2–3.3), read off the window's thread each time the card is read.
    property var calendars: ({ lines: [], agendas: [] })
    readonly property string calendarsAsked: page.person && page.person.uid ? JSON.stringify({ uid: page.person.uid }) : ""
    function readCalendars() {
        if (page.calendarsAsked === "") {
            page.calendars = { lines: [], agendas: [] }
            return
        }
        const kept = page.sioul.ask("card-agendas", page.calendarsAsked)
        page.calendars = kept !== "" ? JSON.parse(kept) : { lines: [], agendas: [] }
    }
    Connections {
        target: page.sioul
        ignoreUnknownSignals: true

        function onAnswered(key, answer) {
            if (page.calendarsAsked !== "" && key === "card-agendas " + page.calendarsAsked)
                page.calendars = JSON.parse(answer)
            if (page.clientAsked !== "" && key === "client-profile " + page.clientAsked)
                page.clientProfile = JSON.parse(answer || "null")
        }
    }
    // The open contact as a client: its profile ({exists, summary, card, fill, …}), asked off the
    // window's thread with the card and after each write of a client (review 59 R59-6).
    property var clientProfile: null
    readonly property string clientRef: page.person && page.person.uid ? "sioul:contact/" + encodeURIComponent(page.person.uid) : ""
    readonly property string clientAsked: page.clientRef !== "" ? JSON.stringify({ reference: page.clientRef }) : ""
    function readClientProfile() {
        if (page.clientAsked === "") {
            page.clientProfile = null
            return
        }
        // Said again even when unchanged: a client written meanwhile is read after its write.
        const kept = typeof page.sioul.askSaid === "function" ? page.sioul.askSaid("client-profile", page.clientAsked) : page.sioul.ask("client-profile", page.clientAsked)
        page.clientProfile = kept !== "" ? JSON.parse(kept) : null
    }
    // The contact open, as what new things are tied to.
    readonly property var source: page.person && page.person.uid ? { uri: "sioul:contact/" + encodeURIComponent(page.person.uid), kind: "contact", key: page.person.key || "", title: page.person.name, name: page.person.name, address: page.person.emails.length > 0 ? page.person.emails[0].value : "" } : null
    property bool editing: false
    // The duplicates, in the place of a card: made the first time they are looked at.
    property bool duplicatesShown: false
    property bool duplicatesMade: false
    // A person of the household whose page is open, by id; "" none.
    property string personId: ""
    property bool personMade: false
    // On a phone, the contact open (or its form, or the duplicates, or a
    // person's page) takes the page; Back leaves the form as Cancel does,
    // then closes what is open (main.qml).
    readonly property bool canGoBack: page.person !== null || page.editing || page.duplicatesShown || page.personId !== ""
    function back() {
        if (page.personId !== "") {
            page.openPerson("")
        } else if (page.duplicatesShown) {
            page.duplicatesShown = false
        } else if (page.editing) {
            page.editing = false
            if (!page.openKey)
                page.person = null
        } else {
            page.open("")
        }
    }
    property bool moreShown: false
    // Its opening hours (OpeningHours.qml): beside its numbers on an
    // organisation's card or one that has hours; under More on the others,
    // when the card can be written.
    readonly property bool hasHours: page.person !== null && page.person.hours !== undefined && (page.person.hours.open !== null || page.person.hours.phone !== null || (page.person.hours.note || "") !== "")
    readonly property bool hoursMain: page.person !== null && (page.person.card === "org" || page.hasHours)
    readonly property bool hoursUnderMore: page.person !== null && !page.hoursMain && !page.person.read_only
    property string problem: ""
    // Their list, who they are to you and why (`personOf`): {who, from, choice
    // ("" when their categories decide), said, own [an address or a number of
    // theirs with a list of its own], choices [{value, label}]}.
    readonly property var noMail: ({ who: "neutral", choice: "", said: "", own: [], choices: [] })
    property var mail: page.noMail

    // Into another address book: asked first when it would not keep everything,
    // or when it changes who may reach you (a book whose groups are held back).
    function moveTo(book, confirmed) {
        if (!page.person || book.id === page.person.place)
            return
        const answer = JSON.parse(page.sioul.moveContact(page.openKey, book.id, confirmed))
        if ((answer.losses || []).length > 0 || (answer.reach || []).length > 0) {
            bookMove.book = book
            const losses = (answer.losses || []).length > 0 ? [page.sioul.textArgs("contact-book-move-ask", JSON.stringify({ place: book.name, list: answer.losses.join(", ") }))] : []
            bookMove.ask(book.name, (answer.reach || []).concat(losses).join(" "), page.sioul.text("move-anyway"))
            return
        }
        if (answer.error)
            page.sioul.status = answer.error
        else
            page.open(answer.key)
    }

    // A person's page, in the place of a card ("" closes it).
    function openPerson(id) {
        if (id !== "") {
            page.open("")
            page.duplicatesShown = false
            page.personMade = true
        }
        page.personId = id
        if (id !== "" && personLoader.item)
            (personLoader.item as PersonPage).reload()
    }

    // A new person on their side card where you are (card-unity step 13d): a name and a contact
    // card perhaps (« This is a person in your household… »), tied to `tie` once made (Add…).
    function startPerson(name, card, tie) {
        const fill = { name: name || "" }
        if (card)
            fill.cards = card
        if (tie)
            fill.tie = tie
        page.window.cardHost.startNew("person", fill)
    }

    function open(key) {
        // What « Lier à… » held for the card left goes with it, never onto the next one saved (review 9 R9-4).
        page.clearHeldTies()
        if (key) {
            page.tie = ""
            page.duplicatesShown = false
            page.personId = ""
        }
        page.openKey = key
        page.editing = false
        page.moreShown = false
        page.problem = ""
        page.person = key ? JSON.parse(page.sioul.contact(key) || "null") : null
        if (page.person !== null)
            page.readBooks()
        page.readClientProfile()
        page.readMail()
        page.readCardPerson()
    }
    // The person of the household the open card is, {id, name}, or null: asked off the window's
    // thread (`ask("person-of-card")`, review 62 R62-7), at each card opened and after each
    // person written; another card's person is never shown meanwhile.
    property var cardPerson: null
    readonly property Asked cardPersonAsk: Asked {
        sioul: page.sioul
        kind: "person-of-card"
        onArrived: text => page.cardPerson = JSON.parse(text || "null")
    }
    function readCardPerson() {
        const uid = page.person && page.person.uid ? page.person.uid : ""
        const args = JSON.stringify({ uid: uid })
        if (page.cardPersonAsk.args !== args)
            page.cardPerson = null
        page.cardPersonAsk.args = args
        if (uid !== "")
            page.cardPersonAsk.again()
    }

    function readMail() {
        page.mail = page.person ? JSON.parse(page.sioul.personOf(page.openKey) || "null") || page.noMail : page.noMail
    }

    // The server a photo's address names, as its button says it: "example.org".
    function photoHost(url) {
        const found = /^https:\/\/([^\/?#@:]+)/i.exec(url || "")
        return found ? found[1] : ""
    }

    // What an address or a number is for ("work", "cell"), in your language; a
    // kind the card writes and Sioul does not know ("other", "car") as written.
    function labelText(label) {
        const kind = label.split(",")[0].trim()
        const said = page.sioul.text("label-" + kind)
        return said === "label-" + kind ? kind : said
    }

    // The card and the form are made when first needed: a list of names alone
    // on a phone, most of the time.
    property bool cardMade: false
    property bool formMade: false
    onPersonChanged: {
        if (page.person !== null)
            page.cardMade = true
        // Once its address (`calendarsAsked`) follows the card read.
        Qt.callLater(page.readCalendars)
    }

    // The contact form, made now if it was not.
    function formNow() {
        page.formMade = true
        return formLoader.item.form
    }

    // « Lier à… »'s held ties out, when the form was ever made (`formLoader`).
    function clearHeldTies() {
        if (formLoader.item)
            formLoader.item.tieHold.clear()
    }

    // A card's text inside rich text: shown as written, never read as markup.
    function escaped(text) {
        return text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;")
    }

    // For the window's tests: the open contact gets another number, and is saved.
    function addNumber(number) {
        page.formNow().load(page.person)
        page.editing = true
        const edited = page.formNow().edit()
        edited.phones.push({ label: "home", value: number })
        const answer = JSON.parse(page.sioul.saveContact(page.openKey, JSON.stringify(edited)))
        page.open(answer.key || page.openKey)
    }

    // The card's details unfolded and scrolled to (`revealed`), for the window's images:
    // on a phone the card's end is below the screen.
    property int revealed: 0
    function revealDetails() {
        page.moreShown = true
        page.revealed += 1
    }
    // The card back at its top (`raised`), for the window's images: after a change made far down it.
    property int raised: 0

    // For the window's images: the open card's hours changed by hand, looked up, asked, closed.
    function changeHours() {
        (hoursForm.now() as OpeningHoursForm).edit(page.openKey, JSON.parse(page.sioul.contactHours(page.openKey) || "null"))
    }
    function lookUpHours() {
        (hoursLookup.now() as OpeningHoursLookup).begin(page.openKey, JSON.parse(page.sioul.contactHours(page.openKey) || "null"))
    }
    function lookUpAsk() {
        (hoursLookup.now() as OpeningHoursLookup).ask()
    }
    function closeHours() {
        hoursForm.close()
        hoursLookup.close()
    }

    // The first contact, for the window's images.
    function openFirst() {
        if (page.shown.contacts.length > 0)
            page.open(page.shown.contacts[0].key)
    }

    // The duplicates in the place of a card, the card closed.
    function showDuplicates() {
        page.open("")
        page.duplicatesMade = true
        page.duplicatesShown = true
    }

    // The duplicates' view, made now if it was not (the window's tests).
    function duplicatesNow() {
        page.duplicatesMade = true
        return duplicatesLoader.item
    }

    // A new card made by Add…: the address of what it was made from, tied once saved ("" for none).
    property string tie: ""

    // A new card; `number` filled in when given (a call's line on the Porch, on a computer);
    // `tie` the address of what Add… made it from, tied to it once saved.
    function startNew(number, tie) {
        page.clearHeldTies()
        page.tie = tie || ""
        page.duplicatesShown = false
        page.openKey = ""
        page.person = { name: "", emails: [{ label: "", value: "" }], phones: [{ label: "", value: number || "" }], org: "", title: "", addresses: [], birthday: "", notes: "", urls: [], categories: [], book: "", read_only: false, photo: "" }
        page.problem = ""
        page.editing = true
        // Its address book: the one Sioul chooses first (the list's, the last one used here, the first), changed in the form.
        page.readBooks()
        page.formNow().loadNew(page.person, page.sioul.newContactBook())
    }

    // The map instead of the list: every contact placed, a pin opening its card.
    property bool mapShown: false
    property var places: ({ allowed: false, tiles: "", pins: [], waiting: 0, locating: false, stopped: "" })
    // The open contact's first address, when placed.
    readonly property var personPin: {
        if (page.person === null || !page.person.addresses)
            return null
        for (const a of page.person.addresses) {
            const at = page.sioul.placeOf(a.value)
            if (at !== "") {
                const p = JSON.parse(at)
                return { key: page.openKey, name: page.person.name, address: a.value, lat: p.lat, lon: p.lon }
            }
        }
        return null
    }

    function reloadPlaces() {
        page.places = JSON.parse(page.sioul.mapView() || "{}")
    }

    onMapShownChanged: if (page.mapShown) page.reloadPlaces()

    // The list changed (a sync, a save): the open contact is read again.
    Connections {
        target: page.sioul

        function onContactsChanged() {
            if (page.openKey && !page.editing) {
                page.person = JSON.parse(page.sioul.contact(page.openKey) || "null")
                page.readMail()
            }
        }

        function onPlacesChanged() {
            page.reloadPlaces()
            if (page.openKey && !page.editing)
                page.person = JSON.parse(page.sioul.contact(page.openKey) || "null")
        }
    }

    // The open contact written, here or by another program (an agent, a sync):
    // read again whatever the list shows (`items_changed`; `[]` for every item), never while edited.
    Connections {
        target: page.sioul
        ignoreUnknownSignals: true

        function onItemsChanged(kind, keys) {
            if (kind !== "contacts" || !page.openKey || page.editing)
                return
            // By its file or by its UID: another program may spell the file's path otherwise.
            const named = JSON.parse(keys || "[]")
            const uid = page.person && page.person.uid ? page.person.uid : ""
            if (named.length > 0 && named.indexOf(page.openKey) < 0 && (uid === "" || named.indexOf(uid) < 0))
                return
            page.person = JSON.parse(page.sioul.contact(page.openKey) || "null")
            page.readMail()
        }
    }

    Shortcut {
        sequence: "Escape"
        // A card open over the page takes Escape first (main.qml).
        enabled: page.visible && !page.window.cardRef && (page.person !== null || page.duplicatesShown)
        onActivated: {
            page.editing = false
            page.duplicatesShown = false
            page.open("")
        }
    }

    RowLayout {
        id: columns

        anchors.fill: parent
        anchors.margins: page.theme.gap
        spacing: page.theme.gap

        ColumnLayout {
            id: listColumn

            // Alone, the list takes the page; beside a card or the duplicates, its left part.
            readonly property bool alone: page.person === null && !page.duplicatesShown && page.personId === ""
            // The width its row gives it: what its head measures its room on.
            readonly property real given: listColumn.alone ? columns.width : Math.round((columns.width - columns.spacing) * 0.38)

            visible: !(page.window.compact && (page.person !== null || page.editing || page.duplicatesShown || page.personId !== ""))
            Layout.fillHeight: true
            Layout.fillWidth: alone
            Layout.minimumWidth: 0
            Layout.preferredWidth: listColumn.given
            spacing: 8

            // The one head (ViewHead.qml): the tabs Liste and Carte with ⋮ (Chercher les
            // doublons, Importer…, Sélectionner) and ⚙ at their right; then Chercher, Carnets,
            // Groupe, « Plus de critères… » (has or lacks a number, an e-mail address, a postal
            // address, a title) and the order. No « new » button: « Nouveau » makes a contact.
            // Narrow beside a card, or on a phone, the tools fold to Chercher and « Filtres ».
            ViewHead {
                id: listHead

                objectName: "contactsHead"
                Layout.fillWidth: true
                sioul: page.sioul
                theme: page.theme
                filtersSet: page.filtersSet
                selectable: !page.mapShown && page.shown.contacts.length > 0
                onSearched: searching.restart()
                onNewAsked: page.window.showNewMenu(listHead.toolsLine)
                onSelectAsked: page.selecting = true
                // Every filter back to rest, the group boxes ticked again as Papers' are (review 8 N1).
                onShowAll: {
                    groupDrop.cleared = false
                    page.editFilter(f => {
                        f.books = []
                        f.groups = []
                        f.ungrouped = false
                        f.phone = "any"
                        f.email = "any"
                        f.address = "any"
                        f.title = "any"
                    })
                }
                moreActions: [
                    Action {
                        objectName: "contactsDuplicates"
                        text: page.sioul.text("contacts-find-duplicates")
                        checkable: true
                        checked: page.duplicatesShown
                        onTriggered: {
                            if (page.duplicatesShown)
                                page.duplicatesShown = false
                            else
                                page.showDuplicates()
                        }
                    },
                    // A vCard or a CSV file read, its contacts imported (ContactImport.qml).
                    Action {
                        objectName: "contactsImport"
                        text: page.sioul.text("books-import")
                        onTriggered: importFile.open()
                    }
                ]
                tabs: Tabs {
                    objectName: "contactsTabs"
                    theme: page.theme
                    name: page.sioul.text("ui-contacts")
                    model: [{ id: "list", text: page.sioul.text("map-list") }, { id: "map", text: page.sioul.text("map-show") }]
                    current: page.mapShown ? "map" : "list"
                    onChosen: id => page.mapShown = id === "map"
                }
                settings: SettingsButton {
                    id: contactsSettings

                    objectName: "contactsSettings"
                    sioul: page.sioul
                    theme: page.theme
                    view: "contacts"
                }
                sort: SortDrop {
                    objectName: "contactsSort"
                    visible: !page.mapShown
                    sioul: page.sioul
                    theme: page.theme
                    options: [{ id: "name", text: page.sioul.text("view-sort-name") }, { id: "changed", text: page.sioul.text("view-sort-changed") }]
                    chosen: page.contactFilter.sort || "name"
                    reverse: page.contactFilter.reverse === true
                    onPicked: id => page.editFilter(f => f.sort = id)
                    onReversed: on => page.editFilter(f => f.reverse = on)
                }

                // The address books shown: every one, or those ticked.
                FilterDrop {
                    objectName: "contactFiltersBooks"
                    visible: page.contactBooks.length > 1
                    sioul: page.sioul
                    theme: page.theme
                    kind: "books"
                    name: page.sioul.text("view-filter-books")
                    options: page.contactBooks.map(b => ({ id: b.place, text: b.name }))
                    usual: page.contactBooks.map(b => b.place)
                    chosen: (page.contactFilter.books || []).length > 0 ? page.contactFilter.books : page.contactBooks.map(b => b.place)
                    onPicked: ids => page.editFilter(f => f.books = ids.length === page.contactBooks.length ? [] : ids)
                }
                // Groups, or in none: what decides who reaches you, never the book. Categories
                // never exclude each other (the owner's rule of 22 December 2026): boxes, a card
                // in any one ticked shows; none or every one ticked, no filter.
                FilterDrop {
                    id: groupDrop

                    readonly property var ids: (page.shown.categories || []).concat(["\u0001none"])
                    // « Tout » unticked: every box empty, to tick from, every card still shown;
                    // never ticked again under the hand (review 6, R6-7).
                    property bool cleared: false

                    objectName: "contactFiltersGroup"
                    sioul: page.sioul
                    theme: page.theme
                    kind: "group"
                    name: page.sioul.text("view-filter-group")
                    options: (page.shown.categories || []).map(g => ({ id: g, text: g })).concat([{ id: "\u0001none", text: page.sioul.text("contacts-filter-group-none") }])
                    usual: groupDrop.cleared ? [] : groupDrop.ids
                    chosen: (page.contactFilter.groups || []).length === 0 && page.contactFilter.ungrouped !== true ? (groupDrop.cleared ? [] : groupDrop.ids) : (page.contactFilter.groups || []).concat(page.contactFilter.ungrouped === true ? ["\u0001none"] : [])
                    onPicked: ids => page.editFilter(f => {
                        groupDrop.cleared = ids.length === 0
                        const every = ids.length === 0 || ids.length === groupDrop.ids.length
                        f.ungrouped = !every && ids.indexOf("\u0001none") >= 0
                        f.groups = every ? [] : ids.filter(id => id !== "\u0001none")
                    })
                }
                // Has, or lacks: a phone number, an e-mail address, a postal address, a title;
                // and how many show.
                MoreCriteria {
                    objectName: "contactFiltersMore"
                    sioul: page.sioul
                    theme: page.theme
                    setCount: page.wantsSet

                    Repeater {
                        model: ["phone", "email", "address", "title"]

                        delegate: PlainComboBox {
                            id: want

                            required property string modelData

                            objectName: "contactFiltersWant"
                            Layout.fillWidth: true
                            Layout.preferredWidth: 260
                            model: page.wants.map(w => page.sioul.text("contacts-filter-" + want.modelData + "-" + w))
                            currentIndex: Math.max(0, page.wants.indexOf(page.contactFilter[want.modelData] || "any"))
                            font.weight: currentIndex > 0 ? Font.DemiBold : Font.Normal
                            Accessible.name: page.sioul.text("contacts-filter-" + want.modelData)
                            onActivated: index => page.editFilter(f => f[want.modelData] = page.wants[index])
                        }
                    }
                    Label {
                        objectName: "contactFiltersCount"
                        visible: text !== ""
                        text: page.shown.counted || ""
                        textFormat: Text.PlainText
                        color: page.theme.muted
                    }
                }
            }
            Timer {
                id: searching

                interval: 250
                onTriggered: page.sioul.searchContacts(listHead.searchText)
            }

            // The household, at the head: you, the others, a person to add.
            Household {
                id: household

                Layout.fillWidth: true
                sioul: page.sioul
                theme: page.theme
                chosen: page.personId
                onOpenPerson: id => page.openPerson(id)
                onAddPerson: page.startPerson("", "", "")
                onNotAPerson: id => {
                    if (page.personId === id)
                        page.openPerson("")
                }
                // Renamed on their card, its title.
                onRenamePerson: id => page.openPerson(id)
            }

            // The selection: how many, all shown, what to do with them; one row on a phone.
            ContactSelection {
                visible: page.selecting && !page.mapShown
                Layout.fillWidth: true
                sioul: page.sioul
                theme: page.theme
                compact: page.window.compact
                keys: page.selectedKeys
                shownCount: page.shown.contacts.length
                books: page.writableBooks
                groups: page.shown.categories || []
                onSelectShown: page.selectShown()
                onSelectNone: page.selected = {}
                onEnded: page.selected = {}
                onFinished: {
                    page.selecting = false
                    page.selected = {}
                }
            }

            Label {
                visible: page.shown.sentence !== ""
                Layout.fillWidth: true
                text: page.shown.sentence
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: page.theme.muted
            }

            // The map: asked first whether addresses may be placed.
            ColumnLayout {
                visible: page.mapShown
                Layout.fillWidth: true
                Layout.fillHeight: true
                spacing: 8

                Label {
                    visible: !page.places.allowed
                    Layout.fillWidth: true
                    text: page.sioul.text("map-allow")
                    wrapMode: Text.Wrap
                    color: page.theme.text
                }
                RowLayout {
                    visible: !page.places.allowed || page.places.waiting > 0 || page.places.locating
                    Layout.fillWidth: true

                    Label {
                        visible: page.places.allowed
                        Layout.fillWidth: true
                        // The map's search service set to None or refused today: said, nothing to press (map.rs).
                        text: page.places.locating ? page.sioul.text("map-locating") : (page.places.stopped || "") !== "" ? page.places.stopped : page.sioul.textArgs("map-waiting", JSON.stringify({ n: page.places.waiting }))
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: page.theme.muted
                    }
                    Button {
                        visible: !page.places.locating && (page.places.stopped || "") === ""
                        text: page.places.allowed ? page.sioul.text("map-place") : page.sioul.text("map-allow-button")
                        icon.name: "mark-location"
                        icon.color: page.theme.text
                        onClicked: page.sioul.locateAddresses(true)
                    }
                }
                Label {
                    visible: page.places.allowed && page.places.pins.length === 0 && !page.places.locating && page.places.waiting === 0
                    Layout.fillWidth: true
                    text: page.sioul.text("map-none")
                    wrapMode: Text.Wrap
                    color: page.theme.muted
                }
                Loader {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    active: page.mapShown && page.places.pins.length > 0

                    sourceComponent: ContactMap {
                        theme: page.theme
                        tiles: page.places.tiles
                        pins: page.places.pins
                        chosen: page.openKey
                        onPinClicked: key => page.open(key)
                    }
                }
            }

            // A card added, changed or deleted: the list keeps its place (ListPlace.qml).
            ListPlace {
                id: listPlace

                view: list
                source: page.shown.contacts
                scope: [page.shown.filter, page.shown.category]
            }
            ListView {
                id: list

                visible: !page.mapShown
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                spacing: 2
                model: listPlace.rows
                ScrollBar.vertical: ScrollBar {}
                // Rows given again to the contacts scrolled in, rather than made anew: a
                // phone made and shaped each one at every pass.
                reuseItems: true
                cacheBuffer: 600

                delegate: ItemDelegate {
                    id: row

                    required property var modelData

                    width: list.width - 12
                    padding: 10
                    highlighted: page.openKey === row.modelData.key || (page.selecting && page.selected[row.modelData.key] === true)
                    // Its words for a screen reader, which heard nothing of the row (accessibility pass 1):
                    // its title and name, then its line (an address, a number).
                    Accessible.name: [[row.modelData.title || "", row.modelData.name || ""].filter(t => t !== "").join(" "), row.modelData.detail || ""].filter(t => t !== "").join(", ")
                    Accessible.selectable: page.selecting
                    Accessible.selected: page.selecting && page.selected[row.modelData.key] === true
                    onClicked: {
                        if (page.selecting)
                            page.select(row.modelData.key, page.selected[row.modelData.key] !== true)
                        else
                            page.open(row.modelData.key)
                    }
                    Keys.onReturnPressed: page.open(row.modelData.key)

                    background: Rectangle {
                        color: row.highlighted || row.hovered ? page.theme.surface : "transparent"
                        radius: page.theme.radius
                        border.color: row.visualFocus ? page.theme.focus : row.highlighted ? page.theme.line : "transparent"
                    }

                    // On a touch screen, the menu comes at a long press; letting go then opens nothing.
                    onPressAndHold: {
                        row.Window.window.menuAt = row.mapToItem(null, row.pressX, row.pressY)
                        const menu = rowMenu.now()
                        menu.target = row.modelData
                        menu.popup()
                    }
                    TapHandler {
                        acceptedButtons: Qt.RightButton
                        // A touch has no buttons: on a touch screen, the row's long press.
                        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                        onTapped: {
                            const menu = rowMenu.now()
                            menu.target = row.modelData
                            menu.popup()
                        }
                    }

                    contentItem: RowLayout {
                        spacing: 10

                        // Selecting: its box.
                        CheckBox {
                            objectName: "contactRowBox"
                            visible: page.selecting
                            checked: page.selected[row.modelData.key] === true
                            Accessible.name: page.theme.plain(row.modelData.name)
                            onToggled: page.select(row.modelData.key, checked)
                        }
                        Avatar {
                            theme: page.theme
                            source: row.modelData.photo
                            name: row.modelData.name
                            size: 32
                        }
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 5

                                // Its title, greyed, before the name (its field, `N`'s prefix).
                                Label {
                                    objectName: "contactRowTitle"
                                    visible: (row.modelData.title || "") !== ""
                                    text: row.modelData.title || ""
                                    textFormat: Text.PlainText
                                    color: page.theme.muted
                                }
                                Label {
                                    Layout.fillWidth: true
                                    text: row.modelData.name
                                    textFormat: Text.PlainText
                                    elide: Text.ElideRight
                                    color: page.theme.text
                                }
                            }
                            Label {
                                visible: row.modelData.detail !== ""
                                Layout.fillWidth: true
                                text: row.modelData.detail
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                color: page.theme.muted
                                font.pixelSize: 13
                            }
                        }
                    }
                }
            }
        }

        // The contact, read: made with the first one opened.
        Loader {
            id: cardLoader

            active: page.cardMade
            visible: page.person !== null && !page.editing
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumWidth: 0
            Layout.preferredWidth: Math.round((columns.width - columns.spacing) * 0.62)

            sourceComponent: Component {
                Panel {
                    id: cardPanel

                    objectName: "contactCard"
                    theme: page.theme

                    ColumnLayout {
                        anchors.fill: parent
                        spacing: 10

                        // The whole card scrolls, its client's part and its ties included; only Edit and
                        // Delete stay under it, gone on a card of a book you only read. Kept under it, the ties (twelve rows at most) took the card's
                        // own room: on a phone its scroll view was left a quarter of the screen, its view
                        // cut through the opening hours' buttons.
                        ScrollView {
                            id: cardScroll

                            objectName: "contactCardBody"
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            contentWidth: availableWidth

                            // Its end in sight once the details are unfolded for a picture (`revealDetails`).
                            Connections {
                                target: page
                                function onRevealedChanged() {
                                    Qt.callLater(() => {
                                        const flick = cardScroll.contentItem as Flickable
                                        if (flick)
                                            flick.contentY = Math.max(0, flick.contentHeight - flick.height)
                                    })
                                }
                                function onRaisedChanged() {
                                    const flick = cardScroll.contentItem as Flickable
                                    if (flick)
                                        flick.contentY = 0
                                }
                            }

                            ColumnLayout {
                                width: cardScroll.availableWidth
                                spacing: 10

                                // Their picture, their name, what they do; the card's ✕ at the top right (CardClose.qml).
                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: 14

                                    Avatar {
                                        Layout.alignment: Qt.AlignTop
                                        theme: page.theme
                                        source: page.person ? page.person.photo : ""
                                        name: page.person ? page.person.name : ""
                                        // Smaller on a phone: the name keeps its words whole beside it (the real
                                        // profile's review of 24 December 2026: a name broken mid-word, one letter
                                        // alone on a line).
                                        size: page.theme.compact ? 48 : 72
                                    }
                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 4

                                        // Selectable, and copied by its menu (CopyText.qml), as each value of the card.
                                        CopyText {
                                            objectName: "contactCardName"
                                            Layout.fillWidth: true
                                            sioul: page.sioul
                                            theme: page.theme
                                            kind: "name"
                                            text: page.person ? page.person.name : ""
                                            font.pixelSize: 22
                                            wrapMode: TextEdit.Wrap
                                        }
                                        CopyText {
                                            visible: page.person !== null && (page.person.org !== "" || page.person.title !== "")
                                            Layout.fillWidth: true
                                            sioul: page.sioul
                                            theme: page.theme
                                            text: page.person ? [page.person.title, page.person.org].filter(t => t).join(" · ") : ""
                                            wrapMode: TextEdit.Wrap
                                            color: page.theme.muted
                                        }
                                        // Its categories, quiet; one shows the list of that category.
                                        Flow {
                                            visible: page.person !== null && (page.person.categories || []).length > 0
                                            Layout.fillWidth: true
                                            spacing: 6

                                            Repeater {
                                                model: page.person ? (page.person.categories || []) : []

                                                // Each with its icon and colour, if given (TagChip.qml, docs/looks.md): a group's look.
                                                delegate: TagChip {
                                                    id: chip

                                                    required property string modelData

                                                    theme: page.theme
                                                    kind: "group"
                                                    name: chip.modelData
                                                    quiet: true
                                                    pixelSize: 12

                                                    TapHandler {
                                                        onTapped: {
                                                            page.sioul.showContactsCategory(chip.modelData)
                                                            // On a phone the list is out of sight behind the card.
                                                            if (page.window.compact)
                                                                page.open("")
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    // Its own action at its top (the light cards, 15 December 2026); none on a
                                    // card of a book you only read.
                                    Button {
                                        objectName: "contactCardEdit"
                                        visible: page.person !== null && !page.person.read_only
                                        Layout.alignment: Qt.AlignTop
                                        flat: true
                                        // Its icon alone on a phone, its word for a screen reader and a long
                                        // press: the name beside it keeps its words whole.
                                        display: page.theme.compact ? AbstractButton.IconOnly : AbstractButton.TextBesideIcon
                                        Accessible.name: page.sioul.text("ui-edit")
                                        ToolTip.visible: page.theme.compact && pressed
                                        ToolTip.text: page.sioul.text("ui-edit")
                                        text: page.sioul.text("ui-edit")
                                        icon.name: "document-edit"
                                        icon.color: page.theme.text
                                        onClicked: {
                                            page.formNow().load(page.person)
                                            page.editing = true
                                        }
                                    }
                                    CardClose {
                                        Layout.alignment: Qt.AlignTop
                                        sioul: page.sioul
                                        theme: page.theme
                                        onClicked: page.open("")
                                    }
                                }

                                // A photo the card names on another server: loaded only when you ask,
                                // then kept here (decided 3 November 2026); nothing remote loads by itself.
                                Button {
                                    objectName: "contactPhotoLoad"
                                    visible: page.person !== null && (page.person.photo_web || "") !== ""
                                    flat: true
                                    icon.name: "image-x-generic"
                                    icon.color: page.theme.text
                                    text: page.person && page.person.photo_web ? page.theme.plain(page.sioul.textWith("contact-photo-load", "host", page.photoHost(page.person.photo_web))) : ""
                                    ToolTip.visible: hovered
                                    ToolTip.text: page.sioul.text("contact-photo-load-help")
                                    ToolTip.delay: 400
                                    onClicked: page.sioul.loadContactPhoto(page.person.photo_web)
                                }

                                // Addresses, each with "Write".
                                Repeater {
                                    model: page.person ? page.person.emails : []

                                    delegate: RowLayout {
                                        id: email

                                        required property var modelData

                                        Layout.fillWidth: true
                                        spacing: 8

                                        Icon {
                                            iconName: "mail-message"
                                            size: 16
                                        }
                                        // The address and its label; its menu copies the address, the name, or both.
                                        CopyText {
                                            objectName: "contactCardEmail"
                                            Layout.fillWidth: true
                                            sioul: page.sioul
                                            theme: page.theme
                                            kind: "person"
                                            name: page.person ? page.person.name : ""
                                            address: email.modelData.value
                                            value: email.modelData.value
                                            text: email.modelData.value + (email.modelData.label ? "  ·  " + page.labelText(email.modelData.label) : "")
                                            wrapMode: TextEdit.WrapAtWordBoundaryOrAnywhere
                                        }
                                        Button {
                                            // The name without the commas and semicolons that would cut the
                                            // recipient in two ("Doe, Jane" → "Doe" and "Jane <…>").
                                            readonly property string name: page.person ? page.person.name.replace(/[,;<>"]+/g, " ").replace(/\s+/g, " ").trim() : ""

                                            text: page.sioul.text("ui-write")
                                            onClicked: page.window.writeTo(name !== "" ? name + " <" + email.modelData.value + ">" : email.modelData.value)
                                        }
                                    }
                                }
                                // Numbers, each with "Call" (the desktop's telephone application).
                                Repeater {
                                    model: page.person ? page.person.phones : []

                                    delegate: RowLayout {
                                        id: phone

                                        required property var modelData

                                        Layout.fillWidth: true
                                        spacing: 8

                                        Icon {
                                            iconName: "call-start"
                                            size: 16
                                        }
                                        // The number and its label; its menu copies it as written or in the international format.
                                        CopyText {
                                            objectName: "contactCardPhone"
                                            Layout.fillWidth: true
                                            sioul: page.sioul
                                            theme: page.theme
                                            kind: "phone"
                                            value: phone.modelData.value
                                            text: phone.modelData.value + (phone.modelData.label ? "  ·  " + page.labelText(phone.modelData.label) : "")
                                            wrapMode: TextEdit.WrapAtWordBoundaryOrAnywhere
                                        }
                                        Button {
                                            text: page.sioul.text("ui-call")
                                            onClicked: Qt.openUrlExternally("tel:" + phone.modelData.value.replace(/[^+0-9]/g, ""))
                                        }
                                    }
                                }
                                // Its opening hours, beside its numbers (an organisation's card, or one that has hours).
                                Loader {
                                    active: page.hoursMain
                                    visible: active
                                    Layout.fillWidth: true

                                    sourceComponent: Component {
                                        OpeningHours {
                                            sioul: page.sioul
                                            theme: page.theme
                                            window: page.window
                                            key: page.openKey
                                            onChangeAsked: shown => (hoursForm.now() as OpeningHoursForm).edit(page.openKey, shown)
                                            onLookUpAsked: shown => (hoursLookup.now() as OpeningHoursLookup).begin(page.openKey, shown)
                                            onCalledBack: answer => page.problem = answer.error || ""
                                            onMarked: answer => page.problem = answer.error || ""
                                        }
                                    }
                                }

                                // « Disponibilités » (shared availability §3.2): each calendar line of the card;
                                // one an agenda here reads opens it, another shows its domain with « Lire ».
                                Label {
                                    objectName: "contactCalendarsTitle"
                                    visible: page.person !== null && page.calendars.lines.length > 0
                                    Layout.topMargin: 4
                                    text: page.sioul.text("together-card-title")
                                    font.weight: Font.DemiBold
                                    color: page.theme.muted
                                    Accessible.role: Accessible.Heading
                                }
                                Repeater {
                                    model: page.person !== null ? page.calendars.lines : []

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
                                                color: page.theme.text
                                            }
                                            Label {
                                                Layout.fillWidth: true
                                                visible: text !== ""
                                                text: [line.modelData.name !== "" ? line.modelData.domain : "", line.modelData.said].filter(t => t !== "").join("  ·  ")
                                                textFormat: Text.PlainText
                                                elide: Text.ElideRight
                                                font.pixelSize: 12
                                                color: page.theme.muted
                                            }
                                        }
                                        Button {
                                            objectName: "contactCalendarOpen"
                                            visible: line.modelData.place !== ""
                                            flat: true
                                            icon.name: "go-next"
                                            icon.color: page.theme.text
                                            display: AbstractButton.IconOnly
                                            Accessible.name: line.modelData.name
                                            onClicked: page.window.openAgendaSetup(line.modelData.place)
                                        }
                                        Button {
                                            objectName: "contactCalendarRead"
                                            visible: line.modelData.place === ""
                                            text: page.sioul.text("together-read")
                                            onClicked: page.window.subscribeTo(line.modelData.url, page.person ? page.person.name : "")
                                        }
                                    }
                                }

                                // How they reach you: no sentence of its own on the card (no notice
                                // rows, decided in the owner's place on 24 December 2026): their list
                                // is a word on « How they reach you », which opens their sheet
                                // (PersonSheet.qml: their list, Always through, what each channel
                                // does with them at each time); why, in its tooltip and to a screen
                                // reader. Any card, with an address or only a number.
                                // The person of your household this card is, or one to make of it.
                                Button {
                                    objectName: "cardPersonButton"
                                    visible: page.person !== null && (page.person.uid || "") !== ""
                                    Layout.maximumWidth: cardScroll.availableWidth
                                    flat: true
                                    icon.name: page.cardPerson ? "go-next" : "list-add"
                                    icon.color: page.theme.text
                                    text: page.cardPerson ? page.theme.plain(page.sioul.textWith("person-of-card", "name", page.cardPerson.name)) : page.sioul.text("person-card-link")
                                    onClicked: {
                                        if (page.cardPerson) {
                                            page.openPerson(page.cardPerson.id)
                                            return
                                        }
                                        cardLink.target = page.person
                                        // The household as « Proches » holds it, read off the window's thread.
                                        cardLink.choices = (household.shown.persons || []).filter(p => p.id !== "me")
                                        cardLink.popup()
                                    }
                                }
                                // Its words carry the card's name, an office's often long: never wider than the
                                // card's column (on a phone in French, it widened the column past the screen's edge).
                                // At the card's edge, as the button above: it is not nested under it (rule 17).
                                Button {
                                    visible: page.person !== null
                                    Layout.maximumWidth: cardScroll.availableWidth
                                    flat: true
                                    objectName: "personSheetButton"
                                    text: page.theme.plain(page.sioul.textWith("attention-sheet-title", "name", page.person ? (page.person.name || page.sioul.text("attention-sheet-them")) : "")) + ((page.mail.list || "") !== "" ? " · " + page.mail.list : "")
                                    icon.name: "go-next"
                                    icon.color: page.theme.text
                                    Accessible.description: page.mail.said || ""
                                    ToolTip.visible: hovered && (page.mail.said || "") !== ""
                                    ToolTip.text: page.theme.plain(page.mail.said || "")
                                    ToolTip.delay: 400
                                    onClicked: page.window.openPersonSheet(page.openKey, "")
                                }
                                // Its address book, in sight when there are several (with one, under More):
                                // another moves the card there, asked first when that book would not keep
                                // everything (Google's keeps less) or when it changes who may reach you.
                                // One row, as wide as its label and its book's name, the card's width at most
                                // (a phone's 372 points), where the chooser gives way: never a gap between them.
                                RowLayout {
                                    objectName: "contactBookRow"
                                    visible: page.person !== null && page.manyBooks
                                    // A row fills its column unless told not to: its own width here.
                                    Layout.fillWidth: false
                                    Layout.maximumWidth: cardScroll.availableWidth
                                    spacing: 8

                                    Label {
                                        text: page.sioul.text("contact-book")
                                        color: page.theme.muted
                                    }
                                    // A card of a book you only read: its book said, nothing offered.
                                    CopyText {
                                        objectName: "contactBookReadOnly"
                                        visible: page.person !== null && page.person.read_only === true
                                        Layout.fillWidth: true
                                        sioul: page.sioul
                                        theme: page.theme
                                        text: page.person ? page.person.book : ""
                                    }
                                    PlainComboBox {
                                        id: bookMain

                                        objectName: "contactBookMain"
                                        visible: page.person !== null && page.person.read_only !== true
                                        // As wide as its longest book's name (Basic's box is 140 points whatever it holds).
                                        implicitContentWidthPolicy: ComboBox.WidestText
                                        Layout.fillWidth: true
                                        Layout.minimumWidth: 0
                                        Layout.maximumWidth: 360
                                        Accessible.name: page.sioul.text("contact-book")
                                        model: page.cardBooks.map(b => page.theme.plain(b.name))
                                        // Where each is kept, its icon beside it: this device only, or a server.
                                        whereKept: page.cardBooks.map(b => b.kept || null)
                                        // The card's own book, by its place ("account/id"), never by a name two books may share.
                                        currentIndex: page.cardBookIndex
                                        Keys.onPressed: event => page.keyOnBook(bookMain, event)
                                        onActivated: index => {
                                            page.moveTo(page.cardBooks[index], false)
                                            // The card's own book shown again until it has moved: asked first, or
                                            // refused, it has not (the box keeps a choice it shows by itself).
                                            bookMain.currentIndex = Qt.binding(() => page.cardBookIndex)
                                        }
                                    }
                                }

                                // Where they live, when the address is placed.
                                Loader {
                                    visible: page.personPin !== null
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 300
                                    active: page.personPin !== null

                                    sourceComponent: ContactMap {
                                        theme: page.theme
                                        tiles: page.places.tiles !== "" ? page.places.tiles : "https://tile.openstreetmap.org/"
                                        pins: page.personPin ? [page.personPin] : []
                                    }
                                }

                                // The rest, folded, made the first time it unfolds (Fold.qml).
                                Fold {
                                    objectName: "contactMore"
                                    // Folded again for each contact shown (`moreShown`, the page's).
                                    controlled: true
                                    open: page.moreShown
                                    onToggled: open => page.moreShown = open
                                    visible: page.person !== null && (page.person.addresses.length > 0 || page.person.birthday !== "" || page.person.notes !== "" || page.person.urls.length > 0 || page.hoursUnderMore)
                                    Layout.fillWidth: true
                                    theme: page.theme
                                    title: page.sioul.text("ui-more-details")

                                    ColumnLayout {
                                        spacing: page.theme.rowGap

                                        GridLayout {
                                            visible: page.person !== null
                                            Layout.fillWidth: true
                                            columns: 2
                                            columnSpacing: 12
                                            rowSpacing: 6

                                            // Each postal address, its label, then the address with Directions (AddressLine.qml).
                                            Repeater {
                                                model: page.person && page.moreShown ? page.person.addresses.reduce((all, a) => all.concat([{ text: page.sioul.text("contact-address") + (a.label ? " · " + page.labelText(a.label) : ""), address: "" }, { text: a.value, address: a.value }]), []) : []

                                                delegate: AddressLine {
                                                    id: addressCell

                                                    required property var modelData

                                                    Layout.fillWidth: addressCell.address !== ""
                                                    Layout.alignment: Qt.AlignTop
                                                    theme: page.theme
                                                    sioul: page.sioul
                                                    text: addressCell.modelData.text
                                                    address: addressCell.modelData.address
                                                }
                                            }
                                            Label {
                                                visible: page.person !== null && page.person.birthday !== ""
                                                text: page.sioul.text("contact-birthday")
                                                color: page.theme.muted
                                            }
                                            CopyText {
                                                objectName: "contactCardBirthday"
                                                visible: page.person !== null && page.person.birthday !== ""
                                                Layout.fillWidth: true
                                                sioul: page.sioul
                                                theme: page.theme
                                                kind: "date"
                                                text: page.person ? page.person.birthday : ""
                                            }
                                            Label {
                                                visible: page.person !== null && page.person.notes !== ""
                                                Layout.alignment: Qt.AlignTop
                                                text: page.sioul.text("contact-notes")
                                                color: page.theme.muted
                                            }
                                            CopyText {
                                                visible: page.person !== null && page.person.notes !== ""
                                                Layout.fillWidth: true
                                                sioul: page.sioul
                                                theme: page.theme
                                                text: page.person ? page.person.notes : ""
                                                wrapMode: TextEdit.Wrap
                                            }
                                            Repeater {
                                                model: page.person && page.moreShown ? page.person.urls.reduce((all, u) => all.concat([page.sioul.text("contact-web"), u]), []) : []

                                                // A web address of the card (which comes from a server, or from
                                                // anyone's vCard): a link only when it is a web page, its text
                                                // escaped, so that it cannot bring markup or remote pictures in.
                                                // Selectable and copied as the address itself (`value`), never its markup.
                                                delegate: CopyText {
                                                    id: urlCell

                                                    required property string modelData
                                                    required property int index
                                                    readonly property bool link: urlCell.index % 2 === 1 && /^https?:\/\//i.test(urlCell.modelData)

                                                    Layout.fillWidth: urlCell.index % 2 === 1
                                                    sioul: page.sioul
                                                    theme: page.theme
                                                    kind: urlCell.index % 2 === 1 ? "url" : "plain"
                                                    value: urlCell.modelData
                                                    // rich on purpose: a link, its address escaped; any other line is plain text.
                                                    text: urlCell.link ? '<a style="color:' + page.theme.accent + '" href="' + page.escaped(urlCell.modelData) + '">' + page.escaped(urlCell.modelData) + '</a>' : urlCell.modelData
                                                    textFormat: urlCell.link ? TextEdit.RichText : TextEdit.PlainText
                                                    wrapMode: TextEdit.WrapAtWordBoundaryOrAnywhere
                                                    color: urlCell.index % 2 === 0 ? page.theme.muted : page.theme.text
                                                    onLinkActivated: link => {
                                                        if (/^https?:\/\//i.test(link))
                                                            Qt.openUrlExternally(link)
                                                    }
                                                }
                                            }
                                            // Its address book here when there is one alone; with several, in the card's main part.
                                            Label {
                                                visible: !page.manyBooks
                                                text: page.sioul.text("contact-book")
                                                color: page.theme.muted
                                            }
                                            CopyText {
                                                visible: !page.manyBooks && page.person !== null && page.person.read_only === true
                                                Layout.fillWidth: true
                                                sioul: page.sioul
                                                theme: page.theme
                                                text: page.person ? page.person.book : ""
                                            }
                                            // Another address book moves the contact there, asked first
                                            // when it would not keep everything (Google's keeps less).
                                            PlainComboBox {
                                                id: bookChoice

                                                objectName: "contactBookMore"
                                                visible: !page.manyBooks && page.person !== null && page.person.read_only !== true
                                                Layout.fillWidth: true
                                                Accessible.name: page.sioul.text("contact-book")
                                                model: page.cardBooks.map(b => page.theme.plain(b.name))
                                                // Where each is kept, its icon beside it: this device only, or a server.
                                                whereKept: page.cardBooks.map(b => b.kept || null)
                                                // The card's own book, by its place ("account/id"), never by a name two books may share.
                                                currentIndex: page.cardBookIndex
                                                Keys.onPressed: event => page.keyOnBook(bookChoice, event)
                                                onActivated: index => {
                                                    page.moveTo(page.cardBooks[index], false)
                                                    bookChoice.currentIndex = Qt.binding(() => page.cardBookIndex)
                                                }
                                            }
                                        }
                                        // Under More, on a card not known as an organisation's and without hours yet.
                                        Loader {
                                            active: page.hoursUnderMore
                                            visible: active
                                            Layout.fillWidth: true

                                            sourceComponent: Component {
                                                OpeningHours {
                                                    sioul: page.sioul
                                                    theme: page.theme
                                                    window: page.window
                                                    key: page.openKey
                                                    onChangeAsked: shown => (hoursForm.now() as OpeningHoursForm).edit(page.openKey, shown)
                                                    onLookUpAsked: shown => (hoursLookup.now() as OpeningHoursLookup).begin(page.openKey, shown)
                                                    onCalledBack: answer => page.problem = answer.error || ""
                                                    onMarked: answer => page.problem = answer.error || ""
                                                }
                                            }
                                        }
                                    }
                                }
                                // As a client: its profile, what its invoices print; a draft invoice for it.
                                CopyText {
                                    objectName: "contactClientProfile"
                                    visible: page.clientsShown && page.clientProfile !== null && page.clientProfile.exists
                                    Layout.fillWidth: true
                                    sioul: page.sioul
                                    theme: page.theme
                                    text: page.clientProfile && page.clientProfile.exists ? page.sioul.textWith("clients-profile-line", "profile", page.clientProfile.summary) : ""
                                    wrapMode: TextEdit.Wrap
                                    font.pixelSize: 13
                                    color: page.theme.muted
                                }
                                Flow {
                                    visible: page.clientsShown && page.clientRef !== ""
                                    Layout.fillWidth: true
                                    spacing: 6

                                    Button {
                                        objectName: "contactBill"
                                        visible: page.invoicesShown
                                        text: page.sioul.text("clients-bill")
                                        icon.name: "document-new"
                                        icon.color: page.theme.text
                                        onClicked: {
                                            const made = JSON.parse(page.sioul.newInvoiceDraft(JSON.stringify({ client: page.clientRef })) || "{}")
                                            if (made.error)
                                                page.problem = made.error
                                            else
                                                page.window.openInvoiceDraft(made.draft)
                                        }
                                    }
                                    Button {
                                        objectName: "contactProfile"
                                        flat: true
                                        text: page.sioul.text(page.clientProfile && page.clientProfile.exists ? "clients-profile-change" : "clients-profile-make")
                                        // Its client's side card, or a new client's filled from the card (card-unity step 13c).
                                        onClicked: page.window.openClient(page.clientProfile)
                                    }
                                }
                                // What they are part of: tasks, notes, events.
                                RelatedList {
                                    Layout.fillWidth: true
                                    sioul: page.sioul
                                    theme: page.theme
                                    title: page.sioul.text("related-title")
                                    uri: page.source ? page.source.uri : ""
                                    onOpenThing: item => page.window.openThing(item)
                                }
                            }
                        }
                        // The links toolbar, fixed at the card's bottom (the light cards): Add, Link to…,
                        // Links, and Delete, as the row menu's (ten seconds with Undo in the status
                        // line, the card closed); greyed on a card of a book you only read.
                        ThingActions {
                            visible: page.source !== null
                            Layout.fillWidth: true
                            sioul: page.sioul
                            theme: page.theme
                            window: page.window
                            source: page.source
                            deletable: page.person !== null && !page.person.read_only
                            onDeleteAsked: {
                                // Its file read before the card closes (`open("")` empties it).
                                const key = page.openKey
                                page.open("")
                                page.sioul.deleteContact(key)
                            }
                        }
                    }
                }
            }
        }

        // The contact, edited in place: made the first time one is.
        Loader {
            id: formLoader

            active: page.formMade
            visible: page.editing
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumWidth: 0
            Layout.preferredWidth: Math.round((columns.width - columns.spacing) * 0.62)

            sourceComponent: Component {
                Panel {
                    id: formPanel

                    // The form, for the page (`formNow`).
                    property alias form: form
                    // What « Lier à… » holds, cleared when another card opens (`clearHeldTies`).
                    property alias tieHold: tieHold

                    theme: page.theme

                    ColumnLayout {
                        anchors.fill: parent
                        spacing: 10

                        ScrollView {
                            id: formScroll

                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            contentWidth: availableWidth

                            ContactForm {
                                id: form

                                width: formScroll.availableWidth
                                sioul: page.sioul
                                theme: page.theme
                                known: page.shown.categories || []
                                books: page.cardBooks
                                // The card's book (a new one's: the one chosen in the form), when its groups are held back.
                                heldBook: {
                                    const place = page.openKey !== "" && page.person ? page.person.place : form.bookPlace
                                    const book = (page.shown.books || []).find(b => b.place === place)
                                    return book && book.groups === false ? book.name : ""
                                }
                            }
                        }
                        Label {
                            visible: page.problem !== ""
                            Layout.fillWidth: true
                            text: page.problem
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: page.theme.warm
                        }
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: page.theme.gap

                            Item {
                                Layout.fillWidth: true
                            }
                            // « Lier à… »: what the card is saved with (creation design §2, step 8).
                            TieHold {
                                id: tieHold

                                objectName: "contactTieHold"
                                sioul: page.sioul
                                theme: page.theme
                                // Never offers the contact itself (review 9 R9-4).
                                kind: "contact"
                                thingId: page.person && page.person.uid ? page.person.uid : ""
                            }
                            Button {
                                text: page.sioul.text("ui-cancel")
                                onClicked: {
                                    tieHold.clear()
                                    page.editing = false
                                    if (!page.openKey)
                                        page.person = null
                                }
                            }
                            Button {
                                text: page.sioul.text("ui-save")
                                highlighted: true
                                onClicked: {
                                    const made = page.openKey === ""
                                    const edited = form.edit()
                                    if (made && page.tie !== "")
                                        edited.tie = page.tie
                                    edited.ties = tieHold.ties
                                    const answer = JSON.parse(page.sioul.saveContact(page.openKey, JSON.stringify(edited)))
                                    if (answer.error) {
                                        page.problem = answer.error
                                        return
                                    }
                                    page.tie = ""
                                    tieHold.clear()
                                    // A card made here: its row brought into view once the list holds it.
                                    if (made)
                                        listPlace.reveal(answer.key)
                                    page.open(answer.key)
                                }
                            }
                        }
                    }
                }
            }
        }

        // The duplicates, in the place of a card: made the first time they are looked at.
        Loader {
            id: duplicatesLoader

            active: page.duplicatesMade
            visible: page.duplicatesShown
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumWidth: 0
            Layout.preferredWidth: Math.round((columns.width - columns.spacing) * 0.62)

            sourceComponent: Component {
                ContactDuplicates {
                    sioul: page.sioul
                    theme: page.theme
                    compact: duplicatesLoader.width < 560
                    onOpenContact: key => page.open(key)
                    onCloseAsked: page.duplicatesShown = false
                }
            }
        }

        // A person's page, in the place of a card: made the first time one is opened.
        Loader {
            id: personLoader

            active: page.personMade
            visible: page.personId !== ""
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumWidth: 0
            Layout.preferredWidth: Math.round((columns.width - columns.spacing) * 0.62)

            sourceComponent: Component {
                PersonPage {
                    theme: page.theme
                    sioul: page.sioul
                    window: page.window
                    personId: page.personId
                    onCloseAsked: page.openPerson("")
                    onOpenContact: key => page.open(key)
                    onKeepsAsked: person => {
                        keepsFolder.person = person
                        keepsFolder.open()
                    }
                    onEndAsked: person => endForm.now().ask(person)
                }
            }
        }
    }

    // An office's opening hours changed by hand (OpeningHoursForm.qml).
    Later {
        id: hoursForm

        sourceComponent: Component {
            OpeningHoursForm {
                sioul: page.sioul
                theme: page.theme
            }
        }
    }

    // An office's opening hours looked up, "Is it this one?" (OpeningHoursLookup.qml).
    Later {
        id: hoursLookup

        sourceComponent: Component {
            OpeningHoursLookup {
                sioul: page.sioul
                theme: page.theme
            }
        }
    }

    // A client written or made on its side card: the open card's profile line read again; a person,
    // the household.
    Connections {
        target: page.sioul
        ignoreUnknownSignals: true

        function onThingWritten(token, answer) {
            if (token !== "" && token === page.cardLinkAsked) {
                page.cardLinkAsked = ""
                page.problem = JSON.parse(answer || "{}").problem || ""
            }
            page.clientChanged(answer)
        }
        function onThingMade(token, answer) {
            page.clientChanged(answer)
        }
    }

    function clientChanged(answer) {
        const read = JSON.parse(answer || "{}")
        if (read.kind === "client")
            page.readClientProfile()
        // A person made or changed on their card: the person the open card is, asked again (the
        // household reads itself again when the persons change: review 62 R62-7).
        if (read.kind === "person")
            page.readCardPerson()
    }

    // Right click on a name.
    Later {
        id: rowMenu

        sourceComponent: Component {
            SioulMenu {
                id: rowMenuForm

                property var target: null
                readonly property var source: rowMenuForm.target ? { uri: rowMenuForm.target.uri, kind: "contact", key: rowMenuForm.target.key, title: rowMenuForm.target.name, name: rowMenuForm.target.name, address: rowMenuForm.target.email } : null

                // A card of a book you only read: said, and neither Edit nor Delete offered.
                MenuItem {
                    objectName: "contactRowReadOnly"
                    visible: rowMenuForm.target !== null && rowMenuForm.target.read_only === true
                    height: visible ? implicitHeight : 0
                    enabled: false
                    text: page.sioul.text("contact-read-only")
                }
                MenuItem {
                    objectName: "contactRowEdit"
                    enabled: rowMenuForm.target !== null && rowMenuForm.target.read_only !== true
                    text: page.sioul.text("ui-edit")
                    onTriggered: {
                        page.open(rowMenuForm.target.key)
                        page.formNow().load(page.person)
                        page.editing = true
                    }
                }
                MenuItem {
                    objectName: "contactRowDelete"
                    enabled: rowMenuForm.target !== null && rowMenuForm.target.read_only !== true
                    text: page.sioul.text("ui-delete")
                    onTriggered: {
                        if (page.openKey === rowMenuForm.target.key)
                            page.open("")
                        page.sioul.deleteContact(rowMenuForm.target.key)
                    }
                }
                // What the row shows, copied without opening the card (CopyText.qml copies it on the card).
                MenuItem {
                    objectName: "contactRowCopyName"
                    visible: rowMenuForm.target !== null && (rowMenuForm.target.name || "") !== ""
                    height: visible ? implicitHeight : 0
                    text: page.sioul.text("person-copy-name")
                    onTriggered: page.copyFromRow(rowMenuForm.target.name)
                }
                MenuItem {
                    objectName: "contactRowCopyEmail"
                    visible: rowMenuForm.target !== null && (rowMenuForm.target.email || "") !== ""
                    height: visible ? implicitHeight : 0
                    text: page.sioul.text("copy-email")
                    onTriggered: page.copyFromRow(rowMenuForm.target.email)
                }
                MenuItem {
                    objectName: "contactRowCopyPhone"
                    visible: rowMenuForm.target !== null && (rowMenuForm.target.phone || "") !== ""
                    height: visible ? implicitHeight : 0
                    text: page.sioul.text("copy-phone")
                    onTriggered: page.copyFromRow(rowMenuForm.target.phone)
                }
                MenuSeparator {}
                AddMenu {
                    sioul: page.sioul
                    window: page.window
                    source: rowMenuForm.source
                }
                MenuItem {
                    text: page.sioul.text("ui-link-existing")
                    onTriggered: page.window.linkFrom(rowMenuForm.source)
                }
            }
        }
    }

    // "What Sioul keeps about…": where to save it; its papers' files copied there, its page written as a PDF.
    PdfWriter {
        id: pdf
    }
    FolderDialog {
        id: keepsFolder

        property var person: null

        onAccepted: {
            // On Windows the address is file:///C:/…, on Android a folder of the phone's storage (Theme.localPath).
            const folder = page.theme.localPath(keepsFolder.selectedFolder)
            if (folder === "") {
                page.sioul.status = page.sioul.text("folder-not-on-device")
                return
            }
            const made = JSON.parse(page.sioul.personKeeps(keepsFolder.person.id, folder) || "{}")
            if (made.error) {
                page.sioul.status = made.error
                return
            }
            const failed = pdf.write(made.html, made.pdf)
            page.sioul.status = failed !== "" ? page.sioul.textWith("invoice-not-written", "path", failed) : page.sioul.textWith("person-keeps-saved", "path", made.folder)
        }
    }

    // "Ends…": the day it ended; for a partner, their own papers saved to hand back, then taken out if you say so.
    Later {
        id: endForm

        sourceComponent: Component {
            SafeDialog {
                id: ending

                property var person: null
                property string folder: ""
                property string problem: ""

                function ask(person) {
                    ending.person = person
                    ending.folder = ""
                    ending.problem = ""
                    endDay.date = ""
                    takeOut.checked = false
                    ending.open()
                }

                parent: Overlay.overlay
                anchors.centerIn: parent
                modal: true
                width: Math.min(460, ending.roomWidth - 2 * page.theme.gap)
                title: ending.person ? page.theme.plain(page.sioul.textWith("person-ends-title", "name", ending.person.name)) : ""

                contentItem: ColumnLayout {
                    spacing: 8

                    Label {
                        text: page.sioul.text("person-ends-on")
                        color: page.theme.muted
                    }
                    DateField {
                        id: endDay

                        theme: page.theme
                        sioul: page.sioul
                        locale: page.window.sioulLocale
                        pickLabel: page.sioul.text("event-pick-day")
                    }
                    // A partner's own papers go back with them; those of two stay, the household's past.
                    Label {
                        visible: ending.person !== null && ending.person.partner === true
                        Layout.fillWidth: true
                        text: page.sioul.text("person-ends-hand-back")
                        wrapMode: Text.Wrap
                        color: page.theme.text
                    }
                    RowLayout {
                        visible: ending.person !== null && ending.person.partner === true
                        Layout.fillWidth: true
                        spacing: 6

                        Label {
                            Layout.fillWidth: true
                            text: ending.folder === "" ? "—" : ending.folder
                            textFormat: Text.PlainText
                            elide: Text.ElideMiddle
                            color: page.theme.text
                        }
                        Button {
                            text: page.sioul.text("papers-choose")
                            onClicked: handBack.open()
                        }
                    }
                    CheckBox {
                        id: takeOut

                        visible: ending.person !== null && ending.person.partner === true
                        enabled: ending.folder !== ""
                        Layout.fillWidth: true
                        text: page.sioul.text("person-ends-take-out")
                    }
                    Label {
                        visible: ending.problem !== ""
                        Layout.fillWidth: true
                        text: ending.problem
                        textFormat: Text.PlainText
                        wrapMode: Text.Wrap
                        color: page.theme.warm
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        Item {
                            Layout.fillWidth: true
                        }
                        Button {
                            text: page.sioul.text("ui-cancel")
                            onClicked: ending.close()
                        }
                        Button {
                            objectName: "personEndSave"
                            highlighted: true
                            text: page.sioul.text("person-ends")
                            onClicked: {
                                const answer = JSON.parse(page.sioul.endPerson(ending.person.id, JSON.stringify({ until: endDay.date, folder: ending.folder, take_out: takeOut.checked })) || "{}")
                                if (answer.error) {
                                    ending.problem = answer.error
                                    return
                                }
                                if (answer.saved > 0)
                                    page.sioul.status = page.sioul.textArgs("person-ends-saved", JSON.stringify({ n: answer.saved, path: ending.folder }))
                                ending.close()
                                household.reload()
                                if (personLoader.item)
                                    (personLoader.item as PersonPage).reload()
                            }
                        }
                    }
                }

                FolderDialog {
                    id: handBack

                    onAccepted: ending.folder = page.theme.localPath(handBack.selectedFolder)
                }
            }
        }
    }

    // "This is a person in your household…": one of them, or a new person, with this card; the
    // link asked of the forms' thread, its answer waited for by this token.
    property string cardLinkAsked: ""
    SioulMenu {
        id: cardLink

        property var target: null
        property var choices: []

        Instantiator {
            model: cardLink.choices

            delegate: MenuItem {
                required property var modelData

                text: page.theme.plain(modelData.name)
                // Linked by the forms' thread (`personAct`); its answer said by its token, the
                // household and the card's person read again then (`clientChanged`).
                onTriggered: {
                    page.cardLinkAsked = "contacts-card-link " + cardLink.target.uid + " " + modelData.id
                    page.sioul.personAct(page.cardLinkAsked, "link-card", JSON.stringify({ id: modelData.id, uid: cardLink.target.uid, linked: true }))
                }
            }
            onObjectAdded: (index, object) => cardLink.insertItem(index, object)
            onObjectRemoved: (index, object) => cardLink.removeItem(object)
        }
        MenuSeparator {
            visible: cardLink.choices.length > 0
        }
        MenuItem {
            text: page.sioul.text("person-card-new")
            onTriggered: page.startPerson(cardLink.target.name, cardLink.target.uid, "")
        }
    }

    // "Import…": a vCard or a CSV file, read on this device (contactimport.rs).
    FileDialog {
        id: importFile

        nameFilters: [page.sioul.text("import-file-kinds") + " (*.vcf *.vcard *.csv)"]
        // Its address as chosen: Rust reads a file's (file:///C:/… on Windows too), and a
        // phone's content: address through a copy Android makes for it (chosen.rs).
        onAccepted: page.sioul.importContacts(importFile.selectedFile.toString())
    }

    ConfirmDialog {
        id: bookMove

        property var book: null

        sioul: page.sioul
        theme: page.theme
        onConfirmed: page.moveTo(bookMove.book, true)
    }
}
