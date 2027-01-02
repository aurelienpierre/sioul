// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// "Read a code" (docs/supplies.md, "Codes"): a barcode or a QR code read once,
// in a modal card. On a phone, the camera (CodeCamera.qml, made only while the
// card is open, so that the camera is never on otherwise), with the torch and
// the zoom; asked of Android only by this press. A refused camera gets one
// calm line and "Open an image", never a push towards Android's settings.
// Everywhere, an image: opened, dropped on the card, or pasted (a screenshot
// of a supplier's page). ZXing-C++ reads it (cpp/codereader.cpp) on a thread
// of its own, a busy sign showing meanwhile; what the code fills is Rust's
// (`supplies::code_read`).
//
// Nothing is taken without the person (the person's words of 5 December 2026, after
// a trial: "the camera app is closing straight away after it caught 'something'
// without reporting what was found"): each code found is said under the view in
// words (`supplies::codes_said`: "A barcode (EAN-13): 3 760 123 456 784, a number
// only", "A medicine's code: use by 31 March 2028, batch AB12 (and its product
// number)"), outlined in the view, and the card waits: Use it (Enter) fills the
// product's card, which says what it filled, with Undo; for a product's code Sioul does not
// know yet, it also asks the public bases at once (still only on that press, its help saying
// what is sent); Read again goes on looking. Several codes: each listed, one chosen (the arrows and
// Enter, or a tap), or all of them taken as boxes to come in (`all`). The camera counts only what
// lies in its aiming frame.
//
// Several boxes (`several`, docs/supplies.md, "Several boxes"): each code is given as it is read
// (`all`), with no choice to make, since nothing is written before the boxes' own rows are; the
// camera stays open until the person closes the card, which says how many codes it read and what
// was done of the last. An image, or several, gives all of its codes, and the card closes once the
// last is read; it stays open when some had no code, and says how many. Closed before, it still
// gives the codes of the images chosen for boxes.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import QtQuick.Layouts
import com.aurelienpierre.sioul

SafeDialog {
    id: scan

    required property var sioul
    required property var theme
    // The camera on a phone; an image alone on a computer.
    property bool camera: Qt.platform.os === "android"
    // What went wrong, said in one line ("No code found in this image.").
    property string problem: ""
    // The camera refused by Android: one calm line, and "Open an image".
    property bool refused: false
    // The codes found and waiting for the person's choice, each with its words (`line`,
    // `can_look_up`); the one chosen.
    property var codes: []
    property int chosen: 0
    readonly property var chosenCode: scan.codes.length > 0 ? scan.codes[Math.min(scan.chosen, scan.codes.length - 1)] : null

    // The code used, as the reader gave it ([one], {text, raw, symbology, format, gs1}); and
    // whether the person asked to look it up too.
    signal read(var codes, bool lookUp)
    // Codes taken together as boxes to come in, each as the reader gave it.
    signal all(var codes)
    // Whether what opened it takes several at once (`all`): « Tous les codes » is offered.
    property bool takesAll: false

    // Boxes read one after another; how many codes so far, and what was done of the last ones.
    property bool several: false
    property int count: 0
    property string line: ""

    // The images being read, in their order (the reader's own): each with how the card was opened
    // when it was chosen. How many of them had no code; how many times the card was opened.
    property var asked: []
    readonly property alias images: reader
    property int without: 0
    property int times: 0

    function begin(several) {
        scan.times += 1
        scan.without = 0
        scan.several = several === true
        scan.count = 0
        scan.line = ""
        scan.problem = ""
        scan.refused = false
        scan.codes = []
        scan.chosen = 0
        scan.open()
    }

    // Codes found (the camera's, in its aiming frame; an image's): said in words, and the card waits.
    function found(codes) {
        if (!scan.opened || codes.length === 0)
            return
        if (scan.several) {
            scan.count += codes.length
            scan.problem = ""
            scan.all(codes)
            return
        }
        const said = typeof scan.sioul.supplyCodesSaid === "function" ? JSON.parse(scan.sioul.supplyCodesSaid(JSON.stringify(codes.map(code => scan.bare(code)))) || "[]") : []
        scan.codes = codes.map((code, i) => Object.assign({}, code, said[i] || { line: code.text, can_look_up: false }))
        scan.chosen = 0
        scan.problem = ""
    }

    // An image's codes; none found said in one line.
    function fromImage(codes) {
        if (codes.length === 0) {
            scan.problem = scan.sioul.text("supplies-code-none")
            return
        }
        scan.found(codes)
    }

    // Images chosen, dropped or pasted, read one after another.
    function readImages(urls) {
        scan.problem = ""
        scan.without = 0
        scan.asked = scan.asked.concat(urls.map(() => ({ several: scan.several, times: scan.times })))
        for (const url of urls)
            reader.readImage(url)
    }

    // The codes of the image read next.
    function imageRead(codes) {
        const from = scan.asked[0]
        scan.asked = scan.asked.slice(1)
        const here = scan.opened && from !== undefined && from.times === scan.times
        if (from === undefined || !from.several) {
            if (here)
                scan.fromImage(codes)
            return
        }
        if (codes.length > 0 && here)
            scan.found(codes)
        else if (codes.length > 0)
            scan.all(codes)
        else if (here)
            scan.without += 1
        // The last one: their boxes are on the page, unless one had no code.
        if (!here || scan.asked.length > 0)
            return
        if (scan.without > 0)
            scan.problem = scan.without === 1 && scan.count === 0 ? scan.sioul.text("supplies-code-none") : scan.sioul.textCounted("boxes-images-none", scan.without)
        else if (!scan.camera)
            scan.close()
    }

    // A code without its pictures nor its place.
    function bare(code) {
        return { text: code.text, raw: code.raw || "", symbology: code.symbology || "", format: code.format, gs1: code.gs1 === true }
    }

    // Every code found taken as a box to come in.
    function takeAll() {
        scan.all(scan.codes)
        scan.close()
    }

    // One code chosen (a tap, the arrows), outlined thicker in the view.
    function choose(index) {
        if (scan.codes.length === 0)
            return
        scan.chosen = Math.max(0, Math.min(scan.codes.length - 1, index))
        const camera = cameraView.item as CodeCamera
        if (camera)
            camera.chosen = scan.chosen
    }

    // "Use it" (Enter): the chosen code given, and the card closes. A product's code that may be
    // looked up (`can_look_up`: never a shop's, a book's or a medicine's) is looked up at once when
    // Sioul does not know the product yet (SuppliesPage.qml, `codeHeard`): the scan is the press.
    function use() {
        const code = scan.chosenCode
        if (!code)
            return
        scan.read([scan.bare(code)], code.can_look_up === true)
        scan.close()
    }

    // "Read again": the list gone, the camera looking again.
    function again() {
        scan.codes = []
        scan.chosen = 0
        scan.problem = ""
        const camera = cameraView.item as CodeCamera
        if (camera)
            camera.readAgain()
    }

    function openImage() {
        picker.open()
    }

    function paste() {
        scan.problem = ""
        scan.without = 0
        scan.asked = scan.asked.concat([{ several: scan.several, times: scan.times }])
        reader.readClipboard()
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(520, (parent ? scan.roomWidth : 520) - 2 * scan.theme.gap)
    height: Math.min(implicitHeight, (parent ? scan.roomHeight : 760) - 2 * scan.theme.gap)
    title: scan.sioul.text(scan.several ? "boxes-several" : "supplies-code-title")

    // Ctrl+V pastes an image on the card, never while a field has the keys.
    EditingShortcut {
        wanted: scan.opened
        sequences: [StandardKey.Paste]
        onActivated: scan.paste()
    }
    // The codes found: Up and Down choose, Enter uses the chosen one.
    Shortcut {
        enabled: scan.opened && scan.codes.length > 1
        sequences: ["Up"]
        onActivated: scan.choose(scan.chosen - 1)
    }
    Shortcut {
        enabled: scan.opened && scan.codes.length > 1
        sequences: ["Down"]
        onActivated: scan.choose(scan.chosen + 1)
    }
    Shortcut {
        enabled: scan.opened && scan.codes.length > 0
        sequences: ["Return", "Enter"]
        onActivated: scan.use(false)
    }

    CodeReader {
        id: reader

        // An image's codes, read off the window's thread.
        onImageRead: codes => scan.imageRead(codes)
    }

    header: DialogHead {
        sioul: scan.sioul
        theme: scan.theme
        title: scan.title
        closes: false
    }

    contentItem: ColumnLayout {
        spacing: 10

        // The camera, while the card is open on a phone and Android allows it.
        Loader {
            id: cameraView

            objectName: "codeCamera"
            visible: scan.camera && !scan.refused
            active: scan.camera && scan.opened && !scan.refused
            Layout.fillWidth: true
            Layout.preferredHeight: visible ? Math.min(scan.width, 420) : 0
            source: "CodeCamera.qml"
            onLoaded: {
                const camera = cameraView.item as CodeCamera
                camera.sioul = scan.sioul
                camera.theme = scan.theme
                camera.several = scan.several
                camera.found.connect(codes => scan.found(codes))
                camera.refused.connect(() => scan.refused = true)
            }
        }
        // The camera refused: said once, calmly; an image instead.
        Label {
            objectName: "codeCameraRefused"
            visible: scan.camera && scan.refused
            Layout.fillWidth: true
            text: scan.sioul.text("supplies-camera-refused")
            wrapMode: Text.Wrap
            color: scan.theme.muted
        }
        // An image dropped on the card.
        Rectangle {
            visible: !scan.camera
            Layout.fillWidth: true
            Layout.preferredHeight: 120
            radius: 8
            color: drop.containsDrag ? scan.theme.hover : "transparent"
            border.color: scan.theme.muted
            border.width: 1

            Label {
                anchors.fill: parent
                anchors.margins: 12
                text: scan.sioul.text("supplies-code-drop")
                wrapMode: Text.Wrap
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
                color: scan.theme.muted
            }
            DropArea {
                id: drop

                anchors.fill: parent
                onDropped: event => {
                    if (event.hasUrls && event.urls.length > 0)
                        scan.readImages(scan.several ? Array.from(event.urls) : [event.urls[0]])
                }
            }
        }
        Flow {
            Layout.fillWidth: true
            spacing: 6

            Button {
                objectName: "codeOpenImage"
                text: scan.sioul.text("supplies-code-open-image")
                icon.name: "document-open"
                icon.color: scan.theme.text
                highlighted: scan.refused
                onClicked: scan.openImage()
            }
            Button {
                objectName: "codePaste"
                visible: !scan.camera
                text: scan.sioul.text("supplies-code-paste")
                icon.name: "edit-paste"
                icon.color: scan.theme.text
                onClicked: scan.paste()
            }
        }
        // Boxes one after another: how many codes so far, and what was done of the last.
        Label {
            objectName: "codeCount"
            visible: scan.several && scan.count > 0
            Layout.fillWidth: true
            text: scan.sioul.textCounted("boxes-scan-count", scan.count) + (scan.line !== "" ? " · " + scan.line : "")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.weight: Font.DemiBold
            color: scan.theme.text
        }
        // What was found, in words, and the person's choice: nothing is filled before it.
        Label {
            objectName: "codeFound"
            visible: scan.codes.length > 0
            Layout.fillWidth: true
            text: scan.sioul.textCounted("supplies-code-found", scan.codes.length)
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: scan.theme.muted
        }
        Repeater {
            model: scan.codes

            delegate: ItemDelegate {
                id: codeLine

                required property var modelData
                required property int index

                objectName: "codeLine"
                Layout.fillWidth: true
                highlighted: codeLine.index === scan.chosen
                Accessible.name: codeLine.modelData.line || ""
                onClicked: scan.choose(codeLine.index)

                contentItem: Label {
                    text: codeLine.modelData.line || ""
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    font.weight: codeLine.highlighted ? Font.DemiBold : Font.Normal
                    color: scan.theme.text
                }
            }
        }
        // An image being read: a large photo takes a moment.
        BusyIndicator {
            objectName: "codeReading"
            visible: reader.reading
            running: reader.reading
            Layout.alignment: Qt.AlignHCenter
        }
        Label {
            visible: scan.problem !== ""
            Layout.fillWidth: true
            text: scan.problem
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: scan.theme.muted
        }
    }

    footer: DialogFoot {
        id: scanFoot

        sioul: scan.sioul
        theme: scan.theme
        // The code found: used at once (and a product Sioul does not know looked up), or read again (review 96 R96-2).
        mainName: "codeUse"
        mainText: scan.codes.length > 0 ? scan.sioul.text("supplies-code-use") : ""
        onAccepted: scan.use()
        cancelText: scan.sioul.text("ui-close")
        onRejected: scan.reject()

        // What « Use it » sends for a product Sioul does not know: said where it is pressed.
        ToolTip {
            objectName: "codeUseHelp"
            parent: scanFoot.mainButton
            visible: scanFoot.mainButton.hovered && scan.chosenCode !== null && scan.chosenCode.can_look_up === true
            delay: 300
            text: scan.sioul.text("supplies-code-use-help")
        }
        Button {
            objectName: "codeAll"
            visible: scan.takesAll && scan.codes.length > 1
            flat: true
            text: scan.sioul.textCounted("boxes-all-codes", scan.codes.length)
            onClicked: scan.takeAll()
        }
        Button {
            objectName: "codeAgain"
            visible: scan.codes.length > 0
            flat: true
            text: scan.sioul.text("supplies-code-again")
            onClicked: scan.again()
        }
    }

    FileDialog {
        id: picker

        fileMode: scan.several ? FileDialog.OpenFiles : FileDialog.OpenFile
        nameFilters: [scan.sioul.text("supplies-code-images") + " (*.png *.jpg *.jpeg *.webp *.heic *.bmp *.gif)"]
        onAccepted: scan.readImages(scan.several ? Array.from(picker.selectedFiles) : [picker.selectedFile])
    }
}
