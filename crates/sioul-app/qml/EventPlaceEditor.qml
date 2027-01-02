// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// An event's place, under its pill (the event card's design, part 3): the
// whole address, written here where it is yours, with the addresses
// suggested as it is typed; « Carte » and « Itinéraire »; the map once it
// was asked. Nothing is asked of a server before a press. Where it is not
// yours to change, the address whole and last one line of why.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

Popup {
    id: editor

    // Sioul's backend (backend.rs): its words in your language and what it does.
    required property var sioul
    // The window's colours, sizes and fonts (Theme.qml).
    required property var theme
    // Its place and its agenda ("account/id"), as its card reads them.
    property string location: ""
    property string calendar: ""
    property bool writable: true
    property string why: ""
    // Changed in the event's form (a meeting you organize).
    property bool formOffered: false
    // The map: "", "asking", "found" or "missing", its point, and what is said of it.
    property string mapState: ""
    property var point: null
    property string mapSaid: ""
    property string title: ""
    // The addresses suggested for what is typed, and the one Up and Down are on.
    property var suggestions: []
    property int at: -1
    property string suggestSaid: ""
    // « Carte » and « Itinéraire » offered (an event's); a task's editor shows the place alone.
    property bool mapOffered: true
    // An event's place (a task's: false): the person's places by label are written by their id.
    property bool forEvent: true
    // A task's: a place is set, in words or not (« with a computer » has none), which « Anywhere »
    // takes off; and another of the person's own places alone, `held` those it has already.
    property bool placed: false
    property bool ownOnly: false
    property var held: []

    // Whose place it is, and whose it was as the editor opened, with the place then: what is
    // written is for that one alone, and only what was typed over that place. An editor opened and
    // left as it was writes nothing, whatever the card shows or reads meanwhile.
    property var whose: undefined
    property var askedOf: undefined
    property string was: ""

    // The place written, with its point when a suggested address was chosen ("" else).
    signal placeWritten(string place, string geo)
    // A place named with « @ » chosen (places §2.3): its pointer and its address as the words.
    signal pointerChosen(var place, string words)
    signal mapAsked
    signal directionsAsked
    signal formAsked

    function ask(pill) {
        editor.parent = pill
        editor.y = pill.height
        editor.askedOf = editor.whose
        editor.was = editor.location
        field.text = editor.was
        editor.suggestions = editor.was === "" ? editor.own() : []
        editor.open()
        // One more place of the person's own: nothing is typed, the keys go to the lines.
        if (editor.ownOnly)
            Qt.callLater(() => editor.goTo(0))
        else if (editor.writable && editor.location === "")
            field.forceActiveFocus()
    }

    // With nothing typed, a task's editor lists the person's own places and « with a computer ».
    function own() {
        if (editor.forEvent || !editor.writable || typeof editor.sioul.placesNamed !== "function")
            return []
        const named = JSON.parse(editor.sioul.placesNamed("", false) || "[]").filter(c => editor.held.indexOf((c.place.mine || [])[0]) < 0)
        const off = editor.placed && !editor.ownOnly ? [{ label: editor.sioul.text("task-place-anywhere"), off: true }] : []
        return off.concat(named.slice(0, 12).map(c => ({ label: c.address !== "" ? c.name + " · " + c.address : c.name, value: c.address, pointer: c.place })))
    }

    function goTo(index) {
        const line = lines.itemAt(index)
        if (line)
            line.forceActiveFocus()
    }

    function commit() {
        const typed = field.text.trim()
        if (!editor.writable || editor.askedOf !== editor.whose || typed === editor.was || typed === editor.location)
            return
        editor.was = typed
        editor.placeWritten(typed, "")
    }

    function choose(found) {
        // The last line (typed words, or « @ »): the shops' search on its own dialog, asked at
        // this press with what is typed and the home's town; its pick sets the place (places §4).
        if (found.search === true) {
            editor.suggestions = []
            const asked = field.text.trim().replace(/^@/, "")
            // Made while this editor is open: a dialog made inside a closed popup has no window
            // to open over (its `Overlay.overlay` is null), and never showed.
            const dialog = placeSearch.now() as PlaceSearchDialog
            // What is typed for the search is no place: closing writes nothing.
            field.text = editor.was
            editor.close()
            dialog.begin(asked, true)
            return
        }
        // A place of the person's with no address has no words of its own.
        field.text = found.off === true ? "" : found.value || (found.pointer !== undefined ? "" : found.label)
        editor.suggestions = []
        // Written here: closing has nothing more to write.
        editor.was = field.text.trim()
        if (found.off === true) {
            editor.placeWritten("", "")
            editor.close()
            return
        }
        if (found.pointer !== undefined) {
            editor.pointerChosen(found.pointer, field.text.trim())
            if (field.text === "")
                editor.close()
            return
        }
        if (found.lat !== undefined && typeof editor.sioul.keepPoint === "function")
            editor.sioul.keepPoint(found.label, found.lat, found.lon)
        editor.placeWritten(field.text.trim(), found.lat !== undefined ? found.lat.toFixed(6) + ";" + found.lon.toFixed(6) : "")
    }

    objectName: "eventPlaceEditor"
    padding: 10
    margins: editor.theme.cardPadding
    onClosed: editor.commit()
    background: PopupGround {
        theme: editor.theme
    }

    ColumnLayout {
        width: parent.width
        spacing: 6

        TextField {
            id: field

            objectName: "eventPlace"
            visible: editor.writable && !editor.ownOnly
            Layout.fillWidth: true
            placeholderText: editor.sioul.text("event-where")
            Accessible.name: editor.sioul.text("event-where")
            onTextEdited: pause.restart()
            onAccepted: {
                if (editor.at >= 0 && editor.at < editor.suggestions.length)
                    editor.choose(editor.suggestions[editor.at])
                editor.close()
            }
            Keys.onDownPressed: editor.at = Math.min(editor.suggestions.length - 1, editor.at + 1)
            Keys.onUpPressed: editor.at = Math.max(-1, editor.at - 1)

            // After 300 ms without typing: the places used before, then the service's (Agenda ⚙).
            Timer {
                id: pause

                interval: 300
                onTriggered: {
                    const typed = field.text.trim()
                    // « @ »: the person's places, then the cards with an address, from what is loaded;
                    // a card with two addresses, two lines; nothing asked of a server (places §2.3).
                    if (typed.startsWith("@")) {
                        const named = typeof editor.sioul.placesNamed === "function" ? JSON.parse(editor.sioul.placesNamed(typed.slice(1), editor.forEvent) || "[]") : []
                        editor.suggestions = named.slice(0, 8).map(c => ({ label: c.address !== "" ? c.name + " · " + c.address : c.name, value: c.address, pointer: c.place }))
                            .concat(editor.writable && typeof editor.sioul.searchPlaces === "function" ? [{ label: editor.sioul.text("place-search-line"), search: true }] : [])
                        editor.at = named.length > 0 ? 0 : -1
                        return
                    }
                    if (typed.length < 2) {
                        editor.suggestions = typed === "" ? editor.own() : []
                        return
                    }
                    if (typed.length >= 3 && editor.suggestSaid === "" && editor.sioul.suggestsAddresses() && editor.sioul.firstTime("suggest"))
                        editor.suggestSaid = editor.sioul.textWith("suggest-said", "service", editor.sioul.addressService())
                    editor.sioul.suggestAddresses(typed, editor.calendar)
                }
            }
            Connections {
                target: editor.sioul
                ignoreUnknownSignals: true

                // Your cards that hold a place and whose name starts with what is typed (shops
                // included; from what is loaded, nothing asked of a server), then your places, the
                // places used before and the service's addresses, each once; last, the shops'
                // search for what is typed, asked only on its press (places §2.3, §4).
                function onAddressesSuggested(typed, suggested) {
                    if (!editor.visible || typed !== field.text.trim())
                        return
                    const read = JSON.parse(suggested || "{}")
                    const cards = typeof editor.sioul.placesNamed === "function" ? JSON.parse(editor.sioul.placesNamed(typed, editor.forEvent) || "[]").slice(0, 5).map(c => ({ label: c.address !== "" ? c.name + " · " + c.address : c.name, value: c.address, pointer: c.place })) : []
                    const all = cards.concat((read.mine || []).map(m => ({ label: m.label, value: m.value }))).concat((read.used || []).map(label => ({ label: label }))).concat(read.found || [])
                    // Two cards at one address are two places, each named: only what is no card is once by its address.
                    const named = all.map(o => (o.pointer !== undefined ? o.label : o.value || o.label).toLowerCase())
                    const held = cards.map(c => (c.value || "").toLowerCase()).filter(a => a !== "")
                    const search = editor.writable && typeof editor.sioul.searchPlaces === "function" ? [{ label: editor.sioul.textWith("place-search-typed", "what", typed), search: true }] : []
                    editor.suggestions = all.filter((o, i) => named.indexOf(named[i]) === i && (o.pointer !== undefined || held.indexOf(named[i]) < 0)).slice(0, 6).concat(search)
                    editor.at = -1
                }
            }
        }
        Repeater {
            id: lines

            model: editor.suggestions

            delegate: ItemDelegate {
                id: suggestion

                required property var modelData
                required property int index

                objectName: "eventPlaceSuggestion"
                focusPolicy: editor.ownOnly ? Qt.StrongFocus : Qt.NoFocus
                highlighted: editor.ownOnly ? suggestion.activeFocus : suggestion.index === editor.at
                Layout.fillWidth: true
                text: editor.theme.plain(suggestion.modelData.label)
                icon.name: suggestion.modelData.search === true ? "edit-find" : suggestion.modelData.off === true ? "edit-delete-remove" : !editor.forEvent && ((suggestion.modelData.pointer || {}).mine || []).length > 0 ? "mark-location" : suggestion.modelData.pointer !== undefined ? "contact-new" : suggestion.modelData.lat !== undefined ? "mark-location" : "document-open-recent"
                onClicked: editor.choose(suggestion.modelData)
                Keys.onDownPressed: editor.goTo(suggestion.index + 1)
                Keys.onUpPressed: editor.goTo(suggestion.index - 1)
                Keys.onReturnPressed: suggestion.click()
                Keys.onEnterPressed: suggestion.click()
            }
        }
        Label {
            visible: editor.suggestSaid !== ""
            Layout.fillWidth: true
            text: editor.suggestSaid
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.pixelSize: 13
            color: editor.theme.muted
        }
        CopyText {
            objectName: "eventCardLocation"
            visible: !editor.writable
            Layout.fillWidth: true
            sioul: editor.sioul
            theme: editor.theme
            kind: "address"
            text: editor.location
            wrapMode: TextEdit.Wrap
        }
        Flow {
            visible: editor.location !== "" && editor.mapOffered
            Layout.fillWidth: true
            spacing: 8

            Button {
                objectName: "eventCardMap"
                visible: editor.mapState === ""
                flat: true
                icon.name: "mark-location"
                text: editor.sioul.text("map-show")
                onClicked: editor.mapAsked()
            }
            Button {
                objectName: "eventPlaceDirections"
                flat: true
                icon.name: "go-next"
                text: editor.sioul.text("map-directions")
                onClicked: editor.directionsAsked()
            }
            Button {
                objectName: "eventPlaceForm"
                visible: editor.formOffered
                flat: true
                icon.name: "document-edit"
                text: editor.sioul.text("ui-edit")
                onClicked: {
                    editor.close()
                    editor.formAsked()
                }
            }
        }
        Label {
            objectName: "eventCardMapSaid"
            visible: text !== ""
            Layout.fillWidth: true
            text: editor.mapState === "asking" ? [editor.mapSaid, editor.sioul.text("map-finding")].filter(t => t !== "").join(" ") : editor.mapState === "missing" ? editor.sioul.text("map-not-found") : editor.mapState === "found" ? editor.mapSaid : ""
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.pixelSize: 13
            color: editor.theme.muted
        }
        // A small map of its point, its tiles through this device's relay from the tile server
        // set (OpenStreetMap's); drawn once the relay runs (its address read when the point is found).
        Loader {
            id: eventMap

            objectName: "eventCardMapView"
            readonly property string tiles: editor.mapState === "found" && typeof editor.sioul.mapTiles === "function" ? editor.sioul.mapTiles() : ""
            active: editor.mapState === "found" && editor.point !== null && eventMap.tiles !== ""
            visible: active
            Layout.fillWidth: true
            Layout.preferredHeight: 200

            sourceComponent: Component {
                ContactMap {
                    theme: editor.theme
                    tiles: eventMap.tiles
                    still: true
                    zoomOne: 16
                    attribution: editor.sioul.text("map-attribution")
                    pins: editor.point ? [{ key: "event", name: editor.title, address: editor.location, lat: editor.point.lat, lon: editor.point.lon }] : []
                }
            }
        }
        Label {
            visible: !editor.writable && editor.why !== ""
            objectName: "eventPlaceWhy"
            Layout.fillWidth: true
            text: editor.why
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.pixelSize: 13
            color: editor.theme.muted
        }
    }

    // « Chercher un lieu » from the last line of the suggestions: the place picked becomes this place (places §4).
    Later {
        id: placeSearch

        sourceComponent: Component {
            PlaceSearchDialog {
                sioul: editor.sioul
                theme: editor.theme
                onPlaceChosen: (place, words, key) => {
                    if (editor.askedOf === editor.whose)
                        editor.pointerChosen(place, words)
                }
            }
        }
    }
}
