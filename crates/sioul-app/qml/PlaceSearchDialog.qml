// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Chercher un lieu » (places design §4, placesearch.rs): two fields,
// « Quoi » (a name, or « boulangerie ») and « Où » (the town of your first
// place, never its street), and one line saying what is sent and to whom;
// nothing leaves before « Chercher », then one request. Each place found
// with its address, what is true now or « Pas d'horaires ici », and « Déjà
// dans vos contacts » for one a card holds; « Choisir » makes its card in the
// book new contacts go into (said with Undo), or takes the card there
// already, then gives the place to whoever opened the dialog
// (`placeChosen`). Each press has its number: an earlier answer never fills
// a later list. Ways in: « Nouveau ▸ Contact ▸ Chercher un lieu… », the last
// line of a place's suggestions (« Chercher « … » parmi les commerces », or
// « @ »'s), which asks at once with what was typed.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: search

    required property var sioul
    required property var theme
    // "ask", "asking", "answered", "making".
    property string step: "ask"
    property int press: 0
    // What `begin` read: {where, map ("off", "waiting", ""), map_name, offline}.
    property var shown: null
    property var found: []
    property var failed: []
    property bool examples: false
    property string problem: ""
    // Asked at once, once « Où » is read (`begin(what, true)`): the row pressed was the press.
    property bool askNow: false

    // A place chosen: its pointer {contact, address}, its words, its card's key (which opens it).
    signal placeChosen(var place, string words, string key)

    // Opened with « Quoi » typed; `now`: the search asked once « Où » is read, as « Chercher »
    // would (nothing leaves while the map's service is off or waiting: `ask` refuses).
    function begin(what, now) {
        search.askNow = now === true
        search.step = "ask"
        search.found = []
        search.failed = []
        search.problem = ""
        search.shown = null
        whatField.text = (what || "").replace(/^@/, "")
        whereField.text = ""
        search.sioul.placeSearchBegin()
        search.open()
        whatField.forceActiveFocus()
    }

    readonly property bool asks: search.shown !== null && (search.shown.map || "") === ""

    function ask() {
        // A word still being composed by a phone's keyboard, committed as its field gives up the focus.
        scroll.forceActiveFocus()
        if (whatField.text.trim() === "" || !search.asks || search.step === "asking" || search.step === "making")
            return
        search.press += 1
        search.step = "asking"
        search.sioul.searchPlaces(JSON.stringify({ what: whatField.text.trim(), where: whereField.text.trim(), press: search.press }))
    }

    function take(place) {
        search.problem = ""
        if (place.known && place.known !== "") {
            search.placeChosen({ contact: "sioul:contact/" + encodeURIComponent(place.known), address: "" }, [place.name].concat((place.address || "").split("\n")).filter(p => p.trim() !== "").join(", "), place.known_key || "")
            search.close()
            return
        }
        search.step = "making"
        search.sioul.makePlaceCard(JSON.stringify(place), search.press)
    }

    Connections {
        target: search.sioul
        ignoreUnknownSignals: true

        function onPlaceSearchSaid(said) {
            const answer = JSON.parse(said || "{}")
            if (answer.kind === "begin") {
                search.shown = answer
                if (whereField.text === "")
                    whereField.text = answer.where || ""
                if (search.askNow) {
                    search.askNow = false
                    search.ask()
                }
                return
            }
            if (answer.press !== search.press)
                return
            if (answer.kind === "found" && search.step === "asking") {
                search.found = answer.found || []
                search.failed = answer.failed || []
                search.examples = answer.offline === true
                search.step = "answered"
            } else if (answer.kind === "made" && search.step === "making") {
                if (answer.error) {
                    search.problem = answer.error
                    search.step = "answered"
                    return
                }
                search.placeChosen(answer.place, answer.words || "", answer.key || "")
                search.close()
            }
        }
    }

    // Closed before « Où » was read: the search asked with it is asked no more.
    onAboutToHide: search.askNow = false

    objectName: "placeSearch"
    parent: Overlay.overlay
    anchors.centerIn: parent
    width: Math.min(560, (parent ? search.roomWidth : 560) - 2 * search.theme.gap)
    height: Math.min(implicitHeight, (parent ? search.roomHeight : 800) - 2 * search.theme.gap)
    modal: true
    title: search.sioul.text("place-search-title")

    header: DialogHead {
        sioul: search.sioul
        theme: search.theme
        title: search.title
        closes: false
    }

    ScrollView {
        id: scroll

        anchors.fill: parent
        contentWidth: availableWidth

        ColumnLayout {
            width: scroll.availableWidth
            spacing: 8

            GridLayout {
                Layout.fillWidth: true
                columns: 2
                columnSpacing: 8
                rowSpacing: 6

                Label {
                    text: search.sioul.text("place-search-what")
                    color: search.theme.muted
                }
                TextField {
                    id: whatField

                    objectName: "placeSearchWhat"
                    Layout.fillWidth: true
                    enabled: search.step !== "asking" && search.step !== "making"
                    Accessible.name: search.sioul.text("place-search-what")
                    onAccepted: search.ask()
                    onTextEdited: search.step = search.step === "answered" ? "ask" : search.step
                }
                Label {
                    text: search.sioul.text("place-search-where")
                    color: search.theme.muted
                }
                TextField {
                    id: whereField

                    objectName: "placeSearchWhere"
                    Layout.fillWidth: true
                    enabled: search.step !== "asking" && search.step !== "making"
                    Accessible.name: search.sioul.text("place-search-where")
                    onAccepted: search.ask()
                    onTextEdited: search.step = search.step === "answered" ? "ask" : search.step
                }
            }
            // What goes, and to whom; or why nothing can.
            Label {
                objectName: "placeSearchSends"
                Layout.fillWidth: true
                text: search.shown === null ? "" : search.shown.map === "off" ? search.sioul.text("hours-lookup-map-off") : search.shown.map === "waiting" ? search.sioul.text("hours-lookup-map-waiting") : search.sioul.textWith("place-search-sends", "map", search.shown.map_name || "")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 12
                color: search.theme.muted
            }
            BusyIndicator {
                visible: search.step === "asking" || search.step === "making"
                running: visible
                implicitWidth: 24
                implicitHeight: 24
            }
            Label {
                visible: search.examples && search.step === "answered"
                Layout.fillWidth: true
                text: search.sioul.text("hours-lookup-offline")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.pixelSize: 12
                color: search.theme.muted
            }
            Label {
                objectName: "placeSearchNone"
                visible: search.step === "answered" && search.found.length === 0 && search.failed.length === 0
                Layout.fillWidth: true
                text: search.sioul.text("hours-lookup-none")
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: search.theme.text
            }
            Repeater {
                model: search.step === "answered" || search.step === "making" ? search.found : []

                delegate: RowLayout {
                    id: row

                    required property var modelData
                    required property int index

                    objectName: "placeSearchRow" + row.index
                    Layout.fillWidth: true
                    spacing: 8

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2

                        Label {
                            Layout.fillWidth: true
                            text: row.modelData.name
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            font.weight: Font.DemiBold
                            color: search.theme.text
                        }
                        Label {
                            visible: row.modelData.address !== ""
                            Layout.fillWidth: true
                            text: row.modelData.address.replace(/\n/g, ", ")
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: search.theme.muted
                        }
                        // What is true now, else the hours are not there; a card holding it named.
                        Label {
                            Layout.fillWidth: true
                            text: (row.modelData.hours === "" ? search.sioul.text("hours-lookup-no-hours") : row.modelData.now) + (row.modelData.known !== "" ? " · " + search.sioul.text("place-search-known") : "")
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: search.theme.muted
                        }
                    }
                    Button {
                        objectName: "placeSearchPick" + row.index
                        enabled: search.step === "answered"
                        text: search.sioul.text("place-search-pick")
                        Accessible.name: search.sioul.textWith("hours-lookup-pick-name", "name", row.modelData.name)
                        onClicked: search.take(row.modelData)
                    }
                }
            }
            Repeater {
                model: search.step === "answered" ? search.failed : []

                delegate: Label {
                    required property string modelData

                    Layout.fillWidth: true
                    text: modelData
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: search.theme.warm
                }
            }
            Label {
                visible: search.found.length > 0 && search.step === "answered"
                Layout.fillWidth: true
                text: search.sioul.text("hours-map-credit")
                textFormat: Text.PlainText
                font.pixelSize: 12
                color: search.theme.muted
            }
            // No hours in any answer: Google's page, on a press alone.
            MapsElsewhere {
                objectName: "placeSearchElsewhere"
                visible: search.step === "answered" && !search.examples && !search.found.some(place => place.hours !== "")
                Layout.fillWidth: true
                sioul: search.sioul
                theme: search.theme
                what: whatField.text
                where: whereField.text
            }
            Label {
                visible: search.problem !== ""
                Layout.fillWidth: true
                text: search.problem
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: search.theme.warm
            }
        }
    }

    footer: DialogFoot {
        sioul: search.sioul
        theme: search.theme
        mainName: "placeSearchGo"
        mainText: search.sioul.text("place-search-go")
        mainEnabled: whatField.text.trim() !== "" && search.asks && search.step !== "asking" && search.step !== "making"
        onAccepted: search.ask()
        onRejected: search.close()
    }
}
