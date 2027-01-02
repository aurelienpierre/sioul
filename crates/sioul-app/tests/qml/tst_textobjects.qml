// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Texts as objects on the Texts page (TextsPage.qml; docs/texts.md, "A text
// is an object"), on a stand-in for Sioul, at a computer's width (900) and a
// phone's (412): a text's menu copies it, makes something new from it (Add ▸,
// the one table's entries for a text, each handed to the window with the
// text as its source), ties it to what exists (Link to…) and opens its card
// (Details…); a text written here and not filed yet offers no tie; what is
// tied to a text shows under it, each a link to its thing, and nothing under
// the others; Add ▾ over the conversation starts from its newest text
// received; on a phone, the page writes nothing (the messages app does,
// Reply and an agent's draft open it there) and has no ⚙. What Add makes and
// how it ties are tested in sioul-core (adding.rs) and the app (texts.rs,
// work.rs). Run by tools/qml-test.sh.

import QtQuick
import QtQuick.Controls.Basic
import QtTest
import "../../qml"

Item {
    id: root

    width: 900
    height: 700

    Theme {
        id: testTheme
    }

    QtObject {
        id: mock

        // A device with telephony of its own (a phone): the page reads there and writes nothing.
        property bool telephony: false
        // What Add was asked about, in order (its sources, as JSON read back).
        property var offersAsked: []
        // What each text is tied to (`ask("text-ties")`).
        property var tied: ({})
        // The answers `ask` gave last, by key, as asked.rs keeps them; and how often the
        // window's own `textTies` was called (never: the ties are walked off its thread).
        property var lastAnswers: ({})
        property int windowTies: 0
        // An agent's draft waiting in the conversation.
        property var drafts: []
        // How many texts the conversation holds; its answer comes later, as the worker's does;
        // the contact cards of its number.
        property int many: 6
        property bool late: false
        property var cards: []

        signal porchChanged()
        signal sharedIn(string stores)
        signal textsAttached(string attached)
        signal linksChanged()
        signal tiesRead()
        signal answered(string key, string answer)
        // The page asks its view and its conversation off the window's thread (`ask`); the stand-in answers at once.
        function ask(kind, json) {
            if (kind === "texts-view")
                return mock.texts("view", json)
            if (kind === "texts-conversation") {
                if (!mock.late)
                    return mock.texts("conversation", json)
                Qt.callLater(() => mock.answered(kind + " " + json, mock.texts("conversation", json)))
                return ""
            }
            // As asked.rs: the answer last made for this key at once, the new one later by `answered`.
            if (kind === "text-ties") {
                const key = kind + " " + json
                const given = mock.lastAnswers[key] || ""
                const made = mock.tiesOf(json)
                mock.lastAnswers[key] = made
                if (made !== given)
                    Qt.callLater(() => mock.answered(key, made))
                return given
            }
            return ""
        }

        function text(key) {
            return key
        }
        function textWith(key, name, value) {
            return key + ":" + value
        }
        // The one table's entries for a text (sioul_core::adding, `a_text_makes_what_a_message_makes_but_mail`).
        function addOffers(source) {
            // Kept without a change signal: the menu asks this inside its binding, which would loop.
            mock.offersAsked.push(JSON.parse(source))
            return JSON.parse(source).kind === "text" ? JSON.stringify(["task", "event", "note", "contact", "movement"].map(k => ({ kind: k, uses: "text", words: "add-" + k }))) : "[]"
        }
        function textTies(addresses) {
            mock.windowTies += 1
            return mock.tiesOf(addresses)
        }
        function tiesOf(addresses) {
            const out = {}
            for (const a of JSON.parse(addresses))
                if (mock.tied[a])
                    out[a] = mock.tied[a]
            return JSON.stringify(out)
        }
        function texts(verb, json) {
            const args = JSON.parse(json)
            if (verb === "view")
                return JSON.stringify({ can: true, phone: { id: "p", name: "", shared: "", said: "" }, conversations: [{ id: "+33199001234", with: ["+33199001234"], title: "01 99 00 12 34", last: "Message 6", when: "09:06", at: 6, group: false, drafts: mock.drafts.length }], said: "", never: "", empty: "" })
            if (verb === "conversation")
                return JSON.stringify({ id: args.id, title: "01 99 00 12 34", messages: mock.thread(), on_the_way: [], drafts: mock.drafts, can_write: !mock.telephony, on_phone: mock.telephony, group: false, cards: mock.cards, attach: false, attach_said: "" })
            if (verb === "parts")
                return JSON.stringify({ parts: 1, said: "" })
            return "{}"
        }
        // A text's address: made up, as its fingerprint would be.
        function address(n) {
            return "sioul:text/" + String(n).padStart(32, "0")
        }
        // Six texts filed by the phone, theirs odd, yours even; then one written here, not filed yet.
        function thread() {
            const list = []
            for (let n = 1; n <= mock.many; ++n)
                list.push({ id: "phone/sms-" + n, address: mock.address(n), at: n, when: "09:0" + n, day: "Today", time: "09:0" + n, direction: n % 2 ? "in" : "out", from: "", body: "Message " + n, picture: false, parts: [], deleted: false, key: "", said: null, to: "" })
            list.push({ id: "request/k1", address: "", at: 7, when: "09:07", day: "Today", time: "09:07", direction: "out", from: "", body: "On my way", picture: false, parts: [], deleted: false, key: "k1", said: { text: "Waiting for your phone.", again: false, state: "waiting" }, to: "0199001234" })
            return list
        }
    }

    QtObject {
        id: stand

        property bool compact: false
        property string copied: ""
        property var added: []
        property var linked: []
        property var opened: []
        property var cards: []
        // Where a link opened the conversation (main.qml), and how often Back went there.
        property var textsFrom: null
        property int wentBack: 0

        function openCard(ref) {
            stand.cards = stand.cards.concat([ref])
        }
        function openedByHand() {
        }
        function textsBack() {
            stand.wentBack += 1
            stand.textsFrom = null
        }
        function copy(text) {
            stand.copied = text
        }
        function addLinked(kind, source) {
            stand.added = stand.added.concat([[kind, source]])
        }
        function linkFrom(source) {
            stand.linked = stand.linked.concat([source])
        }
        function openThing(item) {
            stand.opened = stand.opened.concat([item])
        }
    }

    TextsPage {
        id: page

        anchors.fill: parent
        sioul: mock
        theme: testTheme
        window: stand
    }

    function all(item, test, out) {
        out = out || []
        if (!item)
            return out
        const kids = (item.children || []).concat(item.data || []).concat(item.contentItem ? [item.contentItem] : [])
        if (test(item) && out.indexOf(item) < 0)
            out.push(item)
        for (const kid of kids)
            if (kid && kid !== item && out.indexOf(kid) < 0)
                root.all(kid, test, out)
        return out
    }

    TestCase {
        name: "TextObjects"
        when: windowShown

        function init() {
            mock.telephony = false
            mock.tied = {}
            mock.lastAnswers = {}
            mock.windowTies = 0
            mock.drafts = []
            mock.offersAsked = []
            stand.compact = false
            stand.added = []
            stand.linked = []
            stand.opened = []
            stand.cards = []
            stand.textsFrom = null
            stand.wentBack = 0
            mock.many = 6
            mock.late = false
            mock.cards = []
            root.width = 900
            page.visible = true
            page.close()
            page.reload()
            page.select("+33199001234")
            wait(100)
        }

        function sized(data) {
            root.width = data.width
            stand.compact = data.compact
            page.close()
            page.select("+33199001234")
            wait(100)
        }

        function isShown(address) {
            const thread = findChild(page, "textsThread")
            const item = thread.itemAtIndex(page.messages.findIndex(m => m.address === address))
            return item !== null && item.y + item.height > thread.contentY && item.y < thread.contentY + thread.height
        }

        // A link to one text: its conversation, at that text, ringed, though the conversation is
        // read after the page opens and its rows take their heights after that; the newest text
        // then no longer brings the thread to its end.
        function test_a_link_opens_the_conversation_at_its_text_data() {
            return widths_data()
        }
        function test_a_link_opens_the_conversation_at_its_text(data) {
            root.width = data.width
            stand.compact = data.compact
            mock.many = 50
            for (const late of [false, true]) {
                page.close()
                mock.late = late
                page.select("+33199001234", mock.address(10))
                tryVerify(() => page.messages.length === 51)
                wait(200)
                verify(isShown(mock.address(10)), "in view, read late: " + late)
                verify(!isShown(mock.address(50)), "not at the end")
                compare(page.reachedText, mock.address(10), "ringed")
                page.reload()
                wait(100)
                verify(isShown(mock.address(10)), "read again: still there")
            }
            // Another text of the conversation already open.
            page.select("+33199001234", mock.address(30))
            wait(200)
            verify(isShown(mock.address(30)))
            // A text brought by a later answer than the one last made.
            page.close()
            mock.late = false
            page.select("+33199001234", mock.address(60))
            wait(100)
            verify(isShown(mock.address(50)), "not here yet: at the end")
            mock.many = 60
            page.reload()
            wait(200)
            compare(page.reachedText, mock.address(60))
            // Scrolled by hand: let go.
            page.select("+33199001234", mock.address(30))
            wait(100)
            page.scrollBack()
            wait(200)
            compare(page.heldText, "")
        }

        // Opened by a link, Back returns where the link was; a conversation chosen by hand
        // since, to the list.
        function test_back_returns_where_the_link_was() {
            page.close()
            stand.textsFrom = { page: 4, card: null }
            page.select("+33199001234", mock.address(2))
            page.back()
            compare(stand.wentBack, 1)
            compare(page.openId, "")
            stand.textsFrom = { page: 4, card: null }
            page.choose("+33199001234")
            compare(stand.textsFrom, null)
            page.back()
            compare(stand.wentBack, 1, "to the list")
            // Archived from a link: where it was is forgotten.
            stand.textsFrom = { page: 4, card: null }
            page.closeHere()
            compare(stand.textsFrom, null)
        }

        // The cards holding the number are links under the name, each of them when several do;
        // « Contact card », which makes or fills one, only when none does.
        function test_the_contact_cards_are_links_data() {
            return widths_data()
        }
        function test_the_contact_cards_are_links(data) {
            sized(data)
            const row = findChild(page, "textsCards")
            const links = () => root.all(row, c => c.objectName === "textsCard" && c.visible)
            const button = () => [findChild(page, "senderContact")].filter(b => b.who !== null)
            compare(links().length, 0)
            compare(button().length, 1)
            mock.cards = [{ key: "/books/a.vcf", uid: "a", name: "Noa Linden" }, { key: "/books/b.vcf", uid: "b", name: "" }]
            page.reload()
            tryVerify(() => links().length === 2)
            compare(button().length, 0)
            compare(links().map(l => l.text), ["Noa Linden", "texts-contact-unnamed"])
            links()[0].activated()
            compare([stand.cards[0].kind, stand.cards[0].srcKey], ["contact", "/books/a.vcf"])
            // The card no longer has the number.
            mock.cards = []
            page.reload()
            tryVerify(() => links().length === 0 && button().length === 1)
        }

        // A text's menu, opened as a right click or a long press opens it: its first entry, once shown.
        function menuOf(m) {
            page.textMenu(m, m.body)
            let copy = null
            tryVerify(() => (copy = root.all(page.Overlay.overlay, i => i.objectName === "textsCopy" && i.visible)[0] || null) !== null)
            return copy.menu
        }

        // Its entries by their names, Add ▸'s apart.
        function entries(menu) {
            const acts = []
            const added = []
            for (let i = 0; i < menu.count; ++i) {
                const item = menu.itemAt(i)
                if (!item || item.triggered === undefined)
                    continue
                if (item.subMenu) {
                    for (let j = 0; j < item.subMenu.count; ++j)
                        added.push(item.subMenu.itemAt(j))
                } else {
                    acts.push(item)
                }
            }
            return { acts: acts, added: added }
        }

        function widths_data() {
            return [{ tag: "computer", width: 900, compact: false }, { tag: "phone", width: 412, compact: true }]
        }

        // A text's menu: Copy, Add ▸ (a task, an event, a note, their number, a payment,
        // as the table says for a text), Link to… and Details…, each named by its act;
        // each hands the window the text as what it starts from.
        function test_a_text_s_menu_makes_new_things_ties_and_opens_its_card_data() {
            return widths_data()
        }
        function test_a_text_s_menu_makes_new_things_ties_and_opens_its_card(data) {
            sized(data)
            const text = page.messages[0]
            let menu = menuOf(text)
            const found = entries(menu)
            compare(found.acts.map(a => a.objectName), ["textsCopy", "act:link", "textsDetails"])
            compare(found.added.map(a => a.objectName), ["add:task", "add:event", "add:note", "add:contact", "add:movement"])
            verify(mock.offersAsked.some(s => s.kind === "text" && s.uri === text.address), "Add asked about the text by its address")
            found.added[0].triggered()
            compare(stand.added.length, 1)
            compare(stand.added[0][0], "task")
            compare(stand.added[0][1].uri, text.address)
            compare(stand.added[0][1].kind, "text")
            menu.close()
            menu = menuOf(text)
            entries(menu).acts[1].triggered()
            compare(stand.linked.length, 1)
            compare(stand.linked[0].uri, text.address)
            menu.close()
            menu = menuOf(text)
            entries(menu).acts[2].triggered()
            compare(stand.opened, [], "its card, not its conversation, open already")
            compare(stand.cards.length, 1)
            compare(stand.cards[0].kind, "text")
            compare(stand.cards[0].srcKey, text.address)
            menu.close()
            // Copy copies its words.
            menu = menuOf(text)
            entries(menu).acts[0].triggered()
            compare(stand.copied, "Message 1")
            menu.close()
        }

        // A text written here that the phone has not filed yet has no address: nothing to tie.
        function test_a_text_not_filed_yet_offers_nothing_to_tie() {
            const request = page.messages[page.messages.length - 1]
            compare(request.address, "")
            const menu = menuOf(request)
            const found = entries(menu)
            verify(!found.acts[1].enabled, "Link to…")
            verify(!found.acts[2].enabled, "Details…")
            compare(found.added.length, 0, "Add ▸ empty")
            verify(found.acts[0].enabled, "Copy still")
            menu.close()
        }

        // What is tied to a text shows under it, each a link opening its thing; nothing under
        // the others; read again once something is tied anywhere.
        function test_ties_show_under_their_text_data() {
            return widths_data()
        }
        function test_ties_show_under_their_text(data) {
            sized(data)
            const thread = findChild(page, "textsThread")
            const shown = () => root.all(thread, c => c.objectName === "textsTies" && c.visible)
            compare(shown().length, 0, "nothing tied yet")
            mock.tied = { [mock.address(2)]: [{ uri: "sioul:task/parcel", kind: "task", title: "Fetch the parcel", detail: "", how: "made", found: true, key: "/tasks/parcel.ics" }] }
            mock.linksChanged()
            tryVerify(() => shown().length === 1)
            compare(mock.windowTies, 0, "the ties are walked off the window's thread")
            const links = root.all(shown()[0], c => c.objectName === "textsTie")
            compare(links.map(l => l.text), ["Fetch the parcel"])
            links[0].activated()
            compare(stand.opened[stand.opened.length - 1].uri, "sioul:task/parcel")
            // Within the thread's width, at a phone's too.
            verify(shown()[0].width <= thread.width)
        }

        // Add ▾ over the conversation: from its newest text received, never the reply after
        // it nor a text not filed yet.
        function test_the_conversation_s_add_starts_from_its_newest_text_received() {
            const add = findChild(page, "textsAdd")
            verify(add !== null && add.visible)
            compare(page.newestText.address, mock.address(5))
            compare(page.sourceOf(page.newestText).kind, "text")
        }

        // On a phone, the page writes nothing: no box, no Attach, no ⚙; Reply opens its
        // messages app at the conversation, and an agent's draft goes there with its words.
        function test_on_a_phone_its_messages_app_writes() {
            mock.telephony = true
            mock.drafts = [{ id: "d1", body: "On my way, ten minutes", when: "09:08" }]
            const opened = []
            page.opener = url => opened.push(url)
            sized({ width: 412, compact: true })
            verify(!findChild(page, "textsDraft").visible, "no box")
            const reply = findChild(page, "textsReplyInApp")
            verify(reply !== null && reply.visible)
            reply.clicked()
            compare(opened, ["sms:+33199001234"])
            page.useDraft(0)
            compare(opened[1], "sms:+33199001234?body=" + encodeURIComponent("On my way, ten minutes"))
            verify(!findChild(page, "textsSettings").visible, "no ⚙: nothing is sent from this page on a phone")
            page.opener = url => Qt.openUrlExternally(url)
        }

        // On a computer, the box and the ⚙ as before, and no messages app's button.
        function test_on_a_computer_the_page_writes() {
            verify(findChild(page, "textsDraft").visible)
            // ⚙ at the head's right, or « Réglages de cette page » in ⋮ when the head folds (ViewHead.qml).
            const head = findChild(page, "textsHead")
            verify(findChild(page, "textsSettings").visible || (head.folded && findChild(page, "viewMore").visible))
            const reply = findChild(page, "textsReplyInApp")
            verify(reply === null || !reply.visible)
        }
    }
}
