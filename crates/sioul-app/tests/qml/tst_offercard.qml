// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// An optional feature offered on the Porch (OfferCard.qml; docs/features.md,
// decision 8 of 22 December 2026): shown only while the backend gives an
// offer; « Activer » saves the feature's switch as Settings ▸ Features does
// and puts the card away; « Pas maintenant » puts it away, nothing saved;
// nothing past a phone's 412 points.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 412
    height: 400

    Theme {
        id: phoneTheme

        compact: true
        touch: true
    }

    QtObject {
        id: mock

        property string features: ""
        property var saved: []

        function text(key) { return key }
        function setSetting(key, value) {
            mock.saved = mock.saved.concat([key + "=" + value])
            return ""
        }
    }

    Component {
        id: cardComponent

        OfferCard {
            width: root.width
            sioul: mock
            theme: phoneTheme
        }
    }

    TestCase {
        name: "OfferCard"
        when: windowShown

        function init() {
            mock.saved = []
            mock.features = ""
        }

        function child(item, name) {
            if (item.objectName === name)
                return item
            for (const kid of item.children) {
                const found = child(kid, name)
                if (found)
                    return found
            }
            return null
        }

        function offered() {
            return JSON.stringify({ hidden: { places: ["ui-budgets"], kinds: [], views: [], sections: [], parts: [] }, features: [], offer: { id: "budgets", line: "Budgets is off, and Sioul holds some of its data. Turn it on?" } })
        }

        function test_no_offer_no_card() {
            const card = createTemporaryObject(cardComponent, root)
            verify(!card.visible)
            mock.features = JSON.stringify({ hidden: {}, features: [], offer: null })
            verify(!card.visible)
            mock.features = "{not json"
            verify(!card.visible, "a reading that does not parse offers nothing")
        }

        function test_turn_on_saves_the_switch_and_goes() {
            mock.features = offered()
            const card = createTemporaryObject(cardComponent, root)
            verify(card.visible)
            compare(child(card, "offerSaid").text, "Budgets is off, and Sioul holds some of its data. Turn it on?")
            const on = child(card, "offerOn")
            verify(on.mapToItem(root, 0, 0).x + on.width <= root.width + 0.5, "within 412 points")
            mouseClick(on)
            compare(mock.saved, ["features.budgets=true"])
            verify(!card.visible, "put away")
        }

        function test_not_now_saves_nothing() {
            mock.features = offered()
            const card = createTemporaryObject(cardComponent, root)
            mouseClick(child(card, "offerLater"))
            compare(mock.saved, [])
            verify(!card.visible)
        }
    }
}
