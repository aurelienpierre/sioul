// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// « Chercher un lieu » (PlaceSearchDialog.qml, places design §4) on a
// stand-in for Sioul: « Où » filled with the home's town; only « Quoi »,
// « Où » and the press's number sent, once a press; an earlier press's
// answer never fills a later list; « Déjà dans vos contacts » takes that
// card and makes none; a new place's card made, then given to whoever
// opened the dialog; nothing asked while the map's service is off. Fiction
// only. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 860

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        property string map: ""
        property var asked: []
        property var made: []

        signal placeSearchSaid(string said)

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
        function placeSearchBegin() {
            Qt.callLater(() => mock.placeSearchSaid(JSON.stringify({ kind: "begin", where: "Exempleville", map: mock.map, map_name: "OpenStreetMap", offline: false })))
        }
        function searchPlaces(asked) {
            mock.asked = mock.asked.concat([JSON.parse(asked)])
        }
        function makePlaceCard(place, press) {
            mock.made = mock.made.concat([{ place: JSON.parse(place), press: press }])
        }
    }

    PlaceSearchDialog {
        id: search

        sioul: mock
        theme: testTheme
    }

    property var chosen: []
    Connections {
        target: search

        function onPlaceChosen(place, words, key) {
            root.chosen = root.chosen.concat([{ place: place, words: words, key: key }])
        }
    }

    function answer(press, found) {
        mock.placeSearchSaid(JSON.stringify({ kind: "found", press: press, found: found, failed: [] }))
    }

    readonly property var bakery: ({ name: "Zz Boulangerie", address: "3 Rue Haute\n99999 Exempleville", hours: "Tu-Sa 07:00-19:30", now: "hours-open", known: "", reference: "W1", lat: 45.1, lon: 4.2 })
    readonly property var fournil: ({ name: "Zz Fournil", address: "Quai Bas", hours: "", now: "", known: "c-fournil", known_key: "/book/c-fournil.vcf", reference: "N2" })

    TestCase {
        name: "PlaceSearch"
        when: windowShown

        function init() {
            mock.map = ""
            mock.asked = []
            mock.made = []
            root.chosen = []
        }

        function cleanup() {
            search.close()
        }

        function field(name) {
            return findChild(search.contentItem, name)
        }

        function test_only_the_two_fields_are_sent_once_a_press() {
            search.begin("@boul")
            tryCompare(field("placeSearchWhere"), "text", "Exempleville")
            compare(field("placeSearchWhat").text, "boul", "the « @ » left out")
            verify(field("placeSearchSends").text.indexOf("place-search-sends") === 0)
            search.ask()
            search.ask()
            compare(mock.asked.length, 1, "one request while it is asked")
            compare(Object.keys(mock.asked[0]).sort(), ["press", "what", "where"])
            compare(mock.asked[0].what, "boul")
            compare(mock.asked[0].where, "Exempleville")
        }

        function test_an_earlier_press_never_fills_a_later_list() {
            search.begin("boulangerie")
            tryCompare(field("placeSearchWhere"), "text", "Exempleville")
            search.ask()
            const first = search.press
            root.answer(first - 1, [root.bakery])
            compare(search.step, "asking")
            root.answer(first, [root.bakery, root.fournil])
            compare(search.step, "answered")
            compare(search.found.length, 2)
        }

        function test_a_known_place_takes_its_card() {
            search.begin("fournil")
            tryCompare(field("placeSearchWhere"), "text", "Exempleville")
            search.ask()
            root.answer(search.press, [root.fournil])
            search.take(root.fournil)
            compare(mock.made.length, 0, "no card made")
            compare(root.chosen.length, 1)
            compare(root.chosen[0].place.contact, "sioul:contact/c-fournil")
            compare(root.chosen[0].words, "Zz Fournil, Quai Bas")
            compare(root.chosen[0].key, "/book/c-fournil.vcf")
            verify(!search.visible)
        }

        function test_a_new_place_makes_its_card_then_is_given() {
            search.begin("boulangerie")
            tryCompare(field("placeSearchWhere"), "text", "Exempleville")
            search.ask()
            root.answer(search.press, [root.bakery])
            search.take(root.bakery)
            compare(mock.made.length, 1)
            compare(mock.made[0].place.name, "Zz Boulangerie")
            compare(search.step, "making")
            mock.placeSearchSaid(JSON.stringify({ kind: "made", press: search.press, place: { contact: "sioul:contact/zz-new", address: "" }, words: "Zz Boulangerie, 3 Rue Haute, 99999 Exempleville", uid: "zz-new", key: "/book/zz-new.vcf" }))
            compare(root.chosen.length, 1)
            compare(root.chosen[0].key, "/book/zz-new.vcf")
            verify(!search.visible)
        }

        // Opened from a place's last row: asked at once, once « Où » is read, one search; while
        // the map's service is off nothing leaves and nothing is kept to ask later; opened
        // otherwise, it waits for « Chercher ».
        function test_begin_asked_at_once_sends_one_search_and_none_while_the_map_is_off() {
            search.begin("Zz Grand Magasin", true)
            tryVerify(() => mock.asked.length === 1, 2000)
            compare(mock.asked[0].what, "Zz Grand Magasin")
            compare(mock.asked[0].where, "Exempleville")
            compare(search.step, "asking")
            wait(50)
            compare(mock.asked.length, 1, "once")
            search.close()
            mock.map = "off"
            mock.asked = []
            search.begin("Zz Grand Magasin", true)
            tryCompare(field("placeSearchSends"), "text", "hours-lookup-map-off")
            wait(50)
            compare(mock.asked.length, 0, "nothing while the map is off")
            verify(!search.askNow, "the wish dropped: nothing asked later by itself")
            search.close()
            mock.map = ""
            search.begin("Zz Grand Magasin", true)
            search.close()
            wait(50)
            compare(mock.asked.length, 0, "closed before « Où » was read: nothing asked")
            search.begin("boulangerie")
            tryCompare(field("placeSearchWhere"), "text", "Exempleville")
            wait(50)
            compare(mock.asked.length, 0, "opened without the row: waits for « Chercher »")
        }

        // No hours in any answer: Google's page, with the two fields' words.
        function test_without_hours_google_s_page_is_offered() {
            search.begin("boulangerie")
            tryCompare(field("placeSearchWhere"), "text", "Exempleville")
            verify(!field("placeSearchElsewhere").visible)
            search.ask()
            root.answer(search.press, [])
            tryVerify(() => field("placeSearchElsewhere").visible, 2000)
            compare(field("placeSearchElsewhere").words, "boulangerie, Exempleville")
        }

        function test_nothing_is_asked_while_the_map_is_off() {
            mock.map = "off"
            search.begin("boulangerie")
            tryCompare(field("placeSearchSends"), "text", "hours-lookup-map-off")
            const go = findChild(search.footer, "placeSearchGo")
            verify(go !== null && !go.enabled)
            search.ask()
            compare(mock.asked.length, 0)
        }
    }
}
