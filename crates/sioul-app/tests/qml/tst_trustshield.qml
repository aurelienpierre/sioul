// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The confidence shield of an open message and the signs of usurped and
// unwanted mail (TrustShield.qml, RowSign.qml; the mail rows' design,
// accepted 16 December 2026): the ladder's four steps as a shield that
// fills from its foot, its words its tooltip and, in the full head, beside
// it; struck through with « Non confirmé » after a failed check; never on a
// usurped message; a lock for encrypted mail; the two signs, two shapes on
// two discs, never a picture's opacity. Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml" as App

Item {
    id: root

    width: 400
    height: 200

    App.Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        function text(key) { return key }
        function textWith(key, name, value) { return key + ":" + value }
    }

    Component {
        id: shieldComponent

        App.TrustShield {
            sioul: mock
            theme: testTheme
        }
    }

    Component {
        id: signComponent

        App.RowSign {
            theme: testTheme
        }
    }

    TestCase {
        name: "TrustShield"
        when: windowShown

        function child(item, name) {
            for (let i = 0; i < item.children.length; ++i) {
                const c = item.children[i]
                if (c.objectName === name)
                    return c
                const found = child(c, name)
                if (found !== null)
                    return found
            }
            return null
        }

        function test_the_ladder_s_four_steps() {
            const names = { unknown: "sioul-trust-0", server: "sioul-trust-1", domain: "sioul-trust-2", author: "sioul-trust-3" }
            for (const origin in names) {
                const shield = createTemporaryObject(shieldComponent, root, { origin: origin })
                verify(shield.visible, origin)
                compare(child(shield, "trustShieldMark").iconName, names[origin])
                compare(child(shield, "trustShieldMark").tip, "trust-origin-" + origin, "its words, its tooltip")
                verify(!child(shield, "trustShieldWords").visible, "a mark alone in the minimal head")
            }
            const full = createTemporaryObject(shieldComponent, root, { origin: "domain", words: true })
            verify(child(full, "trustShieldWords").visible)
            compare(child(full, "trustShieldWords").text, "trust-origin-domain")
        }

        function test_a_failed_check_and_usurped_mail() {
            const failed = createTemporaryObject(shieldComponent, root, { origin: "unknown", unconfirmed: "lefevre.example" })
            compare(child(failed, "trustShieldMark").iconName, "sioul-trust-failed")
            verify(child(failed, "trustShieldWords").visible, "what is not ordinary carries its word")
            compare(child(failed, "trustShieldWords").text, "trust-unconfirmed")
            verify(child(failed, "trustShieldMark").tip.indexOf("trust-unconfirmed-why:lefevre.example") >= 0)
            const usurped = createTemporaryObject(shieldComponent, root, { origin: "domain", usurped: true })
            verify(!usurped.visible, "never a confidence mark beside a borrowed name")
            const locked = createTemporaryObject(shieldComponent, root, { origin: "author", encrypted: true })
            verify(child(locked, "trustShieldLock").visible)
            const none = createTemporaryObject(shieldComponent, root, {})
            verify(!none.visible, "nothing known: nothing drawn")
        }

        function test_the_two_signs() {
            const usurped = createTemporaryObject(signComponent, root, { kind: "usurped", size: 24 })
            const spam = createTemporaryObject(signComponent, root, { kind: "spam", size: 24 })
            verify(usurped.visible && spam.visible)
            verify(Qt.colorEqual(usurped.color, testTheme.warm) && Qt.colorEqual(spam.color, testTheme.muted), "two inks")
            verify(usurped.children[0].source.toString().indexOf("view-private") >= 0 && spam.children[0].source.toString().indexOf("mail-mark-junk") >= 0, "two shapes")
            compare(usurped.opacity, 1, "never a picture's opacity")
            const none = createTemporaryObject(signComponent, root, { kind: "" })
            verify(!none.visible)
        }
    }
}
