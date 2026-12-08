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
// A whole website is captured in a view of its own (`apart`, review of
// 8 December 2026, B8): an off-the-record profile, made when first asked,
// with no cookie of any site and nothing kept on disk, so that no link it
// follows acts in a sign-in; any download there but the bar's page save is
// cancelled. The signed-in view shows again once the capture ends.

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtWebEngine

Item {
    id: holder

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

    // A whole website's view, apart from every sign-in; made when first asked.
    property var apart: null
    // Its first page asked: the capture starts once it has loaded.
    property bool siteAtLoad: false

    function captureSite() {
        if (captureBar.busy || captureBar.phase === "starting" || captureBar.phase === "ending")
            return
        if (holder.apart === null) {
            const made = (apartProfileKind.createObject(holder) as WebEngineProfilePrototype).instance()
            // Without Qt's name: some sites refuse browsers they do not know (SitesWeb.qml).
            made.httpUserAgent = made.httpUserAgent.replace(/ QtWebEngine\/[\d.]+/, "")
            made.downloadRequested.connect(download => holder.downloadAsked(download, true))
            holder.apart = apartViewKind.createObject(pages, { profile: made })
        }
        captureBar.problem = ""
        holder.siteAtLoad = true
        captureBar.view = holder.apart
        holder.apart.url = view.url
    }

    function apartLoaded(info) {
        if (info.status === WebEngineView.LoadSucceededStatus) {
            captureBar.loaded(true)
            if (holder.siteAtLoad && !captureBar.busy) {
                holder.siteAtLoad = false
                captureBar.start("site")
            }
        } else if (info.status === WebEngineView.LoadFailedStatus) {
            if (holder.siteAtLoad) {
                holder.siteAtLoad = false
                holder.backToView()
                captureBar.problem = holder.sioul.text("bookmarks-capture-site-not-loaded")
            } else {
                captureBar.loaded(false)
            }
        }
    }

    // The signed-in view shown again, the apart one left blank.
    function backToView() {
        if (captureBar.view === view)
            return
        captureBar.view = view
        if (holder.apart !== null)
            holder.apart.url = "about:blank"
    }

    // A download of a profile: the bar's page save goes on and is handed
    // back; any other page save is cancelled, and in the apart profile every
    // other download too.
    function downloadAsked(download, apart) {
        if (!download.isSavePageDownload) {
            if (apart)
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

    Component {
        id: apartProfileKind

        // No storage name: off the record, in memory only, gone with the window (SignInWindow.qml).
        WebEngineProfilePrototype {
            persistentCookiesPolicy: WebEngineProfile.NoPersistentCookies
        }
    }

    Component {
        id: apartViewKind

        WebEngineView {
            id: apartView

            anchors.fill: parent
            visible: captureBar.view === apartView
            onLoadingChanged: info => holder.apartLoaded(info)
            // Never another window from a page captured apart.
            onNewWindowRequested: request => {}
        }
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
            onSiteAsked: holder.captureSite()
            // A whole website over (or refused): the signed-in view again.
            onPhaseChanged: {
                if (captureBar.phase === "ended" || captureBar.phase === "rest")
                    holder.backToView()
            }
        }

        Item {
            id: pages

            Layout.fillWidth: true
            Layout.fillHeight: true

            WebEngineView {
                id: view

                anchors.fill: parent
                visible: captureBar.view === view
                profile: holder.window.sitesWeb().profile()
                onLoadingChanged: info => {
                    // A whole website's loads are its own view's (`apartLoaded`).
                    if (captureBar.view !== view)
                        return
                    if (info.status === WebEngineView.LoadSucceededStatus) {
                        captureBar.loaded(true)
                        if (holder.captureAtLoad && !captureBar.busy) {
                            holder.captureAtLoad = false
                            captureBar.start("page")
                        }
                    } else if (info.status === WebEngineView.LoadFailedStatus) {
                        captureBar.loaded(false)
                    }
                }
                // A page that opens another window: shown here, in the same view; never
                // while a capture runs, which keeps the list's page (review of the bookmarks, S1).
                onNewWindowRequested: request => {
                    if (!captureBar.busy)
                        view.url = request.requestedUrl
                }
            }
        }
    }

    Connections {
        target: view.profile

        function onDownloadRequested(download) {
            holder.downloadAsked(download, false)
        }
    }
}
