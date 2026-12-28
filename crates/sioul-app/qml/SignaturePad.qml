// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A signature drawn on the screen, with a finger, a pen or the mouse
// (docs/pdf-forms.md, "Your signature"): dark ink on a light pad, each
// stroke smoothed between the points it passes; Clear starts again; Use
// gives the drawing as a PNG (a data URL), its ground transparent, which
// the backend crops to the ink (pdfforms.rs).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts

SafeDialog {
    id: pad

    required property var sioul
    required property var theme
    // Whether anything was drawn.
    property bool drawn: false
    // The strokes, each a list of points, drawn again whole at each paint.
    property var strokes: []

    // The drawing, as a PNG data URL ("data:image/png;base64,…").
    signal used(string picture)

    function begin() {
        pad.strokes = []
        pad.drawn = false
        canvas.requestPaint()
        pad.open()
    }

    function clear() {
        pad.strokes = []
        pad.drawn = false
        canvas.requestPaint()
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(640, (parent ? pad.roomWidth : 640) - 2 * pad.theme.gap)
    title: pad.sioul.text("signature-draw-title")

    // The canvas takes every drag: the body does not scroll, the frame's head and foot hold.
    header: DialogHead {
        sioul: pad.sioul
        theme: pad.theme
        title: pad.title
        closes: false
    }

    contentItem: ColumnLayout {
        spacing: 8

        Label {
            Layout.fillWidth: true
            text: pad.sioul.text("signature-draw-help")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: pad.theme.muted
        }
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: Math.max(140, width / 3)
            color: "#fbfbf8"
            border.color: pad.theme.muted
            radius: 4

            // The line to sign on.
            Rectangle {
                x: 16
                width: parent.width - 32
                y: parent.height * 0.75
                height: 1
                color: "#c8c8c0"
            }
            Canvas {
                id: canvas

                objectName: "signatureCanvas"
                anchors.fill: parent
                onPaint: {
                    const ctx = canvas.getContext("2d")
                    ctx.reset()
                    ctx.lineWidth = 2.6
                    ctx.lineCap = "round"
                    ctx.lineJoin = "round"
                    ctx.strokeStyle = "#101a4a"
                    for (const stroke of pad.strokes) {
                        if (stroke.length === 0)
                            continue
                        ctx.beginPath()
                        ctx.moveTo(stroke[0].x, stroke[0].y)
                        if (stroke.length === 1) {
                            ctx.lineTo(stroke[0].x + 0.5, stroke[0].y + 0.5)
                        }
                        // Smoothed: a curve through the middles of each pair of points.
                        for (let i = 1; i < stroke.length - 1; i++) {
                            const mx = (stroke[i].x + stroke[i + 1].x) / 2
                            const my = (stroke[i].y + stroke[i + 1].y) / 2
                            ctx.quadraticCurveTo(stroke[i].x, stroke[i].y, mx, my)
                        }
                        if (stroke.length > 1)
                            ctx.lineTo(stroke[stroke.length - 1].x, stroke[stroke.length - 1].y)
                        ctx.stroke()
                    }
                }
            }
            MouseArea {
                objectName: "signatureArea"
                anchors.fill: parent
                preventStealing: true
                onPressed: mouse => {
                    pad.strokes = pad.strokes.concat([[{ x: mouse.x, y: mouse.y }]])
                    pad.drawn = true
                    canvas.requestPaint()
                }
                onPositionChanged: mouse => {
                    if (pad.strokes.length === 0)
                        return
                    const last = pad.strokes[pad.strokes.length - 1]
                    last.push({ x: mouse.x, y: mouse.y })
                    canvas.requestPaint()
                }
            }
        }
        Label {
            Layout.fillWidth: true
            text: pad.sioul.text("signature-not-legal")
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            font.pixelSize: 12
            color: pad.theme.muted
        }
    }

    footer: DialogFoot {
        sioul: pad.sioul
        theme: pad.theme
        mainName: "signatureUse"
        mainEnabled: pad.drawn
        mainText: pad.sioul.text("signature-use")
        onAccepted: {
            pad.used(canvas.toDataURL("image/png"))
            pad.close()
        }
        onRejected: pad.close()

        Button {
            objectName: "signatureClear"
            flat: true
            icon.name: "edit-clear"
            icon.color: pad.theme.text
            text: pad.sioul.text("signature-clear")
            enabled: pad.drawn
            onClicked: pad.clear()
        }
    }
}
