// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// A web bookmark's page in Sioul's own view, on a computer
// (docs/bookmarks.md, "Where it happens"): the sites' one web profile
// (SitesWeb.qml), so that a page signed in in a site is signed in here and
// a check passed there counts here; the capture bar under its own bar
// (CaptureBar.qml). The bar asks the view to save a page as an archive; the
// save comes through the profile's `downloadRequested` already accepted
// (Qt: a page save starts by itself), told apart by `isSavePageDownload`:
// the one the bar asked goes on and is handed back once written; any other
// page save is cancelled (nothing else in Sioul asks one). Computers only
// (build.rs lists it with the sites' files).
//
// A whole website is captured here too, signed in where a pinned site is
// (the person's decision of 8 December 2026: an accessibility layer, the
// person at the browser, a challenge solved by hand, not a robot); Rust
// follows only plain page links, never a log-out, delete or unsubscribe one
// (`capture::site_link`). While it runs, any download of the profile but the
// bar's page save is cancelled (review of 8 December 2026, S6).

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtWebEngine
import com.aurelienpierre.sioul

Item {
    id: holder

    // colour: the Sites page's ⚙ (screen colours, calmer colours, black and white), as the sites
    // follow them, whether the Sites page was made or not (docs/colour.md).
    readonly property var colourSettings: holder.sioul.reading ? JSON.parse(holder.sioul.reading) : ({})
    Binding {
        target: ScreenColours
        property: "screenConversion"
        // The setting's value stays once this view goes (review 28 R28-12): never an older one put back.
        restoreMode: Binding.RestoreNone
        value: holder.colourSettings.screen_colours !== false
    }
    Binding {
        target: ScreenColours
        property: "calmer"
        // The setting's value stays once this view goes (review 28 R28-12): never an older one put back.
        restoreMode: Binding.RestoreNone
        value: ({ "little": 1, "more": 2, "grey": 3 })[holder.colourSettings.calmer_colours] || 0
    }

    required property var sioul
    required property var theme
    required property var window
    // The bookmark shown: {id, title, address}.
    property var bookmark: null
    // Capture one page as soon as it has loaded (the add form's "Capture it now").
    property bool captureAtLoad: false
    readonly property alias bar: captureBar
    readonly property alias view: view

    // Back to the list.
    signal closeAsked
    // A capture ended: the page reads the bookmarks again.
    signal captured(var end)
    signal readAsked(string capture)

    function show(mark, captureNow) {
        captureBar.leave()
        holder.bookmark = mark
        holder.captureAtLoad = captureNow === true
        captureBar.reset()
        view.url = mark.address
    }

    function leave() {
        captureBar.leave()
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        RowLayout {
            Layout.fillWidth: true
            Layout.margins: 6
            spacing: 6

            Button {
                objectName: "bookmarkBack"
                text: "←"
                Accessible.name: holder.sioul.text("bookmarks-back")
                ToolTip.visible: hovered
                ToolTip.text: holder.sioul.text("bookmarks-back")
                onClicked: {
                    captureBar.leave()
                    holder.closeAsked()
                }
            }
            Button {
                text: "↻"
                enabled: !captureBar.busy
                Accessible.name: holder.sioul.text("site-reload")
                onClicked: view.reload()
            }
            Label {
                Layout.fillWidth: true
                text: String(view.url)
                textFormat: Text.PlainText
                elide: Text.ElideMiddle
                color: holder.theme.muted
            }
            Button {
                flat: true
                text: holder.sioul.text("bookmarks-open-browser")
                onClicked: Qt.openUrlExternally(view.url)
            }
        }

        CaptureBar {
            id: captureBar

            Layout.fillWidth: true
            sioul: holder.sioul
            theme: holder.theme
            view: view
            bookmark: holder.bookmark
            onEnded: end => holder.captured(end)
            onReadAsked: capture => holder.readAsked(capture)
        }

        WebEngineView {
            id: view

            Layout.fillWidth: true
            Layout.fillHeight: true
            profile: holder.window.sitesWeb().profile()
            // colour: the page as the sites are, in the screen's own colours, calmer or in black
            // and white when asked (ColourEffect.qml, docs/colour.md; 15cb).
            layer.enabled: visible && ScreenColours.revision >= 0 && ScreenColours.active(Screen.name)
            layer.effect: ColourEffect {}
            onLoadingChanged: info => {
                if (info.status === WebEngineView.LoadStartedStatus) {
                    captureBar.loadStarted()
                } else if (info.status === WebEngineView.LoadSucceededStatus) {
                    captureBar.loaded(true)
                    if (holder.captureAtLoad && !captureBar.busy) {
                        holder.captureAtLoad = false
                        captureBar.start("page")
                    }
                } else if (info.status === WebEngineView.LoadFailedStatus) {
                    captureBar.loaded(false)
                } else if (info.status === WebEngineView.LoadStoppedStatus && captureBar.busy && captureBar.how === "site") {
                    // A navigation refused below, or a load the limit stopped: a page that failed, skipped.
                    captureBar.loaded(false)
                }
            }
            // While a whole website is captured, the view goes to no other host and to
            // no private address: a redirect or a script of a page is refused before
            // the browser sends it, with the signed-in profile (review of 8 December 2026, S-C2).
            onNavigationRequested: request => {
                if (!request.isMainFrame || captureBar.navigationRefused(String(request.url)) === "")
                    return
                if (typeof request.reject === "function")
                    request.reject()
                else
                    request.action = WebEngineNavigationRequest.IgnoreRequest
            }
            // A page that opens another window: shown here, in the same view; never
            // while a capture runs, which keeps the list's page (review of the bookmarks, S1).
            onNewWindowRequested: request => {
                if (!captureBar.busy)
                    view.url = request.requestedUrl
            }
        }
    }

    Connections {
        target: view.profile

        function onDownloadRequested(download) {
            if (!download.isSavePageDownload) {
                // A file a page of a whole website starts: never kept, nor sent to the sites' downloads.
                if (captureBar.busy && captureBar.how === "site")
                    download.cancel()
                return
            }
            // The one the bar asked: its name, or at least Sioul's held folder (Qt may name the file its own way).
            const asked = captureBar.saving
            const folder = asked.substring(0, asked.lastIndexOf("/"))
            const name = asked.substring(asked.lastIndexOf("/") + 1)
            const actual = String(download.downloadDirectory) + "/" + download.downloadFileName
            if (asked === "" || (download.downloadFileName !== name && String(download.downloadDirectory).replace(/\/$/, "") !== folder)) {
                download.cancel()
                return
            }
            const done = () => {
                if (download.isFinished)
                    captureBar.saveDone(asked, download.state === 2, actual)
            }
            download.isFinishedChanged.connect(done)
            done()
        }
    }
}
