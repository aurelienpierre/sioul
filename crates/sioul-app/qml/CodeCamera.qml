// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// The camera of "Read a code" (CodeScan.qml), made only while that card is
// open: Android's permission asked once here, the back camera's frames given
// to ZXing-C++ (cpp/codereader.cpp) on a thread of its own, a frame drawn
// where to hold the code, the torch when the phone has one, and the zoom.
// Qt 6.11 on Android focuses by itself, continuously, with no macro mode
// and no tap to focus: a small code reads from farther with the zoom, so
// the view opens zoomed in (`startZoom`, ×2: a trial of 5 December 2026 needed no
// other at the usual distance; docs/supplies.md).
//
// Only what the person aims at (the person's word of 5 December 2026: "it grabs the first code in the
// frame, which might be something hanging on the table"): a code counts only when its
// middle lies in the aiming frame drawn in the view (`inAim`); those are outlined where
// they are, and the view holds them (`held`: nothing more is read) until the card uses
// one or asks to read again (`readAgain`). Calm: no sound, no vibration, no flash.
//
// Boxes shown one after another (`several`): nothing is held, each code is given as it
// comes, outlined a moment, and given again only once it left the frame for a while
// (`awayFor`): a code held still, or missed in a few frames, is one box.

pragma ComponentBehavior: Bound

import QtQuick
import QtCore
import QtMultimedia
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtQuick.Shapes
import com.aurelienpierre.sioul

Item {
    id: view

    property var sioul: null
    property var theme: null
    // The zoom the view opens at: a small code (an 8 mm Data Matrix, a short
    // EAN) read from 15–20 cm, inside the lens's close focus.
    property real startZoom: 2.0
    readonly property bool granted: permission.status === Qt.PermissionStatus.Granted
    // The codes held, in the aiming frame: each the reader's, with `box` its four corners in this
    // view ([x0, y0, … x3, y3]); none while it reads. The card's choice among them (`chosen`).
    property var held: []
    property int chosen: 0
    property bool several: false
    // How long a code is out of the frame before it counts again, in milliseconds.
    property int awayFor: 2500
    // When each code was last seen, by its content (`several`), and those just given, outlined.
    readonly property var lastSeen: ({})
    property var given: []
    // The aiming frame, in this view: a code counts when its middle lies inside.
    readonly property rect aim: Qt.rect(view.width * 0.15, view.height * 0.275, view.width * 0.7, view.height * 0.45)

    signal found(var codes)
    signal refused

    // The reader's corners (0 to 1 across the picture as shown) where they land in this view,
    // which fills itself with the picture, its overflow cut evenly on both sides.
    function boxOf(code) {
        const size = code.shown || [1, 1]
        const fw = Math.max(1, size[0])
        const fh = Math.max(1, size[1])
        const scale = Math.max(view.width / fw, view.height / fh)
        const dw = fw * scale
        const dh = fh * scale
        const ox = (view.width - dw) / 2
        const oy = (view.height - dh) / 2
        const points = code.points || []
        const box = []
        for (let i = 0; i + 1 < points.length; i += 2)
            box.push(ox + points[i] * dw, oy + points[i + 1] * dh)
        return box
    }

    // Whether a box's middle lies in the aiming frame.
    function inAim(box) {
        if (box.length < 8)
            return false
        let x = 0
        let y = 0
        for (let i = 0; i < 8; i += 2) {
            x += box[i]
            y += box[i + 1]
        }
        x /= 4
        y /= 4
        return x >= view.aim.x && x <= view.aim.x + view.aim.width && y >= view.aim.y && y <= view.aim.y + view.aim.height
    }

    // A frame's codes: those in the aiming frame held and given to the card; the others passed over.
    function seen(codes) {
        if (view.held.length > 0)
            return
        const aimed = []
        for (const code of codes) {
            const box = view.boxOf(code)
            if (view.inAim(box))
                aimed.push(Object.assign({}, code, { box: box }))
        }
        if (aimed.length === 0)
            return
        if (view.several) {
            view.pass(aimed, Date.now())
            return
        }
        view.chosen = 0
        view.held = aimed
        view.found(aimed)
    }

    // Codes seen at `now` with the boxes shown one after another: those that were not there just before.
    function pass(codes, now) {
        const come = codes.filter(code => !(now - view.lastSeen[code.text] < view.awayFor))
        for (const code of codes)
            view.lastSeen[code.text] = now
        if (come.length === 0)
            return
        view.given = come
        givenShown.restart()
        view.found(come)
    }
    Timer {
        id: givenShown

        interval: 900
        onTriggered: view.given = []
    }

    // "Read again": the outlines gone, the reader looking again.
    function readAgain() {
        view.held = []
        view.chosen = 0
    }

    Component.onCompleted: {
        if (permission.status === Qt.PermissionStatus.Granted)
            return
        if (permission.status === Qt.PermissionStatus.Denied)
            Qt.callLater(() => view.refused())
        else
            permission.request()
    }

    CameraPermission {
        id: permission

        onStatusChanged: {
            if (permission.status === Qt.PermissionStatus.Denied)
                view.refused()
        }
    }

    CaptureSession {
        camera: Camera {
            id: camera

            active: view.granted && view.visible
            focusMode: Camera.FocusModeAuto
            torchMode: torch.checked ? Camera.TorchOn : Camera.TorchOff
            onActiveChanged: {
                if (camera.active)
                    camera.zoomFactor = Math.max(camera.minimumZoomFactor, Math.min(view.startZoom, camera.maximumZoomFactor))
            }
        }
        videoOutput: output
    }

    VideoOutput {
        id: output

        anchors.fill: parent
        fillMode: VideoOutput.PreserveAspectCrop
    }

    CodeReader {
        id: reader

        videoSink: output.videoSink
        // Nothing read while codes are held: the card waits for the person.
        active: camera.active && view.held.length === 0
        onFound: codes => view.seen(codes)
    }

    // Where to hold the code: only what lies inside counts.
    Rectangle {
        objectName: "codeAim"
        x: view.aim.x
        y: view.aim.y
        width: view.aim.width
        height: view.aim.height
        radius: 10
        color: "transparent"
        border.color: "white"
        border.width: 2
        opacity: 0.8
    }

    // Each code held, outlined where it is; the one chosen drawn thicker.
    Repeater {
        model: view.several ? view.given : view.held

        delegate: Shape {
            id: outline

            required property var modelData
            required property int index
            readonly property var box: outline.modelData.box || []

            objectName: "codeOutline"
            anchors.fill: parent
            preferredRendererType: Shape.CurveRenderer

            ShapePath {
                strokeColor: outline.index === view.chosen ? "#ffd75e" : "white"
                strokeWidth: outline.index === view.chosen ? 4 : 2
                fillColor: "transparent"
                startX: outline.box[0] || 0
                startY: outline.box[1] || 0

                PathPolyline {
                    path: outline.box.length < 8 ? [] : [Qt.point(outline.box[0], outline.box[1]), Qt.point(outline.box[2], outline.box[3]), Qt.point(outline.box[4], outline.box[5]), Qt.point(outline.box[6], outline.box[7]), Qt.point(outline.box[0], outline.box[1])]
                }
            }
        }
    }

    Label {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.top: parent.top
        anchors.topMargin: 10
        width: parent.width - 24
        visible: view.granted
        text: view.sioul ? view.sioul.text(view.several ? "boxes-scan-hint" : "supplies-camera-hint") : ""
        wrapMode: Text.Wrap
        horizontalAlignment: Text.AlignHCenter
        color: "white"
        style: Text.Outline
        styleColor: "black"
    }

    RowLayout {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.margins: 8
        spacing: 8

        // The torch, when the phone has one; off at first.
        Button {
            id: torch

            objectName: "codeTorch"
            // Asked again once the camera runs: before, Android has not said what it has.
            visible: camera.active && camera.isTorchModeSupported(Camera.TorchOn)
            checkable: true
            text: view.sioul ? view.sioul.text("supplies-camera-torch") : ""
            icon.name: "flashlight-on"
        }
        Slider {
            id: zoom

            objectName: "codeZoom"
            Layout.fillWidth: true
            from: camera.minimumZoomFactor
            to: Math.max(camera.minimumZoomFactor, Math.min(camera.maximumZoomFactor, 6))
            value: camera.zoomFactor
            onMoved: camera.zoomFactor = zoom.value
            Accessible.name: view.sioul ? view.sioul.text("supplies-camera-zoom") : ""
        }
        Label {
            text: "×" + camera.zoomFactor.toFixed(1)
            color: "white"
            style: Text.Outline
            styleColor: "black"
        }
    }
}
