// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The camera of "Read a code" (CodeCamera.qml), its frames stood in: only what
// lies in the aiming frame counts (the person's word of 5 December 2026: the first code
// in the frame "might be something hanging on the table"); the reader's corners
// land where the cropped picture shows them; the codes aimed at are outlined
// and held, nothing more read, until the card asks to read again. The camera
// itself never starts here (the view is hidden). Run by tools/qml-test.sh.

import QtQuick
import QtTest
import "../../qml"

Item {
    id: root

    width: 400
    height: 400

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        function text(key) {
            return key
        }
    }

    Component {
        id: cameraMaker

        CodeCamera {
            width: 400
            height: 400
            visible: false
            sioul: mock
            theme: testTheme
        }
    }

    SignalSpy {
        id: foundSpy

        signalName: "found"
    }

    TestCase {
        name: "CodeCamera"
        when: windowShown

        // A code whose middle is at (u, v) of a 4:3 picture held sideways (as a phone's
        // camera gives it, turned): its corners a small square around it.
        function code(text, u, v) {
            const d = 0.03
            return { text: text, format: "EAN-13", gs1: false, shown: [300, 400], points: [u - d, v - d, u + d, v - d, u + d, v + d, u - d, v + d] }
        }

        function test_only_what_lies_in_the_aiming_frame_counts() {
            const camera = createTemporaryObject(cameraMaker, root)
            foundSpy.target = camera
            foundSpy.clear()
            // The picture, 300 × 400, fills the 400 × 400 view: scaled to 400 × 533, cut evenly above and below.
            const box = camera.boxOf(code("x", 0.5, 0.5))
            fuzzyCompare(box[0], 200 - 0.03 * 400, 0.5)
            fuzzyCompare(box[1], 200 - 0.03 * 533.33, 0.5)
            verify(camera.inAim(box), "the middle: in the frame")
            verify(!camera.inAim(camera.boxOf(code("y", 0.08, 0.5))), "at the left edge: out")
            verify(!camera.inAim(camera.boxOf(code("y", 0.5, 0.2))), "above the frame: out")
            // A frame with a code on the table's edge and one aimed at: only the one aimed at, outlined and held.
            camera.seen([code("table", 0.06, 0.1), code("aimed", 0.5, 0.52)])
            compare(foundSpy.count, 1)
            compare(foundSpy.signalArguments[0][0].map(c => c.text).join(" "), "aimed")
            compare(camera.held.length, 1)
            tryVerify(() => camera.children.some(c => c.objectName === "codeOutline"), 2000, "outlined")
            // Held: the next frames change nothing.
            camera.seen([code("other", 0.5, 0.5)])
            compare(foundSpy.count, 1)
            compare(camera.held[0].text, "aimed")
            // Nothing in the frame: nothing given, nothing held.
            camera.readAgain()
            compare(camera.held.length, 0)
            camera.seen([code("table", 0.06, 0.1)])
            compare(foundSpy.count, 1)
            compare(camera.held.length, 0)
            // Two aimed at: both given, the first chosen.
            camera.seen([code("one", 0.45, 0.5), code("two", 0.6, 0.5)])
            compare(foundSpy.count, 2)
            compare(camera.held.length, 2)
            compare(camera.chosen, 0)
        }

        // Boxes shown one after another: nothing is held; a code held still, or missed in a few
        // frames, is given once, and again once it was away for a while.
        function test_boxes_shown_one_after_another() {
            const camera = createTemporaryObject(cameraMaker, root, { several: true })
            foundSpy.target = camera
            foundSpy.clear()
            const given = () => foundSpy.signalArguments.map(a => a[0].map(c => c.text).join("+")).join(" ")
            camera.seen([code("table", 0.06, 0.1), code("one", 0.5, 0.5)])
            compare(given(), "one")
            compare(camera.held.length, 0)
            compare(camera.given.length, 1, "outlined")
            const now = Date.now()
            const pass = (texts, after) => camera.pass(texts.map(t => code(t, 0.5, 0.5)), now + after)
            pass(["one"], 1000)
            pass(["one"], 3000)
            pass(["one", "two"], 5000)
            compare(given(), "one two")
            pass(["two"], 7000)
            pass(["one", "two"], 8000)
            compare(given(), "one two one", "away for three seconds")
        }
    }
}
