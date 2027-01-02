// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The card of a file a site offers and the picker of whose file it goes in
// (DownloadCard.qml, ClientPicker.qml), in the French the window really shows
// (crates/sioul-core/locales/fr/sioul.ftl) and in its own style
// (qml-test: styled), at a phone's width (360) in text twice its size:
// nothing wider than the card, no word of a button, a place or the folders'
// box cut, Save in view.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    ApplicationWindow {
        id: win

        readonly property var theme: testTheme

        width: 360
        height: 760
        visible: true
        font.pixelSize: 28
    }

    Theme {
        id: testTheme

        compact: true
    }

    DownloadsStandIn {
        id: mock

        words: root.words
    }

    property var words: ({})

    SiteDownloads {
        id: downloads

        parent: win.contentItem
        anchors.fill: parent
        sioul: mock
        theme: testTheme
    }

    TestCase {
        name: "DownloadsWidth"
        when: windowShown

        function walk(item, test, found) {
            if (!item || item.visible === false)
                return found
            if (test(item))
                found.push(item)
            for (const kid of item.children || [])
                walk(kid, test, found)
            return found
        }
        function named(name) {
            return walk(win.Overlay.overlay, i => i.objectName === name, [])[0]
        }
        // Everything shown under `inside` lies within its width, and every Label whole or wrapped.
        function fits(inside, what) {
            for (const item of walk(inside, i => i.width > 0 && i.height > 0, [])) {
                const x = item.mapToItem(inside, 0, 0).x
                verify(x >= -1 && x + item.width <= inside.width + 1, what + ": " + (item.objectName || item) + " from " + x + ", " + item.width + " wide, in " + inside.width)
                if (item.truncated === true)
                    fail(what + ": cut, « " + item.text + " »")
            }
        }

        function initTestCase() {
            const file = new XMLHttpRequest()
            file.open("GET", Qt.resolvedUrl("../../../sioul-core/locales/fr/sioul.ftl"), false)
            file.send()
            const words = {}
            for (const line of file.responseText.split("\n")) {
                const at = /^([a-z0-9-]+) = (.*)$/.exec(line)
                if (at)
                    words[at[1]] = at[2]
            }
            root.words = words
            compare(words["download-place-client"], "Le dossier d’un client", "the French read")
        }

        function test_the_card_and_its_picker_fit_a_phone_in_large_french() {
            downloads.offer(mock.request("releve.pdf"), { id: "bank", name: "Banque" }, "https://files.example.org/", null)
            tryVerify(() => downloads.card !== null && downloads.card.opened)
            downloads.card.place = "client"
            tryVerify(() => named("downloadClient") !== undefined)
            waitForRendering(downloads.card.contentItem, 2000)
            compare(named("downloadClient").text, "Choisir le client…")
            fits(downloads.card.contentItem, "the card")
            named("downloadClient").clicked()
            tryVerify(() => named("clientPickQuery") !== undefined)
            tryVerify(() => named("clientPick") !== undefined)
            waitForRendering(win.contentItem, 300)
            fits(walk(win.Overlay.overlay, i => i.objectName === "clientPickQuery", [])[0].parent, "the picker")
            named("clientPick").clicked()
            tryVerify(() => named("downloadClientFolder") !== undefined)
            waitForRendering(downloads.card.contentItem, 300)
            compare(named("downloadClient").Accessible.name, "Client\u202f: Zoé Exemple")
            fits(downloads.card.contentItem, "the card, a client chosen")
            const save = named("downloadSave")
            const y = save.mapToItem(win.Overlay.overlay, 0, 0).y
            verify(y > 0 && y + save.height <= win.height, "Save in view: " + y)
            downloads.card.cancel()
        }
    }
}
