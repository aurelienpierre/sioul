
# The window's QML files

This page is written by `tools/qml-docs.py` from the files' own comments, at each build of this website: a description is corrected in its `.qml` file, never here. How the window is made: [API reference](api.md).

## Reading a QML file

QML is Qt's language for interfaces. A `.qml` file describes one type of object: its *root object* (`Button { … }`) and the objects inside it. The file's name is the type's name: `RailButton.qml` makes a `RailButton`, which another file uses as `RailButton { … }`. A type has everything its root object's type has: a `RailButton` is a Qt `Button`, with a few properties of its own. Each file below says what it is based on, with a link to Qt's page for Qt's types.

- **`required property`**: what whoever makes the object must give it. Most of Sioul's types ask for `theme` (colours, sizes and spacing, [Theme](#qml-theme)), and many for `sioul`, the Rust object behind the window (`Sioul`, in `crates/sioul-app/src/backend.rs`; its functions are in the [Rust reference](https://sioul.aurelienpierre.com/api/rust/sioul_app/backend/index.html)), or `window` (the main window, [main](#qml-main)).
- **`property`**: a value that can be set from outside, or read. `readonly property`: one that is only read, worked out from others (a *binding*, which follows them when they change). `property alias`: another object's property, reached through this one. A value is shown when it is short; `…` stands for a longer one.
- **`signal`**: what the object tells whoever made it; that one answers with a handler named after it (`signal chosen` is answered by `onChosen: …`).
- **`function`**: what other objects may call.
- **Inline component** (`component Name: Type { … }`): a small type used inside its file only.

Only what each file's root object declares is listed. What is deeper (a delegate, a nested object) is in the file, linked under each name. The files belong to the QML module `com.aurelienpierre.sioul`, built by `crates/sioul-app/build.rs`; `qml-desktop/` holds what only computers have (the system tray), `qml/android/` the phone's versions of two pages.

## The window

Sioul's main window and what frames every page: the places on the left, the title bar and edges Sioul draws on a computer, the system tray, the theme, the covers of a pause or of quiet time.

### main {#qml-main}

[`crates/sioul-app/qml/main.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/main.qml) · based on [`SioulWindow`](#qml-sioulwindow)

Sioul's window: on the left, a narrow column of icons ([RailButton.qml](#qml-railbutton)): "New" for anything, the places where your things live, then, apart at the bottom, the accounts, the settings and one button that refreshes everything; their names beside them when Settings ▸ Display says so or the button at the title bar's left end (F9), else said when the pointer rests on one. One quiet status line ([StatusLine.qml](#qml-statusline)), where "Undo" waits ten seconds after anything is moved, deleted or sent: on a computer, it is the window's own title bar, at the top, with the window's buttons where the system puts them ([TitleBar.qml](#qml-titlebar)); on a phone, it is at the bottom. No badges, no counts in the title, no red; the system's dark mode is followed. Everything works from the keyboard: Tab, Enter, Escape, Ctrl+1 to Ctrl+9 and Ctrl+0 (the first ten places, in the menu's order: [PlaceOrder.qml](#qml-placeorder)), Ctrl+N (new), Ctrl+Z, F5 (refresh), F9 (the places' names or their icons only). Whatever links lead to (a task, a message, a note, an event, a contact) opens where it lives. On a phone, or in a window as narrow, the places are pulled over the pages from the left (☰) with their names, the pages take the whole width, and Android's Back closes what is open on top first (a menu, a popup, a page's ⚙, a dialog: each takes the focus as it opens, [SafePopup.qml](#qml-safepopup)), then puts the places away, closes the card or what the page opened, then goes back to the Porch.

**Properties**

- `property int page: 0`
- `readonly property bool phoneGrab: …`: The documentation's pictures (SIOUL_GRAB_STEPS=demo) are a landscape screen; with SIOUL_GRAB_PHONE (or SIOUL_GRAB_STEPS=phone), a phone's: 412 by 891, its layout.
- `readonly property bool demoGrab: …`
- `readonly property bool tabletGrab: …`: A tablet's pictures (SIOUL_GRAB_STEPS=tablet): each page at 1280 by 800, the device a tablet, without the window's own title bar and with touch, as on Android; a computer's layout, since the room decides it, never the system.
- `readonly property bool ownTitleBar: …`: On a computer, Sioul draws its own title bar ([TitleBar.qml](#qml-titlebar)): the status line at the top, the window's buttons where the system puts them; the system draws none. Android's window has none (a phone's, a tablet's: the system's own), nor have a phone's or a tablet's pictures.
- `property int shownAs: Window.Maximized`: How the window was shown before it went to the tray: shown again so.
- `property int beforeFullScreen: Window.Maximized`: What full screen (F11) goes back to.
- `property bool quitting: false`: Quitting for good (the tray's menu, Ctrl+Q): the close goes through.
- `readonly property bool viewsHeld: …`: Hidden in the tray with no other window of Sioul's open: the Porch, the budgets and the accounts, shown here alone, wait until it shows (`set_hidden`).
- `readonly property bool trayHolds: …`: The system tray holds Sioul ([qml-desktop/Tray.qml](#qml-tray)): closing the window hides it there.
- `readonly property var statusLine: …`: The status line ([StatusLine.qml](#qml-statusline)): in the title bar on a computer, at the bottom on a phone.
- `readonly property var namesButton: …`: The button that shows the places' names or keeps their icons only: at the title bar's left end on a computer, else at the places' foot.
- `property var drafts: []`: The drafts open, one per draft: a window each on a computer ([ComposeWindow.qml](#qml-composewindow)), over the pages on a phone ([Compose.qml](#qml-compose), the last opened in front).
- `readonly property bool oneWindow: …`: One window, the main one: a phone (and the phone's pictures). A draft, the focus session and a routine played show in it rather than in windows of their own: Qt for Android called a window already gone as Sioul was left from the recent apps with drafts open ([docs/android.md](android.md), "One window"; tst_onewindow.qml).
- `readonly property var sioulLocale: Qt.locale(sioul.text("qt-locale"))`: Month and day names in Sioul's language, not the system's.
- `readonly property bool compact: window.width < 720`: A phone, or a window as narrow: the places pulled over the pages from the left.
- `property bool placesOpen: false`
- `property bool placesMade: false`: The places made the first time they show, then kept ([Places.qml](#qml-places)): a phone's drawer at its first ☰; the column beside the pages at once.
- `readonly property bool placesNamed: …`: Their names beside their icons, or their icons only: the button at the title bar's left end (at their foot where the status line is at the bottom), F9, or Settings ▸ Display, one setting; wherever they are beside the pages.
- `readonly property bool railShown: !window.compact`: The places beside the pages: a window wide enough; never hidden.
- `property var menuAt: null`: Where a long press opened a menu, for the menu to come there ([SioulMenu.qml](#qml-sioulmenu)): a touch screen has no cursor to place it at. Forgotten after a moment.
- `readonly property var pageNames: …`: Each page's name, by its place in the pages' stack.
- `property var made: …`: Each page is made when it is first shown, then kept: the window opens with the Porch alone, and a page asked for (a link, "New") is made before it is used, as the page is set first.
- `readonly property var pageFiles: …`: Each page's file, read the first time it is made (setSource, for their required properties): what it imports (maps, PDFs, sites, sounds) is loaded then, not as the window opens. Android has its own Sites page.
- `readonly property var porchPage: porchPageLoader.item`
- `readonly property var tasksPage: tasksPageLoader.item`
- `readonly property var mailPage: mailPageLoader.item`
- `readonly property var sitesPage: sitesPageLoader.item`
- `readonly property var agendaPage: agendaPageLoader.item`
- `readonly property var contactsPage: contactsPageLoader.item`
- `readonly property var notesPage: notesPageLoader.item`
- `readonly property var projectsPage: projectsPageLoader.item`
- `readonly property var timePage: timePageLoader.item`
- `readonly property var budgetsPage: budgetsPageLoader.item`
- `readonly property var healthPage: healthPageLoader.item`
- `readonly property var accountsPage: accountsPageLoader.item`
- `readonly property var parametersPage: parametersPageLoader.item`
- `readonly property var papersPage: papersPageLoader.item`
- `readonly property var textsPage: textsPageLoader.item`: texts: the Texts page, a computer's only (a phone has its own SMS app).
- `readonly property var lettersPage: lettersPageLoader.item`: Paper letters: their own page, waiting then filed ([LettersPage.qml](#qml-letterspage)).
- `readonly property var chainPage: chainPageLoader.item`: The chain of ties from one thing ([ChainPage.qml](#qml-chainpage)), opened from any thing's card or menu.
- `readonly property var suppliesPage: suppliesPageLoader.item`: Supplies: what is used up or sold, and what is left of it ([SuppliesPage.qml](#qml-suppliespage)).
- `readonly property var bookmarksPage: bookmarksPageLoader.item`: Bookmarks: knowledge about the world, captured web pages and files ([BookmarksPage.qml](#qml-bookmarkspage)), on computers.
- `readonly property var rulesPage: rulesPageLoader.item`: Rules: what Sioul does by itself when something happens, the last place ([RulesPage.qml](#qml-rulespage)).
- `property int chainFrom: 0`: The page it was opened from, which Back gives again.
- `property var thingShown: null`: The thing last shown with its card's buttons ([ThingActions.qml](#qml-thingactions)), whose ties Ctrl+G opens.
- `readonly property var shownPage: …`: The page in view; on a phone, a page showing one thing it opened (a message, a task) says so (canGoBack) and closes it (back()).
- `readonly property bool canGoBack: …`
- `readonly property alias cardHost: cardHost`: Every object's card, where you are ([CardHost.qml](#qml-cardhost)), and what it shows: the agenda, Tasks and Health outline the open thing.
- `readonly property var cardRef: cardHost.ref`
- `readonly property var moment: …`: Work time or quiet time: \{quiet, reason, until, line, hours\}.
- `property bool drawn: false`: The start timed (on Android, and with SIOUL_TIMING): the first frame drawn.
- `property alias now: clock.now`
- `property alias today: clock.today`
- `property real backAt: 0`: When Sioul last came back on the screen (Unix seconds): a dose's mark is being read until the Health job reads again after it ([WeekPlanning.qml](#qml-weekplanning)).
- `property string lastDone: ""`: The task just done, and the status line that said so.
- `property string lastDoneSaid: ""`
- `property var lastDoneSupplies: null`: Its supplies (`supplies::task_supplies`): what it used, "Change…" in the status line.
- `property var noticed: null`: What the tray's last notice is about (\{address, hint, until\}, `onTrayNotice`): a click on its message opens it, once, until then.
- `readonly property int noticeKept: 6 * 3600 * 1000`: Clicked later than this, a notice opens nothing: its sheet would close another day.
- `readonly property var howWasItPopup: howWasItForm.item`
- `property alias mailFrom: mailOpener.from`
- `readonly property var vaultKeys: …`: What asks a security key for a vault's dialog ([VaultUnlock.qml](#qml-vaultunlock)'s `keys`): Bitwarden's page, held unseen; none on a phone, which has no Qt WebEngine.
- `property Component composer: null`: What a draft is written in ([ComposeWindow.qml](#qml-composewindow), a phone's [Compose.qml](#qml-compose)): read the first time a draft opens.
- `readonly property bool panelsAside: …`: A phone's draft open: the focus session and a routine played step aside until it closes, so that they never cover what a draft shows at its foot (Attach, the line that says what stops sending, the security key's PIN, Send) nor, with the keyboard up, the text being typed. Their time goes on, read from the clock when they come back.
- `readonly property var routinePlayer: routinePlayerLoader.item`
- `readonly property var focusWindow: focusWindowLoader.item`
- `readonly property var offer: …`: What the status line offers now: \{kind, date, line, button\}, kind "" for nothing.
- `readonly property var pauses: …`: The two pauses ([docs/pauses.md](pauses.md)): Free time's choices and today's end of work.
- `property string freeSaid: ""`: The end of work said once, back from free time: "Keep my usual end" shows beside it.
- `property var undoMore: null`: A move on the agenda's timeline, as the plan answered it: what the status line says after its Undo's line (\{line, more\}: "2 tasks moved around it."), and for a meal, a nap or the night, "Every day" beside it (\{line, date, key\}); null without.
- `property var everyDay: null`
- `property var undoShow: null`: A rule saved that the Rules page's search hides (\{line, show\}): "Show it" beside Undo.

**Functions**

- `function hideToTray()`: Hidden in the tray, Sioul going on behind; said once, the first time.
- `function bringBack()`: Shown again as it was (from the tray), and brought forward. `visible` first: declared above, it went false with hide(), and `visibility` set against it warned "Conflicting properties 'visible' and 'visibility'".
- `function simulateSystemBars(top, right, bottom, left)`: For the window's pictures and tests: Android's system bars stood in for (points on each side), as Qt's safe area gives them to every item, the overlay's popups included ([SafeDialog.qml](#qml-safedialog)), and drawn as a dim band.
- `function toggleShown()`: The tray's click: hidden when the window is in front, else brought back.
- `function quitSioul()`: Quit for good: the tray's menu, Ctrl+Q.
- `function toggleFullScreen()`: F11: full screen, or back to how it was.
- `function toggleMaximized()`: The title bar's double click and its button ([TitleBar.qml](#qml-titlebar)): maximized, or back to its size; from full screen, back to how it was.
- `function makePages()`
- `function goToPlace(index)`: The chain of ties from a thing, by its address ([docs/tasks.md](tasks.md), "The chain of ties"). The place at `index` in the menu's order (Ctrl+1 to Ctrl+0), when this device shows that many.
- `function openChain(uri)`
- `function closeChain()`: Back from the chain: the page it was opened from.
- `function goBack()`: Back, on a phone (its button and Android's) and Escape: the card first, then what the page opened.
- `function backTaken()`: Android's Back (and a mouse's), under whatever popup is open, which closes first on its own (it holds the focus: [SafePopup.qml](#qml-safepopup)): the places put away, else the card or what the page opened closed, else back to the Porch. A draft open over the pages (a phone's) closes first, saved. False on the Porch with nothing open: Android's own Back then (Sioul goes to the background).
- `function compose(kind, key)`: Starts a draft ("new", "reply", "reply-all", "forward") and opens its window.
- `function writeTo(recipients)`: "Write" from a contact: a new message to them.
- `function openContact(key)`: A sender's contact, from a message.
- `function openPerson(id)`: A person's page, in Contacts ([docs/persons.md](persons.md)).
- `function newContactWith(number)`: A new contact with a number filled in: a call's line on a computer's Porch ([CallsSection.qml](#qml-callssection)).
- `function openTask(uid)`: A task's card, where you are (the window's one TaskPanel, in the card host).
- `function showAgendaDay()`: Today in the agenda's Day: what Tasks ▸ The day opens (the unified agenda, part 2).
- `function showAgendaWeek()`: This week in the agenda's Week: what Health's Week opens (part 5, for one release).
- `function openNote(path, anchor)`: A note, at one of its headings when `anchor` names one ("Money").
- `function makeEvent(title, note, link)`: A new event made from a message or a task, the link kept.
- `function addLinked(kind, source)`: Something new tied to `source` (\{uri, kind, key, title, start, name, address, trust\}), as Add…'s one table says (sioul_core::adding, read through `sioul.addFill`): its form opened where that kind lives, filled from what the thing gives for it, and tied to it once made (each form's `tie`). A task opens as a new task's full form, its title and its tie given: made once its title is. What the table makes of each pair is written in [docs/tasks.md](tasks.md), "What Add… makes from what".
- `function newThing(kind)`: Something new from the "New" menu: opened where that kind lives.
- `function suppliesAsk(uid, mode)`: What a task done used, said again ("used"), or how many came in for a task to resupply ("arrived") ([SuppliesUsed.qml](#qml-suppliesused), made the first time).
- `function trayMessageClicked()`: The tray's message clicked ([Tray.qml](#qml-tray)): what its notice offered while it holds; the window brought back in any case.
- `function open(address, hint)`
- `function openFile(url)`: A file a notice names (a file a site offered, in Downloads or a folder you chose): a folder in the file manager; a file with the desktop's own application, a program never, its folder instead ([docs/sites.md](sites.md), "Downloads").
- `function downloadOpened(address)`: What a download's notice opens (`sioul:download/<id>`), as this session kept it (downloads.rs).
- `function reviewFromTray(kind)`: The tray's menu ([Tray.qml](#qml-tray)): the work day ("work") or the whole day ("night") closed at any hour, on its sheet in the window.
- `function howWasIt(uid)`: How a task just done was: its ratings as felt, if you want to say ([HowWasIt.qml](#qml-howwasit), made the first time).
- `function askPayment(kind, key, trust)`: "A payment…" from a message, by its file (`kind` "mail", `trust` its sender's level), or a paper letter, by its id (`kind` "letter"): a short form filled from what it says, any budget ([PaymentForm.qml](#qml-paymentform), made the first time).
- `function routeTaskFor(project, route)`: A project's route that makes a task of each message: its form ([RouteTask.qml](#qml-routetask); [docs/notes-folder.md](notes-folder.md), "Routes that make tasks"), `route` as its row in the routes' editor has it. Nothing opens it since the project's mail card became rules ([docs/rules.md](rules.md), part 10) and a message's "Make a task of mail like this…" became "For future mail like this one…" (13 December 2026).
- `function editRuleScoped(rule, scope)`: A face's rule in the one editor, part of it fixed ([RuleEditor.qml](#qml-ruleeditor)'s `editScoped`): a project's mail card's "More conditions…" and "Make a task of each message…".
- `function ruleFromMail(key)`: A message's "For future mail like this one…" (the reader's ⋮, the mailbox's and the Porch's row menus; once each, [docs/client.md](client.md), "A message's menus"): the rule's editor filled from the message (its sender's proven domain, what Sioul recognises in it, its project; [docs/rules.md](rules.md)), over the page where it was asked, where it is told what to do with such mail, a task of each included; saved, the status line says the rule.
- `function openAccounts()`: Mail ⚙ at one of its settings ("mail.filter", "topics.list"): where a rule kept in Mail (a filter, a topic's senders) is changed. Accounts, from an event's card whose invitation waits for an account to send it.
- `function openMailSetting(key)`
- `function newFilterFrom(conditions)`: The search's "Make it a filter…" ([MailSearch.qml](#qml-mailsearch)): a new mail filter with its conditions (\{conditions, match\}, as the filters write them), last in the list, its editor open in Mail ▸ ⚙ to choose what it does. Once the filters are rules, a new rule instead: the rule's editor, filled with the search, which saves it last in the list, after the folded filters.
- `function linkFrom(source, kind)`: "Link to…": the picker, for `source`.
- `function showNewMenu()`: Something new, of any kind, under the New button.
- `function togglePlaces(byKeys)`: The places' names shown beside their icons, or their icons only (the button at the title bar's left end, or at their foot where the status line is at the bottom; F9; the setting of Settings ▸ Display). On a phone, or in a window as narrow, the drawer pulled out or put away instead. The keyboard's focus on the places or on the button stays on the button, with a ring when it came by the keyboard (`byKeys`).
- `function sayRailTip(button, shown, ms)`: The places' names and keys, at the right of the button under the pointer, reached by the keyboard or held by a finger ([RailButton.qml](#qml-railbutton)): one tip for them all, made the first time one is asked for. Half a second on hover; at once, for `ms` milliseconds, after a long press.
- `function askDose(key)`: A dose marked late, or due while Sioul was closed: when it was taken ([DoseTaken.qml](#qml-dosetaken), made the first time); the pages showing doses read them again.
- `function showStorageMove()`: The window of the move of Sioul's lists out of the notes folder ([StorageMove.qml](#qml-storagemove), made the first time): by itself once, when every device knows the new places; from Settings ▸ Sharing at any time.
- `function askNeed(key)`: A meal's, a nap's or the night's question (later, at another time, not today), or "" to note where you stopped alone ([Interruption.qml](#qml-interruption), made the first time); the pages showing them read again.
- `function openDated(item, fromCard)`: A thing's card, where you are (the unified agenda, part 3), by the reference every row carries (its kind, its source's key, start or date, its task): an appointment's, a task's (a step, a time block, a task done), a meal's, a nap's or the night's, in the card host; a dose its day in Health, its row lit, where its medicine is named; days off where they are set. From a card (`fromCard`): the card it came from kept, one level deep. A dated thing's card for a link or a reminder: its kind and key from its address; false when it has none here (a past payment, a paid invoice).
- `function showRules(section, words, project, rule)`: A paper letter on its page ([LettersPage.qml](#qml-letterspage)), its card in view: from the Porch's row, a link, a reminder. Made the first time if need be. The Rules page ([RulesPage.qml](#qml-rulespage)): where Settings ▸ Rules led before, and every door to it. `section`: one section opened and in view ("message"), nothing else closed; `words` searched for; `project`: one project's rules, by its id; `rule`: that rule's card open ([RulesTab.qml](#qml-rulestab)'s `showDoor`).
- `function openLetter(id)`
- `function openPage(kind, key)`: A contract's page, or a budget's (a dated card's "Its page").
- `function agendaShown()`: The agenda shown now: Tasks ▸ The day's while it is in sight (the same page, [AgendaPage.qml](#qml-agendapage), given the Day alone), else the Agenda's.
- `function agendaAgain()`: The agenda's days read again (a date asked changed in its card: its mark follows).
- `function openCard(ref, fromCard)`
- `function openThing(item, fromCard)`: Whatever a link leads to: a task's or an event's card where you are (from a card, `fromCard`, the card it came from kept), the rest opened where it lives.
- `function openMail(ref)`
- `function mailBack()`
- `function openSite(id)`: A site of the Sites page, opened.
- `function openProject(id)`: A project's page.
- `function openInvoiceDraft(id)`: Money ▸ Invoices, a draft in its editor: a project's Make the invoice, a contact's Bill this client.
- `function openInvoice(number)`: Money ▸ Invoices, an issued invoice in its pane.
- `function openDeclaration(anchor)`: The declaration view at a day of its period ("" today's): the Porch's declaration and DES rows.
- `function showTasksOf(id, mode)`: A project's tasks, as a board, a list or a calendar.
- `function openDraft(id)`: A draft opened: in its window on a computer, over the pages on a phone; brought forward when it is already open.
- `function setDraftsAside()`: A phone's drafts closed, each saved as Back saves it, the last opened first.
- `function bringDraft(open)`: A draft brought forward: its window raised; on a phone, put on top of the others.
- `function stackDrafts()`: A phone's drafts in the order they were brought forward, the last on top and its keys working.
- `function copy(text)`: Copies text onto the system's clipboard (`copyText`); whether it holds it then.
- `function reachesTab(): var`: Settings ▸ What reaches you, once made ([ReachesTab.qml](#qml-reachestab)): for the pictures' steps.
- `function wordsTab(): var`: Settings ▸ Words ([WordsTab.qml](#qml-wordstab)), once its tab was shown: the demo steps open its lines.
- `function openPersonSheet(key, addresses)`: How someone reaches you ([PersonSheet.qml](#qml-personsheet), made the first time): a contact's card by its file or UID, or a sender's addresses (a JSON array).
- `function openTexts(id)`: texts: the Texts page ([TextsPage.qml](#qml-textspage)), at a conversation by its id when one is given; a device with telephony (a phone, a tablet with a SIM) has its own SMS app, where the conversation opens.
- `function showParameters(key)`: A setting, by its key, where it lives ([SettingDoor.qml](#qml-settingdoor)): Settings at its tab (the hours, from the Porch), or the ⚙ of the page that reads it.
- `function sitesWeb()`: The sites' one web profile and Bitwarden's page that asks a security key ([SitesWeb.qml](#qml-sitesweb), held by `sitesWebLoader`, at the end of this file): on computers only, made the first time a site's view or a vault's dialog wants it, from Sites or from Accounts.
- `function joinDevices(how)`: The Porch's card "Join your other devices": Settings ▸ Your folder and sharing, where the join begins ([SharePanel.qml](#qml-sharepanel), [JoinPanel.qml](#qml-joinpanel)): "murena", "nextcloud" (its address asked), "folder" (a sync app's).
- `function loadTray()`: The system tray, on a computer, once the window shows (onFrameSwapped); never while taking the documentation's pictures. Plasma's tray menu is made of widgets: Sioul runs as a widgets application there (cpp/application.cpp).
- `function playRoutine(routine)`
- `function watchMoved(ref)`: A meal or a nap had already ("Had it"): watched on the agenda's timeline, as a move is.
- `function setFreeTime(on)`: Free time on or off: on, the line on where you stopped when a session stopped (GP3); off, the end of work said once, with its key (GP11, GP16).
- `function freeMenu()`: Free time's menu, a right click or a long press on its button: back, the usual end kept, nothing at all; nothing opens when none applies ([StatusLine.qml](#qml-statusline)).
- `function reviewDay(kind)`: "work" or "night": the review's sheet.
- `function showClosing(closing)`: The work day closed from the sheet: the Tasks page's screen says where everything went, over the page shown (the Tasks page made if it was not).

### Clock {#qml-clock}

[`crates/sioul-app/qml/Clock.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/Clock.qml) · based on [`QtObject`](https://doc.qt.io/qt-6/qml-qtqml-qtobject.html)

Now, for the whole window ([main.qml](#qml-main)): one clock that the line at now in the day views, today's marks and the pages that read again as time passes all follow. `now` is the minute (Unix seconds at its turn), `today` the day ("2026-10-06"); each changes only when it turns, today first, so that a page reading again at the minute sees the new day. One timer, set again at each minute's turn from the wall clock: a timer counts only while the computer runs (asleep, it waits), and Qt counts a Timer on its animation clock, so the time is read at each turn, never counted. Read again at once when the window or the app comes back (`read`). Held while `paused` (a phone that put Sioul away), read again as soon as it is not.

**Properties**

- `property var source: () => Date.now()`: The time it reads, in milliseconds since 1970: the system's, unless a test gives its own.
- `property var offset: null`: The time zone Sioul shows, its offset from UTC at an instant (ms, both): `zone::current`, [main.qml](#qml-main) gives `zoneOffset`; none (null) for JavaScript's own.
- `property bool paused: false`
- `property real now: Math.floor(Date.now() / 60000) * 60`: The system's time as it is made, its source's once made, then at each turn.
- `property string today: clock.dayOf(clock.wall(Date.now()))`
- `property real turnedAt: 0`: The last minute said turned (minutes since 1970).
- `readonly property Timer turn: …`

**Signals**

- `signal turned`: Each minute's turn, paused or not: the backend's minute rides on it.

**Functions**

- `function wall(ms)`: An instant (ms) as a date whose own clock reads the time zone Sioul shows: moved by that zone's offset, and by JavaScript's own back, whatever zone JavaScript believes it is in.
- `function dayOf(d)`: "2026-10-06": a day as the pages and the views write it.
- `function read()`: The time read again: what changed is said, nothing else.
- `function arm()`: To the next minute's turn, a little after it: set again at each turn, so that a turn come early or late (the computer woken) is not carried on.

### PauseCover {#qml-pausecover}

[`crates/sioul-app/qml/PauseCover.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/PauseCover.qml) · based on [`Rectangle`](https://doc.qt.io/qt-6/qml-qtquick-rectangle.html)

The pause's screen ([docs/pauses.md](pauses.md), P11–P17): over Sioul's whole window, Sioul's content only (on a phone the system stays free: calls, other apps, emergency dialling). A few literal lines about Sioul, never about you; your own list of what helps, folded; your line and the breathing guide if you set them; the emergency number and the crisis line of your country, one tap each; one button to come back, nothing asked. Nothing moves unless you start it: no count, no countdown, no question. Coming back, the same calm ground says it in a few words, with the one offer, then goes.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property bool trial: false`: A try-out from the setup: the screen as it will be, nothing held.
- `property var back: null`: After "Come back": the return's words (\{title, day, tomorrow, lighten, go\}), else null.
- `property var screen: …`: Read again each time the cover shows: the setup may have changed.
- `property bool listOpen: false`
- `property bool numbersOpen: false`
- `property bool lightened: false`
- `property alias guideRunning: guide.running`: The breathing guide moving (its button, a tap on it).

**Signals**

- `signal coming`: "Come back" pressed: the cover stays for the return's words.
- `signal done`: The try-out ended, or the return was read.

**Functions**

- `function reload()`
- `function comeBack()`: Back from the pause: the return's words, the same ground under them.

### Places {#qml-places}

[`crates/sioul-app/qml/Places.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/Places.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

The places, on the left of the window ([main.qml](#qml-main)): New, then the places where your things live, then, apart at the bottom, closing the work day or the day (at any hour), the accounts, the rules (actions between your things, no thing of their own: the owner's word of 5 December 2026), the settings and one button that refreshes everything; at its foot, level with the status line where that line is at the bottom, the button that shows their names or keeps their icons only (F9; on a computer, at the title bar's left end). One icon each ([RailButton.qml](#qml-railbutton)), their names beside them when `named`; scrolled when the window is too short for them all. Made the first time they show: a phone's drawer is not made before ☰ is pressed.

**Required properties (whoever makes it must give them)**

- `required property var window`
- `required property var theme`
- `required property var sioul`
- `required property bool named`: Names beside the icons: in a phone's drawer, else as Settings ▸ Display says.

**Properties**

- `readonly property int row: …`: A row: a finger's in a narrow window or on a touch screen (`theme.touch`), a pointer's elsewhere.
- `readonly property int inset: column.named ? 8 : 6`: The buttons' margin on each side.
- `readonly property alias addButton: newButton`: What the window reaches: New (its menu comes under it), the button that shows the names or keeps the icons (the keyboard's focus stays on it), the places.
- `readonly property alias namesButton: namesToggle`
- `readonly property alias list: placesList`
- `readonly property alias repeater: placesRepeater`

**Functions**

- `function revealCurrent()`: The place shown, brought into view in the list: as the list is made, as the drawer opens on a phone, or as the page changes, so that a place far down the list (Rules, the last) is seen chosen.

### RailButton {#qml-railbutton}

[`crates/sioul-app/qml/RailButton.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/RailButton.qml) · based on [`Button`](https://doc.qt.io/qt-6/qml-qtquick-controls-button.html)

One button of the places ([Places.qml](#qml-places); at the title bar's left end, [TitleBar.qml](#qml-titlebar), the one that shows their names): its icon, and its name beside it where names are shown (a phone's drawer; Settings ▸ Display ▸ "Show the places' names beside their icons"). Its name and its key are said when the pointer rests on it, when the keyboard reaches it, at a long press on a touch screen (which then opens nothing), and to screen readers. The place shown is marked quietly: a soft tint of the accent, its icon in the accent, a short bar on its left; the keyboard's focus by a ring. Light, as it is made with the window: an icon read on a thread, one line of text, empty unless names are shown; the places' tip is one for the whole window ([main.qml](#qml-main)'s sayRailTip).

**Required properties (whoever makes it must give them)**

- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).
- `required property string iconName`: Its icon, by its freedesktop name.
- `required property string name`: What it is, in words: said in its tip and to screen readers, shown when `named`.

**Properties**

- `property string keys: ""`: Its key ("Ctrl+2", "F9"), said with its name; "" for none.
- `property bool named: false`: Its name shown beside its icon.
- `property string after: ""`: Written after its name when it is shown: "  ▾" for a menu.
- `property bool place: false`: A place: checked for screen readers while it is the one shown.
- `property bool current: false`: The place shown: marked, and checked.
- `property bool filled: false`: New: filled with the accent, the window's one such button.
- `property string tip: …`: What its tip says: its name, and its key.
- `property var sayTip: null`: Where its tip is said: the window's function (button, shown, milliseconds), at the right of the places; else Qt's own tip, above it.
- `property bool held: false`: A long press on a touch screen said its name: letting go opens nothing.
- `readonly property alias glyph: glyph`: Its icon, for the window to turn (the sync's button while it syncs, [Places.qml](#qml-places)).

**Signals**

- `signal chosen`: Clicked, or Space or Enter, unless a long press only said its name.

**Functions**

- `function showTip(shown, ms)`: Its tip shown or hidden for `ms` milliseconds: by the window when it says the places' tips (`sayTip`), else by Qt.

### RestCover {#qml-restcover}

[`crates/sioul-app/qml/RestCover.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/RestCover.qml) · based on [`Rectangle`](https://doc.qt.io/qt-6/qml-qtquick-rectangle.html)

A page that waits (quiet time, or while you sleep): one line over it, what may still be done then, and the page itself if you ask ([docs/areas.md](areas.md)).

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).
- `required property string line`: The one line said over the page ("Sleep: nothing disturbs until 07:00.").

**Properties**

- `default property alias content: more.data`: Shown under the line: what may still be done then.

**Signals**

- `signal shown`: "Show anyway" was pressed: the page is shown all the same.

### SioulWindow {#qml-sioulwindow}

[`crates/sioul-app/qml/SioulWindow.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SioulWindow.qml) · based on [`ApplicationWindow`](https://doc.qt.io/qt-6/qml-qtquick-controls-applicationwindow.html)

A window of Sioul: the theme's colours given to Qt's controls, the same in every window (the main one, writing, focus, portals). What you type in has a fill of its own, the theme's `field` (Qt's `base`: text fields, boxes to tick, spin boxes); its border and a flat button's outline, the theme's `edge`, are drawn by Sioul's overrides of the Basic style, which read the window's `theme` (qml/style/, cpp/style.cpp).

**Required properties (whoever makes it must give them)**

- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)). Its colours are given to Qt's controls in the window.

**Properties**

- `property var focusTrail: []`: The keyboard's focus, kept in sight and never lost ([docs/qt-quick.md](qt-quick.md), "The keyboard's focus"; accessibility pass 1, December 2026). The item that takes it is scrolled into view in whatever scrolls around it (a page, a card, a list). When the item that holds it is hidden or goes (a card or a pane closed by Escape, a page left), the focus goes back to the last item that held it and still shows, rather than staying on nothing a screen reader can say.

**Functions**

- `function focusShows(item)`: Whether an item can be seen where it is: shown (with every parent), of some size, in this window.
- `function mendFocus()`: The focus on nothing that shows: back to the last item that held it and still shows.
- `function revealFocus()`: The item with the focus scrolled into view in each Flickable around it (a ScrollView's, a ListView), a few points of room around it; nothing moves when it shows already.

### SitesWeb {#qml-sitesweb}

[`crates/sioul-app/qml/SitesWeb.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SitesWeb.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

The sites' one web profile, and Bitwarden's page that asks a security key, held by the window on computers ([main.qml](#qml-main)'s `sitesWeb`), made the first time either is wanted: a site's view ([SitesPage.qml](#qml-sitespage)), or a key asked by a vault's dialog, from Sites or from Accounts ([VaultUnlock.qml](#qml-vaultunlock)), so that both pages open the vault the same way. One profile for every site and for the vault's page: logins kept, files cached on disk. Its prototype, once complete, starts Chromium (some 25 MB in Sioul's process and 45 MB in its zygotes): made only when a site's view or a key's page needs it. A key signs only for the page it is asked from, and Bitwarden takes signatures for its vault's address only: its own light page is loaded, held unseen in the dialog; the key's PIN, when it has one, comes in Sioul's own dialog, above ([WebAuthDialog.qml](#qml-webauthdialog)). Android has neither: no Qt WebEngine there, and no key asked (build.rs lists this file for computers only).

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `readonly property var webauthnFix: …`: In every page, before its own scripts: Qt 6.10–6.11 never answers PublicKeyCredential.getClientCapabilities(), and sites asking for a security key wait for it forever (QTBUG-149575); without it they ask the key directly. Injection point 2: DocumentCreation; world 0: the page's.
- `property WebEngineProfile made: null`: The profile, once made (`profile()`).

**Functions**

- `function profile()`: The profile, made from its prototype the first time, complete once made: no view exists before it.
- `function keyPage()`: Bitwarden's page that asks a security key, for a vault's dialog ([VaultUnlock.qml](#qml-vaultunlock)'s `keyView`), the profile made first: a new page for each ask, given what it asks (\{mode, page, script\}) once made.

### Theme {#qml-theme}

[`crates/sioul-app/qml/Theme.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/Theme.qml) · based on [`QtObject`](https://doc.qt.io/qt-6/qml-qtqml-qtobject.html)

The colours, spacing and reading type of every window: muted, with even steps of lightness, no pure white or black, no red for lateness ([docs/design.md](design.md), "Keyboard and senses"). Light or dark follows the desktop.

Each pair that is drawn together keeps its contrast: text on surfaces, light text on the accent, text on the hover tint and on the selection. Qt's Basic style draws a hovered list entry in `highlightedText` on `light`, and selected text in `highlightedText` on `highlight`: both are given colours that read on each other here ([SioulWindow.qml](#qml-sioulwindow)).

**Properties**

- `property bool dark: false`: Dark or light: the desktop's, unless forced (for the window's images).
- `readonly property color background: dark ? "#1e1f1c" : "#f5f2ec"`
- `readonly property color surface: dark ? "#272824" : "#fbfaf7"`
- `readonly property color text: dark ? "#e6e2da" : "#2d2a26"`
- `readonly property color muted: dark ? "#a8a297" : "#6b655c"`
- `readonly property color line: dark ? "#3b3b36" : "#e2dccf"`
- `readonly property color button: dark ? "#34352f" : "#ebe5d9"`
- `readonly property color hover: dark ? "#3a3b35" : "#e5ded1"`: Under the pointer, or chosen in a list: text keeps its own colour on it.
- `readonly property color pressed: dark ? "#55574f" : "#c9bfac"`: A pressed or toggled tool button, a scroll bar's handle: one step past the line.
- `readonly property color selection: dark ? "#5d8471" : "#5f8572"`: Selected text and keyboard focus rings: a mid tone, readable under text and around buttons.
- `readonly property color accent: dark ? "#93b5a2" : "#4c6b5c"`
- `readonly property color accentText: dark ? "#1e1f1c" : "#fbfaf7"`
- `readonly property color chosenTint: dark ? "#383f38" : "#d8ddd8"`: A button selected (one choice among several, a state that is on): a light tint of the accent under its 2-point frame in the accent, the accent a fifth (light) or a sixth (dark) of the way in from the cards; the text on it 10.4:1 light and 8.4:1 dark, the frame 4.3:1 and 4.8:1 against it (qml/style/StyleButton.qml, tests/qml/tst_style.qml). Named apart from the light or dark choice `chosen`, which [main.qml](#qml-main)'s Theme declares.
- `readonly property color field: dark ? "#191a17" : "#eeece6"`: What you type in or choose from (a text field, a text area, a combo box, a box to tick): a fill of its own, a step below a card's surface (light 93 L\* against the cards' 98; dark 9 against 16) and away from a filled button's; the text on it 12:1 light and 13.5:1 dark, the placeholders 4.9:1 and 6.9:1.
- `readonly property color edge: dark ? "#807d73" : "#857d71"`: The firmer border of what you type in, and the outline of a flat button: 3:1 or more against the field, the cards, the page and a filled button, in both themes (WCAG's contrast for what tells a control apart).
- `readonly property color focusEdge: dark ? "#d4e1da" : "#27372f"`: The border of a field with the focus, 2 points: the accent's hue, darker on light pages and lighter on dark ones, so as to stand 3:1 or more against the border at rest (3.1:1 both) and 10:1 or more against the fill.
- `readonly property color warm: dark ? "#d4a56c" : "#8f6330"`
- `readonly property color forged: dark ? "#d38e70" : "#97573a"`
- `readonly property color focus: dark ? "#c9d9cf" : "#2f4a3d"`
- `readonly property var accents: …`: Each address's colour (the unified mailbox's part 4; 9 December 2026), in order of the addresses' priority unless chosen in Accounts (`mailbox::tints`). Eight hues after Okabe and Ito's palette for colour blindness: the first six stay apart (ΔE2000 7 at least) for normal vision, deuteranopia, protanopia and tritanopia alike (Machado 2009 at full severity); no two blues among them, light #4 a rose and dark #3 a red (review of 10 December, F12). `accents`: the left edge of a message's row wherever several addresses mix, 3:1 at least against the page, the hover and the chosen row in both themes; `tints`: the same hues, quiet, under an address's letter, the window's own text on each 10:1 light and 4.5:1 at least dark (tst_mailbox.qml measures all of it).
- `readonly property var tagPalette: …`: The same hues as `accents` on light pages: the palette a tag's colour is chosen from ([TagLookEditor.qml](#qml-taglookeditor)), kept as written; drawn on a dark page as the dark accent of its place (`tagColour`).
- `property var tagLooks: ({})`: Tags' looks ([docs/looks.md](looks.md)), as the shared settings keep them (`sioul.tagLooks`, which [main.qml](#qml-main) gives): \{type: \{key: \{icon, colour, coloured\}\}\}.
- `readonly property var tints: …`
- `property bool compact: false`: A phone held upright: narrower margins and spacing ([main.qml](#qml-main) says when).
- `property bool touch: false`: Fingers rather than a mouse (a phone, or the runner's phone size): what is tapped is kept a fingertip wide ([CostTiles.qml](#qml-costtiles)).
- `readonly property int gap: compact ? 10 : 16`: The spacings, by what they part ([docs/qt-quick.md](qt-quick.md), "The look of each kind of thing", rule 17); a page uses these names, never a number of its own. Around a page and between its sections, cards and columns.
- `readonly property int sectionGap: gap`: Between two sections of a card or a column.
- `readonly property int rowGap: 8`: Between the rows of a group (a section's fields, a list's lines in a card).
- `readonly property int labelGap: 6`: Between a label and the control it names, beside or above it.
- `readonly property int cardPadding: compact ? 10 : 14`: Inside a card or a section's frame, on every side ([Panel.qml](#qml-panel), [Section.qml](#qml-section)).
- `readonly property int indent: 24`: One step of indentation: what a fold holds sits under its words, past its arrow ([Fold.qml](#qml-fold)); a level nested under another, one step more.
- `readonly property int radius: 6`
- `readonly property int readable: 720`: A page's column of text and forms ([PageColumn.qml](#qml-pagecolumn)): a legible width, centred.
- `readonly property Component fieldMenuMaker: Qt.createComponent("FieldMenu.qml")`: The menu of what you type in or select ([FieldMenu.qml](#qml-fieldmenu): Cut, Copy, Paste, Select all), which Sioul's fields make at the first right click or long press (qml/style/), in the words the window gives (`fieldWords`).
- `property var fieldWords: …`
- `readonly property bool fieldMenu: …`
- `property string readingFamily: ""`: Long text (notes, mail, a task's notes): the family, size and spacing chosen in Settings ▸ Display (`reading.*`).
- `property int readingSize: 16`
- `property real readingSpacing: 1.5`: Line height, as a multiple of the font's (1.5 reads more easily than Qt's 1.0).
- `readonly property real bodySpacing: …`: Long text as it is read in place (a message's body, a note's or a task's notes shown, not edited): the reading spacing a quarter of a line tighter (1.25 for 1.5, never under 1.15), and a paragraph's space below it half a line of its type ([docs/looks.md](looks.md), "Long text").
- `readonly property int paragraphGap: Math.round(theme.readingSize * 0.5)`
- `readonly property var kindIcons: …`: Each kind of thing by its icon, wherever things are listed.
- `readonly property var familyColours: …`: The chain of ties' families ([ChainBadge.qml](#qml-chainbadge)), each told by its shape first and its colour after, never by colour alone: Paul Tol's "muted" scheme (teal, indigo, rose, olive, cyan, purple), darker on light pages and lighter on dark ones, each at 4:1 or more against the page and the cards.
- `readonly property var chartColors: …`: The projects in the Time page's bars: calm, and apart from each other.
- `readonly property var taskKindIcons: …`: Each kind of task by its icon.
- `readonly property var ownColourIcons: …`: The bundled icons that are drawn in colours of their own at a button's size (Breeze's applications, places, documents, weather, the shields and the lock): a tint would make each a solid shape, a white disc or a black square. Buttons draw these in their own colours, and tint only the symbolic ones (qml/style/StyleButton.qml). Written by tools/bundle-icons.py from the bundle itself: run it again rather than changing the list by hand. own-colour icons: begin
- `readonly property string mono: …`: Fixed-width type: "monospace" names a font on Linux only; Windows and macOS have their own.

**Functions**

- `function darkFrom(chosen: string, scheme: int, lightness: real, highContrast: bool): bool`: Whether the window is dark: the colours chosen in Settings (`chosen`, "dark" or "light"); else, with high contrast on, the system's own colours, by their lightness (`lightness`, the palette's window colour); else the system's colour scheme when it says one (`scheme`, Qt.styleHints.colorScheme: Windows 10's style draws a light palette in dark mode); else the palette's lightness again. Pure, tried by tests/qml/tst_theme.qml; cpp/palette.cpp says the same for the icons chosen as Sioul starts ([docs/qt-quick.md](qt-quick.md)).
- `function tagKey(kind, name)`: A tag's key: a topic's id as it is, any other tag's name trimmed and in lower case.
- `function tagLook(kind, name)`: A tag's look, \{icon, colour, coloured\}; null for none (its name alone, in the text's colour).
- `function tagColour(colour)`: A tag's colour as drawn: a palette's colour as this theme's accent of its place, any other as chosen.
- `function fieldMenuFor(field)`: That menu for one field.
- `function sideWidth(available)`: A side panel's width (a page's settings, Health's): all of a phone's; on a computer, two fifths of the window and a little more, from 520 to 760 pixels, the page beside it keeping 240 at least.
- `function ownColours(name: string): bool`: Whether an icon, by its name, keeps its own colours on a button.
- `function spaced(html)`: Rich text with its lines and paragraphs spaced as long text is read (`bodySpacing`, `paragraphGap`): Qt's text documents take them from a style sheet. Qt gives a paragraph and a list 12 pixels above and below of its own, and draws `<div><br></div>` two lines high: a message's HTML comes here with its empty blocks taken out, and a paragraph break that no paragraph carries said as `class="gap"` on the next block (reading.rs, `spacing`), which takes a paragraph's space above it.
- `function plain(text)`: Words from a message, a site or a server, where Qt guesses HTML from a "&lt;" and has no textFormat to say otherwise (buttons, menu lines, tooltips, dialog titles): a word joiner after each "&lt;" keeps them plain. Else a name holding &lt;img src=…> loads an image from the network, or crashes a button. A Label takes `textFormat: Text.PlainText` instead.
- `function escaped(text)`: Words put into rich text on purpose (a link): escaped, so that they stay words.
- `function fileUrl(path)`: A file's path as a file:// address, each part escaped: "#", "?" or "%" in a name stay in it; a Windows path ("C:\\…") becomes file:///C:/…, a network folder ("\\\\server\\share") file://server/share, as the backend's `file_url` writes them and its `local_path` reads them back.
- `function localPath(url)`: A folder chosen in a dialog (a file:// address) as a path: on Windows "file:///C:/Users" is "C:/Users", not "/C:/Users", and "file://server/share" a network folder, "//server/share". On Android, the phone's own storage as its documents provider names it ("content://com.android.externalstorage.documents/tree/primary%3ADocuments%2FSioul": "primary" the phone, "home" its Documents, else a card's volume; "raw:" a path as is). "" for a folder that is no folder of this device: a cloud's own provider, which Sioul does not read.

### TitleBar {#qml-titlebar}

[`crates/sioul-app/qml/TitleBar.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/TitleBar.qml) · based on [`Rectangle`](https://doc.qt.io/qt-6/qml-qtquick-rectangle.html)

The window's own title bar, on a computer ([main.qml](#qml-main)): the status line ([StatusLine.qml](#qml-statusline)) across the whole width, at the top, where the system's title bar only took room. At its left end, over the places, the button that shows their names or keeps their icons only (F9); the window's buttons, minimize, maximize or restore, and close, on the side and in the order the system puts them (desktop.rs). Its empty space, the sentence included, moves the window when dragged and maximizes or restores it at a double click; the window's edges resize it ([WindowEdges.qml](#qml-windowedges)). While a pause covers the window, only the window's buttons stay, and the bar to move it.

**Required properties (whoever makes it must give them)**

- `required property var window`
- `required property var sioul`
- `required property var theme`

**Properties**

- `readonly property var buttons: …`: The window's buttons on each side, in order: \{left, right\}, each "minimize", "maximize" or "close", where the system puts them (desktop.rs); in the documentation's pictures, minimize, maximize and close on the right, wherever they are taken.
- `property bool covered: false`: A pause covers the window ([PauseCover.qml](#qml-pausecover)).
- `property real placesWidth: 56`: The places' width beside the pages, which the names' button spans when no window button is on the left: the status line starts where the pages do.
- `readonly property int inset: bar.window.placesNamed ? 8 : 6`: The places' buttons' margin on each side ([Places.qml](#qml-places)'s `inset`).
- `readonly property alias statusLine: line`
- `readonly property alias namesButton: namesToggle`

**Inline components (used inside this file)**

- `component WindowButton: ToolButton`: One of the window's buttons: its icon, its name said on hover and to screen readers; reached by Tab, never taking the focus from what you write in at a click. As tall as the bar: maximized, the last one reaches the screen's corner.

### Tray {#qml-tray}

[`crates/sioul-app/qml-desktop/Tray.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml-desktop/Tray.qml) · based on [`Platform.SystemTrayIcon`](https://doc.qt.io/qt-6/qml-qt-labs-platform-systemtrayicon.html)

Sioul in the system tray, on a desktop ([main.qml](#qml-main)): a click shows the window or hides it, Sioul going on behind it (reminders, medicines, mail at its hours, the sharing); its menu shows or hides the window, closes the work day or the whole day on its sheet in the window ([docs/reviews.md](reviews.md)), sets Reachable for an hour, As usual or Do not disturb for an hour, lets everything through for a quarter of an hour or until stopped, or quits. On macOS it is in the menu bar. On Windows the end of work's notice and the night's come as its messages, and a click on one opens what it offers ([main.qml](#qml-main)'s `onTrayNotice`). Without a tray (`available` false: GNOME without its extension, a bare window manager), closing the window quits, as before. Plasma's tray menu is made of widgets: on a computer Sioul is a widgets application (cpp/application.cpp), and this is loaded once the window shows ([main.qml](#qml-main)'s loadTray). Kept out of qml/: the phone's build reads that folder for the modules to carry, and this one would bring Qt Widgets along for a tray Android has not (build.rs).

**Required properties (whoever makes it must give them)**

- `required property var window`
- `required property var sioul`

### WindowEdges {#qml-windowedges}

[`crates/sioul-app/qml/WindowEdges.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/WindowEdges.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

The window's edges, on a computer where Sioul draws its own title bar ([main.qml](#qml-main), [TitleBar.qml](#qml-titlebar)): pressed and dragged, an edge or a corner resizes the window as the system's borders would, the system doing the resizing (snapping, tiling); the pointer takes the resizing shape there. Six pixels inside each edge, the corners sixteen along each; nothing while the window is maximized or full screen, which have no edge to pull.

**Required properties (whoever makes it must give them)**

- `required property var window`

**Properties**

- `readonly property int grip: 6`: How far in from each edge a press resizes, and how far along each edge a corner reaches.
- `readonly property int corner: 16`

**Inline components (used inside this file)**

- `component Edge: MouseArea`: One edge, its corners at its ends.

## The status line and its applets

The line along the window's edge (at its top on a computer, at its bottom on a phone): what just happened, what now is, and the small switches beside it.

### HowWasIt {#qml-howwasit}

[`crates/sioul-app/qml/HowWasIt.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/HowWasIt.qml) · based on [`SafePopup`](#qml-safepopup)

"How was it?", from the status line just after a task is done: its four costs and its gain as tiles, what was foreseen a thin mark on each ([FeltRatings.qml](#qml-feltratings)). Over the window, never in its way: not modal, closed by Escape or a click elsewhere; nothing is kept unless a tile is tapped.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string uid: ""`
- `property string title: ""`
- `property var forecast: ({})`
- `property var kept: null`

**Functions**

- `function ask(uid)`: The task's ratings, read now (it was just written as done).
- `function keep(values)`: Kept as felt, and only that: what else the task says is left as it is on disk.

### LineButton {#qml-linebutton}

[`crates/sioul-app/qml/LineButton.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/LineButton.qml) · based on [`ToolButton`](https://doc.qt.io/qt-6/qml-qtquick-controls-toolbutton.html)

A button of the status line ([StatusLine.qml](#qml-statusline)), its applets' too: its icon, and its words beside it where there is room; `compact` (a phone, a window as narrow), its icon alone, as wide as the icon and an even margin on each side. Its name is said to screen readers, when the pointer rests on it, and at a long press on a touch screen, which then does nothing else (unless `tipOnHold` is false: there, as for do-not-disturb and Free time, a long press opens a menu). Flat: a tint under the pointer, the accent's while it is on, a ring for the keyboard's focus; Undo, which waits ten seconds, is drawn as a button at rest too (`raised`).

**Required properties (whoever makes it must give them)**

- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property bool compact: false`: Its icon alone.
- `property string name: button.text`: What it is, in words: said to screen readers, and its tip unless `tip` says more.
- `property string tip: button.name`: Its tip, when the pointer rests on it: its name, unless more is said.
- `property bool switchedOn: false`: On (Free time, do-not-disturb): its icon in the accent, the accent's tint under it.
- `property bool raised: false`: Drawn as a button at rest too.
- `property color textColor: button.theme.text`: Its words' colour.
- `property bool menuOpen: false`: Its own menu or pop-up is open: no tip over it.
- `property bool tipOnHold: true`: A long press says its name; false where a long press opens a menu.
- `property bool saying: false`: Its name said after a long press, for three seconds.
- `property bool held: false`: A long press said its name, or opened its menu: letting go does nothing.

**Signals**

- `signal chosen`: Clicked, or Space or Enter, unless a long press said its name or opened its menu.

### NoisePlayer {#qml-noiseplayer}

[`crates/sioul-app/qml/NoisePlayer.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/NoisePlayer.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

The sounds' player, in a file of its own ([SoundsApplet.qml](#qml-soundsapplet)): Qt Multimedia and its decoders are loaded the first time a sound plays, not each time the window opens. The noises and the sounds of nature are made as they play, so that they never loop (Sioul.liveSoundStart, [docs/sounds.md](sounds.md)); where the system's audio output cannot play them, their files loop instead, as your recordings do. A sound fades in as it starts and out as it stops, over five seconds; the volume slider meanwhile changes it at once.

**Properties**

- `property var sioul: null`: Sioul's backend, which makes the sounds as they play; none in the tests.
- `property real level: 0`: The volume as it is now, mid-fade too (for the tests): the file's or the sound's made as it plays.
- `readonly property bool fadingOut: fade.running && fade.to === 0`: Fading out, before the sound stops.
- `property bool live: false`: A sound made as it plays, rather than a file.

**Functions**

- `function play(source, volume)`: `source` played, faded in from silence to `volume`: "live:waves" a sound made here as it plays, else a file's URL, looping.
- `function setVolume(volume)`: The slider moved: the volume at once, a fade in under way ended there; never while the sound fades out to stop.
- `function fadeOut()`: Faded to silence; the sound itself stops with `stop`.
- `function stop()`
- `function quiet()`: Whatever plays, stopped at once.
- `function fadeTo(volume)`

### ReachButton {#qml-reachbutton}

[`crates/sioul-app/qml/ReachButton.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ReachButton.qml) · based on [`LineButton`](#qml-linebutton)

The one button of "What reaches you" (part 5; the proposal's 3.5 and 3.6), a button of the status line ([LineButton.qml](#qml-linebutton)): on a phone at the bottom, on a computer in the title bar. It took the place of do-not-disturb's switch and Expecting a call's. Its icon says the state: a bell; crossed out under do-not-disturb; with waves while Reachable. The accent marks any state but As usual, and where there is room it shows its words then ("Reachable until 18:00."). Its name for screen readers says the state and its end. A click or a tap opens the card "What reaches you now" ([ReachCard.qml](#qml-reachcard)); a right click or a long press, a short menu: Reachable for an hour, Do not disturb for an hour, As usual.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var moment`: The status line's moment ([main.qml](#qml-main)): its `dnd` part (everywhere.rs's `moment`), its `calls` part (calls.rs's).

**Properties**

- `property bool below: false`: At the window's top (a computer's title bar): the card opens under it.
- `readonly property var dnd: …`
- `readonly property bool on: button.dnd.on === true`
- `readonly property bool reachable: …`: Reachable now, on any device.
- `readonly property string reachState: …`: "reachable", "usual" or "dnd".
- `readonly property string stateLine: …`: The state and its end, in a sentence.
- `readonly property alias cardLoader: cardLoader`: The card, once made (tests, the documentation's pictures).
- `readonly property alias menuLoader: menuLoader`

**Functions**

- `function openCard()`
- `function openMenu()`
- `function usual()`: As usual: do-not-disturb off (a session it holds, held off until it ends), or Reachable ended.

### SoundsApplet {#qml-soundsapplet}

[`crates/sioul-app/qml/SoundsApplet.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SoundsApplet.qml) · based on [`LineButton`](#qml-linebutton)

Sounds, in the status line, a button of the line ([LineButton.qml](#qml-linebutton)): noise for focus (white, pink, brown), nature to rest by (waves, rain, wind in the trees, crickets, a distant storm, birds at dawn), all made here as they play, never looping, and your own recordings (the notes' `sounds` folder), looping. One at a time, fading in and out; never on by itself.

**Required properties (whoever makes it must give them)**

- `required property var sioul`

**Properties**

- `property bool below: false`: Its pop-up under it, the line at the window's top (a computer's title bar); else above it.
- `property string playing: ""`
- `property string playingTitle: ""`
- `property var calm: []`
- `property real loudness: 0.5`
- `readonly property var noise: player.item`: The player once loaded ([NoisePlayer.qml](#qml-noiseplayer)), as a plain value: naming its type here would load Qt Multimedia with the window.

**Functions**

- `function play(source, title)`: `source` played: "live:waves", a sound made as it plays, or a file's URL.
- `function stop()`: Faded out, then stopped.

### StatusLine {#qml-statusline}

[`crates/sioul-app/qml/StatusLine.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/StatusLine.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

The status line ([main.qml](#qml-main)): one sentence about what happened last, with "Undo" for ten seconds after anything is moved, deleted or sent; what now is (quiet time, work kept late) and, behind a click, the way back, never suggested; the work day or the day offered to close at its time; the keys; what reaches you now (Reachable, As usual, Do not disturb, the card behind it), the sounds and the weather; at its end, Free time and Pause, always in the same place. On a computer, it is the window's title bar, at the top ([TitleBar.qml](#qml-titlebar)); on a phone, it is at the bottom. Narrow (a phone, a window as narrow), every button is its icon alone ([LineButton.qml](#qml-linebutton)), its name said to screen readers and at a long press, and the sentence takes the rest of the line; cut short, a tap or a long press shows it whole, as the pointer resting on it does.

**Required properties (whoever makes it must give them)**

- `required property var window`: The main window ([main.qml](#qml-main)), which opens what is asked of it. The moment it says is the window's.
- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property bool atTop: false`: At the window's top: the pop-ups of its buttons open under it.
- `readonly property bool compact: line.window.compact`: Icons alone: a phone, a window as narrow.
- `readonly property var moment: line.window.moment`: Work time or quiet time, the day to close, the two pauses ([main.qml](#qml-main)).
- `readonly property var offer: line.window.offer`: What is offered to close at its time: the work day, or the day (\{kind, date, line, button\}).
- `readonly property var pauses: line.window.pauses`: What Free time and the pauses offer now: whether there is nothing, the usual end, the moved end, whether it can be kept.
- `readonly property string sentence: …`: What it says: what just happened (Undo's line while it waits). Narrow, when nothing did, the day to close at its time, else what now is, whose button is then its icon.
- `readonly property string undoMore: …`: After a move on the agenda's timeline, what the plan moved around it ("2 tasks moved around it."), said while its Undo is ([main.qml](#qml-main)'s `undoMore`).
- `readonly property bool everyDayShown: …`: A meal, a nap or the night moved that day: "Every day" makes it the usual time.
- `readonly property alias weatherApplet: weatherApplet`: For the documentation's pictures ([main.qml](#qml-main)'s grabber).
- `readonly property alias reachButton: reachButton`
- `readonly property alias modeMenu: modeMenu`: The moment's menu (made the first time), for the window's pictures.
- `readonly property alias mealMenu: mealMenu`: Which meal is now (made the first time), for the tests.

**Functions**

- `function openModeMenu()`: The moment's menu: from its line, or Free time's right click or long press.
- `function freeMenu()`: Free time's menu: back, the usual end kept, nothing at all; nothing opens when none applies.
- `function eatNow(key: string)`: "I'm eating now" ([docs/health.md](health.md)): `key`'s meal ("" for the nearest) starts now; what went wrong said on the line.
- `function doneEating()`: "I've finished": the meal going on ends now.
- `function openMealMenu()`: Which meal (made the first time): today's meals, from a right click or a long press.
- `function sayWhole()`: The sentence whole, for three seconds: a tap on it cut short (and the pictures').

### WeatherApplet {#qml-weatherapplet}

[`crates/sioul-app/qml/WeatherApplet.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/WeatherApplet.qml) · based on [`LineButton`](#qml-linebutton)

The weather in the status line, in one colour, a button of the line ([LineButton.qml](#qml-linebutton)): now, then hour by hour for the next two hours, each as an icon and a temperature (now alone when the window is narrow), the line's room kept for the rest; a tip says what they are. On a click, the next four hours, then the parts of the days to come, and where the data comes from. Without a place, a quiet icon that offers to choose one.

**Required properties (whoever makes it must give them)**

- `required property var sioul`

**Properties**

- `property bool below: false`: Its pop-up under it, the line at the window's top (a computer's title bar); else above it.
- `readonly property var shown: …`
- `readonly property var now: …`
- `readonly property var hours: …`: The next two hours beside now, when the window has room for them (a title bar shares its width with the window's buttons); the rest on a click.
- `property bool choosing: false`
- `readonly property var places: …`

**Functions**

- `function openForecast()`: For the window's images: the forecast open, then as an image.
- `function grab(path)`
- `function openPopup()`

## Pages

One for each place of the window.

### AccountsPage {#qml-accountspage}

[`crates/sioul-app/qml/AccountsPage.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/AccountsPage.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

Accounts, in three tabs. Yours: one card per address, each of its services (mail, calendars and contacts, Google) with its server, what its watcher last said, a switch to turn it off (kept, neither synced nor shown), and, for mail, what it is for, its shield, its rank, how far back and how often, your name and signature; "What this server offers" asks the server what else it has (mail beside calendars, a Nextcloud's apps). Adding one: mail (address, then the server found, then the password, tested before anything is kept), contacts and calendars on a CalDAV/CardDAV server, or Google (signed in on Google's page); Microsoft's mail signs in on Microsoft's page ([MicrosoftMail.qml](#qml-microsoftmail)). Encryption: your keys. At the top of Yours, the password manager's card ([VaultCard.qml](#qml-vaultcard)), Bitwarden's one place: its account added and changed there, open or locked, the lock after a time; every password field of the forms takes a password from it ([VaultFill.qml](#qml-vaultfill)). Who may reach you, and when, is Settings ▸ What reaches you's ([ReachesTab.qml](#qml-reachestab)). Sites are not accounts: they are on the Sites page.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var window: null`: The window ([main.qml](#qml-main)), for what it holds for every page: Bitwarden's page that asks a security key.
- `readonly property var vaultKeys: …`: What asks a security key for the vault's dialogs ([VaultUnlock.qml](#qml-vaultunlock)'s `keys`): the window's, none on a phone.
- `property string vault: "missing"`: Bitwarden on this device, "missing", "locked" or "unlocked": read again as the page shows and when the card changes it, for the forms' "From Bitwarden…".
- `property VaultCard vaultCard: null`: The password manager's card, once Your accounts made it.
- `property var sharedRows: []`: What every address shares (`settings::for_view("accounts")`): how often mail is fetched, at the top of Your accounts; the AI's key, under the cards. Read again as the page shows and as the accounts change, so that a change made on another device (`fetch_minutes` travels with the settings) shows here. Made off the window's thread ([Asked.qml](#qml-asked)): it reads the keyring for the AI's key, and every task list; on Windows such reads held the window grey (issue #4).
- `readonly property Asked sharedAsked: …`
- `property string accountsLatest: ""`: Your accounts: the window's list once the Porch was made; before it, the page's own, read from the configuration alone (`accounts_view`). Neither yet: "Reading your accounts…", never "No account yet" (issue #6: said while three accounts synced). Asked again each time the page shows: a password refused meanwhile by another process (the command line, a phone's background service) stands out on its card without waiting for the window's next views. The newer of the two answers is shown.
- `readonly property string accountsText: …`
- `readonly property bool accountsKnown: page.accountsText !== ""`
- `readonly property var accounts: …`
- `readonly property Asked accountsAsked: …`
- `readonly property Connections accountsHeard: …`
- `readonly property var found: …`
- `readonly property bool oauthFound: …`: Google's or Microsoft's mail: never its password, its own sign-in (or Google's app password).
- `readonly property var scouted: …`
- `property string removing: ""`
- `readonly property var identities: …`: One card per address: its services together.
- `readonly property var removingAccount: …`: The account being removed, as its card shows it.
- `property var securityKeys: ({ cards: [] })`: Your security keys, read again when keys change; what the setup says now; the key a lookup is for ("" for the one the setup read).
- `property var keySetup: …`
- `property string lookingFor: ""`
- `property string publishing: ""`: The key "Send it to keys.openpgp.org" is about, once its sentence is shown.
- `property var keys: ({ keys: [], without_key: [] })`: Your OpenPGP keys and others', read again when they change.
- `property bool othersShown: false`
- `property string importing: ""`
- `property string lastForm: "mail"`: Which form a message from the backend is about: "mail", "dav" or "google".
- `property string againId: ""`: The mail form signs this account in again (Google's mail), rather than adding one.
- `property bool davServerShown: false`
- `property bool smtpServerShown: false`: The mail form's sending server, unfolded: empty, it is found by itself.
- `property bool googleStepsShown: false`
- `property bool microsoftAdminUnfolded: false`: Microsoft's form with "What your administrator does" unfolded (for captures).
- `property string microsoftAsked: ""`: Microsoft's form asking what its sign-in asks when only another login's mailbox opened (for captures).
- `readonly property bool googleBuiltIn: page.sioul.googleBuiltIn()`: Sioul's own Google key in this build, and whether you would rather use yours.
- `property bool ownGoogleKey: false`

**Signals**

- `signal passphraseWanted`: The key's passphrase field, in its tab, takes the focus.

**Functions**

- `function readVault()`
- `function openSettings(open, key)`: The password manager's card in view, at the top of Your accounts (a link by key: [SettingDoor.qml](#qml-settingdoor)); with the vault's own key, its vault opened when it is locked.
- `function readShared()`
- `function saveShared(key, value, shown)`
- `function readAccounts()`
- `function openFirstSettings()`: For the window's images: your accounts in view, or another tab.
- `function showTab(index)`
- `function showGoogle()`: The Google panel, its steps unfolded (for captures).
- `function addMailFor(address)`: Adding the mail of an address whose calendars are here, with another password: the form, filled.
- `function addDavFor(address)`
- `function mailAgain(account)`: A mail account signed in with Google or Microsoft, signed in again (or, Google's, given an app password instead; or added with a password at Microsoft's server, switched to Microsoft's sign-in): the mail form, its address, the provider's own form.
- `function askPassword(account)`: An account's password, given on this device ([AccountPassword.qml](#qml-accountpassword)): made the first time.
- `function lookFor(ident)`
- `function askToSend(ident)`: "Send it to keys.openpgp.org": first what goes public, in a sentence; sent on "Send it" only.

**Inline components (used inside this file)**

- `component ServiceBlock: ColumnLayout`: One service of an address: its server, its switch, what its watcher said; for mail, its own settings in full.

### AgendaPage {#qml-agendapage}

[`crates/sioul-app/qml/AgendaPage.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/AgendaPage.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

The agenda: what comes, from today, as a calm list of days; the day, the week and the month one switch away. The Day and the Week are one timeline of everything that has a time ([WeekPlanning.qml](#qml-weekplanning)): appointments, the plan's steps, meals, naps, the night, doses. Nothing is late or overdue: the past is not shown unless you go back to it. Anything tapped opens its card where you are (`window.openCard`, [CardHost.qml](#qml-cardhost)), beside the page; the open thing is outlined. A new event comes from New, at the top of the places, the timeline's "+" (a click on an empty stretch, then a second one), or a double tap on a day or an empty stretch; where the places fold into ☰ (a phone, a narrow window), a New event button stays on the page. Tasks ▸ The day is this page too, given the Day alone (`modes`, `embedded`).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `readonly property var locale: Qt.locale(page.sioul.text("qt-locale"))`: Month and day names in Sioul's language, not the system's.
- `property string agendaText: ""`: Read while shown: a page out of sight keeps what it showed, and reads again when it comes back; results landing meanwhile cost nothing.
- `readonly property var shown: …`: The window's agenda is one (`showDays`), asked by whichever page shows it now: this one, or Tasks ▸ The day. Days asked for another way or stretch are never drawn here (31 days of What comes laid as a Day's columns): nothing until its own come.
- `property var asked: null`: What `load` asked last: its first day, its count, and whether it is What comes.
- `readonly property int comesPage: 31`: What comes, all of it: a month first, then on, as the list nears its end, to a month past the next thing beyond what it holds (`next`), never a line saying more exists; while the list does not fill the page, on by itself, up to a year. Back to a month when the page shows again, moves, or changes its way: never cut at two weeks.
- `readonly property int comesMost: 3660`
- `property int comesDays: page.comesPage`
- `readonly property var spanEvents: …`: The events over several days shown, each once, by its item's id (`spans`, `ongoing::spans`): what a list's row of one says, what its line opens.
- `readonly property int lineRoom: 26`: The room the lines of events over several days take at the lists' left edge (What comes, a phone's Month list): kept whether lines show or not, so that the days' titles and rows stand at one place in both lists, whatever they hold (rule 17).
- `readonly property real comesTimes: …`
- `readonly property real monthTimes: …`
- `readonly property int monthLineRoom: page.lineRoom`: The same room at the phone's Month list's left edge.
- `readonly property var monthBars: …`: The Month's bars (`ongoing::Bar`), those of a calendar Show hides left out; how many lanes each week's row takes; a bar's height.
- `readonly property var monthBarLanes: …`
- `readonly property int monthBarHeight: 15`
- `readonly property var cardRef: page.window.cardRef`: The card open, as the views outline it: its thing by its id.
- `property var questions: []`: Children's events asked about now (several agendas, part 3: `children::questions`), the nearest first.
- `property bool whole: false`: Whole: its handlers act from here on. A way given as a literal (Tasks ▸ The day's `mode: "day"`) is set before the bindings that give the page its window, and its change read the window's day before there was one (10 November 2026); the page reads its days once made (`Component.onCompleted`).
- `property string mode: "agenda"`: "agenda", "day", "week", "month"; "search", the Search tab ([ThingSearch.qml](#qml-thingsearch)).
- `readonly property bool narrow: page.width < 600`: A narrow screen (a phone): the title under the arrows, events on two lines.
- `property var modes: …`: The ways offered: Tasks ▸ The day gives the Day alone, without the switch.
- `property bool embedded: false`: Inside another page (Tasks ▸ The day): Agenda ⚙ is the Agenda's own, not shown here.
- `readonly property bool searching: page.mode === "search"`
- `readonly property var searchItem: searchLoader.item`: The Search tab's search, once made ([main.qml](#qml-main)'s pictures).
- `property bool searchMade: false`: The Search tab, made the first time it is shown.
- `readonly property real cardRoom: page.mode === "week" ? 830 : 480`: What the page keeps beside an open card: the Week's grid, else a list's room ([main.qml](#qml-main)).
- `property var stepTarget: null`: The step whose menu is open (a row of the timeline).
- `property var view: …`: What every view shows on this device ("Show", agenda-view.toml): \{steps, needs, doses, legs\}; all shown until you say.
- `readonly property var hide: …`: What the views leave out: Show's parts, and the agendas the filter leaves out now, by place ("account/id", the agenda's `hidden`: what the hours admit, or your word until work's hours change; [AgendaFilter.qml](#qml-agendafilter)).
- `readonly property bool filterByHand: …`: The agenda filter by hand in the full views, the Day, the Week, the Month and Search, which hide nothing by the hour; by the hours in What comes, the calm tab (the agenda's `filter`).
- `readonly property var filterShown: …`: The filter as its button lists it: in Search, as the search read it (the full views'), whatever tab the days were last read for.
- `readonly property bool stepsFiltered: …`: The Day and the Week: the steps drawn by their task's area ([AreaFilter.qml](#qml-areafilter)), every area unless you say; hidden while Show leaves the steps out.
- `readonly property var headNow: …`: Today's head line now (`timeline::head_line`, given ahead to midnight): its frame by the window's clock, which counts whole minutes (the first frame starts at the second the job ran).
- `readonly property bool todayShown: …`: Today shown, in the Day, the Week or What comes: the doses' marks and rows, and today's steps, follow the clock; the doses' reading asked at each minute, on showing and on coming back, today laid again at each five minutes' turn (review of 21436bf, M2).
- `readonly property bool dosesAsked: …`: The doses' reading asked of the Health job while today is shown, but not in What comes while Show leaves the doses out there: rows it would not show (review of 679f96a, later 9).
- `property date anchor: page.wall(Date.now())`
- `property bool followsToday: true`: Shown from today: the page follows the days as they turn.
- `property real readAt: 0`: Read again at each five minutes' turn of the window's clock while shown, when shown again, when the app comes back (the clock jumps) and when the day turns: events over leave the list, what another device or the server changed comes in, the days shown from today follow midnight.
- `property string readOn: ""`

**Functions**

- `function more(filling)`
- `function comesRows(day)`: What comes' rows of a day (version 3's `comes`, `timeline::comes`), in time order: its whole-day things first, tonight's night last, but the night going on (after midnight, the one begun the evening before: its evening before the day) at its place by time, first; today's doses by the minute, as the Porch lists them: from their time on until marked, with their mark and what is known (the window's rows, `timeline.markState`), those still to come plainly; never a name.
- `function spanRows(day)`: A list's rows of a day for its events over several days (`ongoing::Through`): an event's row on its first day shown, its whole span under its title ("Ongoing since …" when the list starts after it began), its end mark's row on its last.
- `function monthRows(day)`: A phone's Month list's rows of a day: its lines (`month_lines`) but the copies of an event over several days, which it writes once (`spanRows`), in time order.
- `function timesWidth(days, rowsOf, compact)`
- `function layLines(made, parent, lines, from, to, open)`: An event over several days' lines through a day of a list (`lines`, `ongoing::Line`), made only for a day that has some, so that the lists cost nothing more without them: [SpanLine.qml](#qml-spanline) on `parent` (the list's content), from `from(line)` to `to(line)` there, opening with `open(line)`; those `made` before destroyed.
- `function openSpan(id, day)`: An event over several days opened from its line: its card where you are.
- `function shownHere(item)`: What Show keeps on this device, in What comes and the Month as in the Day and the Week (WeekPlanning's `shown`): the plan's steps, meals and rest, a calendar by its place (review of 21436bf, later 2). The dates asked are never left out (decision 8).
- `function comesPlan(day)`: The plan's line of a day in What comes, unless Show leaves the steps out.
- `function openListed(row, day)`: A row of What comes or of a phone's Month list: its card where you are; a dose's, its day in Health.
- `function menuListed(row, day)`
- `function monthRow(placed)`: A Month's line, as the lists' rows are.
- `function takeShown()`
- `function isOpen(row)`
- `function readQuestions()`: Made off the window's thread (`ask`; it reads every child's calendar): what was last made shows at once, the new questions come by `answered`.
- `function takeQuestions(text)`
- `function answerQuestion(question, who)`: A question answered: "me", "other", "accept", "decline" or "later".
- `function openStepAreas()`: For the window's pictures: the steps' filter unfolded, then folded.
- `function closeStepAreas()`
- `function stepAreas(said)`: The steps' areas changed: ticked, every area, or what now is for; the days read again.
- `function showPart(part, on)`: Show changed: `part` ("steps", "needs", "doses") on or off, kept on this device.
- `function saveView(changed)`
- `function wall(ms)`: An instant (ms) as a date whose own clock reads the time zone Sioul shows (`zone::current`, Settings ▸ Hours ▸ Time zone; `zoneOffset`, JavaScript's own offset back).
- `function today()`
- `function iso(d)`
- `function said(problem)`: A writer's answer, said in the status line when something stops it (a calendar you only read, a meeting with others: Rust's one rule).
- `function startOf(day, mode)`: The first day a mode shows around `day`: the day itself, its Monday, the Monday before the 1st.
- `function length(mode)`
- `function readAgain()`
- `function load()`
- `function move(steps)`: ◂ and ▸: a day, a week, a month; What comes, fifteen days back or on, a step, never its end.
- `function title()`
- `function newEvent(day)`: A new event on `day`: "2026-10-05", a date, or nothing for the day shown.
- `function openShow()`: For the window's pictures: Show's menu open (it is given back), then closed.
- `function closeShow()`
- `function openSettings(open, key)`: For the window's pictures: Agenda ⚙, open at one of its settings or closed, and as an image.
- `function askSubscribe()`: "Subscribe to a calendar…" asked from elsewhere (Settings ▸ Hours ▸ Vacations and holidays): Agenda ⚙ opened at Your agendas, its form open once the panel holds it.
- `function openNewAgenda(whose, name)`: For the window's pictures: "New agenda…" open, its role said (`AgendasSetup.askNew`); closed with "".
- `function openAgendaLine(id)`: For the window's images: one agenda's card opened in Agenda ⚙ ▸ Your agendas ("" closes it).
- `function openAvailabilityChooser()`: For the window's images: "Share with…" opened on the first availability of Agenda ⚙ ▸ Your availability.
- `function askAvailability(who)`: For the window's images: a person's name given in the open "Share with…", and its way asked.
- `function revealSetting(name)`: For the window's images: Agenda ⚙ scrolled to the first part of that objectName shown.
- `function grabSettings(path)`
- `function openFilter()`: For the window's pictures: the agenda filter's list open (it is given back), then closed.
- `function closeFilter()`
- `function whoDoesWhat(child)`: A child's week, who does what (part 4), as the filter opens it beside its agenda.
- `function fillEvent(text, from, to, how)`: For the window's tests.
- `function saveEvent()`
- `function showEventRatings()`: For the window's pictures: the event form's costs and gain in view.
- `function makeFrom(text, note, link, minutes)`: A new event made from something else: a message, a task (as long as its estimate, `minutes`).
- `function openRow(row)`: A thing of the timeline tapped (a row: [WeekPlanning.qml](#qml-weekplanning)): its card, where you are.
- `function menuRow(row)`: Its menu (a right click, a long press): an appointment's or a block's, a step's, a meal's, a nap's or the night's; a dose's opens its day in Health.
- `function editRow(row)`: Ctrl+E: its form; one that cannot be changed here opens where it lives.
- `function showDay(date)`: The days shown as one day (a day's title in the week).
- `function timelineChoose(kind)`: For the window's pictures: today's first thing of `kind` chosen, its times shown; the "+" at `minute` of today; the menu of today's first `kind` to come.
- `function timelinePlus(minute)`
- `function timelineMenu(kind)`
- `function openTitled(words)`: For the window's pictures: the first thing shown whose title starts with `words`, opened in its card; the new event form with `text` typed in its place; that form.
- `function typePlace(text)`
- `function eventForm()`
- `function watchMove(ref)`: A meal or a nap had already ("Had it", from its menu or its card): watched as a move is, the tasks moved around it said with its line.
- `function openEvent(key)`: An event by its file, from a link: its card, where you are (the next time it comes).

### BookmarksPage {#qml-bookmarkspage}

[`crates/sioul-app/qml/BookmarksPage.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/BookmarksPage.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

Bookmarks (« Signets », [docs/bookmarks.md](bookmarks.md)), on a computer: knowledge about the world the person keeps, web pages and files. Calm first: the folders on the left ([FolderTree.qml](#qml-foldertree), as Letters has them: each with how many it holds, the one chosen kept on this device), the bookmarks of the folder chosen on the right, newest change first, each row its title, its host or file name, its categories and one line of its last capture. Nothing stale, no count in red. Add (＋): a web address or a file, two lines saying what goes here and what goes in Papers and Letters. A row opens its card ([BookmarkCard.qml](#qml-bookmarkcard)); a web bookmark opens in Sioul's own view with the capture bar ([BookmarkView.qml](#qml-bookmarkview)). Everything lives in the sealed store.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property var shown: …`
- `readonly property string folder: folderTree.selected`: The folder chosen in the tree ("" for every bookmark), the words and category filtering.
- `property string words: ""`
- `property string category: ""`
- `property var viewing: null`: The bookmark whose page is open in Sioul's view; null for the list.
- `property string line: ""`
- `readonly property var rows: …`
- `property var waiting: ({})`: The calls to Rust waiting for their answers, by ticket: each made on the bookmarks' own thread, never the window's (review of the bookmarks, B1).

**Functions**

- `function call(action, args, then)`: A call to Rust (`bookmarksCall`); `then(answer)` once answered.
- `function reload(then)`: The page's data again; `then()` once it came.
- `function openCard(id)`: A bookmark's card, by its id.
- `function openView(id, captureNow)`: A web bookmark's page in Sioul's view; `captureNow`: one page captured once loaded.
- `function captureFromSite(address, title)`: A pinned site's page, from its ⋮ ([SiteMenu.qml](#qml-sitemenu)): its bookmark found by its address, else made, then shown in the view, the capture bar ready.
- `function startAdd(fill)`: The add form, opened (the demo's pictures); from Add… (`fill`, `work::add_fill`), its title and its tie, the address typed by you.
- `function closeView()`

### BudgetsPage {#qml-budgetspage}

[`crates/sioul-app/qml/BudgetsPage.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/BudgetsPage.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

The budgets page ([docs/accounting.md](accounting.md), "The budgets page"; the money ledger's design §6), in five tabs: Overview, the one it always opens on and the only one the hours filter (each account until its next income, the one chart, each budget in words, what is coming); Budgets, every budget under its area, the reserves, the bank accounts, the contracts; Movements, the full ledger; From mail, every mail about money kept here; Invoices, every invoice and draft ([InvoicesTab.qml](#qml-invoicestab)). On a phone the tabs' row scrolls sideways when it is wider than the screen. A notice or a link opens the tab and the row it names. Overview is made with the page; Budgets without holding the window, just after it on a computer, the first time it shows on a phone, where each object counts (tst_coming.qml), and there only what is in sight ([MoneyBudgets.qml](#qml-moneybudgets)); the other two the first time they show. A budget opened shows its ledger and its balance in place of the tabs. Its ⚙, at the end of the tabs' row, holds the reminder before a planned payment (`settings::for_view("money")`).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property string budgetsText: ""`: Read while shown: a page out of sight keeps what it showed, and reads again when it comes back; results landing meanwhile cost nothing.
- `readonly property var view: …`
- `property int tab: 0`: The tab shown: 0 Overview, 1 Budgets, 2 Movements, 3 From mail, 4 Invoices.
- `property bool budgetsMade: false`: The tabs not made with the page, each kept once made.
- `property bool movementsMade: false`
- `property bool mailMade: false`
- `property bool invoicesMade: false`
- `property int declarationFrom: -1`: The tab the declaration view was opened from (Invoices), which its Back gives again; -1 none.
- `readonly property bool canGoBack: page.openId !== ""`: On a phone, Back closes what the page opened, back to its list (the review of phase 3, F15): a budget's ledger, the declaration view, an invoice's pane, a draft's editor (what was typed written first).
- `property string openId: ""`: A budget opened: its ledger and its balance.
- `property bool detailMade: false`: The budget's detail, made the first time one opens.
- `property var newAccounts: []`
- `readonly property var budgetsShown: budgetsTab.item`: The Budgets tab, its bank accounts and its contracts once made (on a phone, each when it comes in sight: [MoneyBudgets.qml](#qml-moneybudgets)); null until then.
- `readonly property var contracts: …`
- `readonly property var bank: …`
- `readonly property var movements: movementsTab.item`
- `readonly property var moneyMail: mailTab.item`
- `readonly property var invoices: invoicesTab.item`
- `property string draftAsked: ""`: What was asked of Money ▸ Invoices before it was made: done once it is.
- `property string invoiceAsked: ""`
- `readonly property bool barSettings: …`: On a phone, the page's ⚙ is in the window's bar ([main.qml](#qml-main)), so that the tabs keep the row's whole width; it opens `openSettings` below.
- `property bool settingsMade: !page.window.compact`: The page's ⚙, at the end of the tabs' row on a computer, while no budget is open: the reminder before a planned payment (`settings::for_view("money")`). On a phone it is made only when the bar's ⚙ asks for it (`barSettings`): a phone counts its items.

**Functions**

- `function back()`
- `function flushInvoices()`: What was typed in an invoice's editor, written now (Quit, Sioul put away).
- `function takeShown()`
- `function openMessage(key)`: A money row's message, in Mail: by its address ("mid:…", the copy that ranks first; "sioul:mail/…" for one without a Message-ID), or, for a row an older Sioul recorded, by its file ("file:…").
- `function showTab(index)`: A tab shown, the budget open closed.
- `function startNew(fill)`: A movement added by hand, from "New"; the bank accounts it may be on read as it opens, whether or not the Budgets tab is made.
- `function openMovement(address)`: A movement opened in the Movements tab, by its address (a link, a notice, a reminder).
- `function budgetsNow()`: The Budgets tab made now, when asked before it was (the bank, the contracts).
- `function bankNow()`
- `function contractsNow()`
- `function invoicesNow()`: Money ▸ Invoices, made now when it was not.
- `function openInvoiceDraft(id)`: A draft in the editor (a project's Make the invoice, a contact's Bill this client).
- `function openInvoice(number)`: An issued invoice in its pane (a link, a project's row).
- `function openDeclaration(anchor, from)`: The declaration view at `anchor` ("" today's): from the Porch's rows, from Invoices (`from`, the tab its Back gives again; -1 none).
- `function showBank()`: The bank accounts in view: for the window's images.
- `function showComing()`: What is coming in view, the month beside it on a computer: for the window's images.
- `function showMonth()`
- `function openContract(id)`: A contract shown, or started from a mail.
- `function startContract(prefill)`
- `function startBudget(fill)`: A new budget from Add… (`fill`, `work::add_fill`): its title and its tie.
- `function openFirst()`
- `function openSettings(open, key)`: The page's ⚙, open at one of its settings ("reminders.payment_days", from a link by key: [SettingDoor.qml](#qml-settingdoor)), or closed.
- `function acted(text, ask)`: An act on a movement said: its effect, and whether the payee's next ones go there too, asked once.

### ChainPage {#qml-chainpage}

[`crates/sioul-app/qml/ChainPage.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ChainPage.qml) · based on `FocusScope`

The network graph of the links (the chain of ties) from one thing ("Ties of …", [docs/tasks.md](tasks.md)): what it is tied to, what those are tied to, up to four steps, both ways, the strongest chains first, collections shown with what they hold. Made in Rust (`chain::walk`, `sioul.askChain`, brought by `chainReady`); drawn here as a layered tree read from the left, one column per step, the tie's words on each edge, ties between things already shown as thin curves; or as an outline, the same things in the same order. A computer opens on the drawing, a phone on the outline; a switch moves between them, the keys on the same thing.

Keys, as the W3C tree view pattern has them, in both views: ↓ ↑ move, → presses "+" or steps in, ← folds or steps out, Enter opens, Home goes to the entry point, the menu key opens the thing's menu, typing finds a title. A card opens beside the page on a computer and over it on a phone; Back comes back to the same picture. Each opening starts afresh from the entry point; "+" moves nothing already shown.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property string entry: ""`: The entry point, by its address, and the things whose "+" was pressed (once per press).
- `property var opened: []`
- `property var view: null`: The chain as last brought (`chain::ChainView`).
- `property bool outlineShown: page.theme.touch`: The outline rather than the drawing: a phone's first view.
- `property int current: 0`: The thing the keys are on, by its place in the outline's order.
- `property real zoom: 1`: Zoom of the drawing.
- `property string typed: ""`: What typing found by, and when it stops counting.
- `readonly property bool health: …`
- `readonly property bool canGoBack: true`: On a phone, Back closes the page ([main.qml](#qml-main)'s `goBack`); a computer's Escape too.
- `readonly property real cardRoom: 420`
- `readonly property string title: …`: "Ties of …", by the entry point's title.
- `readonly property int columnWidth: …`: On a phone, two columns across the width, swiped a column at a time; the tie's words then on each thing's second line.
- `readonly property int boxWidth: …`
- `readonly property int rowHeight: 60`

**Functions**

- `function show(uri)`: The chain from `uri`, afresh.
- `function ask()`
- `function back()`
- `function at(place)`: The thing at `place`, as a row of the list.
- `function rowOf(t)`: One row of the list from the chain's: flat, as a ListModel keeps it.
- `function apply(json)`: The chain brought: the list made to match it row by row, so that what stays keeps its item (and slides to its new place), the keys kept on the same thing.
- `function plus(place)`: "+" on a thing: what is left out under it, eight more.
- `function minus(place)`: "−": what "+" opened under it folded back.
- `function openAt(place)`: A thing opened where it lives: its card beside the page (over it on a phone).
- `function recentre(place)`: The chain from another thing of it.
- `function showMenu(place, where)`
- `function reveal()`: The thing in view, in the drawing.
- `function fit()`: The drawing whole in view.
- `function edges(cross)`: The tree's edges and the cross-ties, each a stretch of one path.
- `function key(event)`: Keys of the tree view pattern, in both views.

### ContactsPage {#qml-contactspage}

[`crates/sioul-app/qml/ContactsPage.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ContactsPage.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

Contacts, names first: the list is names with one line under each, of one category when chosen; a contact opens on the right with its categories, its addresses and numbers, "Write" and "Call" next to each; the rest (postal addresses, birthday, notes, web sites) folded under "More"; its address book in sight when there are several, under More when there is one. Editing happens in place; deleting (Delete beside Edit under the card, or the row's menu) waits ten seconds with "Undo". A new card's form asks its address book when more than one can take it. "Duplicates" opens in the place of a card. Right click on a name for what is not in view. At the head, the household (« Proches », [docs/persons.md](persons.md)): a person's page opens in the place of a card too. A contact you bill shows its client profile (what its invoices print, [ClientProfileDialog.qml](#qml-clientprofiledialog)) and "Bill this client". Above the list, the filters combined ([ContactFilters.qml](#qml-contactfilters): books, group, has or lacks, how many show; folded behind one Filters button on a phone); "Select" gives each row a box, and the selection bar acts on many at once ([ContactSelection.qml](#qml-contactselection); one row on a phone); "Import…" reads a vCard or a CSV file ([ContactImport.qml](#qml-contactimport), in the window). A card of an address book you only read says so wherever it would be written (wave D). An office's card shows its opening hours beside its numbers ([OpeningHours.qml](#qml-openinghours)), any other under More: changed by hand ([OpeningHoursForm.qml](#qml-openinghoursform)), looked up when asked on an office's card alone ([OpeningHoursLookup.qml](#qml-openinghourslookup)), "Call back…" a task that follows them.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property string contactsText: ""`: Read while shown: a page out of sight keeps what it showed, and reads again when it comes back; results landing meanwhile cost nothing.
- `readonly property var shown: …`
- `property bool searchTaken: false`
- `property bool selecting: false`: "Select": each row a box; the keys ticked, by file.
- `property var selected: ({})`
- `readonly property var selectedKeys: Object.keys(page.selected)`
- `readonly property var writableBooks: …`: The address books a selection can move to: those that can be written.
- `readonly property bool manyBooks: (page.shown.books || []).length > 1`: More than one address book: a card's own is in its main part, its chooser in sight; with one, under More (a card's book, 20 November 2026).
- `property string booksText: "[]"`: The address books a card can go into (\{id, name\}, `addressBooks`): the open card's chooser and a new card's form. Read for each card opened or started, and again when the contacts change (a book made or removed since).
- `readonly property var cardBooks: JSON.parse(page.booksText)`
- `readonly property int cardBookIndex: …`: The open card's book among them; -1 when it is not one (a book you only read).
- `property string openKey: ""`
- `property var person: null`
- `property var clientProfile: null`: The open contact as a client: its profile (\{exists, summary, …\}), read with it.
- `readonly property string clientRef: …`
- `readonly property var source: …`: The contact open, as what new things are tied to.
- `property bool editing: false`
- `property bool duplicatesShown: false`: The duplicates, in the place of a card: made the first time they are looked at.
- `property bool duplicatesMade: false`
- `property string personId: ""`: A person of the household whose page is open, by id; "" none.
- `property bool personMade: false`
- `readonly property bool canGoBack: …`: On a phone, the contact open (or its form, or the duplicates, or a person's page) takes the page; Back leaves the form as Cancel does, then closes what is open ([main.qml](#qml-main)).
- `property bool moreShown: false`
- `readonly property bool hasHours: …`: Its opening hours ([OpeningHours.qml](#qml-openinghours)): beside its numbers on an organisation's card or one that has hours; under More on the others, when the card can be written.
- `readonly property bool hoursMain: …`
- `readonly property bool hoursUnderMore: …`
- `property string problem: ""`
- `readonly property var noMail: …`: Their list, who they are to you and why (`personOf`): \{who, from, choice ("" when their categories decide), said, own \[an address or a number of theirs with a list of its own], choices \[\{value, label\}]\}.
- `property var mail: page.noMail`
- `property var cardPerson: null`: The person of the household the open card is, \{id, name\}, or null.
- `property bool cardMade: false`: The card and the form are made when first needed: a list of names alone on a phone, most of the time.
- `property bool formMade: false`
- `property int revealed: 0`: The card's details unfolded and scrolled to (`revealed`), for the window's images: on a phone the card's end is below the screen.
- `property int raised: 0`: The card back at its top (`raised`), for the window's images: after a change made far down it.
- `property string tie: ""`: A new card made by Add…: the address of what it was made from, tied once saved ("" for none).
- `property bool mapShown: false`: The map instead of the list: every contact placed, a pin opening its card.
- `property var places: …`
- `readonly property var personPin: …`: The open contact's first address, when placed.

**Functions**

- `function copyFromRow(words)`: A row menu's copy: on the clipboard, said in the status line ("Copied.").
- `function takeShown()`
- `function select(key, on)`
- `function openSettings(open, key)`: Contacts ⚙ opened (or closed), scrolled to a setting when one is named (the pictures' steps).
- `function settingsPart(name)`: One of Contacts ⚙'s parts, by its objectName (the pictures' steps), or null.
- `function selectShown()`: Every contact the filters show, ticked.
- `function readBooks()`
- `function keyOnBook(box, event)`: A key on the card's book chooser opens its list, never moves the card by itself: Basic's box takes an arrow, Home, End or a letter on a closed box for a choice made, and a choice there moves the card.
- `function back()`
- `function moveTo(book, confirmed)`: Into another address book: asked first when it would not keep everything, or when it changes who may reach you (a book whose groups are held back).
- `function openPerson(id)`: A person's page, in the place of a card ("" closes it).
- `function editClient(reference)`: The person's form: new (a name and a card perhaps), or theirs. A client's billing form from Add… (a message's sender, a contact): the profile of `reference` (a mail address, a name), found again by it.
- `function startPerson(name, card, tie)`: A person from Add…: their form, a contact's name and card when made from one, tied to `tie` once saved.
- `function personFormNow()`
- `function open(key)`
- `function readMail()`
- `function photoHost(url)`: The server a photo's address names, as its button says it: "example.org".
- `function labelText(label)`: What an address or a number is for ("work", "cell"), in your language; a kind the card writes and Sioul does not know ("other", "car") as written.
- `function formNow()`: The contact form, made now if it was not.
- `function escaped(text)`: A card's text inside rich text: shown as written, never read as markup.
- `function addNumber(number)`: For the window's tests: the open contact gets another number, and is saved.
- `function revealDetails()`
- `function changeHours()`: For the window's images: the open card's hours changed by hand, looked up, asked, closed.
- `function lookUpHours()`
- `function lookUpAsk()`
- `function closeHours()`
- `function openFirst()`: The first contact, for the window's images.
- `function showDuplicates()`: The duplicates in the place of a card, the card closed.
- `function duplicatesNow()`: The duplicates' view, made now if it was not (the window's tests).
- `function startNew(number, tie)`: A new card; `number` filled in when given (a call's line on the Porch, on a computer); `tie` the address of what Add… made it from, tied to it once saved.
- `function reloadPlaces()`

### HealthPage {#qml-healthpage}

[`crates/sioul-app/qml/HealthPage.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/HealthPage.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

Health: its day as a list, ‹ › a day at a time ([docs/health.md](health.md), "The page"): its meals, naps, night and doses in time order, each a tap away from what can change it, that day only: a quarter of an hour later, another time, other times, not that day, taken out; and one can be added for that day alone. The same day in time, among the rest, is the agenda's Day, and its week the agenda's Week (the unified agenda, part 5): Week here opens it, for one release. Today's doses say whether they are marked taken, and the doubt when another device may know: never "not taken". The medicines and the prescriptions are the page's content, after the day: under its list, or in a column of their own on a wide window ([MedicinesSection.qml](#qml-medicinessection)); their forms open from there. What is set once (where the errands go, the pause to move, the limit on chats) is behind the ⚙; the usual meals, naps and night are in Settings ▸ Hours, and the page reads its days again when they change there (backend.rs, `save_needs`). Nothing counts what was not done.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property var shown: …`: The page's view (`health::page`): the week of the day shown, its days' lists, and what only today says.
- `property var medicines: []`: The medicines, the prescriptions and the week's days, taken from the view only when they change: the view comes again each minute, and their rows stay as they are.
- `property var prescriptions: []`
- `property var weekDays: []`
- `property string wanted: page.iso(new Date())`: The day asked for ("2026-10-07"); the day shown is the view's, once it has it.
- `property var day: null`
- `property bool followsToday: true`: Shown from today: the page follows the days as they turn.
- `property string hovered: ""`: A row under the pointer, or chosen ("date|key"): lit.
- `property string chosen: ""`
- `property string reveal: ""`: A row to bring into view, asked from the agenda (its key).
- `property bool menuOpen: false`: A block's menu open (the window's pictures take it).
- `property bool professionalOpen: false`: What a doctor or a pharmacist is shown, open over the window ([ShowMedicines.qml](#qml-showmedicines)).
- `readonly property bool canGoBack: page.professionalOpen`: Back closes it first.
- `readonly property bool narrow: page.width < 760`: A phone, or a window as narrow: the header on two lines.
- `readonly property bool wide: page.width >= 1400`: A window wide enough for a third column: the medicines and prescriptions beside the day (and the week); else under the day's list.
- `readonly property int sideWidth: …`
- `readonly property var locale: Qt.locale(page.sioul.text("qt-locale"))`
- `readonly property bool onToday: page.day !== null && page.day.today`
- `property string revealOn: ""`: The day a row waits for (`openRow`): revealed when the view has it.
- `readonly property bool earlierAllowed: …`

**Signals**

- `signal revealed`
- `signal medicinesWanted`: The medicines and the prescriptions brought into view: under the day's list, scrolled to; in their own column, already there (the window's pictures).

**Functions**

- `function back()`
- `function iso(d)`
- `function showWeek()`: The week: the agenda's Week, where it is drawn in time among the rest (for one release, then the link goes); the day: this page (the window's pictures too).
- `function showDay()`
- `function settingsPanel()`: The page's ⚙, made the first time (the window's pictures).
- `function closeSettings()`
- `function showMedicines()`
- `function openRow(date, key)`: A meal, a nap, the night or a dose of `date` (its key: "meal:1", "sleep", a dose's), from the agenda: that day shown, its row lit and brought into view once the day is there.
- `function showMenu(key)`: A block of the day shown: its menu, or its form ("move", "times"); what is open; all closed.
- `function showChange(key, mode)`
- `function openPopup()`
- `function closePopups()`
- `function editMedicine(medicine)`: A medicine or a prescription, new (null) or changed: its form, made the first time. The prescriptions it can come with as they are now: the view coming again each minute leaves an open form alone.
- `function editPrescription(prescription)`
- `function showProfessional(id)`: A prescription's medicines (its id), or all those taken now (""), read-only over the whole window, for a doctor or a pharmacist.
- `function professionalView()`: The view, for the window's pictures; closed.
- `function closeProfessional()`
- `function fetched(id)`: Fetched at the pharmacy today: the next visit is counted from today.
- `function reload()`: The week of the day asked for, made again off the window's thread (`healthView`).
- `function said(problem)`: A dose writer's answer, said in the status line when it says something went wrong (a dose of a day to come, a record that could not be written).
- `function takeView()`
- `function pick()`: The day asked for, once the view has its week; until then the one shown stays. The same as before, it stays as it is: its timeline and its rows are not made again each minute for nothing.
- `function goTo(date)`
- `function earliest()`: Past days are as they were: a week back at most.
- `function move(steps)`: A day earlier or later.
- `function title()`
- `function change(date, key, action, more)`: A day's block changed, that day only (`health::change_need`): the page and the plan follow.
- `function openMenu(day, item, under)`: What can change a block that day: under `under` (its ⋯), else where the pointer or the finger is (window.menuAt). Nothing for a past one, nor a dose; a night not over is never past, whatever its day (after midnight, the one begun the evening before: the core changes it as any to come).
- `function follow()`: Another day when the clock turns past midnight, if the page showed today.

**Inline components (used inside this file)**

- `component WeekLink: Button`: The week, drawn in time among the rest: the agenda's (for one release, then it goes).
- `component SettingsGear: ToolButton`: The page's settings: what is set once (SettingsButton's look).
- `component Medicines: MedicinesSection`: The medicines and the prescriptions, as the page lists them; their forms are the page's.

### LettersPage {#qml-letterspage}

[`crates/sioul-app/qml/LettersPage.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/LettersPage.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

The Letters page ([docs/porch.md](porch.md), "Paper letters"): your paper post, as scans read on a computer. It opens on the letters waiting, each a card ([LettersSection.qml](#qml-letterssection)), then those filed, by year, the newest first. Its bar adds a scan (copied into the folder scans arrive in), links scans where they are (never copied: a linked scan that moved or went says so) and opens that folder; its ⚙ holds where scans arrive, and what installs the reading programs when this computer lacks them. A phone reads none: it shows the cards a computer read, without adding or linking. The tree at the left ([FolderTree.qml](#qml-foldertree), as Bookmarks has it) shows the states (received first, then sent, then drafts), each with the folders of the person's own inside it and how many letters each holds; the line chosen narrows the list to its letters, its folders' included, and is kept on this device. On a phone the tree folds above the list, behind one button saying where you are. "Move…" sends a letter to another state or folder: its scan moves there ([docs/porch.md](porch.md), "States and folders").

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property var shown: …`
- `property bool loaded: false`: The page's data asked once.
- `readonly property bool compact: …`: A phone, or a window too narrow for the tree beside the list: the tree folds above it.
- `readonly property string nodeShown: letterTree.selected`: The line chosen in the tree: a state ("received"), or a folder of the person's own inside it ("sent/Town hall"); the state and the folder it names.
- `readonly property string stateShown: page.nodeShown.split("/")[0]`
- `readonly property string folderShown: …`
- `readonly property var everyLetter: …`: Every letter, waiting and filed: what the tree counts.
- `readonly property var filtered: …`
- `readonly property var folderLines: …`: The Move dialog's folders, of every state: "All folders", then each folder indented by its depth.
- `readonly property bool place: Qt.platform.os !== "android"`: On a computer, the place and its bar: the folder, adding, linking, the settings.
- `property string wanted: ""`: The letter to bring into view once read (`openLetter`), by its id.
- `property alias section: section`

**Functions**

- `function nodeOf(letter)`: A letter's line in the tree: its state, then its folder.
- `function keeps(letter)`: What the tree lets through: the letters of the line chosen, its folders' included.
- `function moveLetter(letter)`: Where a letter goes: its state and a folder of the person's own; its scan moves there.
- `function reload()`
- `function addScan()`: A scan chosen here, copied into the folder (the New menu's "A paper letter (scan)…").
- `function linkScans()`: Scans kept elsewhere, linked where they are.
- `function writeLetter(id)`: The letters' editor, made at its first use: a letter of the list (`id`), or a new one ("") in the folder shown.
- `function replyLetter(letter)`: "Reply by letter": a new draft to the letter's sender, its reference as yours, in its folder.
- `function openSettings()`
- `function grabSettings(path)`: For the window's images: the settings panel, floating over the page.
- `function openLetter(id)`: A letter brought into view: its card, or its row among those filed.
- `function reveal()`
- `function find(item, id)`: The first item under `item` showing the letter `id` (its `letterId`).

### MailPage {#qml-mailpage}

[`crates/sioul-app/qml/MailPage.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/MailPage.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

The mail client, for when you choose to look: the accounts and their folders on the left, the main ones in view and the others folded; a folder's last two weeks in the middle, without previews, a small dot for the unread; a message on the right, the folders folding away while you read. No counts, no badges. Right click on a message for what is not in view. "More…" beside the search opens the search by conditions in the folders' place ([MailSearch.qml](#qml-mailsearch)): its results in the same list, dragged onto folders as any. At the top of the column, "All addresses": every address's mail in time order (the unified mailbox's parts 4 and 5, `mailbox::page`), chosen when Mail opens: one line a message on a computer, two on a phone, its rows coming by pages of sixty. Its filter ([docs/areas.md](areas.md), "A page's filter by area"): the areas ticked ([AreaFilter.qml](#qml-areafilter)) and each address switched on or off, beside the chips on a computer, in the folders' sheet on a phone. Spam and Not spam on every message your filter flagged or that lies in a junk folder.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property string mailAccountsText: ""`: Read while shown: a page out of sight keeps what it showed, and reads again when it comes back; results landing meanwhile cost nothing.
- `readonly property var accounts: …`
- `property string mailFolderText: ""`
- `readonly property var shown: …`
- `property string draftsText: ""`
- `readonly property var drafts: …`
- `property string account: ""`
- `property string folder: ""`
- `property bool draftsShown: false`: Sioul's own drafts, instead of a folder.
- `property bool boxShown: false`: "All addresses": every address's mail in time order, instead of a folder (`mailbox::page`): its chip (all, unread, sent, spam), everything kept (no horizon), by pages as the list's end shows; its filter is kept by Rust (`mail::mailbox_filter`).
- `property var box: null`: Its head as its last page said it (`mail::page_texts`): its sentence, the filter, the marks switched on or off; its rows in `boxModel` (one ListView reusing its rows, the day as its section) and, as plain rows for the menu, the selection and the opener, `boxRows`. `boxMore`: the window holds more than the rows come, asked for when the list's end shows; `boxWanted`, how many rows are asked for.
- `property var boxRows: []`
- `property bool boxMore: false`
- `property int boxWanted: page.boxPage`
- `readonly property int boxPage: 60`
- `property string boxChip: "all"`
- `property string boxTopic: ""`: The topic shown ([TopicFilter.qml](#qml-topicfilter)), by id; "" for all: a way to look, never a place.
- `property int topicsCount: 0`: How many topics there are: the filter shows once there is one, read again after each act.
- `readonly property bool boxListed: …`: The mailbox's own list, not a search's.
- `property int folderRows: page.boxPage`: A folder's rows asked for (`view::folder`): a page, one more each time its end shows; where the list was, kept while the next page comes (`folderPlace`).
- `property string query: ""`
- `property string openKey: ""`: The message being read, by its file, and its row.
- `property int askedTicket: 0`: A message the window's one opener asked for (`window.openMail`): its ticket, and what Rust found (\{state, file, place, reused\}: openmail.rs), the reader saying where things stand until a copy opens; null for a message opened from the list.
- `property var answer: null`
- `readonly property bool reading: …`: A message shown, or asked for: the reader's place taken.
- `property bool readerMade: false`: Whether a message was opened since the page was made: its reader is made then.
- `property bool foldersShown: false`: On a phone, one at a time: the folders (asked for), the list, the message; Back goes the other way ([main.qml](#qml-main)).
- `readonly property bool allResting: …`: Every account resting (quiet time) and none chosen: no list, the line saying so.
- `readonly property bool canGoBack: …`: On a phone the views are the list's parent (review of 10 December, F9): Back from the list goes up to them, as the arrow does; from them, to the Porch.
- `readonly property bool searchBelow: …`: The search on a line of its own, under the folder's name: on a phone, and beside an open message, where the list's column is narrow; on one line there, "Plus de critères…" and "Temps réel" pushed the row under the reader, the name and the dates cut. Too narrow beside the folders (a phone held sideways: LB, item 4), so that the title keeps its words.
- `readonly property var opened: findItem(page.openKey)`
- `readonly property string viewTitle: …`: What the list shows, in words: its title, and the dropdown's name. A search's list: "Results", the column beside it being "Search".
- `readonly property var viewLines: …`: The title's dropdown, as lines: All addresses, Drafts when there are some, each address (its inbox); on a phone, "All folders…" last.
- `property var listThreads: ({})`: Each list's "By conversation" (`mail::MailboxView::threads`), as this device keeps it.
- `readonly property string threadList: …`
- `readonly property bool threadsOn: …`
- `property var unfolded: ({})`: Accounts unfolded by hand; the first one is unfolded at first.
- `property var moreShown: ({})`
- `property var selected: ({})`: Messages chosen with Ctrl or Shift: acted on together, or dragged onto a folder.
- `property int anchorIndex: -1`
- `readonly property var selectedKeys: Object.keys(page.selected)`
- `property var threadsOpen: ({})`: Conversations unfolded, by their first message.
- `property bool dragging: false`: Messages being dragged onto a folder.
- `property var dragKeys: []`
- `property bool searchOpen: false`: The search by conditions: open (its column in the folders' place, what it finds in the list), made once asked for; on a phone, its fields or its results, one at a time.
- `property bool searchMade: false`
- `property bool searchFormShown: false`
- `property string searchText: ""`
- `readonly property var found: …`
- `readonly property var folderItems: …`: The list's rows: the folder's, or what the search found. A folder's or a search's rows, and what the list shows: the mailbox's when chosen. Each list takes its own rows, never `listItems`: as the mailbox opens or closes, `listItems` may still hold the other list's rows for a moment.
- `readonly property var listItems: …`
- `readonly property string listRole: …`: What the rows are in: a folder's purpose ("trash"…); none for a search's or the mailbox's, each row its own.
- `property string bringing: ""`: A message being brought from its server, opened once here.
- `property bool choosing: false`: A selection begun from a row's menu (on a touch screen, a long press): a tap then chooses, as Ctrl+click does.
- `property string moveFromAccount: ""`: Where "Move to…" leaves out: the folder its messages are in, when they share one.
- `property string moveFromFolder: ""`
- `readonly property bool mixed: …`: Messages of several addresses mix here (the mailbox, a search): each row's address said by the accent on its left edge ([Theme.qml](#qml-theme)'s `accents`), its name to screen readers.
- `readonly property bool edged: page.mixed || !page.boxListed`: A row's left edge in its address's colour: where addresses mix, and in one address's folder.
- `readonly property alias topicMenu: topicMenu`
- `property bool fromLink: false`: A message opened from a link: it stays open whatever folder is shown.
- `readonly property var noRow: …`
- `property var starts: ({})`: The start of a row's text, its subject's tooltip on a computer (11 December 2026): as the file kept here says it (`message_start` in Rust, read on hover, kept for the window's life), plain text; a search's row found on its server only says it is not here, and asks nothing; a hostile message's words stay its own. "" until known.

**Functions**

- `function takeShown()`
- `function followMoved(moves)`: Messages Sioul moved whose files followed them into their new folders (\[\[before, after], …], the unified mailbox's part 3): one a link or the opener opened stays open on its file now; one of the folder shown leaves it with its file, and the reader closes (`onShownChanged`).
- `function back()`: Back (a phone's button, Android's, Escape on the reader): a message the window's opener brought from another page returns there, one level ([main.qml](#qml-main), `mailBack`); else Mail's own way: the message, the folders, the search; on a phone, from the list up to the views, the way the arrow goes.
- `function openInbox(account)`: An address's inbox, by its folder of that purpose (its server's name for it).
- `function switchThreads(on)`: The list's switch turned: kept, then the list asked again by conversation or not.
- `function viewChosen(line)`
- `function chooseView(line)`
- `function openDrafts()`: The column's Drafts: Sioul's own, kept until sent.
- `function accentOf(account)`: An address's accent by its id; transparent for one unknown here.
- `function accountTitle(account)`: An address's whole name by its id, for screen readers; "" for one unknown here.
- `function faceName(row)`: The name a row's initials are made from: who wrote; for what you sent, the address it went to.
- `function rowShown(item)`
- `function clickRow(index, key, modifiers)`: A click: alone, it opens the message; with Ctrl (or once a selection was begun from a row's menu), it adds it to the selection or takes it out; with Shift, everything from the last one clicked. A message the search found on its server only is brought here first.
- `function boxAsk(fresh)`: The mailbox as chosen, asked of Rust (`open_mailbox`): `fresh` when the list holds nothing, every page then new to it.
- `function askBoxAgain()`: Asked anew (another chip, search or filter): the list emptied, its first page asked for.
- `function boxRowOf(row, prefix)`: A row as it crossed (`mail::RowOut`), whole again: its keys under the page's prefix, its flags and words where it left them out.
- `function applyBoxPage(text)`: A page of the mailbox (`mailbox_page`): its rows in their place from `start`; without `more`, what followed goes. The model's rows change in place, so that the list keeps where it was.
- `function boxMoreRows()`: The list's end in sight while the window holds more: the next page.
- `function bringFolders()`: The mailbox shows on a phone: the other folders' round, at once (decision 19).
- `function openBox(keepOpen)`: "All addresses": the mailbox instead of a folder; `keepOpen` as for a folder.
- `function openBoxTop()`: New mail's notification of several messages: the mailbox at its top (decision 3).
- `function chooseChip(chip)`: A chip: one at a time; the list starts again from its newest.
- `function chooseTopic(topic)`: A topic's mail alone, or every message ("").
- `function askTopic(item, keys, row)`: "Topic…" on rows (their keys) under `item` (null: in the middle, from a menu): one row's current topic and sender's rules, or several's; the topic they all have ticked (a doubt of Sioul's is no topic there), in the mailbox and in a folder alike.
- `function sharedTopic(keys, row)`: The topic every row of `keys` has, sure; "" when they differ or one has none.
- `function askTopicOfFirst()`: "Topic…" for the first row with a topic, in the middle (the pictures' step list "topics").
- `function tickAreas(areas)`: The filter ([docs/areas.md](areas.md), "A page's filter by area"), kept by Rust: the areas ticked ("work+leisure", "" for none), held until the hours change; "As the hours say"; an address switched on or off. The list asked anew.
- `function areasAsHours()`
- `function switchAddress(id, on)`
- `function bringBack(act)`: What the head of the mailbox says is not shown, brought back: an address switched on (an area is the filter's button's own: never said there).
- `function filterAgain()`
- `function settles(item)`: Whether a row's message is one to settle, Spam or Not spam: your filter flagged it (probably spam, maybe spam, probably not spam), your provider's word on it, or it lies in a junk folder.
- `function beginChoosing(key)`: A row's menu, "Select": the selection begins with it; then a tap chooses.
- `function clearSelection()`
- `function selectAll()`
- `function startDrag(key)`: What a drag carries: the selection when the row is in it, else the row alone.
- `function endDrag()`
- `function dropOn(account, folder)`
- `function rowKeys(item)`: A mailbox row held by several addresses: each one's copy (`Row::keys`), acted on as one message; null for a row of one copy.
- `function rowsOf(keys)`: Rows by their keys, as the actions take them: each mailbox row's copies together.
- `function actOnRow(item, action)`: The row's menu: on each address's copy of it, as one message.
- `function askMove(keys)`: "Move to…" for `keys`: the folder they are in left out of the choices, when they share one.
- `function chooseFirst(n)`: For the window's pictures: the first `n` rows chosen, as a long press, "Select", then a tap would.
- `function chooseAcross()`: For the window's pictures: the first message of two addresses chosen, as Ctrl+click would.
- `function holdOver(keys, role)`: For the window's pictures: messages held over the first folder of a purpose ("archive"), as a drag holds them; never let go there.
- `function letGo()`: The drag held for a picture ends without a drop: nothing moves.
- `function closeMove()`
- `function findNamed(item, prefix)`
- `function onUndelivered(row, from, x, y, names)`: Sent and not delivered (9 December 2026): whether a click at (x, y) of `from` fell on the row's word ("Not delivered", one of `names`), which opens the delivery report; anywhere else, the message itself.
- `function openUndelivered(row)`: The delivery report a sent message's mark opens.
- `function unfoldAreas()`: For the window's pictures: the filter unfolded where it is (the chips' end; on a phone, the folders' sheet), then folded again.
- `function foldAreas()`
- `function openRowMenu(index)`: For the window's pictures: a row's menu, as a right click or a long press opens it, then closed.
- `function closeRowMenu()`
- `function selectBySubjects(words)`: For the window's tests: messages chosen by words of their subjects, as Ctrl+click would.
- `function moveSelection(account, folder)`
- `function unfoldConversations()`
- `function actOnSelection(action)`
- `function sameMessage(a, b)`: A message keeps the start of its file name when reading or flagging it renames it; one seen on its server only is known by its whole key.
- `function findItem(key)`
- `function openSearch()`: The search opens in the folders' place, with what the quick search held.
- `function searchWith(conditions, any)`: The same, its conditions given (the window's pictures): \[\{field, test, value, until\}].
- `function closeSearch()`: "Clear": the folder again.
- `function runSearch(now)`: A condition changed: the mail here at once, after a short pause in typing.
- `function openFolder(account, folder, keepOpen)`: A folder of an address; `keepOpen`: the message a link opened stays open beside it.
- `function folderMoreRows()`: A folder's list end in sight while it holds more: its next page, the list kept where it was.
- `function isUnfolded(index, id)`: The first account open, unless you chose; in quiet time, the first of yours.
- `function say(line)`: What went wrong, in the status line; nothing when all went well.
- `function toggle(map, id, value)`
- `function openMessage(key)`
- `function openFound(ticket)`: The window's one opener (`window.openMail`): the reader says "Opening the message…" at once, never the folder's first message; `answered` brings what Rust found under `ticket`.
- `function answered(ticket, answer)`: What the opener found (`message_found`), if it is still the one asked: the servers being asked, the message opening, or why it does not.
- `function leaveMessage()`: The message left (Back, Escape, filed away): a message the opener brought from another page returns there; else the list again.
- `function openSubject(text)`: A message by its subject, for the window's tests.
- `function openFirst()`: The first message of the folder, for the window's images.
- `function showAttachments()`: The message open with its attachments unfolded and in view, for the window's images.
- `function openSettings(open)`: The page's settings, open or not, scrolled to one of them, and their picture: for the window's images.
- `function scrollSettings(key)`
- `function grabSettings(path)`
- `function boxRowWords(row)`: Its words for screen readers: a row has no text of its own. Its address where several mix; its check's word after who ("forged" is its quiet word).
- `function rowOf(row)`: The page's own row for a drawn row, by its key, never by its place: a folder's list shows its new rows a moment later than the page has them ([ListPlace.qml](#qml-listplace), held while the list moves), and a row's menu or its Spam and Not spam must act on the message it draws (review S6). Null once gone.
- `function rowItemOf(model)`: A row's own data, as a plain object: a folder's array gives its object (`modelData`); the mailbox's ListModel its roles, copied here, each read so that a role changed in place makes the copy again. Never the model's own object kept: a `var` holding one reads null once the list lets it go, and the row's bindings with it. A delegate on its way out: an empty row.
- `function folderRowOf(item)`: A folder's or a search's row (`view::MailItem`) in the mailbox's row's shape (`boxRowOf`): both lists draw it with one row (oneLine, twoLines).
- `function trustIcon(level)`: The shield's icon for a check's level, as the reader's ([Reader.qml](#qml-reader)).
- `function shieldWords(row)`: The shield's tip and name: its word, then each check, as the reader's.
- `function rowWord(row)`: Its quiet words: where a search found it ("Inbox · noa@example.com"), then its quiet word.
- `function startOf(row)`
- `function askStart(row)`
- `function keepStart(key, words)`: Kept for the window's life, two hundred at most (then begun again); "not here" never kept, so that the text is read once it comes (review N5).
- `function rowMarkWords(row)`: What a row's dot and marks show, in words, for its name (accessibility pass 1: the dot and the icons were the only signal): not read, answered, an attachment, flagged.
- `function quietWord(row)`: Its quiet word: spam's, else "forged", else your filter's flag where it lies ("probably not spam", "maybe spam"; decided 3 November 2026).
- `function topicLook(row)`: The topic's look, when a row's quiet word is its topic ([docs/looks.md](looks.md)): its icon before the word, its colour on it, if chosen; null else (a louder word, no topic).

**Inline components (used inside this file)**

- `component SearchField: TextField`: The folder's search: in the title's row, or under it on a phone.
- `component AddressMark: Rectangle`: An address's mark: its first letter on its tint, the whole address said by its tooltip and to screen readers (the unified mailbox's part 4).
- `component AddressSwitch: ToolButton`: An address's mark at the chips' end (a computer), switched on or off in the filter: its outline alone when off; its whole address beside it where the row has room (`named`), else in the tooltip; to screen readers always.
- `component ConversationButton: ToolButton`: An address's accent on the left edge of a message's row, where several addresses mix. A conversation's first row in the mailbox: how many messages it holds, and the arrow that unfolds it (the folder's list has its own, the same).
- `component AccountEdge: Rectangle`
- `component SettleButtons: Row`: Spam and Not spam on a row to settle (a computer's): the act of the Porch's review queue and the Reader, on each address's copy (`actOnRow`).
- `component MoreButton: Button`: The search by conditions: a word, not an icon, its tip saying what it offers.

### NotesPage {#qml-notespage}

[`crates/sioul-app/qml/NotesPage.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/NotesPage.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

Notes: your folder of Markdown files, read as Obsidian reads a vault. Search first, folders folded: no filing asked. The search finds a note by its title, path and tags at once, and by its text after a pause in typing (notesview.rs). One line under it chooses what the list shows (by folder, last changed, created) and of which type, kept on this device. A note opens read, its links followed with a click, wherever they lead (another note, a task, a message), its checklist's boxes ticked with a tap; editing is one switch away. On the side: its outline, what is tied to it, and its unticked lines, each one click from becoming a task; on a narrow screen, the outline folds at the top of the note.

A note is read as a list of its blocks (Rust cuts them: compose::markdown_blocks), only those in sight laid out, so that a long note shows at once; the editor takes the note's text only when Edit is pressed; a change elsewhere in the notes folder leaves the note open as it is ([docs/tasks.md](tasks.md), "Notes: a long note opens at once").

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `readonly property bool narrow: page.width < 640`: A narrow screen (a phone): what is tied to a note goes under it.
- `property string notesText: ""`: Read while shown: a page out of sight keeps what it showed, and reads again when it comes back; results landing meanwhile cost nothing.
- `readonly property var shown: …`
- `readonly property string showing: page.shown.show || "folder"`: What the list shows and of which type, as Rust keeps them on this device; whether it shows what a search found.
- `readonly property string typed: page.shown.type || "all"`
- `readonly property bool searching: (page.shown.query || "") !== ""`
- `property var documents: ({ offer: false, limited: false })`: A phone's notes in Documents ([docs/notes-folder.md](notes-folder.md), "On a phone"): `offer`, the one card of a blank phone until answered; `limited`, the notes folder on the shared storage while Android no longer gives Sioul access to all files. Read again when the page shows and when Sioul comes back from Android's settings.
- `property bool askingDocuments: false`: Android's switch for "All files access" opened from the card: its answer read on return.
- `property string documentsProblem: ""`: The card's or the switch's sentence when it could not be done.
- `readonly property bool folderEmpty: …`: The folder read and holding no note of any type, its path known: said under the list (never while Android hides the notes other apps put there: `limited` says that instead).
- `property string path: ""`
- `property var note: null`
- `property var blocks: []`: The note as read: its blocks, each \{ html, kind, end, picture, key \} (`notesview::blocks_json`), and the stamp of the text they were made from. Its file unchanged, the note is not read again.
- `property string shownStamp: ""`
- `property bool wholeSelected: false`: The whole note selected in the reading view (Ctrl+A): copying takes its Markdown text.
- `readonly property var source: …`: The note open, as what new things are tied to.
- `property bool editing: false`
- `property bool dirty: false`
- `property bool newer: false`: A newer version of the note open came through the sharing while you typed in it: said, never put over your text.
- `readonly property bool canGoBack: page.note !== null`: On a phone, the note open takes the page; Back keeps it (saved) and closes it ([main.qml](#qml-main)).
- `readonly property bool barSettings: …`: On a phone, the ⚙ in the window's bar ([main.qml](#qml-main)) while the folder is asked for in the page's place ([FolderNeeded.qml](#qml-folderneeded)): the page's head, which holds it otherwise, is hidden then.
- `readonly property string kind: page.note ? page.note.kind : "text"`: A picture, a PDF, a sound: read or played, never edited here; an office document ("document"): named, opened elsewhere.
- `property var openFolders: ({})`
- `property bool recentOpen: page.sioul.viewFlag("notes-recent")`: What changed lately: folded until opened, as you left it.
- `property string query: ""`
- `property string pending: ""`: A memo just recorded, opened once the notes are read again.
- `readonly property var rows: …`: What the left column lists: when searching, what was found (by name, then by text); by folder, what changed lately, then the tree of folders; last changed or created, one list under quiet headings.
- `property var wanted: null`: A heading asked for while its note opens (\{ anchor \}), or chosen in the fold that closes (\{ heading \}): gone to once the window has laid the note out anew, after Qt's polish and before the frame is drawn.
- `property var editedOutline: []`: The note's headings: as read, from Rust with the note; while it is edited, from its text after a pause in typing (`outlinePause`).
- `readonly property var outline: …`
- `readonly property bool outlined: page.outline.length >= 2`: Shown only for two headings or more.
- `readonly property int topBlock: …`: The block at the top of the reading view, and the heading of the outline it is under (its line marked there): -1 before the first.
- `readonly property int readHeading: …`

**Functions**

- `function readDocuments()`
- `function keepInDocuments()`: The card's yes: with Android's access, the notes to Documents/Notes; else Android asked first.
- `function keepInSioul()`: The card's no, or Android's access refused: never offered again (Notes ▸ ⚙ keeps the choice).
- `function takeShown()`
- `function openSettings(open, key)`: The page's ⚙, open at one of its settings ("case_store", the notes folder, from a link by key: [SettingDoor.qml](#qml-settingdoor), the sharing's line), or closed; with no folder too (its panel floats over the window, the head hidden or not).
- `function back()`
- `function whenWords(when)`: A dated list's heading: "today", "week"… in words; a year as it is.
- `function tree()`: Folders first, then the notes in them, each folder folded until opened: the folder tree's lines ([FolderNodes.qml](#qml-foldernodes)), as Bookmarks' and Letters' sidebars have them.
- `function open(path)`
- `function openAt(path, anchor)`: A note opened at one of its headings ("#Money" in a link): its words, case aside, or as a web page writes them ("#money-first"); none found, the note opens at its top.
- `function goToAnchor(anchor)`
- `function goToHeading(heading)`: A heading of the outline pressed: its place in the note brought to the top of the view. Read, its block (Rust says which: `notesview::place_headings`); edited, the cursor goes to its line.
- `function scrollTo(view, y)`: A note's view scrolled so that `y` of its text is at its top, as far as it goes.
- `function gapBelow(index)`: The space under block `index` of the note as read: the one Qt's rich text leaves between two blocks of one document, the larger of the margins that meet, as `Theme.spaced` sets them ([docs/looks.md](looks.md), "Long text"). Above: a heading's own (Qt's: 18, 16, 14, 12, 12 pixels for h1 to h5), none for anything else: a paragraph, a list, a quote, code, a rule, h6; none at all before a table, which takes no margin above it. Under: for a list's end, none when its next item follows, else a paragraph's; none for a rule, h6 or a table; a heading's own (12; h5, 4); else a paragraph's (`Theme.paragraphGap`). None under the last. `kind` and `end`: the elements a block's first and last lines are drawn in (`compose::Block`). Measured with Qt 6.11 on 11 December 2026; tst_notesblocks.qml holds it to the whole note's layout.
- `function blockText(block, more, room)`: A block's rich text as drawn: links in the theme's colour (rich text would draw them pure blue), lines spaced, pictures no wider than `room` (only a block holding one reads the width). An item with another of its list after it (`more`) has no space under its list: Qt gives that space to a list's last item, before a list nested in it.
- `function itemFollowed(index)`: Whether block `index` is an item of a list, another item of it under it.
- `function readingKey(event)`: A key pressed in the reading view: Ctrl+A selects the whole note, then copying puts its Markdown text on the clipboard; anything else leaves the selection to the block (a selection made with the mouse stays in one).
- `function fitted(html, room)`: Pictures in a note: never wider than the column, their line not spaced.
- `function toggleFolder(row)`: A folder folded or unfolded: the list stays where it was; unfolded, its notes come into view, its own line kept on screen.
- `function unfold(path)`: A folder of the tree opened, for the window's images.
- `function scrollList(pixels)`: The list scrolled down by `pixels` (for the window's images).
- `function grabSearch(words)`: Words searched, as if typed and left a moment, for the window's images.
- `function grabOutline()`: The outline's fold opened, where the note shows it (a phone), for the window's images.
- `function typeAtEnd(words)`: Words typed at the end of the note being edited, for the window's images.
- `function startNew()`: The note changed last, for the window's images. A new note: its name asked first.
- `function openFirst()`
- `function reload()`: The note open read again, only when its own file changed (its stamp): a change elsewhere in the folder, a tie made, the plan made again set nothing, and the view stays where it is. Changed, its blocks go to the list, which keeps the block at its top (`readPlace`); the editor, while nothing is typed in it, takes the new text.
- `function save()`
- `function tick(line, state)`: A box of the note's checklist, tapped while it is read (`sioul-check:<line>`, compose::note_blocks): ticked or unticked in its file, one character (work::tick_note), said with Undo. The file changed since it was shown (another app, another device): nothing written, said, the note read again.
- `function resolve(href)`: "../plan.md#october" from "admin/letters.md" → "plan.md".
- `function follow(href)`: A link of the note: another note, something of Sioul, a file of the notes folder by its place from this note, or a page elsewhere. Elsewhere is web pages, addresses, numbers and this computer's own files only: a link in a note made from a mail must not reach a shared folder (file://server/…, smb:) nor start a program through one of the system's protocols.

### PapersPage {#qml-paperspage}

[`crates/sioul-app/qml/PapersPage.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/PapersPage.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

The papers wallet: the papers asked again and again, by family (identity, health, home, money, warranties), each with where it stands in words (valid until, time to renew, older than what is usually asked), its file one click away, its renewal planned as a task. No red, no count.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property var shown: …`
- `property string forId: ""`: The person whose papers are shown (a chip), "" everyone's.
- `property string problem: ""`
- `readonly property bool narrow: page.width < 560`: A narrow screen (a phone): a paper's buttons under it.
- `property string wanted: ""`: The paper to show once the page is read: its id.
- `property alias dialog: paperDialog`

**Functions**

- `function reload()`
- `function startNew(fill)`: A new paper, from nothing; from Add… (`fill`, `work::add_fill`), its title and its tie.
- `function startFrom(file, title, kind, tie)`: A paper made from a file kept (an attachment): what it is, asked; tied to `tie` (its message) once saved.
- `function open(id)`: A paper of the wallet, its form open.

### ParametersPage {#qml-parameterspage}

[`crates/sioul-app/qml/ParametersPage.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ParametersPage.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

What belongs to Sioul as a whole rather than to one page: language and colours, working hours, the usual meals and sleep and days off, what reaches you and when ([ReachesTab.qml](#qml-reachestab)), the words Sioul looks for ([WordsTab.qml](#qml-wordstab)), reminders, the pauses, your folder and sharing, your devices ([DevicesTab.qml](#qml-devicestab): each phone's card, with what sets it up), invoices, extensions ([ExtensionsTab.qml](#qml-extensionstab)). What one page alone reads is behind that page's ⚙ ([SettingDoor.qml](#qml-settingdoor) opens it by its key). Each setting says in a sentence what it changes and is saved at once.

On a computer, the sections are tabs across the page ([Tabs.qml](#qml-tabs)), and each section's rows sit in a centred column of legible width ([PageColumn.qml](#qml-pagecolumn)), grouped under their headings in frames ([Section.qml](#qml-section)); What reaches you and Devices, tables and grids, take the whole width. On a phone, the page opens on the list of its sections, each with a line saying what it holds; a tap opens one, and Back (the system's, or the arrow in the page's bar) returns to the list. A link to a setting opens its section, there as here.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var rows: []`
- `property string problem: ""`
- `readonly property var share: shareLoader.item`: The sharing panel, made the first time its tab is shown, then kept.
- `readonly property var devices: devicesLoader.item`: The devices' tab, while it is shown.
- `property bool shareMade: page.section === "files"`
- `readonly property var sections: …`: One tab at a time: how it looks, the hours, what reaches you, the words, reminders, the pauses, your folder and sharing, your devices, invoices; extensions ([docs/extensions.md](extensions.md)); what AI agents may use (each project closed to them until opened). The texts a device without telephony sends through the phone are the Texts page's ⚙. What a phone sets up (its calls, what Android must allow, other apps' notifications, its texts) is in its own card in Devices (design of 18 November 2026: the tab "This phone" merged into it). Calls (the owner's word of 4 December 2026: easy to find): one step from the first page, it opens the Calls of this phone's card, else of the first phone's, unfolded with its call screening (`settings:devices.calls`); a place to reach them, no setting of its own. No tab for the rules: they have their own place, the last of the menu ([RulesPage.qml](#qml-rulespage), the owner's word of 5 December 2026), and a tab holding only a link to it would be a second door that says where they went (the interface's rule 1); [SettingDoor.qml](#qml-settingdoor) sends `rules` there.
- `property bool android: Qt.platform.os === "android"`: On Android. The system's; the layout test of the tabs sets it to measure a phone's row (tst_settingstabs.qml).
- `property string section: "look"`
- `readonly property var shown: …`: What reaches you and the words draw their own rows ([ReachesTab.qml](#qml-reachestab), [WordsTab.qml](#qml-wordstab)): none listed here. On a phone's list, none: the section's rows are made when it is opened.
- `property string reachesAsked: ""`: A view of What reaches you asked for before its tab was made: shown once it is.
- `property string wordsAsked: ""`: A list of the words asked for ("words.voicemail.operators") before its tab was made: its line opened once it is.
- `readonly property bool phone: page.theme.compact`: A phone: the sections as a list, one open at a time.
- `property bool listShown: true`: On a phone, the list of sections shows, rather than the one open.
- `readonly property bool listed: page.phone && page.listShown`
- `property bool linked: false`: On a phone, the section open came from a link elsewhere (a notice, the Porch, another page): Back returns where the link was, as from any page, not to the list.
- `readonly property bool canGoBack: …`: On a phone, a section opened from the list: Back returns to it ([main.qml](#qml-main)'s `goBack`).
- `readonly property var groups: …`: The rows shown, gathered by heading, in their order: one frame each ([Section.qml](#qml-section)).
- `readonly property bool rowsKnown: rowsAsked.known`
- `property string settingAsked: ""`: A setting asked for (a link) before the rows came.

**Signals**

- `signal tryPause`: The pause's screen tried from its setup ([main.qml](#qml-main) shows it, nothing held).

**Functions**

- `function tabKey(section)`: A tab's name's key.
- `function about(section)`: What a section holds, in one line, for the phone's list: each key written out, so that the messages' check finds every one in each language.
- `function back()`
- `function open(section)`: A section shown, from its tab or the phone's list: from its top.
- `function reload()`: The rows, made off the window's thread ([Asked.qml](#qml-asked); issue #4: on Windows the reads behind them held the window grey for a minute): the page shows at once, its rows when they come, a line saying they are being read meanwhile.
- `function save(key, value, shown)`: `shown`: the value the row showed: a list's change is set over the files as they are now.
- `function bringIntoView(item)`: An item of the page brought to the top of its view (the pictures' steps).
- `function scrollBy(part)`: Further down by a part of the page.
- `function showReaches(key)`: What reaches you at one of its views ("attention.dnd"), times ("attention.pause") or channels ("attention.calls"); the older screens' keys lead there too ("notify", "dnd.people", "calls").
- `function showWords()`: The line holding a list of the words, opened.
- `function showAsked()`: What reaches you's tab or part asked (ReachesTab.show): Your rules at a part ("person", "people", a channel, "own", "exceptions", "circles", "dnd", "calls"), What comes when for a time or a layer ("pause", "sleep") and "table". "people" (Your people's line: a person's page, the notice said once) and "circles" (Who is in which circle) are parts, never times (review M3).
- `function showSetting(key)`: One setting in view: where the Porch sends you for the hours. Once the page is laid out, which takes a moment after it shows.
- `function rowItem(item, key)`: A setting's row, by its key, among the frames (`setting:<key>`).
- `function revealNamed(name)`: An item of the page by its name, scrolled to the top of the view (the window's pictures).
- `function toEnd()`: Sharing, at the end of the files' tab.

### PersonPage {#qml-personpage}

[`crates/sioul-app/qml/PersonPage.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/PersonPage.qml) · based on [`Panel`](#qml-panel)

A person's page, in the place of a contact's card ([docs/persons.md](persons.md)): their name and one line ("Child · 12 · lives with you"), then each section only when it holds something: their papers with where each stands, and a paper to add for them; the contact cards that are them, and one to link; at the foot, quiet, "Open to AI agents". One "?" says what a person is. On a phone it takes the page, as a card does.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var window`

**Properties**

- `property string personId: ""`
- `property var shown: null`: persons::page: \{id, me, name, full_name, relation, line, born, lives_with, agents, holds_papers, of, papers, cards\}.
- `property string problem: ""`
- `property bool helpShown: false`

**Signals**

- `signal closeAsked`
- `signal editAsked(var person)`
- `signal removeAsked(string id)`: "Remove…" from the page's ⋮: the household asks what becomes of what points at them.
- `signal openContact(string key)`
- `signal changed`
- `signal keepsAsked(var person)`: "What Sioul keeps about…" and "Ends…": the page holding this one asks where ([ContactsPage.qml](#qml-contactspage)).
- `signal endAsked(var person)`

**Functions**

- `function reload(kept)`: Read again; `kept`, for a change heard from elsewhere: what went wrong stays said, and so does the hand-over line while the page shows that person.

### PorchPage {#qml-porchpage}

[`crates/sioul-app/qml/PorchPage.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/PorchPage.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

The Porch ([docs/porch.md](porch.md)): what came, as notices, in sections every one alike ([PorchSection.qml](#qml-porchsection)), each notice a row ([NoticeRow.qml](#qml-noticerow)): codes first, whatever the time; then, inside an admin window, each project, what you sent yourself, the people you know, what your phone brought, the sites' notifications, the week's money, the paper letters, then what is filed, someone new, less important accounts, your filter's catches, what is set aside; outside the window, only when it opens. Dismiss and Mark read act at once, with ten seconds to undo. A message opens on the right, in the Reader.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property string porchText: ""`: Read while shown: a page out of sight keeps what it showed, and reads again when it comes back; results landing meanwhile cost nothing.
- `readonly property var view: …`
- `property var notices: ({ sites: [], money: [], letters: [] })`: The Porch's sections that are not mail, as notices (`notices::view`): \{sites, money, letters\}, each a list of rows; read while shown.
- `property var gone: ({})`: The notices just dismissed or read here, by id: gone from the rows at once, before the Porch is read again; back with Undo.
- `property var lastSaid: null`: The last word said here, for its ten seconds: \{verb, row, at, said\}.
- `property int agendaStamp: 0`: The agenda's conflicts read again each minute: a time's area comes into view, or leaves it.
- `readonly property bool narrowRows: …`: Rows on two lines, their quiet actions in their menu: a phone, or the list narrowed beside a message open in the Reader.
- `property var withheld: []`: Notes or papers gone many at once here and held, not said yet (`share::withheld`): read when the Porch shows and at each minute.
- `property string withheldProblem: ""`
- `property string puttingBack: ""`: "Put them back" pressed, its answer not come yet (off the window's thread: thousands take a while), and for which card.
- `property var personsMade: []`: The persons made from older texts on this device ([docs/persons.md](persons.md), "Made from older texts"), in an admin window: said once, nothing to answer; once shown a few seconds, not shown again when the Porch is left.
- `property bool personsMadeRead: false`
- `property bool withheldRead: false`: Shown a few seconds while the Porch is in view: said once, put away when the Porch is left.
- `readonly property var doses: …`: The doses ([docs/health.md](health.md), "On the Porch"), made off the window's thread (`missedView`, `health::missed`): today's from their time on, not marked yet, reminded or not; and those due while Sioul was closed, asked about. Whatever the hours: doses are not mail.
- `readonly property var dueDoses: page.doses.due || []`
- `readonly property var missedDoses: page.doses.closed || []`
- `property string openKey: ""`: The message being read, by its file; it stays open across refreshes.
- `readonly property var opened: findItem(openKey)`
- `readonly property bool canGoBack: page.openKey !== ""`: On a phone, the message open takes the page; Back closes it ([main.qml](#qml-main)).
- `property string cardKey: ""`: A message tapped on the phone's home screen card (homecard.rs, [main.qml](#qml-main)'s "card-mail"), by its address (`address`: this version's card) or its file (an older card's): opened here, in the Reader, once the Porch is read, while the Porch shows it; else through the window's one opener (filed, moved, read on another device).
- `property string cardAddress: ""`

**Functions**

- `function takeShown()`
- `function readNotices()`
- `function readNoticesNow()`: Made off the window's thread (`ask`): what was last made shows at once, and the new notices come by `answered` ([docs/store.md](store.md), "Threads").
- `function takeNotices(text)`
- `function newOnes(rows)`: The rows still new (not dismissed, read or done on any device), and the message open in the Reader, which stays while it is read.
- `function say(verb, row)`: A word said of a row's notices (`notices::call`): "dismiss", "read", "done"; gone from the Porch at once, ten seconds to undo.
- `function openEvent(e)`: An event of a conflict opened at that time of it (a series' Thursday, not its next).
- `function answerConflict(row, answer)`: A conflict answered (`pim::answer_conflict`): "keep" says it no more, both events kept; "move" opens your own event to move it. Either settles its notice on every device (Done), gone at once; what went wrong is said.
- `function undo()`
- `function isLate(key)`: Sections after the phone's, the sites', the money's and the letters'.
- `function readWithheld()`
- `function withheldSaid(key)`: Said: not again on the Porch for that bulk of files (a later one is said anew).
- `function readPersonsMade()`
- `function reloadDoses()`
- `function back()`
- `function openCardMessage(address, key)`
- `function openMessage(key)`
- `function lookForCard()`
- `function findByAddress(address)`: A message the Porch shows, by its address (`ItemView::uri`).
- `function sameMessage(a, b)`: A message keeps the start of its file name when reading or flagging it renames it.
- `function findItem(key)`
- `function openSettings(open, key)`: How mail is sorted, every lane, and the calls' settings; at one setting by its key (a link `settings:porch.voicemail_seconds`, [SettingDoor.qml](#qml-settingdoor)). For the window's images too.
- `function grabSettings(path)`
- `function openSpam(word)`: A message Sioul's own spam filter put a word beside ("" any), opened with why it is here unfolded: for the window's images.
- `function showReasons()`
- `function laneSectionOf(key)`: A lane's section, by its key, among the Porch's (the window's images).
- `function scrollToLane(key)`: A lane at the top of the list (the window's images).
- `function openFirst()`: The first message of the first lane, for the window's images.
- `function openLane(key)`: A lane opened, as its title opens it (the window's images).
- `function trustIcon(level)`
- `function dismissFirst()`: The first new message of the first lane dismissed, as its row's Dismiss does (the window's images).
- `function showHelp(lane)`: A section's help, once, and what changes it: in a popup (`helpPopup`).
- `function helpItem()`: The help's popup, when made (the window's pictures), and closed.
- `function closeHelp()`
- `function helpOf(lane)`: A lane's help as its "?" says it: what it holds, how mail lands there.
- `function sourceOf(item)`: A message as AddMenu ties things to it.
- `function mailRow(item)`: A message's notice's row: its kind, its notice, the file Read marks.
- `function openMoney(row)`: A money row opened: a declaration's or a DES's, the declaration view at its period (where it is said "Declared"); any other, Budgets.
- `function openLetter(letter)`: A letter opened: on its scan, as a letter opens until the Letters page opens it. A letter opened on the Letters page ([main.qml](#qml-main)'s `openLetter`); its scan alone by "See the scan".
- `function seeScan(letter)`
- `function letterAct(id, letter)`: A letter's own actions (its row's menu): a task for its date, its appointment in the agenda, done (filed with its project).

### ProjectsPage {#qml-projectspage}

[`crates/sioul-app/qml/ProjectsPage.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ProjectsPage.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

Projects, the umbrella over everything else. On the left, each with its open tasks and the time left to bill, by Mail's filter by area ([AreaFilter.qml](#qml-areafilter)): work's, admin's or leisure's as the hours say on this device, any of them one tick away ([docs/areas.md](areas.md)); on the right, the one open: what is coming, then what happened, on one line of time; its tasks one click away as a board, a list or a calendar; its time and its invoices; its client's profile ([ClientProfileDialog.qml](#qml-clientprofiledialog)). "Make the invoice" opens the draft of its unbilled time in Money ▸ Invoices' editor. The list shows the current projects (open and waiting); closed and archived ones one choice away, and every project by the search, whatever its state. A project is closed, archived or reopened from its page or its row's menu (⋮, a right click, a long press on a phone): [ProjectCloseDialog.qml](#qml-projectclosedialog) asks once, with Undo in the status line. An archived one shows read-only.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property var rows: []`: Every project, in the list's order, each with whether the filter shows it (`shown`).
- `property string view: "current"`: Which projects the list shows: "current" (open and waiting), "closed", "archived".
- `property string query: ""`: Words typed in the search: every project they name, whatever its state and area.
- `readonly property var listed: …`
- `readonly property bool archived: …`: The project open: archived, it shows as it was, read-only.
- `property var filter: null`: The filter by area as Rust says it (`areafilter::Shown`); kept on this device with Time's, in projects-view.toml.
- `property bool routesShown: false`: The mail that belongs to the one open: its routes, folded until asked.
- `property var routes: []`
- `property string openId: ""`
- `readonly property bool canGoBack: page.openId !== ""`: On a phone, the project open takes the page; Back closes it ([main.qml](#qml-main)).
- `property var shown: null`
- `property string problem: ""`
- `property var profile: null`: The client's profile of the project open, for work for a client: \{exists, summary, …\}; null for none.

**Functions**

- `function viewOf(row)`: The view a row belongs to: "current" for open and waiting (and a row that says nothing), else its state.
- `function named(row)`: Whether the search's words are all in its name or its client, case and accents aside.
- `function setState(row, target)`: A project closed or archived (`target` "closed", "archived"): asked once ([ProjectCloseDialog.qml](#qml-projectclosedialog)); reopened at once ("open"). Undo in the status line either way.
- `function menuOf(row)`: A row's menu, at the ⋮, a right click or a long press.
- `function back()`
- `function reload()`: Asked of Rust, made off the window's thread (it may read every store: minutes on a slow computer, 8 December 2026): `projectsView` brings it, and the page shows what it had until then.
- `function showView(text)`: The page as Rust made it last: \{open, rows, filter, shown, routes, profile\}. An answer made for another project than the one open now changes only the list.
- `function saveRoutes(key, value, shown)`: A setting of the project's own (its routes, whether AI agents may read it), saved at once. `shown`: the routes the row showed: the change is set over the file as it is now.
- `function open(id)`
- `function startNew(fill)`: A new project: its form; from Add… (`fill`), its title and its tie.
- `function editOpen()`: The open project's form (its Edit button); returns the form.
- `function showAll()`: Every area ticked, whatever the hour (the window's pictures): what the projects' filter keeps until the hours change, as a tick of yours.
- `function openFirst()`: The first the list shows, else the first of all (the window's pictures).
- `function money(value)`: An amount as the core says amounts: digits in your language's way, the currency where it puts it ("€62.50", "62,50 €"), cents only when there are some.
- `function makeInvoice()`: The draft of the hours not billed yet (the project's draft, the time since added, never time a draft holds or you took out), in the editor; what was added said in the status line.
- `function printInvoice(made)`: An issued invoice's file comes as it was kept, copied by the core: never printed again. Only an invoice from before November 2026, which kept none, is printed from its page, as it always was.

### RulesPage {#qml-rulespage}

[`crates/sioul-app/qml/RulesPage.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/RulesPage.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

The Rules page ([docs/rules.md](rules.md), "The view"): the last place of the menu, after Supplies, on computers and phones. Rules say what Sioul does by itself when something happens, across mail, agenda, tasks and calls (the links between things are kept apart, in the data model); they are one of Sioul's central features, so they have a place of their own rather than a tab in Settings (the owner's word of 5 December 2026). The page opens calm: its name, one sentence saying what rules do, then the table ([RulesTab.qml](#qml-rulestab)) with everything it does: several rows chosen and their bar, a row's menu, "Add a rule…" and its presets. Every door that led to Settings ▸ Rules before (a link `settings:rules`, a notice, a project's retired route, the guide) opens this page ([SettingDoor.qml](#qml-settingdoor)); Settings has no tab for them.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `readonly property alias table: rulesTable`: The table, once made (the window's pictures and tests).

**Functions**

- `function scrollBy(part)`: Further down by a part of the page (the window's pictures).

### SitesPage {#qml-sitespage}

[`crates/sioul-app/qml/SitesPage.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SitesPage.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

Sites kept in Sioul: secure mailboxes, chats, a dating site. Pinned on the left, one open on the right, logged in once: the profile keeps cookies and the files sites download to show themselves. Their notifications are always accepted, then wait for the Porch, unless the site is in real time; calls and video work (microphone, camera, sharing the screen). A site can be silenced; a chat's real time is one tick away, always in view. Logins come from Bitwarden when you ask, its account set in Accounts ([VaultCard.qml](#qml-vaultcard)). The profile every site shares, and Bitwarden's page that asks a security key, are the window's ([SitesWeb.qml](#qml-sitesweb)), so that Accounts asks a key too. A file a site offers waits in Sioul's own folder until you say where it goes ([SiteDownloads.qml](#qml-sitedownloads)).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property var sites: []`
- `property string openId: ""`
- `property alias narrow: list.narrow`: The column of sites folded to their icons, as you left it ([SitesList.qml](#qml-siteslist)).
- `property alias bitwardenUnlock: unlock`: For the window's images: Bitwarden's dialog, the page it asks a key from, the chooser.
- `property alias bitwardenKeyView: unlock.keyView`
- `property alias loginChooser: chooser`
- `property alias addSiteDialog: adding`
- `property alias addSiteFind: adding.findText`
- `property alias downloads: siteFiles`: The files the sites offer, and their card (the window's images).
- `property string afterUnlock: "fill"`: What follows Bitwarden's unlocking: the login filled ("fill") or chosen ("choose").
- `property var visited: ({})`: Sites opened this session stay loaded: going back to one does not reload it.
- `property string problem: ""`
- `property var siteViews: ({})`: Each site's view, once made, by its id.
- `property var webNotices: ({})`: The web notices Sioul told (`siteNotified` true), kept by "&lt;site id>#&lt;key>" (\{ notice, at \}; the key their tag, "" without one, so that the next takes its place): Qt gives them to JavaScript, which would collect them; kept, a click on Sioul's notice calls their own click() (`clickNotice`), and a call's `closed` takes Sioul's away ([docs/notifications.md](notifications.md)). Each goes once its site is opened, or after the longest a notice of Sioul's lasts (`webNoticeKept`).
- `readonly property int webNoticeKept: 60 * 60 * 1000`
- `readonly property int closeWait: 2000`: How long a page may take to close: Chromium itself gives one that does not answer half a second for its beforeunload, as much for its unload.
- `property int freezeAfter: 60 * 1000`: How long a site's page stays awake once hidden, unless kept open to hear from it: a quick look elsewhere and back finds it as it was, awake.
- `property var leaving: ({})`: The sites taken out of Sioul whose pages are closing, by id: their views go once closed.
- `property var popups: []`: The pop-ups open (`openPopup`): their pages are closed with the sites'.
- `readonly property string callsScript: page.sioul.callsScript()`: Calls take the camera, microphone and speaker you chose, by their names (the browser's own ids are each site's), and change them during a call (src/calls.js, [docs/sites.md](sites.md)). The names go only to sites allowed a microphone or a camera, which can read them from their browser anyway; inside the script they stay out of the page's reach. A change comes to the pages open as an event ("sioul-devices"), in every frame.
- `readonly property string callToken: …`: A secret of this run, which marks what the calls script says in the console: a page cannot write in its name. Qt's JavaScript draws Math.random from QRandomGenerator::global(), seeded by the system.
- `property bool chatsCovered: page.sioul.chatsCovered()`: Chats covered: their daily time used (Health page), until it comes back.
- `readonly property var colourSettings: …`: colour: the two lines of this page's ⚙, for every site and pop-up: the screen's own colours, and calmer colours (cpp/screencolours.cpp, [docs/colour.md](colour.md)).
- `readonly property var opened: …`
- `property string menuId: ""`: The site the site menu acts on: the open one (⋮), or one right-clicked in the list.
- `readonly property var menuSite: …`
- `readonly property int menuIndex: …`
- `property alias areaFilter: list.areaFilter`: The list's filters, its order and its folded line ([SitesList.qml](#qml-siteslist)), for the window's images.
- `property alias kindFilter: list.kindFilter`
- `property alias categoryFilter: list.categoryFilter`
- `property alias presetsMenu: list.presetsMenu`
- `property alias siteMenu: siteMenu`
- `property alias devicesDialog: devicesDialog`
- `property alias callPanel: callPanel`
- `property alias filterMenu: list.filterMenu`
- `property alias byCategory: list.byCategory`: The list by type, or in your own order, as you left it.
- `property alias laterShown: list.laterShown`: The sites for other hours ([docs/areas.md](areas.md)), shown when asked.
- `readonly property int openedIndex: …`
- `property var callDevices: …`: The camera, microphone and speaker calls use, by their names: given to the pages of sites allowed a device (`webFixesFor`, for the pages to come), and to every frame of those open now, pop-ups too: calls in progress change at once.
- `property var calls: ({})`: The sites with a call now, by id: how many of their pages and frames have one (src/calls.js says "call" and "end"); a pop-up counts its own (`callCount`), gone with it. The call button shows then.
- `property WebEngineProfile profile: null`: One profile for every site: logins kept, files cached on disk. It is the window's ([SitesWeb.qml](#qml-sitesweb)), shared with Bitwarden's page that asks a security key, and starts Chromium once made (some 25 MB in Sioul's process and 45 MB in its zygotes, with no site): made with the first site's view, a site kept open or one opened, never for the page shown with no site open.
- `readonly property bool profileWanted: page.sites.some(s => page.alive(s))`
- `property MediaDevices mediaDevices: null`: The devices of calls: the system's list of cameras, microphones and speakers, the same on every computer; "The system's own" when unsaid. A device chosen but not plugged in now stays named, at the end of its list. Known from a site's first call, or from the first look at the list: Qt Multimedia, started for it, loads FFmpeg, makes a graphics context of its own and reaches the sound server (some 60 MB in all, in the sandbox without a graphics card where it was measured).

**Signals**

- `signal sitesClosed()`: Sioul quitting: every page closed (`closeAll`), for the program to end (cpp/webengine.cpp).

**Functions**

- `function devicesFor(site)`
- `function webFixesFor(site)`: A page's scripts, for a site (null: a page of no site). Bindings read it: the sites' web holder is made before them (`keepViews`).
- `function openSettings(open, key)`: This page's ⚙, open at one of its settings ("calmer_colours", from a link by key: [SettingDoor.qml](#qml-settingdoor)), or closed.
- `function openPopup(request, site)`: A sign-in window, a call window: each in a window of its own, on the sites' profile, so it stays tied to the page that opened it (a sign-in answers it there). It may use what the site that opened it may, kept as it was then: not the switches of the site in front at the time.
- `function closeAll()`: Sioul quits: every site's page closed as a browser closes its tabs, before Qt WebEngine shuts down. Its beforeunload, pagehide and unload run: some sites keep their login only in the open page and write it back to their storage then (Discord takes its token out of localStorage once loaded, and puts it back as the page goes); a page destroyed without them loses it, and the site asks to log in again. The pop-ups' pages too. Returns how many are still closing; `sitesClosed` says when none is (cpp/webengine.cpp waits for it, two seconds at most).
- `function popupOpen(popup)`: A pop-up not gone yet (one gone reads as null, or as nothing).
- `function showPresets()`
- `function startAdd(tie)`: A site to pin from Add… on a card: its form, the site tied to `tie` (an address) once pinned.
- `function showFilters()`
- `function reload()`
- `function keepViews()`
- `function dropView(id)`: A site taken out of Sioul: its page closed first, as a browser closes a tab (its login stays in the profile, whole), then its view goes.
- `function keepPermissions()`: Notifications granted to every site before it asks, and kept: Sioul takes them and gathers them itself, so a site never asks again. A microphone, camera, screen or clipboard once allowed is forgotten when its switch is off: a grant kept on disk is never asked again, and the page would go on using it (decision 40, the clipboard).
- `function setCallDevice(which, name)`
- `function everyFrame(view, script)`: A script run in each frame of a view, in the page's world: a call may be in a frame of another site (an embedded room), which the view's own runJavaScript never reaches.
- `function calling(id)`
- `function heard(site, message, popup)`: What a page's console says: the calls script's lines carry this run's token; a device it could not open is said in the line above the site, with the name Sioul has, never words from the page. `popup`: the pop-up it comes from, or none.
- `function open(id)`
- `function hostOf(url)`: "https://app.element.io/#/room" → "app.element.io".
- `function siteOf(origin)`: The site a notification comes from: the same host, or the same domain.
- `function clickNotice(id, key)`: A site's notice clicked ([main.qml](#qml-main)'s `open`, after the site is open): its web notice's own click, which the site answers (a chat opens the conversation); false when it is gone (the view unloaded, withdrawn).
- `function forgetNotices(site)`: The web notices kept no longer: a site's own once it is opened (`site`), and every one older than `webNoticeKept`.
- `function alive(site)`
- `function viewOf(id)`
- `function fillLogin()`: The login Bitwarden keeps for the open site, written into its form: the only one at once, unless another was chosen there last; else chosen in the chooser, found by site and by user name.
- `function chooseLogin()`: Any login of the vault, chosen in the list.
- `function vaultOpen(then)`: Whether the vault is open; else its dialog, then `then` ("fill" or "choose").
- `function fillChosen(item)`: One login of the vault, by its id, written into the open site's form: Rust's whole call, the one a phone's site screen runs too (sites.rs, `fill_call`). It sets the password field and the name field before it as typing would, and only in a page still at the origin the login was asked for: the page's document checks its own origin first, so that a page that changed meanwhile gets nothing. Its values are quoted by Rust; the page keeps no script of its own.
- `function makeProfile()`: The profile, complete once made; no view exists before it.
- `function siteOfView(view)`: The site a page belongs to, and the pop-up when it is one: a site's own view, or a pop-up it opened; \{site: null, popup: null\} for another page.
- `function knowDevices()`
- `function shareScreen(request, site)`: Sharing a screen in a call, from a site's page or its call window: you choose which, or none; only where the site's switch allows it.
- `function shareChosen(screen, index)`: What a call shares, chosen: a screen (`screen`) or a window, by its place in the list.

### StorePage {#qml-storepage}

[`crates/sioul-app/qml/StorePage.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/StorePage.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Settings ▸ Sealing ([docs/store.md](store.md), "Its settings"; storesettings.rs): one page for what Sioul keeps on this device, sealed or in clear, on computers and phones. The calm view first: whether it is sealed, what is sealed and what stays in clear, how it opens, which ways back exist. Then each act, in a headed card of its own that says what happens: seal it or put it back in clear, the passphrase changed, added or taken out, a new recovery code, a security key as a way back, a copy in clear, the check. Every act runs away from the window, its progress on the page, one at a time; stopped half way (Sioul closed, the battery out), the next start goes on or rolls back, never leaves half of it.

"How it opens" is a list of ways it opens, each with its card: today the keyring at the start of the session (Android's keystore on a phone), or a passphrase at each start where there is no keyring. A lock opened by a security key alone joins this list later, with a card of its own.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var page: ({})`: What the page shows (`storePage`), read again while an act runs and after.
- `readonly property bool busy: …`
- `readonly property var ways: store.page.ways || []`
- `readonly property bool hasPassphrase: …`
- `readonly property bool hasCode: store.ways.some(w => w.kind === "code")`
- `readonly property var cards: …`
- `readonly property var result: store.page.result || null`: What the last act said (\{ok, said\}), shown in the card that asked it, or on the page.

**Functions**

- `function look()`
- `function wayName(kind)`: A way back's name, its words written out so that the messages' check finds each one.
- `function folderName(what)`: What stays in clear, by name.
- `function opensName(kind)`: A way it opens: its name, its line, its card's paragraphs.
- `function opensAbout(kind)`
- `function opensDetails(kind)`

**Inline components (used inside this file)**

- `component CodeShown: ColumnLayout`: A recovery code, shown once, with Copy, Save as file… and Print… (a PDF where you choose, opened in your PDF reader, to print from there).
- `component StoreCardFrame: SafeDialog`: A card's frame: headed, over the window, its sections one under the other, scrolled when long.

### SuppliesPage {#qml-suppliespage}

[`crates/sioul-app/qml/SuppliesPage.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SuppliesPage.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

Supplies ([docs/supplies.md](supplies.md)): what is used up or sold, and what is left of it. Its calm view first: the supplies of what now is for, by category, one line each (its name, what is free, "4 planned" when some is, and the quiet words "low" or "none left"); every supply one tab away, whatever the hour, with its stock, its threshold and its prices; the archived folded under them. No colour of alarm, no count of what is low. A press opens the supply's card ([SupplyCard.qml](#qml-supplycard)); ⚙ says where its tasks to resupply go.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property var shown: …`
- `property string tab: "now"`: The calm view ("now", the default) or every supply ("all").
- `property bool archivedShown: false`: The archived, unfolded under the full view.
- `readonly property bool narrow: page.width < 560`: A narrow screen (a phone): a supply's numbers under its name.
- `readonly property var groups: …`: The supplies of the tab shown, by category.
- `property alias card: supplyCard`: The supply's card, made the first time.

**Functions**

- `function reload()`
- `function startNew(fill)`: A new supply, its card empty; from Add… (`fill`), its name and its tie.
- `function open(id)`: A supply's card, by its id.
- `function readCode(camera)`: "Read a code": the camera on a phone; `camera` shows its card so anywhere (the tour's picture).
- `function fromCode(codes, lookUp)`: A code read from the page: the product with its EAN opened, its item offered; else a new product, its EAN filled (`supplies::code_read`).

### TasksPage {#qml-taskspage}

[`crates/sioul-app/qml/TasksPage.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/TasksPage.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

Tasks. "Now" first: the one next step, picked by the plan, with why, and the one after it; nothing else unless asked. The day, the list, the board and the timeline are one switch away; the day is the Agenda's Day itself ([AgendaPage.qml](#qml-agendapage), given the Day alone), in its own tab. "New task", first in the page's head, opens the full form, its domain and its list at the top, as New ▸ A task and Add ▾ ▸ A task do (a task in one typed line went on 30 November 2026: it left its list and its domain unsaid). "New task list…" beside it makes a list where you choose. Nothing is overdue: a date asked is time left; a day that passed moves the task forward instead ([docs/tasks.md](tasks.md)).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property string tasksText: ""`: Read while shown: a page out of sight keeps what it showed, and reads again when it comes back; results landing meanwhile cost nothing.
- `readonly property var shown: …`
- `readonly property var panel: …`: The task open: the window's one task card, in its card host beside the list ([CardHost.qml](#qml-cardhost), the unified agenda, part 3), as it opens from anywhere.
- `readonly property bool panelOpen: …`
- `readonly property bool making: …`: A new task's form open in the card, not made yet.
- `readonly property real cardRoom: …`: The list keeps its rows on one line beside the card ([main.qml](#qml-main)'s `cardRoom`); the day, what the Agenda's Day keeps.
- `readonly property var agendaDay: dayLoader.item`: The day's tab: the Agenda's Day, once made ([main.qml](#qml-main) reads and reloads the agenda shown).
- `property alias routines: routinesDialog`
- `property string mode: "now"`: "now", "day", "list", "board", "timeline", "search" ([ThingSearch.qml](#qml-thingsearch)).
- `readonly property bool searching: page.mode === "search"`: The Search tab: its own project, type and category, so the page's three, their fold on a phone are not shown and take no room (20 November 2026).
- `readonly property var searchItem: tasksSearchLoader.item`: The Search tab's search, once made ([main.qml](#qml-main)'s pictures).
- `property var made: ({ now: true })`: The views made so far: each the first time it is shown; "now" not while the rest cover hides it.
- `property bool nowMade: false`
- `readonly property string opened: …`: The task whose card is open: outlined in the views.
- `readonly property bool canGoBack: false`: The card host takes Back ([main.qml](#qml-main)).
- `property string twoOffered: ""`: "I dread it", "It is boring": two minutes offered for this task, until it changes.
- `property bool othersShown: false`
- `property bool startedShown: false`
- `property bool doneShown: false`
- `property bool joyShown: false`
- `property string by: "project"`
- `property bool showDone: false`
- `property string query: ""`
- `property string projectFilter: ""`
- `property var picked: ({})`: The list's selection for batch edits, by UID ([BatchBar.qml](#qml-batchbar)): its Select button, then a click or a tap on each row; Ctrl or Shift with a click, a long press on a touch screen, pick too.
- `property string pickAnchor: ""`
- `readonly property var pickedList: …`
- `property bool selecting: false`: Select is on; choosing, either that or something picked another way: each row has its box, a click picks, the bar shows.
- `readonly property bool choosing: …`
- `readonly property bool narrow: page.width < 640`: A narrow screen (a phone): the board's columns one under the other.
- `property alias filtersShown: head.filtersShown`: On a phone, the project, kind and category filters folded behind one Filters button, which says how many are set: the first task comes rows sooner. Unfolded by it.
- `readonly property bool filtersFolded: head.filtersFolded`
- `readonly property int filtersSet: …`
- `readonly property real listLeast: 480`: What the list keeps beside an open card: `listLeast` pixels, where its rows still hold on one line (the day's weather and its three choices, in French); narrower, the card covers its right part ([main.qml](#qml-main)).
- `readonly property int halfFlow: …`
- `readonly property string kindFilter: …`: One kind, one category; "" for all. Kept between sessions, as the choices above.
- `readonly property string categoryFilter: …`
- `readonly property string assigneeFilter: …`: Whom the tasks shown are assigned to, by address (a card's for someone without one); "" for anyone.
- `property bool restored: false`
- `property bool anyway: false`: Asleep: Now behind its cover, unless you ask; the next visit asks again. The other tabs show everything (a full view hides nothing).
- `readonly property bool rest: …`
- `property var dragging: null`: A card dragged on the board, and where.
- `property point dragPoint: Qt.point(0, 0)`

**Functions**

- `function takeShown()`
- `function back()`
- `function open(uid)`
- `function closePanel()`: The card closed; a new task's form with a title typed makes the task first.
- `function startNew(source)`: A new task: the panel's full form, its title first; from `source` (a card's Add ▾ ▸ A task), its title and its tie given. Asleep on Now, Now shows anyway, as its own button does.
- `function leaveForm()`: A new task's form left: a title typed makes the task, as leaving its field does.
- `function showProject(id, mode)`: One project's tasks, from its page.
- `function apply()`
- `function stopChoosing()`: The selection emptied and Select off: after an act, or asked.
- `function pick(uid, range)`: A row of the list picked or let go; with `range`, every row from the last one picked.
- `function tick(task)`
- `function focusOn(uid, minutes)`
- `function stopForToday()`: "Done for today": the end of the work day's review first ([DayReview.qml](#qml-dayreview), [docs/reviews.md](reviews.md)); its "Work done for today" closes the day as this button always did, then `showClosing` says where everything went.
- `function showClosing(closing)`: The day closed: the screen after it says where everything went.
- `function grabStop(path)`: For the window's tests.
- `function openSettings(open, key)`: The page's ⚙, open or closed, and as an image (the window's tests); open at one of its settings ("reminders.waits", from a link by key: [SettingDoor.qml](#qml-settingdoor)).
- `function grabSettings(path)`
- `function settingsPart(name)`: For the window's images: a part of the settings panel by its objectName (the task lists' block).
- `function closeStop()`: For the window's tests: the screen closed.
- `function openDetails(uid)`: A task's form with its folded fields shown (for captures): a task opens on its details.
- `function openFirst()`
- `function askStepOf()`: "Make it a step of…": the open task's form, once shown, the field to find its bigger task.
- `function showPanelDetails()`: For the window's pictures: the open task's form, its folded fields shown.
- `function newList()`: "New task list…" opened (the page's head; the window's tests and pictures).

### TextsPage {#qml-textspage}

[`crates/sioul-app/qml/TextsPage.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/TextsPage.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

Texts (« SMS »), on a computer ([docs/texts.md](texts.md)): a page of the window, laid out as Mail is. Your phone's texts, read there and carried sealed by the sharing's part "Texts", and those you write here for your phone to send. On the left, the conversations, newest first, people by your address books' names, their last words, when, and "a draft waits" where an AI agent left one; over them, the search through every text's words. On the right, the conversation chosen, as a thread: the whole history in time order, each day said once, yours on the right and theirs on the left, quietly; a multimedia message's pictures shown and its other media opened or saved (each kept sealed here; the copies opened for the page deleted when it goes out of sight); a text deleted on your phone said so; what became of each text you sent, in words, never in red: waiting for your phone, sent at, delivered at (only when your carrier says so), not sent and why, expired, may not have been sent; and "Send again", which makes a new text. Under it, an AI agent's drafts, then writing, with how many texts it takes; and what you attach (Attach, or files dropped on the page), offered once your phone has said what its carrier takes: made fit for one multimedia message off the window's thread (texts.rs `attach`), each shown as it will go, a picture as it was written again (small, with no place, camera or time in it) with its size, the others as they are when they fit, five at most; why any did not go, in words; and how much the message takes of its limit ("One multimedia message (412 kB of 600 kB)"). Never sent from here: short numbers, several people at once. In a narrow window, one at a time, as Mail: the list, then the conversation, and Back. Read again at once whenever the sharing brings texts, while the page is open: the conversation open, the draft, the row chosen and the place read back to all stay (tests/qml/tst_texts.qml). Its ⚙, at the end of the list's first row, holds the multimedia messages sent from here ([TextsSending.qml](#qml-textssending)). A phone has its own SMS app: no page there ([main.qml](#qml-main)).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property string listedText: ""`: texts.rs's `view`, as its text: compared before it is taken, so a list that did not change keeps its place. \{can, phone: \{id, name, shared, said\}, conversations, said, never, empty\}.
- `readonly property var listed: …`
- `readonly property var rows: page.listed.conversations || []`
- `property string copying: ""`: What the menu of a text copies: its selection, else its words.
- `property bool archivedView: false`: The archived conversations listed instead of the others (25 October 2026).
- `property var opener: url => Qt.openUrlExternally(url)`: How a link of a text opens: in the browser, never fetched by Sioul (a test puts its own).
- `readonly property alias deleteAsk: deleteChoice`: The question before a conversation is deleted, for the window's tests.
- `property string openId: ""`: The conversation open, by its id ("+33199001234"), and texts.rs's `conversation` for it: \{id, title, messages, drafts, can_write, group\}.
- `property string talkText: ""`
- `readonly property var talk: …`
- `readonly property var messages: …`
- `property string query: ""`: The search through the texts' words, and what was said of the last action.
- `property string chosenId: ""`: The conversation chosen in the list when it was read again, by its id.
- `property string said: ""`
- `property var counted: ({ parts: 0, said: "" })`
- `property var attachSources: []`: What you attach (texts.rs `attach`, off the window's thread): the files chosen, the round last asked (an older one's answer is let go), what came of it: each medium made fit \{source, kind, ct, path, url, size, said\}, why the others did not go, and the limit they were made for.
- `property int attachRound: 0`
- `property bool attaching: false`
- `property var attached: []`
- `property var attachSaid: []`
- `property real attachMax: 0`
- `property bool atEnd: true`: The thread held at its end while its rows take their heights, until you scroll back.
- `property bool keyed: false`: The list moved through with the keyboard: its ring shows; a click hides it.
- `readonly property bool canGoBack: page.openId !== ""`: In a narrow window, one at a time: the list, the conversation; Back goes the other way ([main.qml](#qml-main)).

**Functions**

- `function openLink(url)`: A text's link: http and https alone, handed to the browser.
- `function openSettings(open, key)`: The page's ⚙, open at one of its settings (from a link by key: [SettingDoor.qml](#qml-settingdoor)), or closed.
- `function back()`
- `function act(verb, args)`
- `function reload()`: Read while shown, as Mail, and again whenever the sharing brings texts (`onSharedIn`). What did not change keeps its place: the list keeps the row chosen, and the row at its top (`listPlace`); a thread read to its end stays at its end as a new text comes, one read back keeps the message at its top.
- `function select(id)`: A conversation opened: from the list, the Porch's Text back, a person's sheet (window.openTexts). Its newest text in view.
- `function close()`: Back to the list alone.
- `function attachFiles(urls)`: Files chosen (Attach, or dropped on the page): made fit again with those attached already, as they share one message. Before your phone said what its carrier takes, why not, in words.
- `function makeAttached(sources)`: The files chosen made fit for one message (their answer: onTextsAttached); none, let go.
- `function unattach(index)`: One let go: the others made again, sharing the message anew.
- `function clearAttached(remove)`: Every file attached let go (another conversation, the list, sent, the page out of sight); `remove`: their files deleted too.
- `function count()`: How many texts the words take; with media attached, how much the multimedia message takes of its limit. A limit changed since they were made (the Texts page's ⚙): made again for it, once.
- `function send()`: The words, and what is attached, to your phone: a text, or one multimedia message.
- `function search(words)`: The search through the texts' words (also the window's pictures).
- `function useDraft(index)`: An AI agent's draft (the conversation's `drafts`, by its place): its words in the box, the draft taken away; sending stays the Send button's.
- `function save(part)`: A media file opened for the page, saved where you choose.
- `function showNotSetUp()`: For the window's pictures: the page as it is before texts are read on this computer.
- `function scrollBack()`: The thread a screen further back (the window's pictures, PageUp).

**Inline components (used inside this file)**

- `component SearchField: TextField`: The search through the texts' words: in the title's row, or under it in a narrow window.

### TimePage {#qml-timepage}

[`crates/sioul-app/qml/TimePage.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/TimePage.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

Time spent: a week, a month or a year, as bars stacked by project, the hours of each project and what is left to bill, then each stretch of time, newest first. Time is noted by hand here too; a click changes any stretch not billed (its start, its end, what, its task), its menu takes it out. The Projects page's filter by area ([AreaFilter.qml](#qml-areafilter), its ticks shared): time on a project not ticked folds; one project chosen shows whatever the ticks ([docs/areas.md](areas.md), "A page's filter by area").

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property string period: "week"`: "week", "month", "year".
- `property date anchor: page.wall(Date.now())`
- `property string project: ""`
- `property var shown: null`
- `property var projects: []`
- `property string problem: ""`
- `readonly property var periods: ["week", "month", "year"]`
- `readonly property bool narrow: page.width < 600`: A narrow screen (a phone): the title and the choices under the arrows, each stretch of time on two lines.
- `property alias changing: timeDialog`: For the window's tests: the first stretch, being changed.

**Functions**

- `function changeFirst()`
- `function wall(ms)`: An instant (ms) as a date whose own clock reads the time zone Sioul shows (`zone::current`, Settings ▸ Hours ▸ Time zone; `zoneOffset`, JavaScript's own offset back).
- `function iso(d)`
- `function showAll()`: Every area ticked, whatever the hour (the window's pictures): what the projects' filter keeps until the hours change, as a tick of yours.
- `function startNew(fill)`: Time spent, noted by hand; from Add… (`fill`, `work::add_fill`), on its task, in its project.
- `function reload()`: The period asked: made off the window's thread, shown when it comes (`timeView`).
- `function move(steps)`
- `function colour(index)`
- `function barTip(bar)`: A bar's day (or month, over a year) in your language, and its length as the core writes lengths: "45 min", "2 h", "2 h 05" (timereport::duration).

**Inline components (used inside this file)**

- `component ProjectChoice: PlainComboBox`: The project shown: beside the title, or under it on a phone.

## Parts of pages

The sections, rows, cards, timelines and forms that pages are made of.

### AccessCard {#qml-accesscard}

[`crates/sioul-app/qml/AccessCard.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/AccessCard.qml) · based on [`Panel`](#qml-panel)

On a phone's Porch: what Android has not allowed Sioul yet that it needs here (access.rs; [docs/android.md](android.md), "What Android withholds"): the texts' permissions while the part Texts is on, notification access while other apps' notifications are held or the phone's messages go to your computers, the contacts where calls are screened or the phone's messages go to your computers. Each thing in a line with what Android wants, in its steps' order: Allow in Android…, and, where Android may keep restricted settings from Sioul installed from a file (Android 13 and later, once asked), Sioul's app info beside. Said once: Not now puts the card away for those things for good (a view flag each), and a thing Android allows leaves it. Read only while the Porch is in view (`active`). Never counted, never red. Nothing on a computer.

**Required properties (whoever makes it must give them)**

- `required property var sioul`

**Properties**

- `property bool active: true`: The Porch in view: Android's state is read only then (and when it comes into view).
- `property var lines: []`: access.rs's lines: \{what, said, info (Sioul's app info beside), switch\}.
- `property var shown: []`: Those not put away: read again with the lines (a view flag is no binding).

**Functions**

- `function reload()`
- `function ask(what)`
- `function info()`
- `function notNow()`

### AccountPassword {#qml-accountpassword}

[`crates/sioul-app/qml/AccountPassword.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/AccountPassword.qml) · based on [`SafeDialog`](#qml-safedialog)

An account's password, given on this device: an account come from another device arrives without one, since passwords never travel. Typed, or taken from your Bitwarden vault ([VaultFill.qml](#qml-vaultfill)), found by the name the account logs in with (its address, unless it names another) as the user name; tested with the account's server before this device's keyring keeps it.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var account: null`: The account, as the Accounts page has it: id, address, host, login.
- `property string problem: ""`
- `property string note: ""`
- `property string vault: "missing"`: Bitwarden: "missing" (no account set), "locked" or "unlocked".
- `property var keys: null`: What asks a security key ([VaultUnlock.qml](#qml-vaultunlock)'s `keys`): the window's, none on a phone.
- `property var held: null`: The page's keeper of fields holding a vault's password ([VaultHeld.qml](#qml-vaultheld)): the field emptied if the vault locks while the dialog is open.
- `readonly property var appWords: …`: A server that takes app passwords only (Google's, Yahoo's): its guide, its field's name and the page where one is made, as Sioul knows them (backend's app_password_for); empty for any other server.
- `readonly property bool appPassword: !!dialog.appWords.url`

**Functions**

- `function ask(account)`
- `function site()`: The account's server, as a site: the vault's logins for it come first.
- `function login()`: The name the account logs in with: its own, else its address.
- `function take()`: A login chosen in the vault, its password in the field: tested and kept at once.
- `function keep()`

### ActionFolds {#qml-actionfolds}

[`crates/sioul-app/qml/ActionFolds.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ActionFolds.qml) · based on [`QtObject`](https://doc.qt.io/qt-6/qml-qtqml-qtobject.html)

A row of actions with their words (rule 10 of the interface: an icon alone only for ⚙, ✕, ⋮, +, ◂ ▸; nothing named only on hover). On a phone (`folding`), the actions show in the row while their words fit, in their rank, and the others wait in the row's ⋮ menu, which lists `folded` first (an Instantiator of MenuItems, each pressing its action). On a computer nothing folds: what took one press still takes one, and a row too narrow for its actions wraps them onto a second line with their words (the page lays that out: `wraps`). Each action is an ActionButton whose `folds` is this. The row's ⋮ itself is the page's: its width is left out of `room`.

**Properties**

- `property var actions: []`: The row's actions, in the order they stand in it ([ActionButton.qml](#qml-actionbutton)).
- `property real room: 0`: The width the row gives its actions, its ⋮ and the rest of it left out.
- `property real spacing: 4`: The row's spacing, between two actions.
- `property bool folding: true`: Actions without room go into ⋮ (a phone); else none folds and the row wraps.
- `readonly property real wanted: …`: The width of the actions offered, side by side with their words.
- `readonly property bool wraps: …`: On a computer, the actions do not fit the room on one line: the page wraps them.
- `readonly property var folded: …`: The actions offered that have no room, in the order they stand in the row. The ranks fill the row from the lowest; once one does not fit, every one after it in rank waits in ⋮ too, so that a smaller one never jumps ahead.

### AddressLine {#qml-addressline}

[`crates/sioul-app/qml/AddressLine.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/AddressLine.qml) · based on `GridLayout`

One cell of a contact's postal addresses, in its card's details ([ContactsPage.qml](#qml-contactspage)): the address's label, or the address itself with Directions beside it (the owner's word, 6 November 2026: "geo: links should also be implemented for contact's address"), the way there opened as an event's place opens it ([Directions.qml](#qml-directions)): the point the contacts' map placed it at when it has (`placeOf`), else its words. On a phone (`theme.compact`) Directions goes under the address, so that the row stays within the screen. The address can be selected, and copied on one line or as a block.

**Required properties (whoever makes it must give them)**

- `required property var theme`
- `required property var sioul`: Sioul's backend: `text`, `placeOf`, `geoHandler`.

**Properties**

- `property string text: ""`: What the cell says: the label, or the address.
- `property string address: ""`: The address, when this cell holds one; "" for its label's cell.
- `property Directions way: …`: The way there ([Directions.qml](#qml-directions), shared with the event card).

**Functions**

- `function directions()`: Directions pressed: what was opened (`Directions.open`).

### AgendaCard {#qml-agendacard}

[`crates/sioul-app/qml/AgendaCard.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/AgendaCard.qml) · based on [`SafeDialog`](#qml-safedialog)

One agenda's card (Agenda ⚙ ▸ Your agendas, its row's Details…; 26 November 2026): what needs more room than its row, in headed sections (the owner's rule 3), each setting in this one place, never one its row changes (its colour, whose it is, what for, when it reaches you, what you may do, its busy time). Its name (yours, on its server; a calendar read by its address keeps its name in its settings); whose name, for a role that names a person; for its availability only, whether its events' titles show; a child's other parent and who usually takes each kind; where it comes from (its account and server, Sioul's own, an account no longer set up, the extensions that fill it); who sees it, as its server says, shared with a person, a group or by a link; a calendar read by its address: its line, Refresh now, its address, its name, whether it holds holidays; kept hidden on this device; Remove… (or Stop showing…), asked in one sentence first. A calendar of busy blocks Sioul keeps says for which availability, opens it, and is removed after its question. Every change is saved at once through the page ([AgendasSetup.qml](#qml-agendassetup)), which reads itself again: the card shows the agenda as the page has it now.

**Required properties (whoever makes it must give them)**

- `required property var setup`: The page that opened it ([AgendasSetup.qml](#qml-agendassetup)): its words, its saves, its view.

**Properties**

- `property string agendaId: ""`: The agenda shown, by its place.
- `readonly property var agenda: …`: The agenda as the page reads it now; \{\} when it is gone.
- `readonly property var on: …`
- `readonly property var sub: card.agenda.subscription || null`
- `readonly property bool mirror: card.agenda.mirror === true`
- `readonly property var share: …`: Its server answered who sees it (`agendaShared`); null while asked.
- `readonly property bool canShare: …`
- `readonly property bool onServer: …`
- `readonly property bool own: …`
- `readonly property bool orphan: …`: Of an account no longer set up: removed from this device alone.
- `property bool changing: false`: A subscription's address being changed, or its stop asked.
- `property bool stopping: false`

**Functions**

- `function show(id)`

### AgendaFilter {#qml-agendafilter}

[`crates/sioul-app/qml/AgendaFilter.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/AgendaFilter.qml) · based on [`Button`](https://doc.qt.io/qt-6/qml-qtquick-controls-button.html)

The agenda filter (several agendas): one button that opens the list of the agendas, grouped by whose they are (yours, each child, another parent, partners, shared), each group foldable, with a box for the group and one for each agenda. In the calm views (the Agenda's What comes, Tasks ▸ Now), unless you say, it shows what the hours admit (a work agenda in work hours only); your word holds until work's hours change, and "As the hours say" gives them back. In the full views (the Agenda's Day, Week and Month, the Tasks page's other tabs) it is by hand alone (`byHand`). One filter for every view: the Tasks page's lists show the same list of their own agendas. On a computer under its button; on a phone a sheet from the bottom, as wide as the screen. Named sets of agendas come first (part 4): chosen by hand, or brought by Sioul's own times, never by a place; "Keep these as a set" names what shows. Beside each child's agenda, "Who does what" opens its week (`WhoDoesWhat`).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var shown: ({ chosen: false, groups: [] })`: The filter as its list shows it (`agenda::FilterShown`): \{chosen, until, groups: \[\{key, title, agendas: \[\{id, name, colour, on, usual, place\}]\}]\}; `place`: where it is kept (\{here, words\}, its icon: [PlaceMark.qml](#qml-placemark)). The Agenda's Day, Week and What comes list the lists of tasks too, whose steps an untick takes off (agenda.rs, `shown_with_lists`).
- `property bool narrow: false`: A phone: the list a sheet from the bottom, the button its icon alone.
- `property bool byHand: false`: A full view's filter (the Agenda's Day, Week and Month; the Tasks page's day, list, board and timeline): the hours shape nothing there, so a tick is your word against "shown unless kept hidden".
- `property bool iconOnly: filter.narrow`: The button its icon alone, its name in a tip (a narrow window, a crowded line).
- `property var folded: ({})`: The groups folded on this page, by key, while it lives.
- `property var window: null`: The window, for the who-does-what rows' cards; none on the Tasks page.
- `property bool naming: false`: "Keep these as a set" opened.
- `readonly property var groups: …`
- `readonly property bool narrowed: …`: Some agenda the hours, or your word, leave out now: the button says so by its look alone.

**Functions**

- `function open()`: The list, made the first time it opens; given back (for the window's pictures).
- `function close()`
- `function turn(ids, on)`: Agendas turned on or off by hand: your word, kept until work's hours change.
- `function useSet(name)`: A set chosen, kept or forgotten (part 4).
- `function keepSet(name, times)`
- `function forgetSet(name)`
- `function whoDoesWhat(child)`: A child's week, who does what.
- `function asTheHoursSay()`
- `function groupState(group)`: A group's box: all its agendas shown, none, or some.
- `function fold(key)`

### AheadChart {#qml-aheadchart}

[`crates/sioul-app/qml/AheadChart.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/AheadChart.qml) · based on [`Canvas`](https://doc.qt.io/qt-6/qml-qtquick-canvas.html)

The budgets page's one chart (research/budgets.md §4.1): an account's balance ahead as a step line, from today to a few days past its next income. Zero dashed, what the account keeps (its floor) plain, the incomes and the large payments marked with their names, a doubtful income's absence as a lighter second line; never red. The sentences above it say everything it shows: it is never needed to understand them.

**Required properties (whoever makes it must give them)**

- `required property var theme`

**Properties**

- `property var shown: null`: `moneyview::ChartView`: \{name, floor_label, chart: \{points, without, floor_cents, marks, low_cents, high_cents, from, to\}\}.

**Functions**

- `function dayOf(text)`: A day as the chart's points write it ("2026-11-28"), in days.

### AreaFilter {#qml-areafilter}

[`crates/sioul-app/qml/AreaFilter.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/AreaFilter.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

A page's filter by area ([docs/areas.md](areas.md), "A page's filter by area"): a drop-down saying what shows ("Admin · Leisure", "All areas") that unfolds three boxes, Work, Admin and Leisure, ticked as the hours say until you tick others; "As the hours say" sets them back, while your ticks hold; one "?" says how it works. Rust keeps the ticks and decides when they end (`areafilter`); this lays them out. Mail's All addresses, the Budgets, Projects and Time pages use it, and each cell of Settings ▸ Devices ([DeviceGrid.qml](#qml-devicegrid)), where the boxes are what comes forward on a device at a time and the way back is "As its areas say" (`asHoursText`, `name`). The Agenda's Day and Week use it for the steps they draw, every area ticked unless you say: there "All areas" (`offersEverything`) ticks the three in one tap. The button is the window's drop-down ([DropDown.qml](#qml-dropdown)): it shows a value chosen in a list.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var shown: null`: What Rust says of it (`areafilter::Shown`): \{work, admin, leisure, label, own\}, and `device`, the sentence that says this device keeps areas back now, when it does.
- `property string help: ""`: The "?"'s words: what this page's filter does, once.
- `readonly property string helpText: …`: What the "?" says: how the filter works, then, where this device and not the hour is the reason some area is not ticked, the sentence that says so.
- `property string asHoursText: …`: What the way back says: "As the hours say", or a page's own words.
- `property string name: ""`: What a screen reader says of the button, when the page has better words than "What shows: …" (a cell: its device, its time, its areas).
- `readonly property alias unfolded: list.opened`
- `property bool offersEverything: false`: "Everything" offered while some area is not ticked.

**Signals**

- `signal ticked(string areas)`: The three areas as they are now ticked, as written ("work+leisure", "" for none).
- `signal asHours`: "As the hours say".
- `signal everything`: "Everything": the three ticked (`offersEverything`).

**Functions**

- `function tick(which, on)`: One box changed: the three as they now stand, said at once.
- `function fold()`: Folded again (the window's pictures).
- `function unfold()`: Unfolded under its button (the window's pictures and tests too); the list, for a picture of it.

### AreaSwitches {#qml-areaswitches}

[`crates/sioul-app/qml/AreaSwitches.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/AreaSwitches.qml) · based on `Flow`

What a thing is for: work, your admin, leisure; any of them together, as three switches, on more lines when there is little room ([docs/areas.md](areas.md)). An address's card and a device's ([SettingRow.qml](#qml-settingrow), [DevicesTab.qml](#qml-devicestab)) show the same three: what was ticked is given back as it is written in files ("work+admin"; "" for none), and the switches follow `value` again. In a narrow column (`stacked`), one under the other, each as wide as the column, its word wrapping.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language.

**Properties**

- `property string value: ""`: The areas ticked, as written in files: "work+admin"; "" for none.
- `readonly property var on: …`
- `property bool stacked: false`: One switch a line, each as wide as this: for a table's column.
- `property var kinds: ["work", "admin", "leisure"]`: The kinds offered, in their order: the three areas everywhere; a project's form offers work, admin and personal (`projects::KINDS`, 12 December 2026).

**Signals**

- `signal picked(string value)`: A switch turned: every area ticked now, as written in files.

### Asked {#qml-asked}

[`crates/sioul-app/qml/Asked.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/Asked.qml) · based on [`QtObject`](https://doc.qt.io/qt-6/qml-qtqml-qtobject.html)

What a part of a page reads, made off the window's thread (`sioul.ask`, asked.rs; [docs/store.md](store.md), "Threads"): a setting's rows, the devices, the sharing's state. On Windows the reads behind Settings (every task list, the keyring, the sealed files, another Sioul holding their locks) held the whole window grey for a minute (issue #4): the page shows at once, and each part fills in when its answer comes.

`again()` asks; `arrived(text)` says the answer. The answer last made for the same question is given at once the first time, while nothing is shown yet; later, what is shown stays until the new answer comes, so that a switch you just turned never turns back for a moment. Asked another question (another folder), its own answer last made shows at once, or nothing: never the previous question's. `known`: an answer came.

**Required properties (whoever makes it must give them)**

- `required property var sioul`

**Properties**

- `property string kind: ""`: What is asked ("settings-parameters", "devices"…; `ask` in backend.rs).
- `property string args: ""`: What is asked of it, as text ("" most often).
- `property string text: ""`: The last answer, "" until one came.
- `property var direct: null`: What reads the same on the window's thread, for a stand-in of the backend without `ask` (the window's tests): its answer taken at each ask.
- `readonly property bool known: asked.text !== ""`
- `property string textKey: ""`: The question `text` answers ("" none): another question's answer is never kept as this one's.
- `readonly property Connections heard: …`

**Signals**

- `signal arrived(string text)`

**Functions**

- `function take(answer, key)`
- `function again()`

### AssigneesRow {#qml-assigneesrow}

[`crates/sioul-app/qml/AssigneesRow.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/AssigneesRow.qml) · based on `Flow`

Whom a task is assigned to ([TaskPanel.qml](#qml-taskpanel), [docs/tasks.md](tasks.md) "Assigned to"): each person's name, selected and copied as a message's people are ([PersonText.qml](#qml-persontext): a right click or a long press gives the name, the address, or both), taken off with ×; one more typed in a field that completes from the contacts ([AddressField.qml](#qml-addressfield)). The people go back as \[\{name, address, contact\}]; the card of an address is found when saved.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var people: []`: \[\{name, address, contact\}], as the task has them.
- `property bool editable: false`: Whether they may be changed here.

**Signals**

- `signal changed(var people)`: The whole list after a change.

**Functions**

- `function parse(words)`: "Name &lt;address>, other@example.org" as people, each address once, none already in `people`; words with no address are left out.
- `function add()`: What the field holds, added; the field emptied.
- `function remove(index)`

### AttentionGrid {#qml-attentiongrid}

[`crates/sioul-app/qml/AttentionGrid.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/AttentionGrid.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

The matrix of what reaches you, or a part of it (Settings ▸ What reaches you, [ReachesTab.qml](#qml-reachestab); the matrix is sioul_core::attention): the rows down, in their groups (a channel's people, or Sioul's own kinds), the seven times and the two layers across, a mark in each cell ([LevelMark.qml](#qml-levelmark)). A press on a mark opens its choices in words; a fixed mark, greyed, says why; a cell changed from As Sioul does now carries a dot. On a screen too narrow for a row, its name stands above its marks, and the times' names stand upright when even they are too wide (a phone shows lists instead: [ReachesTab.qml](#qml-reachestab)). Each choice is saved at once, the row whole ("attention.&lt;row>"). With `words` (What reaches you ▸ What comes when), each cell says its value in one or two words in place of a mark, and the columns read now (`now`) are marked. With `explains` (What comes when, worked out: read-only), a press says which line decides the cell (its `by`) and offers "Add an exception for this…" (`except`, with the exception the cell starts from).

**Required properties (whoever makes it must give them)**

- `required property var setting`: The setting it shows, as the core gives it, its matrix in `grid`: \{columns, marks, rows\}.
- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property bool explains: false`: Read-only: a press says which line decides the cell, and offers an exception for it.
- `property string prefix: "attention."`: Where a row is saved: "attention." and its id ("attention.mail.safe").
- `property bool words: false`: Each cell in a word (its `word`) rather than a mark.
- `property var now: []`: The columns read now, by id: their names marked.
- `readonly property bool anyFixed: …`: The legend's "fixed" mark: shown only where a row has a fixed cell.
- `readonly property var matrix: …`: The matrix shown: its times and layers across (`columns`), its marks, its rows.
- `readonly property var columns: grid.matrix.columns`: The seven times and the two layers, across: each its id and its name.
- `readonly property var rows: grid.matrix.rows`: The rows down, in their groups: each its name, its help, its cells and the choices they offer.
- `readonly property real cell: 36`: A mark's cell, as narrow as a finger allows.
- `readonly property var flatWidths: …`: Each time's name across, as wide as it is; the kinds' names as wide as the widest.
- `readonly property real flatWidth: …`: The width of every column with its time's name lying across.
- `readonly property real nameWidth: …`: The width of the widest row's name, 60 pixels at least.
- `readonly property bool beside: …`: The kinds' names beside their marks when both fit; else above them.
- `readonly property bool upright: …`: The times' names upright when even they do not fit across.
- `readonly property var widths: …`: Each column's width: a mark's cell when the names stand upright, else its name's.
- `readonly property real tallest: …`: The height the times' names need standing upright: the longest of them.
- `readonly property var scroller: …`: The page's own scrolling (Settings' ScrollView): the times' names are kept in sight while the rows scroll under them (`kept`).
- `readonly property real scrolled: …`: How far the page has scrolled past the grid's top, in the grid's own terms; 0 while its first line shows. Read again as the page scrolls.
- `property var openRow: null`: The cell whose choices are open.
- `property var openCell: null`: The cell whose choices are open, in `openRow`; null when none is.
- `readonly property var lines: …`: What the open cell's choices say: its row and time, the row's help, then each choice it offers, or why it is fixed.
- `property var groupNotes: ({})`: A line under a group's last row, by the group's id: \{text, door_label, door\} (ReachesTab).
- `readonly property var legendMarks: …`: What each mark shown in these rows says, and no other: at once on the Always through row is ★, said apart.

**Signals**

- `signal save(string key, var value, var shown)`: A row's words, nine of them, the one chosen changed. `shown`: the row's words as it showed them, so that only the cell changed is set.
- `signal except(var start)`: Read-only (`explains`): "Add an exception for this…" pressed on a cell, `start` its exception.

**Functions**

- `function open(row, cell, item)`: A cell's choices opened under `item`, its mark.
- `function choose(value)`: The open cell's row, with this value in that cell: saved whole.
- `function openAt(rowId, columnId)`: A cell's choices opened by its row's and column's ids, and closed: for the documentation's pictures ([main.qml](#qml-main)'s steps "attention").
- `function closeChoices()`: The cell's choices closed.

**Inline components (used inside this file)**

- `component Heads: RowLayout`: The times across, turned upright on a narrow screen: once above the rows, and again over them while the page scrolls past it.

### AvailabilityChooser {#qml-availabilitychooser}

[`crates/sioul-app/qml/AvailabilityChooser.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/AvailabilityChooser.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

"Share with…" on an availability's card ([AvailabilitySetup.qml](#qml-availabilitysetup)): only who is asked (a person, a group, anyone with a link, a booking tool, and for a person or a group their name); Sioul then names the way it will use and why, in one sentence, its server's own first (`availability_ways`), the others one press away; a way set up on your server's own page (a booking page, Fastmail's link) opens that page and takes the link you paste back. Share makes it (`share_availability`).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string availability: ""`: The availability's id.
- `property var pageOf: null`: Its server's own page for a way you set up there (AvailabilitySetup's `pageOf`).
- `property string audience: "person"`
- `property var choices: []`
- `property int chosen: 0`
- `property string problem: ""`
- `readonly property var choice: …`
- `readonly property bool pasted: …`: A way whose link you paste from your server's page.
- `readonly property bool named: …`
- `readonly property bool needsCalendar: …`: A way that writes busy times into a calendar of their own, where the availability has none: an empty calendar of that server chosen, or a new one under the name typed; Sioul never makes one by itself (the hard rule of 3 December 2026).
- `readonly property var calendars: …`
- `readonly property bool newCalendar: …`
- `readonly property bool calendarSaid: …`

**Signals**

- `signal done(bool shared)`

**Functions**

- `function askWho(name)`: A name given as if typed, and the ways asked for it (the window's pictures).
- `function ask()`: The ways asked again: the audience, or the name, changed.

### BackFrame {#qml-backframe}

[`crates/sioul-app/qml/BackFrame.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/BackFrame.qml) · based on [`Rectangle`](https://doc.qt.io/qt-6/qml-qtquick-rectangle.html)

The window's frame, the keys' last stop: the keyboard's focus rests here when nothing else holds it, and every page's key that nothing took comes up to it. A Back that reaches it found no popup to close it (one open beside a field that keeps the focus holds the window's Back shortcut back): it goes back as the shortcut would (`host.backTaken()`, [main.qml](#qml-main)), never leaving Sioul while something is open; with nothing open, it is left to Android, which puts Sioul in the background. tst_backkey.qml checks it.

**Required properties (whoever makes it must give them)**

- `required property var host`: The window: its `backTaken()`, true when it went back from something.

### BalanceChart {#qml-balancechart}

[`crates/sioul-app/qml/BalanceChart.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/BalanceChart.qml) · based on [`Canvas`](https://doc.qt.io/qt-6/qml-qtquick-canvas.html)

A budget's balance over time: what happened as a line, what is planned as the same line, dotted; the target as a quiet dashed line, zero as a thin one.

**Required properties (whoever makes it must give them)**

- `required property var theme`

**Properties**

- `property var points: []`
- `property real low: 0`
- `property real high: 0`
- `property real target: 0`

### BankSection {#qml-banksection}

[`crates/sioul-app/qml/BankSection.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/BankSection.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Where the money is, on the Budgets page ([docs/accounting.md](accounting.md), "Bank accounts"): each bank account (a current account, PayPal, Stripe) with its exports taken in, its balance, the budgets it fills, what tops it up before its next income, and its movements, each saying where it went and why, with what else tells of it (the mail's invoice, the letter, the contract); moved, split or said not the same from its row. Then, in words, what the movements found: a payment not seen, an amount that changed. What is coming and the balance ahead are the page's own, above.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var shown: …`
- `property string said: ""`
- `property bool saidWell: true`
- `property var asking: null`: Asked once, after a movement was moved: \{payee, budget, title, way\}; null for nothing to ask.
- `property string importing: ""`: The account an export is being taken in for; "" for one named by the export.
- `property var unfolded: ({})`: The accounts whose movements are unfolded.
- `readonly property var kindIcons: …`
- `readonly property bool narrow: section.width < 560`: A narrow screen (a phone): an account's buttons under its name, a movement's budget under it.
- `property alias accountDialog: accountDialog`
- `property alias rulesDialog: rulesDialog`
- `property alias reserveDialog: reserveDialog`

**Functions**

- `function reload()`
- `function say(problem)`
- `function placed(answer)`: A movement placed from its row (`placeMovement`): its effect said ("Home holds €12 more for October."), and whether its payee's next ones go there too asked once.
- `function answer(next)`: Your answer: a yes is a rule of the budget file, which the rules list shows.
- `function toggle(id)`
- `function unfold(id)`: The account's movements open: for the window's images.

### BatchBar {#qml-batchbar}

[`crates/sioul-app/qml/BatchBar.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/BatchBar.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Batch edits in the full lists (8 November 2026): above the task list and the Search tab while their Select button is on (10 November 2026: nothing showed that a selection existed) or tasks or events are selected (Ctrl or Shift with a click, a long press on a touch screen). How many, then what changes for all of them in one act, with Undo on the status line: project, type, category, day, status, list, Done, Delete; each waits for a first row ticked. What a batch leaves out, a meeting with others above all, is said under it, each with why (`batch.rs`).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var things: []`: What is selected: \[\{thing, key, uid, title\}].
- `property var projects: []`: The choices: \[\{id, label\}] for projects and kinds, names for categories, \[\{id, label, tasks, events\}] for lists and calendars.
- `property var kinds: []`
- `property var categories: []`
- `property var lists: []`
- `property var leftOut: []`: What the last act left out: \[\{title, why\}].
- `property bool selecting: false`: Its list's Select is on: the bar shows, nothing ticked yet.
- `property string offers: "both"`: What its list holds, for the acts offered before a first row is ticked: "tasks", "events" or "both".
- `readonly property bool any: bar.things.length > 0`
- `readonly property bool hasTasks: …`
- `readonly property bool hasEvents: …`

**Signals**

- `signal cleared`: The selection is to be emptied: after an act, or asked.

**Functions**

- `function change(asked)`: One act on everything selected; what it left out kept to be said.
- `function counted(id, n)`

### BookmarkCard {#qml-bookmarkcard}

[`crates/sioul-app/qml/BookmarkCard.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/BookmarkCard.qml) · based on [`SafeDialog`](#qml-safedialog)

A bookmark's card ([docs/bookmarks.md](bookmarks.md), "A bookmark's card"), modal, its sections headed, the most useful first: The page (its address, Open in Sioul's view) or The file (its name, its text); Captures (newest first, each with Read and its menu: Keep this one, Remove, and for a capture made in a site's sign-in the agents' switch); Folder and categories, changed in place; Note; Ties (a flat list). The bookmark's words are the person's or a site's, drawn plain.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var folders: []`: The folders in use, to choose one.
- `property string bookmarkId: ""`
- `property var shown: null`: Its card as Rust gives it (`bookmarks::card`).
- `property string problem: ""`
- `property var reading: null`: A capture's text, read in the card: \{id, text\}; null when none is read.
- `property var waiting: ({})`: The calls to Rust waiting for their answers, by ticket: each made on the bookmarks' own thread, never the window's (review of the bookmarks, B1).
- `readonly property var mark: …`

**Signals**

- `signal saved`: Something changed: the page reads the bookmarks again.
- `signal openAsked(string id)`: Open the bookmark's page in Sioul's view.

**Functions**

- `function call(action, args, then)`: A call to Rust (`bookmarksCall`); `then(answer)` once answered.
- `function show(id)`
- `function reload()`
- `function change(field, value)`
- `function read(capture)`: A capture's text, shown in the card ("Read").
- `function captureSet(capture, what)`

### BookmarkView {#qml-bookmarkview}

[`crates/sioul-app/qml/BookmarkView.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/BookmarkView.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

A web bookmark's page in Sioul's own view, on a computer ([docs/bookmarks.md](bookmarks.md), "Where it happens"): the sites' one web profile ([SitesWeb.qml](#qml-sitesweb)), so that a page signed in in a site is signed in here and a check passed there counts here; the capture bar under its own bar ([CaptureBar.qml](#qml-capturebar)). The bar asks the view to save a page as an archive; the save comes through the profile's `downloadRequested` already accepted (Qt: a page save starts by itself), told apart by `isSavePageDownload`: the one the bar asked goes on and is handed back once written; any other page save is cancelled (nothing else in Sioul asks one). Computers only (build.rs lists it with the sites' files).

A whole website is captured here too, signed in where a pinned site is (the person's decision of 8 December 2026: an accessibility layer, the person at the browser, a challenge solved by hand, not a robot); Rust follows only plain page links, never a log-out, delete or unsubscribe one (`capture::site_link`). While it runs, any download of the profile but the bar's page save is cancelled (review of 8 December 2026, S6).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property var bookmark: null`: The bookmark shown: \{id, title, address\}.
- `property bool captureAtLoad: false`: Capture one page as soon as it has loaded (the add form's "Capture it now").
- `readonly property alias bar: captureBar`
- `readonly property alias view: view`

**Signals**

- `signal closeAsked`: Back to the list.
- `signal captured(var end)`: A capture ended: the page reads the bookmarks again.
- `signal readAsked(string capture)`

**Functions**

- `function show(mark, captureNow)`
- `function leave()`

### BudgetDetail {#qml-budgetdetail}

[`crates/sioul-app/qml/BudgetDetail.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/BudgetDetail.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

A budget opened: its period in words, its balance as a line (days, weeks, months or years; what is planned dotted), and its ledger: every movement of the period, newest first. Movements are added by hand here, once or recurring. Folded under them, the mail that counts here ([ProjectMail.qml](#qml-projectmail) for a budget): the rules that propose its lines.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property string budget: ""`
- `property string step: "day"`
- `property date anchor: detail.wall(Date.now())`
- `property var shown: null`
- `readonly property var steps: ["day", "week", "month", "year"]`
- `readonly property bool narrow: detail.width < 560`: A narrow screen (a phone): the title under the arrows, each date under its line.
- `readonly property string inOut: …`

**Signals**

- `signal back`

**Functions**

- `function wall(ms)`: An instant (ms) as a date whose own clock reads the time zone Sioul shows (`zone::current`, Settings ▸ Hours ▸ Time zone; `zoneOffset`, JavaScript's own offset back).
- `function iso(d)`
- `function reload()`
- `function move(steps)`: A month or a year away, on the same day or on that month's last: from 31 October, back is 30 September, never 1 October again.

### CallCard {#qml-callcard}

[`crates/sioul-app/qml/CallCard.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/CallCard.qml) · based on [`CardFrame`](#qml-cardframe)

A call's card ([docs/porch.md](porch.md), "A call's card"): a call of one of your phones as an object of its own, read by its address (`callCard(address)`, calls.rs `card`). Its head says what it was ("Missed call from Noa Linden") and when; its first section the call itself, the most useful first: who, their number, when, how long, which way, answered or not, on which phone, and what the screening did when it screened it; its second what it is tied to, as every card lists its ties ([RelatedList.qml](#qml-relatedlist)): the card of whom it was with, the task it made, the call that closed it. Opened from the Porch's row of calls, a person's sheet, and any tie. Read only: a call is what the phone says it was, never written here.

**Required properties (whoever makes it must give them)**

- `required property var window`

**Properties**

- `property string address: ""`: The call's address, `sioul:call/<phone>:<start>-<in|out>`.
- `property var shown: null`: What `callCard` read: \{there, address, title, when, fields: \[label, value, label, value, …], change, changeText\}; \{there: false, gone\}.
- `readonly property bool there: …`

**Functions**

- `function read()`: Read from what was just given, never from the card's properties: on a phone the card may be let go (another card opened) between the call and this read, which comes a moment later.

### CallsSection {#qml-callssection}

[`crates/sioul-app/qml/CallsSection.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/CallsSection.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

The calls your phones declined, and, from their call histories, the calls you missed and those of yours that did not reach them: rows of the Porch's "From your phone" on every device ([docs/porch.md](porch.md), "Calls declined" and "Calls"; [docs/android.md](android.md), "Calls"): each shown at the times its caller may reach you, by phone or in writing; never counted, no badge. A row says who, the time of day it was, when; under it a later call that rang, the voicemail your operator mailed; that one may have been left otherwise is said once, in the section's "?". Its main action texts back, writing before calls, else calls back (the phone's own apps, or on a computer the system's app for such links, KDE Connect handing them to your phone; else the number is copied: nothing is sent by Sioul); Dismiss, its "forget", takes it away on every device, with ten seconds to undo. A click opens its last call's card ([CallCard.qml](#qml-callcard): the call, then its ties). The rest is in the row's menu (⋮, a right click, a long press, the Menu key or Shift+F10): the call's card, call back, listen, add to your contacts (Android's form on a phone, Sioul's on a computer), block, how they reach you, why it went to voicemail.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`
- `required property var porch`: The Porch ([PorchPage.qml](#qml-porchpage)): its words on notices (`say`), the rows still new (`newOnes`).

**Properties**

- `property var shown: …`: calls.rs's `view`: \{lines: \[\{ids (their notices), notice, kind ("declined", "missed", "unreached"), text, number, dial, known, hidden, doubt, message: \{text, path, sound\}, why, again, address (its last call's, `sioul:call/…`)\}], phone, links: \{tel, sms\}\}.
- `property string playing: ""`: The voicemail being played: its line's first notice, and its sound's address.
- `property string playingUrl: ""`
- `property var whyShown: ({})`: Lines whose "Why?" is open, by their first notice.
- `readonly property bool onPhone: section.shown.phone === true`
- `readonly property bool canCall: …`
- `readonly property bool canText: …`
- `readonly property var rows: …`: The rows shown: the Porch's section counts them.
- `readonly property int count: section.rows.length`

**Functions**

- `function reload()`: Made off the window's thread (`ask`): what was last made shows at once, and the new view comes by `answered` ([docs/store.md](store.md), "Threads").
- `function take(text)`
- `function act(verb, args)`
- `function textWord(line)`: A row's main action, written first: a text before a call ([docs/research.md](research.md), finding 29); else a call back; else, a computer with no app for them, its number copied. A call of yours that did not reach them says "Text them" and "Call again".
- `function callWord(line)`
- `function mainOf(line)`
- `function openCard(line)`: The row's other actions, in its menu: a call back after the text. A row's call, its last, on its card ([CallCard.qml](#qml-callcard)).
- `function moreOf(line)`
- `function chosen(id, line, key)`

### CaptureBar {#qml-capturebar}

[`crates/sioul-app/qml/CaptureBar.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/CaptureBar.qml) · based on [`Rectangle`](https://doc.qt.io/qt-6/qml-qtquick-rectangle.html)

The capture bar under Sioul's web view of a bookmark ([docs/bookmarks.md](bookmarks.md), "Capture"), and what drives a capture: one page, or a paginated list followed page after page, while the person watches.

\- At rest: "Capture this page" and "Capture the whole list", and the bookmark it files into. - Running: "Page 7", Stop. Each page loads, then 2 s of calm, then the view saves it as an archive (MHTML) into Sioul's held folder; Rust reads it, keeps it sealed and says what next (`capturePage`): the next page's address, loaded 4 s after the save (a page every 6 to 8 s, never faster); the same text as before (the step has not shown yet: saved again in 2 s); a challenge; the limit; the end. - Paused at a challenge: the only time the person is asked anything. The page is not kept; each new load, and every 5 s, it is saved again, and the capture goes on by itself once the page is no longer a check. - At 200 pages: "Go on for 200 more". - A whole website ("site"): in the same view, signed in where a pinned site is (the person's decision of 8 December 2026); Rust follows plain page links only (`capture::site_link`); a page that fails to load is skipped (`capture-skip`), never the end of the run (review of 8 December 2026, B8). - Ended: how many pages were kept and why it stopped; for a capture made in a site's sign-in, a line saying agents cannot read it, and the switch.

The view is given (`view`: its `url`, `save(path, format)`); the host calls `loaded(ok)` when a load ends and `saveDone(path, ok)` once the archive is written ([BookmarkView.qml](#qml-bookmarkview)). This file imports no Qt WebEngine, so that its test runs on a stand-in view (tst_capturebar.qml).

Every call to Rust (`bookmarksCall`) is made on the bookmarks' own thread, never the window's (each opens the sealed store), and answers by `bookmarksAnswered`: the bar acts in the answer (review of the bookmarks, B1).

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var view: null`: The web view: its `url`, `save(path, format)`.
- `property var bookmark: null`: The bookmark it files into: \{id, title\}.
- `property string phase: "rest"`: "rest", "starting" (asked, not answered yet), "running", "paused" (a challenge), "limit", "ending" (its end asked), "ended".
- `property string run: ""`: The capture's run (`captureStart`) and how it was asked ("page", "follow").
- `property string how: "page"`
- `property int pages: 0`: Pages kept so far, and the address shown while saving.
- `property var end: null`: The end, as Rust says it: \{pages, ended_by, ended, signed, site, open, capture\}.
- `property string problem: ""`
- `property string saving: ""`: The archive asked of the view, waited for; how many asked (for its name).
- `property int saves: 0`
- `property bool retried: false`: A load that failed is tried once more, 10 s later.
- `property bool away: false`: Paused because the view left the list's site (a link clicked, a sign-in's detour), not at a check.
- `property string ending: ""`: The run whose end was asked, until its answer comes.
- `property bool giving: false`: A page given to Rust, its answer not come yet: no other save meanwhile (one page at a time).
- `property var waiting: ({})`: The calls to Rust waiting for their answers, by ticket.
- `property int settleMs: 2000`: The pace (ms): calm after a load, between a save and the next page, a failed load's second try, an unchanged page, a challenge's look. Tests shorten them.
- `property int paceMs: 4000`
- `property int retryMs: 10000`
- `property int sameMs: 2000`
- `property int challengeMs: 5000`
- `property int loadLimitMs: 60000`: A whole website's page whose load has not ended after this long is skipped (a long poll, a stalled resource held the run for ever: review of 8 December 2026, M-C3).
- `property string siteAddress: ""`: A whole website's first address: the view goes to no other host while it runs (`navigationRefused`).
- `property bool stoppedByLimit: false`: The load stopped by the limit: its stop is the skip already asked, not another.
- `readonly property bool busy: …`

**Signals**

- `signal readAsked(string capture)`: Read asked for the capture just made (the card opens its text).
- `signal ended(var end)`: The capture ended: the page shows it in the bookmark's card.

**Functions**

- `function call(action, args, then)`: A call to Rust, on the bookmarks' thread; `then(answer)` once answered.
- `function reset()`: Back at rest, for another bookmark: an answer still coming for the capture before is let go.
- `function start(how)`: Starts a capture of the page shown: "page" or "follow".
- `function stop()`: Stop: the page under way dropped, the pages before kept.
- `function finish(by)`
- `function over(end)`
- `function loadStarted()`: The host: a load of the view began. A whole website's page gets `loadLimitMs` to end.
- `function navigationRefused(address)`: The host, for each main-frame navigation while a whole website runs: why the view may not go there (another host, a private address), "" when it may.
- `function loaded(ok)`: The host: a load of the view ended (`ok`: it succeeded; a load stopped, or a navigation refused, while a whole website runs, is a page that failed).
- `function skipPage()`: A whole website's page that did not load: skipped and counted by Rust, which says the next.
- `function save()`: The view asked to save the page shown into the held folder.
- `function saveDone(path, ok, written)`: The host: the archive asked is written (`ok`), or not; `written`, where the engine wrote it when it named it its own way.
- `function stepped(run, step)`: What Rust said of a page given (`saveDone`), once answered.
- `function pageKept()`: A page kept: a save still due of the page shown would give it twice (a load that ended while it was saved, as the reload after a check passed while the look saved it). The next save is the next page's.
- `function goOn()`: "Go on for 200 more".
- `function leave()`: The view leaves (closed, another bookmark): a capture under way ends there, its pages kept.

### CaptureField {#qml-capturefield}

[`crates/sioul-app/qml/CaptureField.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/CaptureField.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

One line, one step of a task: "Call the CAF tomorrow ~15m \{30/10\}". What the line says besides the title shows as chips while typing, so nothing is misread silently; Enter makes the step, in its task's list, Escape empties the line. A task of its own is made in its form, its domain and list first (a line for a whole task went on 30 November 2026).

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does. The core reads the line there (`capture`).
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property string parentUid: ""`: The task the steps are made in: nothing is made until it is.
- `property string placeholder: capture.sioul.text("task-add-step")`: What the line says while empty.
- `readonly property var parsed: …`: What the line says, read by the core as it is typed (`capture`): the chips shown, and the task's fields.

**Signals**

- `signal added(string uid)`: A step was made from the line, by its UID.

**Functions**

- `function focusLine()`: The keyboard's focus given to the line.

### CardClose {#qml-cardclose}

[`crates/sioul-app/qml/CardClose.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/CardClose.qml) · based on [`ToolButton`](https://doc.qt.io/qt-6/qml-qtquick-controls-toolbutton.html)

The ✕ of an object's card ([docs/qt-quick.md](qt-quick.md), rule 16): at the top right of every card that shows one thing (a message, a note, a task, an appointment, a contact, a supply, a bookmark…), where cards close by convention. The foot of a card keeps the thing's own actions only, and is gone when it has none: its body takes the room a row of Close took (a phone's message lost a whole row to it). Its name, "Close", is said on hover and to screen readers; Escape and a phone's Back still close the card, each by its page.

CardClose \{ sioul: card.sioul theme: card.theme onClicked: card.close() \}

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

### CardEdge {#qml-cardedge}

[`crates/sioul-app/qml/CardEdge.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/CardEdge.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

The left edge of every object's card on a computer ([CardHost.qml](#qml-cardhost), [main.qml](#qml-main)'s page area): how wide the card is, yours to set ([docs/qt-quick.md](qt-quick.md), "A card's width"). A grip shows in its middle. Pressed and dragged, the edge follows the pointer; focused (Tab), ← widens the card and → narrows it, with Shift four times as far; a double press, or Enter, gives the card its own width again. No letter is a shortcut here. The width is kept on this device for the window's size class (`viewNumber("card-width.<class>")`, the window's own state, never shared), between the narrowest a card is made for (a phone's) and the room the page keeps beside it. A phone shows the card over the whole page: no edge there.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property real areaWidth: 0`: The room the page and the card share ([main.qml](#qml-main)'s page area), and the window's width.
- `property real windowWidth: 0`
- `property bool compact: false`: A phone (`window.compact`): the card takes the whole page, and no edge shows.
- `property real naturalWidth: 520`: The card's own width (`CardHost.naturalWidth`): what it takes until you set another.
- `readonly property real least: 360`: The narrowest a card is made for (a phone's width), and the widest: a strip of the page kept in view.
- `readonly property real most: …`
- `readonly property string sizeClass: …`: The window's size class, each with its own width kept: under 1200 points, under 1600, wider.
- `readonly property string key: "card-width." + edge.sizeClass`
- `property real kept: 0`: The width you gave the card for this size class; 0 for its own.
- `property real dragged: 0`: Where a drag would put it, while the edge is pressed.
- `readonly property bool dragging: grip.pressed && edge.dragged > 0`
- `readonly property real cardWidth: …`: How wide the card is now: a phone's whole page; else what you set, or its own, within bounds.
- `readonly property real step: 24`: One press of an arrow key moves the edge this far.

**Functions**

- `function bounded(width)`
- `function readKept()`: The width kept for this size class, read again (as the window starts, and when its class changes).
- `function setWidth(width)`: The card set `width` wide (within bounds), kept once you stop (`keepLater`).
- `function reset()`: The card's own width again: the one you set forgotten for this size class.
- `function keep()`: The width you set, written in the window's state (one small write, never at each step of a drag).

### CardFrame {#qml-cardframe}

[`crates/sioul-app/qml/CardFrame.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/CardFrame.qml) · based on [`Panel`](#qml-panel)

Every card's three parts (the unified agenda, part 3): the head, kept in view while the card scrolls (its mark, its title as plain text with Edit beside it, when, where it comes from, one quiet line of its state, and the reason in Edit's place where nothing can be changed here), its ✕ at the top right ([CardClose.qml](#qml-cardclose)); the body, the kind's own; the foot, the kind's own actions, gone when none applies, the body taking its room. A card opened from another says so at its top, "‹ Doctor", which goes back to it. The head's words can be selected and copied ([CopyText.qml](#qml-copytext)).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var host`

**Properties**

- `property string iconName: ""`: The kind's mark: an icon's name, or a colour dot when there is none.
- `property color dot: "transparent"`
- `property string title: ""`
- `property bool struck: false`
- `property bool editable: false`: Edit offered (its kind's own form); else `why` says why not, in its place.
- `property string why: ""`
- `property string when: ""`
- `property string from: ""`
- `property string stateLine: ""`
- `default property alias body: bodyColumn.data`: The kind's body, under the head; the kind's actions, in the foot.
- `property alias actions: actionsRow.data`

**Signals**

- `signal editAsked`

### CardHost {#qml-cardhost}

[`crates/sioul-app/qml/CardHost.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/CardHost.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

The card host (the unified agenda, part 3): every object's card where you are, one host per window, beside the page on a computer (over its right part where the page would lose its room), the whole page on a phone. It opens by a reference that every row carries (`window.openCard(ref)`: its kind, its source's key and start or date, its task), and holds one card per kind, each made the first time it is needed (on a phone, an appointment's and a meal's unloaded once closed): an appointment's (EventCard), a task's (the window's one TaskPanel: a step, a time block and a task done open their task), a meal's, a nap's or the night's (NeedCard), a date asked's (DatedCard; a task's date opens its task), a call's (CallCard). A dose keeps opening its day in Health, where its medicine is named. It keeps the card you came from, one level deep (`follow`, `back`); Back and Escape close it first, and on a phone a place opened closes it (`leave`).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property var ref: null`: The card open: \{card: "event" | "task" | "need", kind, srcKey, srcStart, srcDate, owner, date, itemId, title, when, at, until, certainty, making\}; else null.
- `property var previous: null`: The card it was opened from, one level deep: Back goes there.
- `readonly property bool open: host.ref !== null`
- `readonly property string kind: host.open ? host.ref.card : ""`
- `readonly property real naturalWidth: …`: As wide as the card reads: the task's form's own, else about seventy characters.
- `property var made: ({})`: The kinds' cards made so far (on a phone, an appointment's and a meal's unloaded once closed).
- `readonly property var taskPanel: taskLoader.item`
- `readonly property EventCard eventCard: eventLoader.item as EventCard`
- `readonly property NeedCard needCard: needLoader.item as NeedCard`
- `readonly property DatedCard datedCard: datedLoader.item as DatedCard`
- `readonly property QtObject keeper: …`: What you typed in a card's form closed without Save, by thing, until you save or cancel.
- `property var choices: …`: What a task's card offers to choose from (`taskCardChoices`).
- `property int opened: 0`: Each opening counted: a card's late answer is for the one it was asked of.
- `property var leftRef: null`: The card a place's opening just closed (`leave`), for the message opener's Back ([main.qml](#qml-main), `openMail`): the card shown again; gone at the next turn.
- `property var hadAt: null`: "Had it at…": made the first time it is asked (`askHadAt`).

**Functions**

- `function eventTime(key)`: An event's file and the time a reminder named ("…/yoga.ics#1793520000", `remind::event_time`): \{key, start\}; the file alone, start 0 (its next time).
- `function cardOf(ref)`: The card a reference opens, by its kind; "" for none here.
- `function copyOf(ref, card)`: A plain copy of what the card needs (a timeline's row is a live model row).
- `function show(ref)`: Opened from a page: the card shown, nothing kept behind it.
- `function follow(ref)`: Opened from a card (its task, its appointment): the one it came from kept, one level deep.
- `function place(ref, keep)`
- `function named(itemId, title)`: Its kind's own words for the head, once its card read them: Back's "‹ Doctor", the agenda's outline. (After the read that asked it: never while a card's own bindings are being made; and only for the card still open, never one opened since.)
- `function rename(opened, itemId, title)`
- `function back()`: Back: to the card it came from, else closed.
- `function close()`
- `function leave()`: The page changes under the card, or a place opens (a message, a note, a contact, a project): on a phone, where the card covers the page, it closes, so that what opens shows; on a computer it stays beside the page (review of 590eb18, M3).
- `function leaveTask()`: The task's card left (another card, another task, Back, closed): a new task's form with a title typed makes the task first; a task's field being typed in is saved first.
- `function startNewTask(source)`: A new task's full form, its title first; from `source` (a card's Add ▾ ▸ A task), its tie given.
- `function taskFollows()`: The task card shows the task the reference names (set, not bound: the card goes to another task by itself, its bigger task, a step). (By the reference itself: `kind`, bound to it, may not have followed yet.)
- `function eventMenu(ref)`: An appointment's menu (a right click, a long press), from any view.
- `function needMenu(ref)`: A meal's, a nap's or the night's menu, from any view: that day's change, or its form in its card.
- `function hadNeed(date, key, kind, from)`: A meal or a nap had already, today, before its time (its menu's or its card's "Had it"): at `from` ("11:40"), or ending now when "" (`hadNeed`); watched on the agenda's timeline as a move is, the tasks moved around it said.
- `function askHadAt(date, key, kind, name)`: "Had it at…": its time picked in two taps ([HadAt.qml](#qml-hadat)), then had then.
- `function needMenuNow()`: For the window's pictures: the meal's menu, once asked.
- `function readChoices()`

### Caret {#qml-caret}

[`crates/sioul-app/qml/Caret.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/Caret.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

A caret written as text (▾ ▸ ▴ ◂, ▼ ▶ ▲ ◀), drawn from Sioul's bundled arrows (go-down, go-next, go-up, go-previous), never from a font: a system's fonts may lack these shapes, and Windows 7 drew a box where the mail view's caret was (a report of 5 December 2026), whatever font Sioul named as a fallback. `text` keeps the caret as written, which tests and screen readers read; it is drawn as an icon of the words' size, tinted with `color`. Buttons do the same by themselves ([BareButton.qml](#qml-barebutton), style/StyleButton.qml, style/StyleToolButton.qml: a caret at the start or the end of their words).

**Properties**

- `property string text: ""`: The caret as written: "▾", "▸"…
- `property color color: "black"`
- `property font font`
- `readonly property string iconName: …`: Its icon by its shape: none for any other text.
- `readonly property int side: …`

### ChainBadge {#qml-chainbadge}

[`crates/sioul-app/qml/ChainBadge.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ChainBadge.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

A thing's family as a shape, with its kind's icon inside (the network graph of the links, the chain of ties: [ChainNode.qml](#qml-chainnode) and [ChainOutline.qml](#qml-chainoutline)): time and doing a rounded square, messages a wide pill, people a circle, money a diamond, records a square with a folded corner, projects a hexagon. Each tinted with its family's colour, its outline in that colour at 3:1 against the page ([Theme.qml](#qml-theme)'s `familyColours`): the shape says the family without colour.

**Required properties (whoever makes it must give them)**

- `required property var theme`
- `required property string family`: "time", "messages", "people", "money", "records", "projects" (`chain::family`).
- `required property string kind`

**Properties**

- `readonly property color colour: …`

### ChainNode {#qml-chainnode}

[`crates/sioul-app/qml/ChainNode.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ChainNode.qml) · based on `FocusScope`

One thing of the network graph of the links (the chain of ties; [ChainPage.qml](#qml-chainpage)), as the drawing shows it: its family's shape with its kind's icon, its title and a line beneath (its kind, its date or detail), and "+N" for what was left out under it ("−" once opened). The entry point has a double outline; a thing not found is dimmed. Its family is said by its shape and its colour, its kind by its icon and in words: never by colour alone.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var thing`: One row of the chain (`chain::ChainNode`, flattened by [ChainPage.qml](#qml-chainpage)).
- `required property int place`: Its place in the outline's order, which the keys follow.

**Properties**

- `property bool current: false`
- `property bool entry: false`
- `property bool howOnLine: false`: The tie's words on its second line: where a column is too narrow for them on the edge (a phone).
- `readonly property var t: …`: The row, or an empty one while a removed row's item goes.

**Signals**

- `signal chosen(int place)`
- `signal opened(int place)`
- `signal plus(int place)`
- `signal minus(int place)`
- `signal menu(int place, var at)`

### ChainOutline {#qml-chainoutline}

[`crates/sioul-app/qml/ChainOutline.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ChainOutline.qml) · based on `ListView`

The network graph of the links (the chain of ties) as an outline ([ChainPage.qml](#qml-chainpage)): the same things as the drawing, in the same order, each indented by its step, how it is tied to the thing above it on its second line, "+N" at its end. The phone's view, and the text alternative everywhere: each row is a tree item whose name says its kind, its title, how it is tied and what is left out, and whose description says whether it is folded (Qt 6.12's `expanded` until then).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var things`: The things, in the outline's order ([ChainPage.qml](#qml-chainpage)'s ListModel).

**Properties**

- `property int current: 0`: The thing the keys are on.

**Signals**

- `signal chosen(int place)`
- `signal opened(int place)`
- `signal plus(int place)`
- `signal minus(int place)`
- `signal menu(int place, var at)`

### ClockField {#qml-clockfield}

[`crates/sioul-app/qml/ClockField.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ClockField.qml) · based on [`TextField`](https://doc.qt.io/qt-6/qml-qtquick-controls-textfield.html)

A time of day, by keyboard alone or by pointer alone: every form's one field for a time (the unified agenda, part 5; a medicine's takes are picked from lists, [TimeField.qml](#qml-timefield)). Its form reads `text`, "14:30", as from the field it replaces, and hears `textEdited`, `accepted` and `editingFinished`.

Keys: `1430`, `14:30`, `14h30`, `930` (09:30), `14` then Tab (14:00), read by `readClock` when the field is left. What does not read ("25:00") is left as typed, for its form to say. Up and Down move it by five minutes, to the next whole five, and Page Up and Page Down by an hour, around midnight; an end field (`end`) stays within its day. Alt+Down opens the panel, and Tab goes past the button and never enters the grids: the field does all they do. A step edits the text as typing does, so a `text:` binding holds: over the whole text selected, `insert` writes through the input mask, as a key typed does, which every use gives ("99:99"); without a mask it would add to the text, so a field without one is written by assignment.

Pointer: the clock button at the field's end opens the panel, as DateField's calendar button opens its month. 24 hours, 12 minute steps, -1 and +1. Each click applies at once, an hour with no minutes yet gives :00, a click outside keeps the value, Esc gives back the earlier one, and there is no OK. On a computer the panel sits beside the field, or under it where the window is too narrow, with the focus left in the field, so that typing goes on beside it, and a press on the form both closes it and reaches what it was aimed at. On a touch screen it is a bottom sheet of cells a fingertip wide, the two grids side by side where the sheet is wide enough, and the soft keyboard stays away until the field itself is tapped. A form that saves on `editingFinished` hears it once, when the panel closes.

A screen reader finds a spin button: its readable value in `value` (Qt reads a property of that name for this role), its steps by the increase and decrease actions; the cells are radio buttons in two named groups. Without `theme` there is no panel and the field is typed only. [docs/design.md](design.md) says why a grid over a dial or wheels, on what evidence.

**Properties**

- `property bool end: false`: An end of something (its "to", its "until"): Up stops at 23:55 and Down at 00:00, never around midnight to the same day's start (review of 21436bf, later 10).
- `property var theme: null`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).
- `property var sioul: null`: The window's words, for the names a screen reader says and the button's tip.
- `property var timeLocale: …`: The locale the cells are labelled in: 24 cells in any case, "12 AM" to "11 PM" where its short time has a period. The field itself stays on "14:30".
- `readonly property string clock: field.readClock(field.text)`: What the text reads as, half typed or not ("14:30"); "" while it reads as no time.
- `readonly property int hour: …`: Its hour and minute, -1 while it reads as no time.
- `readonly property int minute: …`
- `readonly property bool twelveHours: …`
- `readonly property bool sheet: …`: Fingers rather than a mouse: a bottom sheet with no keyboard, cells a fingertip wide.
- `readonly property bool hasWords: …`: Numbers said with their units, in your language; without words, the numbers alone.
- `readonly property string value: field.spoken(field.hour, field.minute)`: What a screen reader says of the field: "14 hours 30".
- `readonly property Popup panel: panelMaker.item as Popup`: The panel, once made (null until it first opens), and whether it shows.
- `readonly property bool panelOpen: …`
- `property string earlier: ""`: The text when the panel opened, for Esc.

**Functions**

- `function pad(n)`: A number on two digits, "05".
- `function readClock(typed)`: A time as typed, read as "14:30"; "" when it reads as no time. "1430", "14:30", "14h30", "930" (three digits are H:MM), "14", "14:", "9:30". An input mask leaves blanks and its colon in what was typed: "93:0" is 930 and "14:" is 14. One minute digit after a separator of its own ("9:5") could mean :05 or :50 and reads as no time.
- `function hourLabel(hour)`: An hour's cell: "14", or "2 PM" where the locale counts twelve.
- `function hourName(hour)`: An hour as a screen reader says it, "14 hours", or "2 PM" where the locale counts twelve.
- `function minuteName(minute)`: A minute step as a screen reader says it.
- `function spoken(hour, minute)`: A time as a screen reader says it: "14 hours 30", "14 hours", "2:30 PM". "" for no time.
- `function write(time)`: Puts `time` in the field, as typing does: the form hears `textEdited`, a binding holds.
- `function settle()`: What was typed read whole: "14:" becomes "14:00". A field left half typed hears no `editingFinished` from Qt, so whoever calls this says it when it returns true.
- `function wholeMinutes()`: The text as minutes from midnight when it reads whole; -1 while "9:" or "25:00".
- `function moveTo(now, at, top)`: `at` minutes from midnight, written. It goes around midnight, but an end field stays between 00:00 and `top` (or where it is, typed past `top`).
- `function stepBy(step)`: Five minutes later (`step` 1) or earlier (-1), from the time typed; what does not read whole ("9:", "25:00") stays as typed.
- `function hourBy(step)`: An hour later (`step` 1) or earlier (-1), on the same minute.
- `function minuteBy(step)`: One minute later or earlier, for the panel's -1 and +1: an end field reaches 23:59.
- `function pickHour(hour)`: An hour's cell clicked: on the minutes there are, else :00.
- `function pickMinute(minute)`: A minute's cell clicked; it waits for an hour, it never makes one up.
- `function openPanel()`
- `function closePanel()`
- `function cancelPanel()`: Esc: the earlier value back, the panel closed.
- `function moveHere()`: A day was just picked beside this field (DateField's `hourField`): on to the hour. Typing goes to the field at once and the pointer carries on in the panel; a phone opens its sheet alone. A field with no hour yet (a task's "No hour") takes the focus and stays closed: a day alone is a whole answer there.

**Inline components (used inside this file)**

- `component ClockCell: AbstractButton`: A cell of the panel, reached by pointer and screen reader alone: the field does by keys all that the cells do, so no Tab stops here.

### CodeCamera {#qml-codecamera}

[`crates/sioul-app/qml/CodeCamera.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/CodeCamera.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

The camera of "Read a code" ([CodeScan.qml](#qml-codescan)), made only while that card is open: Android's permission asked once here, the back camera's frames given to ZXing-C++ (cpp/codereader.cpp) on a thread of its own, a frame drawn where to hold the code, the torch when the phone has one, and the zoom. Qt 6.11 on Android focuses by itself, continuously, with no macro mode and no tap to focus: a small code reads from farther with the zoom, so the view opens zoomed in (`startZoom`, ×2: a trial of 5 December 2026 needed no other at the usual distance; [docs/supplies.md](supplies.md)).

Only what the person aims at (the person's word of 5 December 2026: "it grabs the first code in the frame, which might be something hanging on the table"): a code counts only when its middle lies in the aiming frame drawn in the view (`inAim`); those are outlined where they are, and the view holds them (`held`: nothing more is read) until the card uses one or asks to read again (`readAgain`). Calm: no sound, no vibration, no flash.

**Properties**

- `property var sioul: null`
- `property var theme: null`
- `property real startZoom: 2.0`: The zoom the view opens at: a small code (an 8 mm Data Matrix, a short EAN) read from 15–20 cm, inside the lens's close focus.
- `readonly property bool granted: …`
- `property var held: []`: The codes held, in the aiming frame: each the reader's, with `box` its four corners in this view (\[x0, y0, … x3, y3]); none while it reads. The card's choice among them (`chosen`).
- `property int chosen: 0`
- `readonly property rect aim: …`: The aiming frame, in this view: a code counts when its middle lies inside.

**Signals**

- `signal found(var codes)`
- `signal refused`

**Functions**

- `function boxOf(code)`: The reader's corners (0 to 1 across the picture as shown) where they land in this view, which fills itself with the picture, its overflow cut evenly on both sides.
- `function inAim(box)`: Whether a box's middle lies in the aiming frame.
- `function seen(codes)`: A frame's codes: those in the aiming frame held and given to the card; the others passed over.
- `function readAgain()`: "Read again": the outlines gone, the reader looking again.

### CodeScan {#qml-codescan}

[`crates/sioul-app/qml/CodeScan.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/CodeScan.qml) · based on [`SafeDialog`](#qml-safedialog)

"Read a code" ([docs/supplies.md](supplies.md), "Codes"): a barcode or a QR code read once, in a modal card. On a phone, the camera ([CodeCamera.qml](#qml-codecamera), made only while the card is open, so that the camera is never on otherwise), with the torch and the zoom; asked of Android only by this press. A refused camera gets one calm line and "Open an image", never a push towards Android's settings. Everywhere, an image: opened, dropped on the card, or pasted (a screenshot of a supplier's page). ZXing-C++ reads it (cpp/codereader.cpp) on a thread of its own, a busy sign showing meanwhile; what the code fills is Rust's (`supplies::code_read`).

Nothing is taken without the person (the person's words of 5 December 2026, after a trial: "the camera app is closing straight away after it caught 'something' without reporting what was found"): each code found is said under the view in words (`supplies::codes_said`: "A barcode (EAN-13): 3 760 123 456 784, a number only", "A medicine's code: use by 31 March 2028, batch AB12 (and its product number)"), outlined in the view, and the card waits: Use it (Enter) fills the product's card, which says what it filled, with Undo; Use it and look it up, for a plain EAN, also asks the public bases (still only on that press); Read again goes on looking. Several codes: each listed, one chosen (the arrows and Enter, or a tap). The camera counts only what lies in its aiming frame.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property bool camera: Qt.platform.os === "android"`: The camera on a phone; an image alone on a computer.
- `property string problem: ""`: What went wrong, said in one line ("No code found in this image.").
- `property bool refused: false`: The camera refused by Android: one calm line, and "Open an image".
- `property var codes: []`: The codes found and waiting for the person's choice, each with its words (`line`, `can_look_up`); the one chosen.
- `property int chosen: 0`
- `readonly property var chosenCode: …`

**Signals**

- `signal read(var codes, bool lookUp)`: The code used, as the reader gave it (\[one], \{text, raw, symbology, format, gs1\}); and whether the person asked to look it up too.

**Functions**

- `function begin()`
- `function found(codes)`: Codes found (the camera's, in its aiming frame; an image's): said in words, and the card waits.
- `function fromImage(codes)`: An image's codes; none found said in one line.
- `function choose(index)`: One code chosen (a tap, the arrows), outlined thicker in the view.
- `function use(lookUp)`: "Use it" (Enter), or "Use it and look it up": the chosen code given, and the card closes.
- `function again()`: "Read again": the list gone, the camera looking again.
- `function openImage()`
- `function paste()`

### ColourEffect {#qml-coloureffect}

[`crates/sioul-app/qml/ColourEffect.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ColourEffect.qml) · based on `ShaderEffect`

colour: a site's picture in the screen's own colours, and calmer when asked ([docs/colour.md](colour.md)). A WebEngineView's layer.effect, while ScreenColours.active(Screen.name) says its tables change something: each pixel is looked up in the two tables ScreenColours made for the screen the window is on (cpp/screencolours.cpp, colour.rs), by shaders/colour.frag.

**Properties**

- `property var source`: The picture, given by the layer.
- `readonly property Image cube: cubeImage`: The tables, as textures (shaders/colour.frag): the cube, 33 tiles of 33 × 33 side by side, and the curve.
- `readonly property Image curve: curveImage`: The tone curve's table, as a texture: 1,024 entries.
- `readonly property real tableSize: ScreenColours.cubeSize`: The cube's entries on each side, for the shader's lookup (ScreenColours.cubeSize).

### ComingSection {#qml-comingsection}

[`crates/sioul-app/qml/ComingSection.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ComingSection.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

What is coming (research/budgets.md §6, recommendation 3): every movement expected over the next six weeks, or until the income after next, in date order and grouped by week; each with who, the amount or "about", its budget, its state in words and what tells of it. Money in looks as money out does. A month grid on demand, beside the list, never instead of it (a computer's; a phone keeps the list). A row's menu (a long press, a right click, its ⋮; a tap on a phone) moves it, splits it, says it is not the same.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property var view: null`: The page's view (`view::BudgetsView`).
- `property bool month: false`: The month grid beside the list.
- `property date monthShown: …`: The first day of the month the grid shows.
- `readonly property bool compact: section.window.compact === true`
- `readonly property var rows: …`
- `readonly property real dateWidth: …`: The days' column: as wide as its widest day, in this language ("Wed 18 Nov", "mer. 18 nov."), in the font the section has now. `dateFont.font` is read so that the width is measured again when it changes: a call to advanceWidth() alone is read once, in the font the section had when it was made (6f429ea), and a tablet's font and size may change later.

**Signals**

- `signal said(string text, var ask)`: Its effect said by the page; asked once there too.

**Functions**

- `function menuOf(row, item, x, y)`: A row's menu, at the finger on a phone.
- `function monthDays()`: The days of the month shown, Monday first: \[\{day: "2026-11-02", number, inMonth\}].

### CommandText {#qml-commandtext}

[`crates/sioul-app/qml/CommandText.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/CommandText.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

A line Sioul says that may hold commands to run by hand, each written in backticks in its words (`sudo apt install pcscd`): its words as text, and each command on a line of its own, in a read-only field that selects (keyboard and mouse) with Copy beside it. Words after a command lose the separators that joined them to it (", ", "; "). A line without a command reads as a plain label.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does. The Copy buttons' words come from there.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property string text: ""`: The line, its commands in backticks.
- `property color color: said.theme.text`: The words' colour; the commands keep the fields' own.
- `property int pixelSize: 0`: The words' size; 0 for a label's own.
- `property bool commands: true`: Backticks read as commands; off, the line is words alone, as written.
- `readonly property var parts: …`: Its parts in order: \{command, text\}.

### Compose {#qml-compose}

[`crates/sioul-app/qml/Compose.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/Compose.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

Writing a message, in Markdown. In view: to whom, the subject, the text, "Attach" and "Send". Cc and Bcc are folded, the sending account shows only when you have several. Everything is saved as you type, so closing it loses nothing: the draft waits in Drafts. "Send" waits ten seconds with "Undo" in the main window before the message leaves. A message your security key signs is signed here first, at Send, with its PIN and maybe a touch ([SecurityKeyBand.qml](#qml-securitykeyband)); the ten seconds come after.

What is written, not where: on a computer a window of its own holds it ([ComposeWindow.qml](#qml-composewindow)); on a phone it covers the main window's pages ([main.qml](#qml-main), `openDraft`), so that a phone's Sioul never has a second window (Qt for Android called a window already gone as Sioul was left from the recent apps with drafts open: [docs/android.md](android.md), "One window").

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).
- `required property string draftId`

**Properties**

- `property bool front: true`: In front of the other drafts (a phone's, all in the main window): its keys work.
- `property var draft: …`
- `property bool previewing: false`
- `property bool copiesShown: …`
- `property string note: ""`: "Saved at 14:02", or what stops sending.
- `property bool problem: false`
- `property bool leaving: false`: Sent or discarded: the main window says it, with "Undo".
- `property var protection: …`: What OpenPGP allows: signing with your key, encrypting to every recipient's.
- `readonly property bool expired: …`: The security key that signs for this address has an expired certificate.
- `readonly property string signNotHere: compose.protection.sign_not_here || ""`: This device cannot use the security key that signs for this address yet (a phone): why "Sign" is off.
- `readonly property string selfCopy: compose.protection.self_copy || ""`: Encrypted while your own certificate cannot take it: you would not read your sent copy.
- `readonly property string sealedQuote: compose.protection.sealed_quote || ""`: The copy of the message answered or forwarded is encrypted: unencrypted, a reply goes without its quote, a forward not at all.
- `readonly property string bccSeen: compose.protection.bcc_seen || ""`: Encrypted with Bcc recipients: every recipient sees which keys it was encrypted to.
- `property bool keySigns: true`: At Send, the security key signs (else it only opens the encrypted message answered, for its quote).
- `property string attaching: …`: "Attaching 2 files…" while files shared from another application are copied (outside.rs).
- `readonly property string said: …`: Under the text: files still coming, until they are there, unless something stops sending; else the last save or what stops sending; else how to write in Markdown.
- `readonly property string keysMissing: …`: Whose keys are missing to encrypt: "No key for …".
- `readonly property bool narrow: …`: Too narrow for the buttons under the text in one row with a little of the note beside them (a phone): the note goes on a line of its own, the buttons on two rows, Delete and Send on the right of the second. Every button is a fixed width in a layout: in one row they would widen the whole window's column past the screen, the fields and the text with it.
- `readonly property bool saidBetween: …`: The note whole between the buttons; else on its line above them, whole too (the Markdown hint was cut to "Markdown: …" between them on a computer).
- `readonly property string title: …`: The window's title on a computer ([ComposeWindow.qml](#qml-composewindow)).
- `property bool closed: false`: Closed once: saved and said (`finished`), whether it was asked here or by its window.

**Signals**

- `signal finished(string id)`

**Functions**

- `function edit()`: What is written, as the backend saves it.
- `function save()`
- `function readProtection()`: Recipients changed, or keys were found: what can be signed and encrypted, again.
- `function reloadAttachments()`: Attachments changed: read them again, the text stays as typed.
- `function attach(urls)`
- `function send()`
- `function discard()`
- `function grab(path)`: For the window's images: the writing window as it opens.
- `function prefill(recipients)`: "Write" from a contact: the address already there.
- `function setSigned(on)`: For the window's pictures: as if "Sign" were ticked.
- `function fill(recipients, title, text)`: For the window's tests: as if typed.
- `function close()`: Closing loses nothing: what was typed is saved, unless it was sent or discarded.

### ConflictMatrix {#qml-conflictmatrix}

[`crates/sioul-app/qml/ConflictMatrix.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ConflictMatrix.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Agenda ⚙'s matrix of conflicts (several agendas): the exceptions to the rule its sentence says once above it (a conflict is you in two places). Each agenda that takes events is a row and a column, one box per pair, an agenda with itself included; unsaid, a box shows the rule (your agendas among themselves ticked, the rest not). A ticked pair compares all its events, whoever they need; one of yours unticked, none (`agendas::Matrix`). On a computer, a triangle; on a phone, the same as a list of pairs grouped by agenda.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string about: ""`: The rule, said once.
- `property var view: ({ agendas: [], pairs: [] })`
- `property string problem: ""`
- `readonly property bool listed: matrix.width < 480`: A phone, or a narrow panel: the list of pairs.
- `readonly property var agendas: …`: A calendar of busy blocks Sioul keeps for your availability is compared with nothing.
- `readonly property real nameWidth: …`: The names' column of the triangle: what the boxes leave of the width, 200 at most.
- `readonly property Asked viewAsked: …`

**Functions**

- `function read()`: Off the window's thread ([Asked.qml](#qml-asked), issue #4).
- `function pair(a, b)`
- `function tick(a, b, on)`

### ContactDuplicates {#qml-contactduplicates}

[`crates/sioul-app/qml/ContactDuplicates.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ContactDuplicates.qml) · based on [`Panel`](#qml-panel)

Duplicates in the contacts, looked for when this view opens: the cards that hold a number or an address twice, each ticked, cleaned with one click; then the pairs of cards that may be one person, one at a time, merged, kept apart or left for later; and what was done lately, each with Undo. How many is said in words; nothing changes without a click.

**Required properties (whoever makes it must give them)**

- `required property var sioul`

**Properties**

- `property bool compact: false`: One column, on a phone: the two cards of a pair one under the other.
- `property string answer: ""`
- `readonly property var found: …`
- `property bool looking: false`
- `property string problem: ""`
- `property var unticked: ({})`: Cards left unticked, by file: kept as they are.
- `property var passed: ({})`: Pairs passed over this time ("Later"), by their two files.
- `readonly property var pairs: …`
- `readonly property var pair: …`
- `property string kept: "first"`: Whose name is kept: "first" or "second".
- `readonly property var crossing: …`: What the merge would take across a book's switch (review L2): the groups only the other card carries, from a book whose groups do not decide who may reach you into one whose groups do; taken only when its box is ticked.
- `property bool takeGroups: false`

**Signals**

- `signal openContact(string key)`
- `signal closeAsked`

**Functions**

- `function look()`
- `function ticked()`
- `function clean()`
- `function merge()`
- `function notSame()`
- `function later()`
- `function undoLast()`: The newest of what was done, undone (the window's tests).
- `function setTicked(key, on)`

### ContactFilters {#qml-contactfilters}

[`crates/sioul-app/qml/ContactFilters.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ContactFilters.qml) · based on `Flow`

The Contacts page's filters, combined (wave D): the address books shown (one, several or all), a group or no group, whether a card has or lacks a phone number, an e-mail address, a postal address or a title, and how many show ("132 of 840"). The search field is the name's filter, beside it. What the core decides (`contactfilter`) is drawn here; each change goes back whole (`asked`), kept on this device. On a phone (`compact`) the filters fold behind one Filters button that says how many are set, as on the Tasks page: the button, "Show all" when one is set, and the count make one row; unfolded, the row wraps.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var view: …`: The page's view (`view::contacts_filtered`): \{filter, books, categories, counted, shown, total\}.
- `readonly property var filter: …`
- `readonly property var books: …`
- `readonly property var groups: …`
- `readonly property int setCount: …`: How many filters are set: the books, the group, then each of has or lacks.
- `readonly property bool narrowed: row.setCount > 0`
- `property bool compact: false`: A phone's width (the window's `compact`): the filters folded behind their button until it unfolds them.
- `property bool unfolded: false`
- `readonly property bool folded: row.compact && !row.unfolded`
- `readonly property var wants: ["any", "has", "lacks"]`

**Signals**

- `signal asked(var filter)`: The filters as they should be now (JSON for `setContactsFilter`), the search kept.

**Functions**

- `function edit(change)`: The filter with one change.
- `function turnBook(place, on)`: A book shown or not; none ticked shows them all.

### ContactForm {#qml-contactform}

[`crates/sioul-app/qml/ContactForm.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ContactForm.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

A contact's form: the name, its parts folded under it (the title, given names, family name, suffix: kept as typed, wave D), addresses and numbers in view, each with what it is for; the organisation and the role; its categories, chosen among those in use or typed; then, folded, postal addresses, the birthday, notes and web sites. A new card (`loadNew`) shows its address book above its categories when more than one can take it, the one Sioul chose first already chosen. `edit()` gives what the backend saves.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property bool moreShown: false`
- `property bool partsShown: false`: The name's parts open under the name.
- `readonly property var labels: ["", "work", "home", "cell"]`
- `property var known: []`: The categories the cards have (the page's list), to choose from.
- `property string heldBook: ""`: The card's address book, when its groups do not decide who may reach you (someone else can write it): its name; "" when they do.
- `property var books: []`: The address books a new card can go into (\{id, name\}: those that can be written).
- `property bool isNew: false`: A new card (`loadNew`): its address book is chosen here, by place ("account/id"), the one Sioul proposed first until changed. A card that exists stays in its book: its card's chooser moves it.
- `property string bookPlace: ""`
- `readonly property bool placed: …`
- `property var chosen: []`: This contact's categories, as edited.
- `readonly property var others: form.known.filter(k => !form.has(k))`: Those in use it does not have yet, to choose from.

**Functions**

- `function folded(name)`: Categories compare as the sender lists compare them: case and accents aside.
- `function has(name)`
- `function plus(list, name)`: The categories with one more: the spelling already in use when there is one.
- `function addCategory(name)`
- `function load(person)`
- `function loadNew(person, place)`: A new card, into `place` until another book is chosen.
- `function rows(model)`
- `function edit()`

### ContactImport {#qml-contactimport}

[`crates/sioul-app/qml/ContactImport.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ContactImport.qml) · based on [`SafeDialog`](#qml-safedialog)

Contacts imported from a file (wave D, contactimport.rs), in one window, three steps: what the file holds and how it was read (its encoding, the separator of a CSV file, which can be changed, each limit reached said in a sentence; for a CSV file, which column is what: each column offered a field or "leave out", guessed from its heading and shown with its first values, the whole kept under a name if you wish, at Import); where the cards go (an address book that can be written, or a new one) with groups added to every new card, the title moved into its field where it cannot be anything but a title, numbers written in their international form; then the count before anything is written: new cards, those already here (the same identifier, or the same name with an address or a number) left as they are, each listed with what the file would add, added only when "Complete them with what the file adds" is ticked (review F14). Import is one batch with its progress, undone as a whole. The file is read on this device alone; nothing is sent anywhere.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `readonly property var state: …`: The import's step (`contactsImport`): \{step, line, kind, name, columns, fields, books, homes, broken, kept, export, more, count\}.
- `property var read: …`: What was read (the first step), kept while the plan is asked.
- `property var fields: []`: Each column's field, as chosen.
- `property bool edited: true`: Something changed since the count was asked: it is asked again before Import.
- `property var completeAlso: []`: The cards here under another name to complete all the same, by file, ticked one by one (review V5).
- `property bool keepListed: false`: The file's own groups that a list reads, kept on its new cards (off at first, review V6).
- `readonly property var separators: [";", ",", "\t"]`: The separators a CSV file can be read with.

**Functions**

- `function follow()`: Shown when a step comes; closed when the import is.
- `function asked()`: What the import asks, for its plan.
- `function count()`
- `function reveal(name)`: A part of the window brought into sight by its objectName (the pictures' steps).

### ContactMap {#qml-contactmap}

[`crates/sioul-app/qml/ContactMap.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ContactMap.qml) · based on [`MapView`](https://doc.qt.io/qt-6/qml-qtlocation-mapview.html)

OpenStreetMap, with a pin for each place given; a click on a pin says whose it is. Tiles come from the server set in the Contacts settings (OpenStreetMap's by default), asked by name (Sioul and its site), only for what is in view, never ahead (no prefetching: the tile policy forbids it), and kept by Qt's cache; Qt's own lookup of map providers is turned off. Still (`still`), it is a small map that neither pans nor zooms: an event's place ([EventCard.qml](#qml-eventcard)). Its attribution in its corner, a tap opening the licence's page.

**Required properties (whoever makes it must give them)**

- `required property var theme`

**Properties**

- `property string tiles: "https://tile.openstreetmap.org/"`: "https://tile.openstreetmap.org/".
- `property var pins: []`: \[\{ key, name, address, lat, lon \}].
- `property string chosen: ""`
- `property bool still: false`: A small map of one place: neither panned nor zoomed, at `zoomOne`.
- `property real zoomOne: 15`
- `property string attribution: "© OpenStreetMap contributors"`: OpenStreetMap's contributors, as their licence asks, in your language.

**Signals**

- `signal pinClicked(string key)`

**Functions**

- `function fit()`: Every pin in view: the map centred on them, as close as they allow.

### ContactSelection {#qml-contactselection}

[`crates/sioul-app/qml/ContactSelection.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ContactSelection.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

The Contacts page's selection bar (wave D): how many are selected, "Select the 132 shown", none, then what to do with them: move to an address book, add to a group or take out of one, move the title into its field, delete. Each asks first, in its dialog, how many it will change and why some cannot (`contactsBatchPlan`): a move says who sees the book it fills; the title's move lists every card with its own box, ticked only where the word cannot be anything but a title (review F18). Runs off the window's thread with its progress and a Stop (`contactsBatch`); ends by naming what it could not do, card by card, and is undone as a whole from the status line, or for thirty days from Contacts ⚙ ▸ Address books. On a phone (`compact`), one row: the count is a box that selects the ones shown, or none once they all are, then "With them…" and "Done"; the two buttons it stands for would not leave room for the others on that row.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var keys: []`: The keys selected (file paths).
- `property int shownCount: 0`: How many the filters show.
- `property var books: []`: The writable address books, to move to: \[\{place, name\}].
- `property var groups: []`: The groups in use, to choose from.
- `property bool compact: false`: A phone's width (the window's `compact`): the bar in one row.
- `readonly property bool allShown: …`: Every card shown is ticked (the selection keeps only cards in sight: [ContactsPage.qml](#qml-contactspage)).
- `readonly property var batch: …`: The batch running or last ended (`contactsBatch`): \{running, done, total, line, failed\}.
- `property bool wasRunning: false`

**Signals**

- `signal selectShown`
- `signal selectNone`
- `signal finished`
- `signal ended`: A batch ended: the cards it moved or deleted are no longer where the selection named them.

**Functions**

- `function act(action)`: The dialog of an action opened ("move", "group-add", "group-remove", "title", "delete").

### ContractsSection {#qml-contractssection}

[`crates/sioul-app/qml/ContractsSection.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ContractsSection.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Contracts and subscriptions, on the Budgets page: what you are bound to, each with when it renews and the last day to stop it, in words; the recurring payments that have no contract yet, one click from being one; stopping one: its own cancel page, or the letter drafted. No offers.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property var shown: …`
- `property string problem: ""`
- `property alias dialog: contractDialog`

**Functions**

- `function reload()`
- `function start(prefill)`: A contract to say, from a mail or a payment.
- `function open(id)`

### CopyText {#qml-copytext}

[`crates/sioul-app/qml/CopyText.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/CopyText.qml) · based on `TextEdit`

A value a card shows, which you can select and copy: a name, an email address, a phone number, a postal address, a web address, an account number as the screen masks it, a date, an amount, a reference, or any words (`kind`). Grown from the mail reader's sender ([PersonText.qml](#qml-persontext), which is this with the kind "person").

The words select with the mouse, and with a long press on a phone; the system's copy keys copy the selection, or the whole value when nothing is selected. A right click, a long press or the menu key (Shift+F10 too) opens a menu of copies that fits the kind: - every kind: Copy, the value as it is written; - a phone number: as written, and in the international format (+33…); - a postal address: on one line, and as a block of lines; - a person: the name, the address, and "Name &lt;address>"; - a part selected: the selection. A small copy button shows after the words while the pointer is on them or they have the keyboard's focus, where the card leaves room beside them (`copyButton`, `buttonShown`). What was copied is said in the status line ("Copied."), never in a dialog.

An account number is copied as the screen shows it, masked: its `value` is never read, so a card cannot copy more than it displays.

Light enough to stand for a label in any card: one object until its menu or its button is first asked for (each made then, once), so that a card's object budget (tst_cards.qml) counts it as the label it replaces. What the words say stays plain text: a "&lt;" opens no tag.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend: its words (`text`, `textWith`), the clipboard (`copyText`) and the status line (`status`).
- `required property var theme`

**Properties**

- `property string kind: "plain"`: What the words are: "plain", "name", "email", "phone", "address", "url", "account" (masked), "date", "amount", "reference" or "person".
- `property string value: ""`: What Copy puts on the clipboard when it is not the words shown ("" for the words themselves). Never read for an account: the words are copied.
- `property string name: ""`: A person: their name ("" for none) and their address ("" for none).
- `property string address: ""`
- `property string region: …`: The country a phone number without its country code is from ("FR", "US"…): the system's own unless the card knows better.
- `property bool copyButton: true`: The copy button at the words' end, on hover or focus; off where the card has no room.
- `property real widest: Number.MAX_VALUE`: The longest it may be: beyond, it is cut (`clip`) and selecting scrolls it.
- `readonly property string copied: …`: What Copy puts on the clipboard: the words shown for an account, else the value or the words.
- `readonly property string both: …`: A person's "Name &lt;address>", as a mail program writes it; the address alone without a name. A name holding a comma, a dot or another of RFC 5322's specials is quoted, its quotes and backslashes escaped: "Doe, Jane" &lt;jane@example.org> is one person, pasted anywhere (review S9).
- `readonly property string worldwide: …`: A phone number in the international format, "" when it cannot be known.
- `readonly property string oneLine: …`: A postal address on one line, and as a block of lines.
- `readonly property string block: …`
- `property SioulMenu menu: null`: The menu of copies and the copy button, each made the first time it is asked for.
- `property Item button: null`
- `readonly property bool buttonShown: …`: Shown on hover or focus, where the words leave it room: never over them.

**Functions**

- `function quoted(name)`
- `function international(number, region)`: A phone number in the international format (E.164: "+", the country's code, then the number without the 0 a country dials before it at home): "06 12 34 56 78" in France is "+33612345678", "(555) 010-0199" in the United States "+15550100199". A number written with "+" or "00" keeps its own country; one without is read as `region`'s. "" for what cannot be known: a short number (a service's), a country Sioul does not know, letters.
- `function addressLines(address)`: A postal address's lines: those it is written on, else its parts between commas.
- `function addressLine(address)`
- `function addressBlock(address)`
- `function copy(words)`: The words on the clipboard, said in the status line; where the system refuses them, they are selected, to copy by hand.
- `function menuAt(x, y, byKeys)`: The menu of copies, at the point pressed; from the keyboard, its first line chosen.
- `function firstShown()`: The menu's first line shown.

### CrashCard {#qml-crashcard}

[`crates/sioul-app/qml/CrashCard.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/CrashCard.qml) · based on [`Panel`](#qml-panel)

On the Porch, once: Sioul stopped last time, and where its report is (crash.rs; [docs/crash-log.md](crash-log.md)). The report's place can be selected and copied; Copy puts the whole report on the clipboard, for a bug report; Open shows it in the system's text viewer. The ✕ puts the card away: it is not named again. Calm: no red, no count, nothing to do.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words, the report, the clipboard.

**Properties**

- `property var report: null`: The report, as `crashReport` gives it: \{path, url, text\}; null when none is named.
- `property bool copied: false`: Copy said done, until the card goes.

**Functions**

- `function reload()`
- `function seen()`

### DatedCard {#qml-datedcard}

[`crates/sioul-app/qml/DatedCard.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/DatedCard.qml) · based on [`CardFrame`](#qml-cardframe)

A date asked's card, where you are (the unified agenda, part 4): a letter's (its date asked, its appointment), a contract's last day to give notice, a paper's last valid day, a planned payment, an invoice you issued, a prescription's dates. Read by its kind and key (`datedCard(kind, key)`), in the words its own page says; its mark filled within seven days. Edit opens that thing's own form: a letter's dates while it has neither its task nor its event (then theirs), the paper's, the contract's, the budget line's; an invoice is its own record, said so; a prescription's form is Health's. Its own actions beside: See the scan, its task, Into the agenda, Done; Plan the renewal; Paid; Fetched today.

**Required properties (whoever makes it must give them)**

- `required property var window`

**Properties**

- `property string kind: ""`: Its kind as `dated::Kind` writes it ("letter", "notice"…) and its key.
- `property string key: ""`
- `property var shown: null`: What `datedCard` read: \{there, kind, key, title, mark, when, filled, lines, edit, item, …\}.
- `readonly property bool there: …`
- `property string problem: ""`
- `readonly property string thing: …`: What it is, by its address, for its ties: "" for a date that is no thing of its own.

**Functions**

- `function read()`
- `function written(problem)`: Written: read again, and the agenda's marks follow.
- `function edit()`

### DayHead {#qml-dayhead}

[`crates/sioul-app/qml/DayHead.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/DayHead.qml) · based on [`RowLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-rowlayout.html)

A day's whole-day things on one line, as a phone's Day draws them above its hours (`AgendaPage`'s head line): the first one by its title and "2 more"; a date asked first in its day (`timeline::days`), with its diamond, filled within seven days, and its words ("CAF form · Date asked · four days left", `WeekPlanning.datedWords`), as the computer's Day says it (the unified agenda, part 4, later 2). A tap opens the first one (`opened`).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var planning`: The agenda's timeline, whose words a date asked takes (`datedWords`).

**Properties**

- `property var chips: []`: The day's head, as `days` gives it: each \{item, when, …\}.
- `readonly property var firstDated: …`: The first, when it is a date asked.

**Signals**

- `signal opened()`

### DayReview {#qml-dayreview}

[`crates/sioul-app/qml/DayReview.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/DayReview.qml) · based on [`SafeDialog`](#qml-safedialog)

The end of the work day, or of the whole day before sleep ([docs/reviews.md](reviews.md)). First, in words, how the day started and what the plan did with it; for the night, the end of work as said then, tomorrow's first step and what the day asked and gave, never a number. Then how the day felt, its mix, a note in Markdown: each answer optional, and closing without any is as plain as with. "Work done for today" closes it as the Tasks button of that name always did, and the screen after it says where everything went; "Not now" changes nothing. The notes of the last days, folded, in the words said then: no count, no streak, no calendar. Made the first time it is asked for ([main.qml](#qml-main)).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property var view: null`: The sheet's view (`reviews::view`): kind, date, title, lines, balance, the answers given, back.
- `property string felt: ""`: The answers being given: "" for none.
- `property string mix: ""`
- `property bool previewing: false`
- `property bool backShown: false`

**Functions**

- `function show(kind)`: "work" or "night": the sheet for it, with the answers already given, or those being given when it was left with "Not now" the same day; or a notice's press for a day ("work:2026-10-14"), nothing once the day turned.
- `function closeIt()`: Kept for the day the sheet shows, though the day turned while it was open; the work day closed as "Done for today" closes it, its screen after.
- `function write(text)`: For the window's pictures: a note written, the sheet as an image.
- `function grab(path)`

### DayReviewLine {#qml-dayreviewline}

[`crates/sioul-app/qml/DayReviewLine.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/DayReviewLine.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Under a day on the Health page ([docs/reviews.md](reviews.md)): how the day went, in the words said then, and its notes; today, in the evening and during the night, "Close the day", which opens its review ([DayReview.qml](#qml-dayreview)). Read only for the days before. Nothing at all when nothing was said: no gap, no mark.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property string date: ""`: The day shown ("2026-10-06").
- `property var shown: null`: `reviews::line`: said, words, memos, close, button.

**Functions**

- `function reload()`

### Description {#qml-description}

[`crates/sioul-app/qml/Description.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/Description.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

The notes of a task or an event, read ([docs/tasks.md](tasks.md)): their Markdown drawn in Rust (description::description_html), whoever wrote them, an invitation's sender too. HTML in them shows as words, no picture is drawn and nothing is fetched; a link opens in the browser (an address, in a new message), never in Sioul. Where a link leads is said under the notes before it opens: under the pointer on a computer, after a first tap on a touch screen, as in a message. Your own notes' checklist is ticked here ([docs/tasks.md](tasks.md), "Checklists"): a tap on a box ticks it or takes the tick away; its menu (a right click, a long press) says done, to do, or not needed this time.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).
- `required property var window`: The window ([main.qml](#qml-main)): an address opens a new message there.

**Properties**

- `property string markdown: ""`: The notes as written, in Markdown.
- `property var opener: url => Qt.openUrlExternally(url)`: How a web link opens: in the browser, never fetched by Sioul (a test puts its own).
- `property string pointed: ""`: The link under the pointer, or the one tapped once: said before it opens.
- `readonly property alias drawn: words.text`: What is drawn, for the window's tests.
- `property bool tickable: false`: The notes are yours to tick: each box of their checklist a link (`sioul-check:<line>`).
- `property int menuLine: -1`: The line of the box whose menu is open.
- `property bool converts: false`: An item can be made a task of its own; a step of the task the notes are of.
- `property bool steps: false`
- `readonly property real measure: …`: The longest line the notes are given, about 75 characters of their font: a card made wide ([CardEdge.qml](#qml-cardedge)) keeps its notes at a measure that reads.

**Signals**

- `signal check(int line, string state)`: An item of the checklist, by its line in the notes: "toggle", "done", "open" or "skipped".
- `signal convert(int line, string to)`: An item made a step ("step") or a task ("task"), by its line.

**Functions**

- `function follow(link)`: A link of the notes: the web, an address or a number, and nothing else. The first activation of a link not yet said says it; the next opens it.
- `function address(url)`: The address of a mailto: link, without what it asks to write.
- `function isBox(link)`: Whether a link is a box of your own checklist.
- `function boxMenu(link)`: A box's menu, when the press is on one.

### DeviceGrid {#qml-devicegrid}

[`crates/sioul-app/qml/DeviceGrid.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/DeviceGrid.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

What comes forward on each device at each time (Settings ▸ Devices; [docs/areas.md](areas.md), "What each device is for"): a cell per device and time, saying in words the areas that come forward there ("Work", "Admin · Leisure", "Nothing"). A cell opens three boxes, Work, Admin and Leisure, and "As its areas say", which puts back what the time brings, kept to what the device is for ([AreaFilter.qml](#qml-areafilter) lays them out); a cell you changed is drawn apart, in a frame. In a wide window the cells line up as one matrix, devices by times, under the times' names; in a narrow one (a phone's 412 points) each device says its cells in words, one line per time. A device whose Sioul is older says in their place that everything still comes there; one whose own settings say other cells (it does not share yours, or not yet) says under its cells that it follows those. Only the times your week has get a cell. Rust decides and words every cell (sioul-sync's device_table, device_grid); this lays them out and says what was ticked.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var rows: []`: The devices' rows (`share::devices`): each with its name, its id, `follows` (its Sioul follows what devices are for), `cells_older` (said in the cells' place when it does not), `cells_apart` (said under them when it follows its own) and `cells`, one per time of the week: \{time, title, work, admin, leisure, label, own, name\}.
- `property var times: []`: The names of the times the week has, in the cells' order.
- `property bool wide: false`: One matrix, devices by times; else each device's cells in words, a line per time.
- `property bool named: false`: Each device named above its lines (a narrow list of several devices).
- `property string help: ""`: What the "?" of a cell's boxes says.
- `readonly property int nameWidth: Math.floor(grid.width * 0.22)`: The width of the matrix's first column, the devices' names, and of a cell.
- `readonly property int cellWidth: …`

**Signals**

- `signal picked(string device, string time, string areas)`: A cell changed: the device's id, the time ("work", "meals"), and the areas as written: "work+leisure", "none" for nothing, "" as its areas say.

**Inline components (used inside this file)**

- `component Cell: Rectangle`: A cell: its words on a button that unfolds the three boxes.

### DevicesTab {#qml-devicestab}

[`crates/sioul-app/qml/DevicesTab.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/DevicesTab.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Settings ▸ Devices (« Appareils »; [docs/database.md](database.md), "Devices"): every device Sioul shares with, this one first, as the core words them (sioul-sync's device_table, the same rows `sioul devices` prints). Each card shows four things, nothing else: its name (and "This device"), what it is, how it is now (in use, or when it was last opened), and what it is for (three switches, nothing ticked being everything); on this phone, one line more while Android has not given an access, with its door. The rest is one step away, under the card's Details ([Fold.qml](#qml-fold)), closed until opened at every width, and left as it was on this device (`viewFlag`, never shared): Rename… (yours when you gave one) and What this device is (as in Settings ▸ This device); when it last opened (while in use), last shared, its Sioul, the parts it shares (read only for another device: a part is switched on where its data lands); a phone's own number (yours when you gave one, else the one Android gives: "Change the number…"); in a narrow window its cells by time; a phone's own sections; last, for another device, Count it again, Forget, Forget it now, and Forget it and remove its files ([RemovalAsked.qml](#qml-removalasked)). In a wide window the four line up under their names, as a table; in a narrow one each field is under its name. With sharing off, this device alone. Design of 20 November 2026 (the card too long).

What a device is for is written into the shared settings, and each device then brings forward only that, at its hours ([docs/areas.md](areas.md), "What each device is for"). Under the devices, the grid says what comes forward on each at each of the five times ([DeviceGrid.qml](#qml-devicegrid)): in a wide window one matrix, devices by times; in a narrow one each card's Details say its cells in words, a line per time. A cell opens three boxes and "As its areas say"; one you changed is framed. Then one sentence for now on this device, one for the areas no device is for, and what a device's areas never keep back.

A phone's Details hold its own sections ([PhoneCard.qml](#qml-phonecard)): its calls, set from any device; on the phone itself, what Android must allow, Android's restricted settings, and what the tab "This phone" held (design of 18 November 2026). Each section folds at every width, made once opened. A door (`reveal`) opens the card's Details and the section it leads to, and the page scrolls to it once laid out (`shown`).

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var kindRow: null`: The setting of what this device is (`device_kind`), as the settings' rows give it; none while they are not read.
- `property var view: …`: What the core says: \{ on, why, stays, rows, grid, calls \} (`share::devices`): `calls`, each phone's section Calls by its id (`calls_line::view`).
- `readonly property var calls: tab.view.calls || ({})`
- `property var own: ({ phone: false })`: What this phone says of itself, on the phone (`phonecard::view`): \{phone, allow, restricted\}.
- `readonly property var rows: tab.view.rows || []`
- `property var ids: []`: The devices' ids, in the table's order when a device last came or went: changed only then, never by a rename, so that a reload keeps each card (its folds opened, its sections) instead of making them again.
- `readonly property string callsDoor: …`: The phone card a door lands in, by its part ("calls", "apps"): this device's when it is a phone, else the first phone's (`reveal`); this phone's own ("here", "allow"), on a phone alone.
- `readonly property string appsDoor: …`
- `readonly property string hereDoor: …`
- `property int lists: 0`: How many apps, conversations and sites have times of their own (`appNotesSetup`).
- `property string doorSaid: ""`: A door that found no card to land in, in a line (`reveal`); "" otherwise.
- `readonly property var grid: …`: What is said around the cells: the times' names, now on this device, the areas no device is for, what is never kept back (`device_grid::Grid`).
- `property string problem: ""`
- `readonly property bool wide: tab.width >= 900`: Wide enough for a table: the four line up under their names, and the Details' fields side by side.
- `readonly property var shares: [0.25, 0.16, 0.29, 0.30]`: Each column's share of the width: the device, what it is, now, what it is for. The others are read in Details, each under its name.
- `readonly property var titles: …`
- `readonly property int pad: 12`
- `readonly property int between: 10`
- `readonly property int quarter: …`: A field's width among the Details' four, in a wide window.
- `property string renaming: ""`: The device being renamed (its id), and the one whose kind is being changed (this one).
- `property string nameDraft: ""`: The name being typed there, kept by the tab: anything else pressed in it reads the devices again and makes every card anew (the review of phase 1, R5), and the new card's field takes it back.
- `property string numbering: ""`: The phone whose number is being typed (its id), and what is typed, kept as the name is.
- `property string numberDraft: ""`
- `property bool kindOpen: false`
- `property string removing: ""`: "Remove its files" pressed for a device (its id): what goes and what stays, said first (\{text, live\}).
- `property var removal: ({ text: "", live: false })`
- `readonly property Asked devicesAsked: …`
- `readonly property bool viewKnown: devicesAsked.known`
- `property string revealWaiting: ""`: A door asked before the devices came (`reveal`).
- `readonly property Asked appsAsked: …`

**Signals**

- `signal save(string key, var value, var shown)`: This device's kind changed: saved as any setting ([ParametersPage.qml](#qml-parameterspage)).
- `signal sharingAsked`: Sharing asked for: where this device's parts are switched.
- `signal storeAsked`: Settings ▸ Sealing ([StorePage.qml](#qml-storepage)), from this device's card.
- `signal shown(var item)`: A part a door opened, laid out: to be brought into view ([ParametersPage.qml](#qml-parameterspage) scrolls to it).

**Functions**

- `function col(index)`: A column's width in the table.
- `function flag(name)`: How this window left a card, kept on this device between starts ("devices-details.&lt;id>": its Details open; `viewFlag`, the window's own state, never shared).
- `function setFlag(name, on)`
- `function reload()`: The devices again: every 20 seconds while shown, after each change. Never Android's accesses nor the phone's stars (review of `phones`, L12): those when the tab shows or the window comes back (`reloadAll`), and in answer to what is asked of them. Made off the window's thread ([Asked.qml](#qml-asked), issue #4): the devices are read from the sharing's sealed folder; the tab shows at once, the cards when they come.
- `function reloadAll()`: Everything the tab shows: what this device says of itself first (the cards are made knowing it), the devices, the apps with times of their own.
- `function reveal(asked)`: A door's part in view ([ParametersPage.qml](#qml-parameterspage): "devices.calls", "devices.apps", "devices.here"; a card's line of missing accesses: "allow"): the card it lands in, its Details opened, that section unfolded, and brought into view once laid out (`shown`); for "here", this phone's own sections. None without such a card.
- `function detailsOf(id)`: A device's card by its id, its Details opened (and made, if they were not); none when it is not listed.
- `function cardOf(item, id)`
- `function doorOf(fits)`: The device whose card a door lands in: this one when it fits, else the first that does.
- `function say(id, field, value)`
- `function askRemoval(id)`

**Inline components (used inside this file)**

- `component Field: ColumnLayout`: A field of a device in sight: in the table, a cell under its column's title; in a card, its name above it. What is declared inside comes under its words.
- `component Detail: ColumnLayout`: A field of a device's Details: its name above it, at every width; in a wide window four side by side, each a quarter of the card. None while it says nothing.

### DialogFoot {#qml-dialogfoot}

[`crates/sioul-app/qml/DialogFoot.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/DialogFoot.qml) · based on [`Pane`](https://doc.qt.io/qt-6/qml-qtquick-controls-pane.html)

The one foot of a dialog ([docs/qt-quick.md](qt-quick.md), "The look of each kind of thing", rule 15): what removes or sets aside at the left (Remove, Not today), written inside it; Cancel, then the main action, at the right, in that order on every system (Qt's DialogButtonBox orders them as each system does, and the dialogs changed order from one to the next). The main action is the one button filled with the accent, and its words say what it does (Save, Send, Add a calendar), never "OK". Too narrow for one line (a phone), what is at the left goes on a line above, at the left still.

footer: DialogFoot \{ sioul: form.sioul theme: form.theme mainText: form.sioul.text("ui-save") onAccepted: form.save()      // the page closes the dialog when it is done onRejected: form.close()

Button \{ text: form.sioul.text("health-remove"); onClicked: … \} \}

Unlike a DialogButtonBox given as the footer, it never closes the dialog by itself: a save that fails keeps the form, and says why, open.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property string mainText: ""`: The main action's words: what it does. None: no main action (a dialog that only informs).
- `property bool mainEnabled: true`: The main action can be taken now.
- `property string cancelText: foot.sioul.text("ui-cancel")`: Cancel's words: "Cancel" unless a dialog has better ones ("Close", once nothing is left to cancel).
- `property bool cancels: true`: A Cancel at all.
- `default property alias aside: asideRow.data`: What removes or sets aside, at the left.
- `readonly property alias mainButton: mainButton`: The two at the right, for a page's tests and pictures.
- `readonly property alias cancelButton: cancelButton`
- `readonly property bool stacked: …`: Too narrow for one line: what is at the left goes above.

**Signals**

- `signal accepted`: The main action.
- `signal rejected`: Cancel.

### DialogHead {#qml-dialoghead}

[`crates/sioul-app/qml/DialogHead.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/DialogHead.qml) · based on [`RowLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-rowlayout.html)

The head of an object's card shown as a dialog (a bookmark's, a supply's, how someone reaches you): its title, and the card's ✕ at the top right ([CardClose.qml](#qml-cardclose)), so that its foot holds the thing's own actions only, and none at all when it has none. Escape and a phone's Back close the dialog as before ([SafeDialog.qml](#qml-safedialog)).

header: DialogHead \{ sioul: card.sioul theme: card.theme title: card.title onCloseAsked: card.close() \}

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property string title: ""`: The dialog's title, as plain text.
- `property bool closes: true`: The ✕ shown: a card not yet made (a new supply's form) keeps Cancel in its foot instead.

**Signals**

- `signal closeAsked`: The ✕ pressed.

### Directions {#qml-directions}

[`crates/sioul-app/qml/Directions.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/Directions.qml) · based on [`QtObject`](https://doc.qt.io/qt-6/qml-qtqml-qtobject.html)

The way to a place, one helper for every card that offers Directions (an event's place, 5 November 2026; a contact's postal address, 6 November 2026): a `geo:` link (RFC 5870), with its point when one is known, else its words; opened by the app this system has for such links, asked at each press and never assumed (`geoHandler`: Linux's default handler, Windows' URL protocol, macOS's LaunchServices; on Android, an intent that resolves); else a page: Apple's maps on macOS, OpenStreetMap's directions elsewhere. Nothing is fetched here, and no address leaves the device but to the app or the page you open.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend: `geoHandler`.

**Properties**

- `property var opener: url => Qt.openUrlExternally(url)`: How an address is opened (the tests watch it): Qt's own, false when nothing took it.

**Functions**

- `function uris(point, place, os)`: The links to `place` for `os` (Qt.platform.os): \{geo, page\}; `point` (\{lat, lon\}) when its place is known, else null.
- `function open(point, place, os)`: Directions pressed: the `geo:` link when this system has an app for it, else the page. `point`: \{lat, lon\}, or anything else when not known. What was opened, "" for no place.

### DoseMark {#qml-dosemark}

[`crates/sioul-app/qml/DoseMark.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/DoseMark.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

A dose's mark on the agenda (the unified agenda, §8.2), by what is known of it: a muted ring before its time, a ring once its time has come, a warm ring to check, filled once taken, dotted while it is being read; a short tick on a day to come. Never a medicine's name, never "not taken": what the device cannot know is said as a doubt ([WeekPlanning.qml](#qml-weekplanning)'s `doseState`).

**Required properties (whoever makes it must give them)**

- `required property var theme`

**Properties**

- `property string known: "reading"`: "ahead", "reading", "not-come", "come", "check", "taken".

### DoubtLine {#qml-doubtline}

[`crates/sioul-app/qml/DoubtLine.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/DoubtLine.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Under a dose not answered here: why Sioul cannot tell whether it was taken (never "not taken"), or the answers your devices gave that differ; and for each device the doubt names, "This device is off" ([docs/health.md](health.md), "Knowing"): said off, it is not counted until it says anything newer. It never answers the dose for you. Warm, never red.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property string doubt: ""`: The sentence; "" when the dose is known.
- `property var offs: []`: \[\{id, label\}]: a button each.

**Signals**

- `signal saidOff()`: A device said off: the page reads the doses again.

### DownloadCard {#qml-downloadcard}

[`crates/sioul-app/qml/DownloadCard.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/DownloadCard.qml) · based on [`SafeDialog`](#qml-safedialog)

The question a file a site offers asks, over the site or over the pop-up that offered it ([docs/sites.md](sites.md), "Downloads"). Headed in two sections. The file: its name in a field that can be changed (one plain file name, as Rust made it), its size when the site says it and the host it comes from, one calm line saying it waits in Sioul's own folder until a place is chosen and that Cancel deletes it, and a line of caution for a program. Where: the five places, one chosen (the one chosen last for this site first), each with a line saying where it goes or why it cannot take this file; they follow the name typed. A site that had a file refused, or offers several, gets a flat link to refuse every file from it until it is closed. Save and Cancel; Escape and a phone's back key are Cancel. By keyboard: Tab through it; the arrows move the choice among the places; Enter on a place chooses it and saves; Enter on Cancel cancels. What the card shows is `downloadOffer`'s (downloads::OfferView); what is pressed goes to its page ([SiteDownloads.qml](#qml-sitedownloads)). Words from the site (the name, the host) are drawn as plain text, already cut short by Rust; a problem is announced to a screen reader.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var offer: …`: What `downloadOffer` says of the file.
- `property bool canRefuseSite: false`: Whether the link to refuse every file from this site shows.
- `property var radios: ({})`: Each place's button by its id, as the rows made them (for the arrows).
- `property string place: "downloads"`: The place chosen here: "downloads", "folder", "notes", "papers", "letters".
- `property string problem: ""`: Why the file could not start, from its page; "" none.
- `property bool answered: false`: Answered (Save or Cancel): closing then says nothing more.

**Signals**

- `signal saved(string place, string name)`: Save pressed: the place, and the name in the field.
- `signal cancelled()`: Cancel, Escape, a phone's back key: nothing saved.
- `signal siteRefused()`: "Refuse every file from this site".
- `signal renamed(string name)`: The name in the field changed, by you.

**Functions**

- `function ask(offer, problem, canRefuseSite)`: The question for one file; `problem`, why its last place refused it ("" none).
- `function update(offer)`: What the places can take for the name typed: the choice kept while it can take it.
- `function refocus()`: The keys back in the card, its name's field first (the system's "Save as" window closed).
- `function say(problem)`: A problem shown under the places, and said to a screen reader.
- `function moveChoice(step)`: The arrows: the next place that can take the file, chosen and focused.
- `function save()`: Save: a name is needed; the page closes the card once the place is taken.
- `function done()`: Closed by its page once answered: nothing more said.
- `function cancel()`

### DropDown {#qml-dropdown}

[`crates/sioul-app/qml/DropDown.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/DropDown.qml) · based on `T.Button`

A button that opens a list to choose a value from, drawn as the window's one drop-down ([docs/qt-quick.md](qt-quick.md), "The look of each kind of thing", rule 2): a PlainComboBox's closed box, the field's fill and its firmer `edge` (2 points of the `focusEdge` with the focus), the value at the left and the ⇕ at the right, so that a choice of a value looks the same whether Qt's ComboBox or a list of the page's own opens under it (the filter by area, by topic). "▾" after words is for a button that opens a menu of actions ("New ▾"), never for a value. Its words are plain text, cut with "…" when the box is narrower than they are; a screen reader hears a combo box, by `Accessible.name`, or by its value, and the keys that open a combo box open it (Space, Return, Enter, Down, Alt+Down).

DropDown \{ theme: page.theme text: page.theme.plain(chosen.name) Accessible.name: page.sioul.textWith("topic-filter-name", "topic", chosen.name) onClicked: list.open() \}

**Required properties (whoever makes it must give them)**

- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

### EditingShortcut {#qml-editingshortcut}

[`crates/sioul-app/qml/EditingShortcut.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/EditingShortcut.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

A shortcut of Sioul's own on one of the editing keys (Copy, Cut, Paste, Select all: a card's paste of a picture, [CodeScan.qml](#qml-codescan); a PDF's copy of its selection, [PdfView.qml](#qml-pdfview)). It acts only while it is shown and no field has the keyboard: a field or a text area with the focus keeps the key, read only or not. Qt's own fields keep Ctrl+C, Ctrl+X and Ctrl+V from a window's shortcuts while they can be typed in, but a read-only field (a recovery code shown to be copied) lets them through, and a shortcut enabled there took Ctrl+C from it. No shortcut of the window holds an editing key any other way ([docs/qt-quick.md](qt-quick.md), "The editing keys").

**Properties**

- `property bool wanted: true`: Whether the shortcut is wanted now, as a Shortcut's `enabled` says it.
- `property var sequences: []`
- `readonly property var focused: editing.Window.activeFocusItem`: A field or a text area holds the keyboard: anything with a cursor that pastes.
- `readonly property bool fieldHasKeys: …`

**Signals**

- `signal activated`

### EventCard {#qml-eventcard}

[`crates/sioul-app/qml/EventCard.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/EventCard.qml) · based on [`CardFrame`](#qml-cardframe)

An appointment's card, where you are (the unified agenda, part 3): read from its own file by its reference (`eventCard(key, start)`), whatever page opened it. Its time and the time kept around it, its place, with its map and the way there on a press (nothing is asked of a server before), its own status (chosen here when it is yours) and your answer to an invitation, its calendar and "repeats", its reminder, its notes with their list, the people it names and their answers, what prepares it (part D's pairing), what it is tied to. Edit opens its form; Delete asks this time or every time, never for a meeting with others; "Make it a task" and back. A time block of a task known here says the task it is, and opens it. Gone, or its deletion waiting for "Undo": it says so, and offers nothing.

**Required properties (whoever makes it must give them)**

- `required property var window`

**Properties**

- `property string key: ""`: Its file and the time asked (Unix seconds); 0: the next time it comes.
- `property real start: 0`
- `property var event: null`: What `eventCard` read: \{id, key, uid, start, end, summary, when, before, after, location, categories, calendar, color, recurring, cancelled, tentative, read_only, with_others, task, list, notes, organizer, attendees, why\}.
- `readonly property bool there: …`
- `readonly property bool isTask: …`
- `readonly property bool narrow: card.width < 480`
- `property var reminder: ({})`: When it is reminded, and its own choice: \{line, remind, writable\}.
- `readonly property var reminds: …`
- `property bool moreShown: false`
- `property string converting: ""`: The event being made a task, asked about first.
- `property var point: null`: Its map, once Map was pressed: \{lat, lon\} found, "asking", "missing", or "" not asked.
- `property string mapState: ""`
- `property string mapSaid: ""`: "To draw the map, the address goes to OpenStreetMap's servers.", the first time only.
- `readonly property Directions way: …`: The way there ([Directions.qml](#qml-directions), shared with a contact's addresses).
- `property string statusAsked: ""`: The status a meeting you organize waits for, while who hears of it is asked.
- `property bool deleteOnlyThis: false`: Which times a deletion that tells its guests waits for, while it is asked.
- `readonly property var statuses: ["confirmed", "tentative", "cancelled"]`: Its own status (`STATUS`), chosen here for an event you may write.
- `readonly property string status: …`
- `readonly property bool statusChosen: …`
- `readonly property var source: …`: The open event, as what new things are tied to.
- `readonly property bool canBeTask: …`: An event of your own that could be a task instead: not a task's time already, not a meeting with others (others expect you there), not read only.
- `readonly property string invitation: …`: The message that brought its invitation, while it is in your mail (`invitationOf`); "" for none.
- `readonly property var refused: …`: Its line among what did not reach its server, read with the event; null when it has none. (A page's stand-in for Sioul without it: none.)

**Functions**

- `function showMap()`: Map pressed: its point from its own GEO or the places kept, else asked of OpenStreetMap's geocoder once (`locatePlace`); the map drawn when it is known.
- `function readPoint(ask)`: Its point as known now; `ask`: asked of the geocoder when it is not.
- `function directionsOf(point, place, os)`: The way there, for `os` (Qt.platform.os): \{geo, page\} (`Directions.uris`).
- `function directions()`: Directions pressed: its point when known (its GEO, the places kept), else its words (`Directions.open`).
- `function setStatus(status)`: Its own status set ("confirmed", "tentative", "cancelled"), by its own writer; for a meeting you organize, who hears of it said first (`statusSaid`), Save or Cancel.
- `function setStatusNow(status)`
- `function read()`
- `function readReminder()`
- `function said(problem)`: A writer's answer, said in the status line when something stops it.
- `function tick(line, state)`: A box of its notes ticked: a task's shown at once and written off the window's thread (`tickItem`, [docs/tasks.md](tasks.md), "Checklists"); an event's through its own writer (`checkItem`).
- `function take(who)`: Who takes a child's event (several agendas, part 3): "me", "other", "accept", "decline".
- `function childAnswers(info)`: What you may answer of a child's event, by where its asking stands.
- `function changeKind()`: A task made an appointment (the event form, its block's time), or an appointment made a task.
- `function toTask(key)`
- `function askDelete()`: Deleted: a repeating one asks this time or every time; a single one goes at once; a meeting you organize then says first who hears of it (`deleteSaid`).
- `function chosenDelete(onlyThis)`
- `function deleteNow(onlyThis)`
- `function edit()`

### ExceptionCard {#qml-exceptioncard}

[`crates/sioul-app/qml/ExceptionCard.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ExceptionCard.qml) · based on [`SafeDialog`](#qml-safedialog)

One exception of What reaches you, added or changed ([ReachesTab.qml](#qml-reachestab); the redesign of 24 November 2026, [docs/attention.md](attention.md) "The page"): four headed drop-downs, What, From whom, Where and When it reaches you, the first three starting at "anything", "anyone" and "every device". "A person…" opens a field that finds them by name in your address books; "Your own times…" alone opens the nine moments, each with its drop-down. The choices of the first three come from the page (`choices`, reaches.rs's `card`); those of When, for what is chosen, from the backend (`reachesAct("offered")`). Saved through `reachesAct("save")`, the exception before it given too when it is changed; a save that fails keeps the card open and says why ([DialogFoot.qml](#qml-dialogfoot): Cancel, then the main action, at the right).

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var choices: ({ what: [], whom: [], where: [] })`: The page's choices for What, From whom and Where: each \[\{value, label, search?\}].
- `property var old: null`: The exception changed, as the page lists it (its store with it); null for a new one.
- `property var what: null`: What is chosen, each a value as the core reads it (sioul_core::exceptions).
- `property var whom: null`
- `property var where: null`
- `property var when: null`
- `property var offered: ({ when: [], own: false, moments: [] })`: When's choices for what is chosen: \{when: \[\{value, label, cells\}], own, moments: \[\{column, label, levels\}]\}.
- `property bool ownChosen: false`: "Your own times…" chosen: a level per moment, W A L M S P F Y D.
- `property var cells: []`
- `property bool searching: false`: "A person…" chosen and nobody found yet: the field shows.
- `property var found: []`
- `property string problem: ""`
- `readonly property bool narrow: card.width < 480`: Narrow (a phone): each moment's drop-down under its name.

**Signals**

- `signal saved`: Saved: the page reads itself again.

**Functions**

- `function same(a, b)`: Two values the same (the core writes each in one order).
- `function indexIn(list, value)`: A value's place among `list`'s choices; -1 when none.
- `function edit(exception, start)`: `exception`, as the page lists it, to change; or a new one, from `start` (a cell of What comes when) or from the first choices.
- `function refresh()`: When's choices read again for what is chosen; the choice kept when it is still offered. Changing an exception, its own When comes among them even where the card could not offer it (a phone's table set cell by cell), so that saving it as it was writes nothing.
- `function takeEnter(event)`: Enter takes the card's main action (a drop-down open takes it to choose); in the field of a name, the one person found.
- `function chooseOwn()`: "Your own times…" chosen: each moment starts as the pattern chosen before says, else its first level.
- `function find(text)`: People of your address books by name, for "A person…".
- `function save()`

**Inline components (used inside this file)**

- `component Head: Label`: A heading over each choice: what it chooses.

### ExtensionLog {#qml-extensionlog}

[`crates/sioul-app/qml/ExtensionLog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ExtensionLog.qml) · based on [`SafeDialog`](#qml-safedialog)

An extension's Details… ([docs/extensions.md](extensions.md), "Its log"): the last lines of its log on this device, the newest first (`extensions::log_json`), to read and to select, with Copy, on every device, a phone included. Sioul takes out of each line what it recognises as a password, a token, a cookie, a header's value or a web address's query, when the line is written and again when it is read here (`state::scrub`); the card asks for a look before sharing.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property string extension: ""`: The extension shown, and what the backend gave for it: \{title, lines\}.
- `property var view: ({ title: "", lines: [] })`
- `readonly property var lines: card.view.lines || []`
- `readonly property string text: card.lines.join("\n")`: The lines as one text, the newest first: what is shown and what Copy copies.

**Functions**

- `function show(id)`: Its log read now, then shown.

### ExtensionSignIn {#qml-extensionsignin}

[`crates/sioul-app/qml/ExtensionSignIn.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ExtensionSignIn.qml) · based on [`SafeDialog`](#qml-safedialog)

A credentials sign-in form, framed entirely by Sioul ([docs/extensions.md](extensions.md), "A credentials sign-in"): no text comes from the extension itself; the signed manifest's words alone show beside Sioul's, the extension's name and, where its publisher gave them, a field's label and a line of help under it (Planity's "iCal private link" and where Planity Pro shows it), each as plain text, chosen in Rust (`cred_label`, `Offer::fields`); else every field's label is Sioul's own fixed word for that kind. The password is masked. A plain dialog in Sioul's process on every device, with no web view. One sign-in at a time. Sign in hands the values back once (`extensionCredentials`); Cancel, and closing the form, hand nothing back; the backend clears the form (hide) when the wait ends or the extension is removed.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var asked: null`: What the backend asked: \{id, name, fields:\[\{kind, label, help, masked\}], french, make\}: `make` is \{url, label\} for a token's field, from the signed list alone (a page on one of the extension's own hosts), else null.
- `property var opener: url => Qt.openUrlExternally(url)`: How the page to make a token opens: in the system's browser, never in Sioul (a test puts its own).
- `property var typed: ({})`: The values typed, by field kind, gathered as each field changes.
- `property bool answered: false`: Handed back once: the values on Sign in, or "" when cancelled; the backend's clearing (hide) hands nothing back.

**Functions**

- `function show(what)`: Shown with what the backend asked.
- `function hide()`: Closed because the wait ended or the extension was removed: nothing handed back.
- `function record(kind, value)`: A field's value as it changes, kept by its kind until Sign in.
- `function sendIn()`: Sign in: the values handed back once, the form closed. A phone's keyboard may still hold the word being typed (its suggestion underlined, not yet in the field's text): it is committed first, and each field's text read as it is now, in the fields' order, not only as its last change said.
- `function cancel()`: Cancel, or a close that is not a deliberate Sign in: nothing handed back.
- `function makeToken()`: Where to make the token: its site's page in the system's browser. An https address the signed list gave, checked by Sioul when it was read.

### Face {#qml-face}

[`crates/sioul-app/qml/Face.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/Face.qml) · based on [`Rectangle`](https://doc.qt.io/qt-6/qml-qtquick-rectangle.html)

Who wrote, by their picture beside their row (the mail's lists, an open message, Texts: `faces`): the picture kept here, else their initials on a soft disc of a colour of their own. Three objects only, for a phone's long lists; a ring in the accent says the row waits to be read. Decorative: the row says who in words.

**Required properties (whoever makes it must give them)**

- `required property var theme`: The window's colours ([Theme.qml](#qml-theme)).

**Properties**

- `property string source: ""`: The picture's address (a file kept here, or on a sealed profile its bytes as a `data:image/…` URL, never a file in clear); "" for the initials.
- `property string name: ""`: Whose: their initials (two at most) and the disc's colour come from it.
- `property int size: 32`: Its side, in pixels.
- `property bool ring: false`: A ring in the accent: the row's dot (waits to be read).
- `readonly property string initials: …`: A word's first letter as a whole character, for words that begin with a letter: a phone number has none.
- `readonly property color discColour: …`: The same name, the same colour: one of the theme's tints.

### FeltRatings {#qml-feltratings}

[`crates/sioul-app/qml/FeltRatings.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/FeltRatings.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

How a task was, once done, if you want to say ([docs/research/capacity-budget.md](research/capacity-budget.md), criteria 6 and 7: rated after, the gap to the forecast learned): the four costs and the gain as tiles ([CostTiles.qml](#qml-costtiles)), what was foreseen a thin mark on each gauge. Only what you tap is kept as felt; the rest stays unsaid, never copied from the forecast (it would bring its bias back: dread is foreseen higher than it is felt). Never asked twice, never counted, never praised.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var forecast: ({})`: What was foreseen: \{cognitive, emotional, anxiety, body, gain\}, each 0 to 10 or null.
- `property var kept: null`: What was felt today, as kept so far; null before.
- `readonly property var names: …`: The four costs and the gain, by their names in a task's record.
- `readonly property bool said: …`: Whether anything was said of how it was.
- `readonly property alias tiles: tiles`: The tiles themselves (for the tests).
- `readonly property real naturalWidth: tiles.naturalWidth`: Its natural width, the tiles' ([CostTiles.qml](#qml-costtiles)).

**Signals**

- `signal given(var values)`: Today's five values to keep: the one just given, the others as kept so far.

**Functions**

- `function felt(name)`: What was said of one of them: 0 to 10, or null when unsaid.
- `function give(name, value)`: One of them said (a tile tapped): kept as felt, the others as they were.

### FocusPanel {#qml-focuspanel}

[`crates/sioul-app/qml/FocusPanel.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/FocusPanel.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

The focus session: a small panel that stays on top while you work in another window (a form, a letter): on a computer in a window of its own ([FocusWindow.qml](#qml-focuswindow)), on a phone over the main window's pages ([main.qml](#qml-main)), so that a phone's Sioul never has a second window ([docs/android.md](android.md), "One window"). A soft disc drains as the time chosen passes, in a neutral colour; there is no ticking and no sound. Two minutes before the end, the disc and a line say it is time to find a stopping point. At the end, nothing rings: "Keep going" or "Stop here, it counts". Stopping offers one line, "next time, start by…", kept with the task ([docs/tasks.md](tasks.md): time made visible, transitions as steps, a breadcrumb to come back to).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property bool inside: false`: Over the main window's pages (a phone): edged, as a card.
- `property var session: null`: The session, as the core keeps it (`focusSession`), parsed.
- `property real now: Date.now() / 1000`
- `property bool stopping: false`
- `readonly property bool openEnded: …`
- `readonly property real elapsed: …`
- `readonly property real remaining: …`
- `readonly property bool paused: …`
- `readonly property bool closing: …`
- `readonly property bool over: …`
- `readonly property real leftShare: …`: A slow fill, then a drain: the share of the time chosen still left.
- `property int moveEvery: 0`: The pause to move: minutes of focus between two (Health page), 0 when off; the focus counted at the last offer; offered now; taken now.
- `property real movedAt: 0`
- `property bool moving: false`
- `property bool breaking: false`
- `property real sessionStart: 0`
- `property alias face: face`: What the window shows, for the window's images.

**Signals**

- `signal closeDay()`: Stopped here, and the day closed: the main window says where everything went.
- `signal wantsFront()`: Time to move: brought to the front (its window raised).

**Functions**

- `function minutes(seconds)`
- `function line()`
- `function stop(done)`
- `function checkMove()`: Time to move: asked, never imposed. The session goes on until you pause it: something urgent may come first, and a pause missed must not stop the time counted. Unanswered, it stays asked; "Not now" asks again later.
- `function takeBreak()`: Paused for it: a line on where you stopped, for when you are back.
- `function notNow()`
- `function backFromMoving()`

### Fold {#qml-fold}

[`crates/sioul-app/qml/Fold.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/Fold.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

The one fold of the window ([docs/qt-quick.md](qt-quick.md), "The look of each kind of thing", rule 8): a line with its arrow before its words, "▸ More details" folded and "▾ More details" unfolded, the whole line reacting to a click, a tap, Space, Enter, or the Right and Left arrows; a screen reader hears a button by its name (`name`), checked while it is unfolded. Under the line, what it holds, one step in (the theme's `indent`, under its words), or in a section's frame (`framed`: a phone's card in Settings ▸ Devices), whose heading the line then is, in the heading's look. What it holds is made the first time it unfolds (a Loader inside: a page full of folds costs nothing until one opens) and kept when it folds again, so that what was typed there stays. Never folding (`folds: false`), it shows what it holds under its words, made at once.

Fold \{ Layout.fillWidth: true theme: page.theme title: page.sioul.text("ui-reasons")

ColumnLayout \{ … \}   // made when first unfolded \}

What it holds is one item (a column for several), written inside it: it is a Component, so its ids are seen inside it only; the page reaches it through `item` once it is made. A page that keeps whether it is unfolded (to fold it again for the next thing shown) either reaches `open` (an alias to it), or, when the fold is inside a component of its own, sets `controlled`, binds `open` and follows `toggled`.

**Required properties (whoever makes it must give them)**

- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property string title: ""`: Its words, fixed (a translation) or made plain.
- `property string name: fold.title`: What a screen reader says of its line: its words, unless something more is needed to tell it apart (a card's Details: "Details of Work desk").
- `property bool folds: true`: It folds; never folding, what it holds shows under its words.
- `property bool open: false`: Unfolded.
- `property bool controlled: false`: Its state is the page's: the page binds `open` and follows `toggled`, and the fold never sets `open` itself (a page that folds it again from elsewhere).
- `property bool framed: false`: What it holds in a section's frame, the line as that section's heading; else flat, one step in, under the line's words.
- `property int titleSize: 0`: The size of its line's words; 0: the heading's size when framed, else the window's own.
- `property bool made: false`: Opened once, or never folding: what it holds is made, and kept folded again. Set by the fold itself.
- `default property Component body`: What it holds, made the first time it unfolds.
- `readonly property alias item: holder.item`: What it holds once made, else null.
- `readonly property alias line: foldLine`: Its line, for a page that gives it the focus.
- `readonly property var shownIn: fold.Window.window`: The window it is shown in, for its font's size (a SioulWindow's).

**Signals**

- `signal toggled(bool open)`: Its line pressed (or its keys): unfolded or folded, as asked.

**Functions**

- `function want(open: bool)`: Unfolded (true) or folded, as its line asks.

### FolderBrowser {#qml-folderbrowser}

[`crates/sioul-app/qml/FolderBrowser.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/FolderBrowser.qml) · based on [`SafeDialog`](#qml-safedialog)

A folder chosen in Sioul itself, on Android: the system's picker refuses the phone's storage (Murena's, among others) and gives addresses, not paths. The phone's folders are read through "All files access"; one your other devices already share through says so.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var shown: …`: The folder shown: its path, its parent's, its folders, and whether it can be read.
- `property bool access: true`: Whether Android gives Sioul "All files access": without it, the phone's folders cannot be read.

**Signals**

- `signal chosen(string path)`: A folder chosen, by its path.

**Functions**

- `function begin(path)`: Opens in `path`, else in the phone's storage.
- `function go(path)`: The folder at `path` shown, its list scrolled back to the top.

### FolderNeeded {#qml-folderneeded}

[`crates/sioul-app/qml/FolderNeeded.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/FolderNeeded.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

The Notes page's own prompt for its folder, in the page's place, when this device has none, or has one it cannot read (a drive not plugged in): what the folder is, in one sentence, or which folder does not read, by its path, and "Choose a folder…", which opens the system's folder chooser right there (on Android, Sioul's own, [FolderBrowser.qml](#qml-folderbrowser), which asks for "All files access" as the sharing's does). Chosen, it becomes this device's notes folder (`case_store`, the Notes page's ⚙: [docs/notes-folder.md](notes-folder.md)), and the page fills. Never an empty list in its place, and the page's ⚙ one press away: beside the title on a computer (`settingsHere`), in the window's bar on a phone. The state is the backend's `notesFolder` (`Config::notes_folder`), read again at each minute, so that a drive plugged in is seen; not known yet, the page shows as it is.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): the folder's state, and the setting it writes.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property string title: ""`: The page's name, as a heading (the window's bar says it on a phone).
- `readonly property var folder: …`: \{state: "ready" | "unreadable" | "unset", path\}; ready while not known yet.
- `readonly property bool shown: needed.folder.state !== "ready"`: Shown in place of the page: no folder, or one that does not read.
- `property string problem: ""`: What went wrong keeping the folder chosen, in words.
- `property bool ownChooser: Qt.platform.os === "android"`: Sioul's own folder chooser in place of the system's: on Android (a test sets it, to try that way on a computer).
- `readonly property var ownBrowser: browser.item`: Sioul's own chooser once made, for that test; null before.
- `property bool settingsHere: false`: The page's ⚙ at the right of the title, on a computer (where the title shows): the page's head, which holds it otherwise, is hidden while this shows. A phone has it in the window's bar ([NotesPage.qml](#qml-notespage), `barSettings`).

**Signals**

- `signal chosen`: A folder chosen and kept: the page reads itself again.
- `signal settingsWanted`: The page's ⚙ pressed: its settings open (the notes folder among them).

**Functions**

- `function take(path)`: The folder chosen: this device's notes folder, at once.
- `function choose()`: The system's chooser, or on Android Sioul's own (the system's refuses the phone's storage). Each step is its own statement, in braces: a line that starts with "(" after a call would continue that call (tools/lint-qml.sh refuses it).

### FolderNodes {#qml-foldernodes}

[`crates/sioul-app/qml/FolderNodes.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/FolderNodes.qml) · based on [`QtObject`](https://doc.qt.io/qt-6/qml-qtqml-qtobject.html)

The lines of a folder tree ([docs/qt-quick.md](qt-quick.md), "The folder tree"): one implementation for every page that shows folders, the sidebars of Bookmarks and Letters ([FolderTree.qml](#qml-foldertree)) and the Notes page's list, where each folder's notes come under it ([NotesPage.qml](#qml-notespage), `tree`). Paths are written "a/b"; a folder named only by what lies in it is a folder too.

`rows(options)` gives the lines in their order: - `all`, when named: a first line for everything, its path ""; - `tops` (\{path, label, icon\}, Letters' states): lines kept in the order given, each with the folders under its path, drawn with its label; - the other folders by name, case aside, each followed by its own folders, then (`withItems`) by what lies in it. A folder's line: \{type: "folder", path, title, icon, depth, open, children, count, top\}, `count` the items in it and below; an item's line: \{type: "item", item, depth\}. `open` (path → true) unfolds a folder, the others folded; left out, every folder shows unfolded.

**Functions**

- `function byName(a, b)`: By name, case aside, as the Notes page always sorted its folders.
- `function rows(options)`

### FolderTree {#qml-foldertree}

[`crates/sioul-app/qml/FolderTree.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/FolderTree.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

The folder tree at the left of a page ([docs/qt-quick.md](qt-quick.md), "The folder tree"): the Bookmarks page's folders, the Letters page's states and folders. Its lines come from [FolderNodes.qml](#qml-foldernodes), as the Notes page's do: one line a folder, indented by its depth, with how many things it holds, its own folders' included (`counted`); `all` names a first line for everything, `tops` lines of their own (Letters' states) with their folders under them. A line chosen narrows the page's list (`selected`, `chosen`).

The line chosen is kept on this device between sessions (`keptAs`, a name for `sioul.viewText`); one that no longer exists (renamed or removed, here, on another device or in a file manager) clears itself to `fallback` once the page's data is read (`ready`), and is forgotten. On a phone (`folds`), the tree folds behind one button that says where you are, unfolded by it and folded again once a line is chosen, as a page's filters fold behind "Filters" ([PageHead.qml](#qml-pagehead)). What a page puts inside (its "New folder…") comes under the lines, folded with them.

FolderTree \{ sioul: page.sioul theme: page.theme title: page.sioul.text("bookmarks-folders") all: page.sioul.text("bookmarks-all") folders: page.shown.folders items: page.shown.bookmarks keptAs: "bookmarks-folder" onChosen: path => …

Button \{ text: …; onClicked: … \} \}

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): where the line chosen is kept.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property string title: ""`: The heading above the lines ("" for none), already in your words.
- `property string all: ""`: A first line for everything, its path "" ("" for none), and its icon.
- `property string allIcon: "folder"`
- `property var tops: []`: Lines of their own, in this order, each \{path, label, icon\}, with the folders under their path.
- `property var folders: []`: Every folder, as "a/b".
- `property var items: []`: What the folders hold, counted on their lines, and the folder each is in.
- `property var folderOf: item => item.folder || ""`
- `property bool counted: true`: The count on each line (none for an empty folder).
- `property string fallback: ""`: The line chosen when none is kept, or the kept one is gone.
- `property string selected: tree.fallback`: The line chosen, by its path.
- `property string keptAs: ""`: The name it is kept under on this device ("" for not kept).
- `property bool ready: true`: The page's data read: until then, a kept line is not judged gone.
- `property bool folds: false`: On a phone: folded behind one button.
- `property bool unfolded: false`
- `property bool started: false`: The kept line read (`Component.onCompleted`): judged only after.
- `readonly property var rows: …`: Its lines ([FolderNodes.qml](#qml-foldernodes)), every folder unfolded.
- `readonly property string where: …`: Where you are, from the top down ("Sent › Town hall"): the phone's button says it.
- `default property alias below: belowSlot.data`: What a page puts inside: under the lines.

**Signals**

- `signal chosen(string path)`: A line chosen, by a click or by `choose`.

**Functions**

- `function exists(path)`
- `function choose(path)`: A line chosen: kept, the tree folded again on a phone, the page told.
- `function keep()`: The line chosen, kept on this device; the fallback is kept as none.
- `function check()`: A line chosen that is gone: back to the fallback, and forgotten.

### ForgedBanner {#qml-forgedbanner}

[`crates/sioul-app/qml/ForgedBanner.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ForgedBanner.qml) · based on [`Rectangle`](https://doc.qt.io/qt-6/qml-qtquick-rectangle.html)

A forged message's banner in the Reader ([docs/porch.md](porch.md), "Forged mail"), said before its text: who it claims to be, where the claim was read, where it really comes from, and two buttons, "It is genuine" and "Block" (only for a sender whose own domain proved the message). While its account has no folder for forged mail, the first-time question: one of the account's folders, or one made under the name typed, offered as « Usurpations ». Sioul never makes that folder by itself.

**Properties**

- `property var sioul`
- `property var theme`
- `property var forged: null`: The message's banner (`view::ForgedView`), or null for any other message.
- `property string role: ""`: Its folder's purpose: "forged" once it is in the folder for forged mail.
- `property bool asking: false`: The first-time question opened.
- `readonly property bool needsFolder: …`

**Signals**

- `signal acted(string action)`: "genuine", "block" or "forged": the Reader does it.

### GoogleMail {#qml-googlemail}

[`crates/sioul-app/qml/GoogleMail.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/GoogleMail.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Google's mail (Gmail, Google Workspace) in the mail form: Google refuses the account's password there, so this form never asks for it. Two ways: an app password made at Google (the default without a key of your own), or "Sign in with Google" on Google's page, in the system's browser, with a key of your own (Google gives its mail's scope to no key of Sioul's yet). Made the first time an address turns out to be Google's ([AccountsPage.qml](#qml-accountspage)). [docs/google.md](google.md), "Mail".

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string address: ""`: The address, and what was found for it (backend's FoundView).
- `property var found: null`
- `property string againId: ""`: An account signed in again: its id; empty when adding one.
- `property var keys: null`: What asks a security key ([VaultUnlock.qml](#qml-vaultunlock)'s `keys`): the window's, none on a phone.
- `property string vault: "missing"`: Bitwarden on this device, as the Accounts page reads it: "missing", "locked" or "unlocked".
- `property var held: null`: The page's keeper of fields holding a vault's password ([VaultHeld.qml](#qml-vaultheld)).
- `property bool stepsShown: false`
- `property bool ownKey: false`
- `readonly property bool keyKept: …`
- `readonly property bool builtIn: form.sioul.googleBuiltIn()`
- `readonly property string chosen: signInWay.checked ? "google" : "app"`: "app" or "google": the way ticked (its default set by `reset`).
- `readonly property bool phone: Qt.platform.os === "android"`
- `property string problem: ""`: An app password given to an account signed in again: what its server said.

**Signals**

- `signal started`: Something was asked of the backend: the page shows its answer under this form.
- `signal done`: An account signed in again took an app password instead.

**Functions**

- `function reset()`: A new address: its fields emptied, and the way ticked by default: Google's page when a key of yours is kept here (or the account signs in again), else an app password.

### HadAt {#qml-hadat}

[`crates/sioul-app/qml/HadAt.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/HadAt.qml) · based on [`SafePopup`](#qml-safepopup)

When a meal or a nap was had, picked in two taps ("Had it at…", from its menu or its card): its hour among the hours of today up to now, then its minute, by five, never after now. The second tap gives the time (`picked`, "11:40") and closes; "Just now" gives "" at once. Nothing is asked beyond the time.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string title: ""`: Its name, said at its head ("Lunch").
- `property int nowMinute: 0`: Now on the clock, in minutes from midnight: no time after it is offered.
- `property int hour: -1`: The hour tapped first; -1 until then.

**Signals**

- `signal picked(string time)`

**Functions**

- `function pad(n)`
- `function ask(title, minute)`: Asked for `title`, now at `minute` of the day.

### Household {#qml-household}

[`crates/sioul-app/qml/Household.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/Household.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

The household at the head of the Contacts page (« Proches »; [docs/persons.md](persons.md)): one row of chips, you first, then the others in their order, children's other parents after a thin space, "Add a person" at the end. A chip opens the person's page; right click, or a long press on a touch screen, opens its menu. The row wraps rather than running past the screen's edge. One "?" says what a person is, once.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var shown: …`: persons::household: \{persons: \[\{id, name, relation, line\}], others: \[...], relations: \[\{id, label\}]\}.
- `property string chosen: ""`: The person whose page is open, to mark their chip.
- `property bool helpShown: false`
- `property string removedLine: ""`: The last removal said, with its Undo for ten seconds: \{line, undo\}; "" none.
- `property string removedUndo: ""`

**Signals**

- `signal openPerson(string id)`
- `signal addPerson`
- `signal renamePerson(string id)`
- `signal notAPerson(string id)`: "This is not a person" or "Remove…" said from a chip's menu: their page, if open, closes.

**Functions**

- `function askRemove(id)`: "Remove…", from a chip's menu or a person's page: what points at them said first ([RemovePersonDialog.qml](#qml-removepersondialog)).
- `function sioulWindow(): var`: Sioul's window, with its own properties (not only a window's): where a long press opens a menu.
- `function reload()`

### Interruption {#qml-interruption}

[`crates/sioul-app/qml/Interruption.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/Interruption.qml) · based on [`SafeDialog`](#qml-safedialog)

Something interrupts you: a meal's, a nap's or the night's notice, or you stop of your own accord. For a meal, a nap or the night, today only: a few minutes later (as often as you like), at another time, or not today, without a word asked. Always: one line on where you stopped, shown again when you are back ([StoppedCard.qml](#qml-stoppedcard)). Nothing comes again because of it.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string key: ""`: A block of today ("meal:1"), or "" to note where you stopped alone.
- `property var block: null`: Its row, as needsToday() gives it.
- `property string problem: ""`

**Signals**

- `signal changed`: The block moved or skipped: the pages showing it read again.

**Functions**

- `function ask(key)`
- `function keepLine()`: The line kept when it changed; an empty one is "done" only when typed so.
- `function move(minutes, time)`
- `function skip()`

### InvoiceEditor {#qml-invoiceeditor}

[`crates/sioul-app/qml/InvoiceEditor.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/InvoiceEditor.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

A draft in its editor ([docs/projects.md](projects.md), "The editor"; the invoicing design §9), saved as it is typed (`invoice::edit`): each save sends only what was changed, lines by their ids, against the draft's revision, so that what changed elsewhere meanwhile is taken in and said, never written over; what was typed and not sent yet is written before the draft is left or Sioul quits (the review of phase 3, F2, F11). A draft a newer Sioul wrote opens to be read only, saying why (F13). Its client, chosen among the client profiles and the contacts, with the kind and the country shown and changeable (written in the client's profile, which the draft follows until it is issued); its days, the issue's (today, when you press Issue) and the service's (the issue's unless said); its lines, those from time folded, each with its quantity, unit, price and discount, its own tax, its activity and its words under "More"; the deposits a final invoice deducts; its terms and notes; its totals; what it lacks (required items wait before Issue, the others are said); its preview, in Qt's HTML. Keep as draft, Issue, Discard; a deposit invoice made from it. On a phone the same page, one column, every row within its width.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property string draftId: ""`: The draft open, by its id.
- `property var view: null`: The draft as the core shows it (`invoices::draft_view`); null before it reads.
- `property string revision: ""`: The draft as read, sent with each change: one made elsewhere meanwhile is taken in and said.
- `property var lines: []`: The lines as typed (each by its id), and the draft's other fields typed: notes, order, terms, currency.
- `property var fields: ({})`
- `property var pendingLines: ({})`: What was typed and not sent yet: each line's fields by its id, the draft's fields.
- `property var pendingFields: ({})`
- `property var unread: ({})`: The number fields whose text does not read (or is empty where a number is needed), each "&lt;line id>/&lt;field>": what they show was not sent, so Issue waits and says so (the second review of phase 3, R1).
- `readonly property bool anyUnread: Object.keys(editor.unread).length > 0`
- `property bool gone: false`: The draft is gone (discarded or issued elsewhere): nothing to try again.
- `property bool leaving: false`: A save failed and Back was pressed once: a second Back leaves without those changes (R5).
- `readonly property bool readOnly: …`
- `property int shownLines: 0`: How many lines the page shows: made again when lines come or go, never while one is typed.
- `property bool timeOpen: false`: The lines from time unfolded.
- `property bool previewOpen: false`
- `property bool moreOpen: false`
- `property bool tracing: false`: The client's kind and country being changed.
- `property string problem: ""`
- `property bool elsewhere: false`: Invoices are numbered on another computer: offered here, on purpose.
- `property var found: []`: Who the client may be, as typed: \[\{ref, name, detail\}].
- `readonly property bool compact: editor.window.compact === true`
- `readonly property int timeLines: editor.lines.filter(l => l.time).length`

**Signals**

- `signal closed`: Back to the list (Keep as draft: it is kept already).
- `signal issued(var made)`: Issued: the core's answer (\{number, pdf, said\}).
- `signal depositAsked(string id)`: A deposit invoice asked of this draft.

**Functions**

- `function load(id)`
- `function take(answer)`: The core's answer taken: the draft, or what went wrong; what it found to say besides (a change made elsewhere taken in) in the status line.
- `function viewFields()`: The draft's own fields as it holds them, as typed in the window.
- `function rebuild()`: The lines as the draft holds them, the page made again with them.
- `function merge(sentLines, sentFields)`: The draft read back after a change: what was just typed stays as typed, the rest as the draft says now (a change made elsewhere taken in); the page made again only when the lines themselves came or went.
- `function send(change)`: What was typed and not sent yet, sent with `change` (a choice, a line added or taken out, the client): only what changed, lines by their ids, the draft's revision as read. Returns whether it was kept.
- `function flush()`: What was typed and not sent yet, written now (Issue, Back, another draft, Quit). Returns whether the draft holds it.
- `function changedElsewhere()`: The invoices changed: the draft open, when it changed elsewhere (another device, the command line), read again at once while nothing typed waits; else taken in by the next save, which sends its revision. Its own saves change nothing here: the revision is the one it read.
- `function leave()`: The draft left (Back, another draft, Quit): what was typed written; one New made and never written in taken out, without a word (F17). Returns whether the editor may be left: a save that failed and can be tried again keeps it open once, saying that a second Back leaves without those changes; a draft gone or issued elsewhere is left, and that is said (R5).
- `function putBack()`: The time taken out of the draft, put back in it (R15).
- `function reading(text)`: An amount typed, read by the window's language (F8): \{ok, value, words\}, its words ("= €1,500.00") said beside the field as it is typed.
- `function readingNumber(text)`: A quantity or a rate typed, read the same way and said without a currency ("= 2.5").
- `function mark(index, field, bad)`: A number field of a line marked as not read, or read again.
- `function typed(value)`: A number of the draft as typed in the window's language: "1500", "12,5".
- `function changeLine(index, change)`: A line's fields changed in a copy of the list, the list given again (a list held by a property is changed by giving it again, never in place).
- `function pend(index, change)`: A line's change waiting to be sent, by its id.
- `function setLine(index, field, value)`: One field of a line typed: kept as typed, sent a moment after the typing stops; a number only once it reads as one. Returns what a number reads as (\{ok, words\}), for the label beside its field: a quantity and a rate too, and an emptied number that is needed (R1).
- `function chooseLine(index, change)`: One field of a line chosen: sent at once, with what was typed.
- `function setField(field, value)`: One of the draft's own fields typed (notes, order, terms, currency): kept as typed, sent a moment after the typing stops (F11).
- `function addLine()`
- `function removeLine(index)`
- `function chooseClient(reference)`: The client chosen: its profile, its contact, or a name as typed.
- `function saveTraits(kind, country)`: Its kind and its country, written in its profile.
- `function issueNow()`: Issue: numbered, kept, its file copied where invoices go. Refused, the reason is said beside Issue and in the status line (F14).
- `function toPreview()`: The preview unfolded and in sight, at the page's end (the window's pictures).
- `function discard()`

### InvoiceSettings {#qml-invoicesettings}

[`crates/sioul-app/qml/InvoiceSettings.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/InvoiceSettings.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Settings ▸ Invoices ([docs/projects.md](projects.md), "Settings ▸ Invoices"; the invoicing design §3, §9): the country's preset first, then what it asks (your legal form, asked once of a table from before November 2026; your name; the identifiers it requires, each printed or not, a SIRET being given among them); the rest folded under "More": the income regime, the VAT scheme from a day on, your trade name, address, country and email, bank accounts and the payment QR code, terms and the late-payment rate, the invoices' language and currency, the numbering, the legal lines on and off, insurance, a company's capital. Then the books (activities, period, versement libératoire, the day you started, the VAT summary's period, the option for debits, rates of your own such as ACRE's) and the e-invoicing platform you use. Each value is saved as it is left.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string about: ""`: Its sentence, said once at its head (the setting's help).
- `property var view: null`: Settings ▸ Invoices as the core gives it (`invoices::settings_view`).
- `property bool more: false`
- `property bool books: false`
- `property string problem: ""`
- `property var ids: []`: The lists as typed, sent whole when a row is left.
- `property var tax: []`
- `property var banks: []`
- `property var lines: []`
- `property var contributions: []`

**Functions**

- `function reload()`
- `function save(key, value)`: One value saved (its key without "invoice."), then read again.
- `function saveText(key, text)`: A text saved when it changed.
- `function number(text)`
- `function lineRows()`: A legal line's row as Settings keeps it: changed or off; a preset's line as it is, not written.

### InvoicesTab {#qml-invoicestab}

[`crates/sioul-app/qml/InvoicesTab.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/InvoicesTab.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

Money ▸ Invoices ([docs/projects.md](projects.md), "Invoices in the window"; the invoicing design §9): every draft, then every invoice by its day, the newest first, each with where it stands in words (a draft, not paid yet, partly paid, paid, credited, to pay back: nothing "overdue", nothing red), filtered by client, year and status; New; For the declaration, the receipts book and the declarations beside them. A draft opens in its editor ([InvoiceEditor.qml](#qml-invoiceeditor)); an issued invoice in its pane, with Back: what it holds, its payments, what changed outside Sioul, and its acts (Print again, Paid…, Credit note…, Write the mail, a deposit's final invoice), its menu the same on a long press, a right click or "⋯".

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property var asked: ({ client: "", year: "", status: "" })`: What the filters ask: \{client, year, status\}, "" for any.
- `property var shown: …`: The list's answer: \{rows, clients, years, statuses, said, declares\}.
- `property var invoice: null`: An issued invoice in its pane (`invoiceShown`); null for none.
- `property string draftId: ""`: A draft in the editor, by its id; "" for none.
- `property string problem: ""`
- `readonly property bool compact: tab.window.compact === true`
- `readonly property var editor: editorLoader.item`

**Signals**

- `signal declarationAsked(string anchor)`: "For the declaration": the page shows the declaration view, on `anchor` ("" today's).

**Functions**

- `function reload()`
- `function read()`
- `function ask(change)`: A filter changed: \{its field: its value\}.
- `function openRow(row)`
- `function openDraft(id)`: A draft in the editor: read by it at once when it is made already, else when it is made (the Loader's onLoaded), never twice.
- `function openInvoice(number)`: An issued invoice in its pane.
- `function back()`: Back to the list: what was typed in the draft written first, a draft made and never written in taken out (the editor's `leave`).
- `function flush()`: What was typed in the editor, written now (Quit, Sioul put away).
- `function startNew()`: New: a blank draft, its client chosen in the editor.
- `function made(answer)`: A draft made elsewhere (a credit note, a deposit, a final invoice): opened, the list read again.
- `function printed(made)`: An issued invoice's file: the one kept, copied where invoices go; an invoice from before November 2026, which kept none, printed from its page.
- `function printAgain(number)`
- `function issued(made)`: Issued from the editor: its file shown, its pane opened.
- `function writeMail(number)`
- `function askPaid(invoice)`: Paid… (Paid back… on a credit note), Credit note…, a deposit invoice: their forms.
- `function askCredit(invoice)`
- `function askDeposit(of)`
- `function menuOf(row, item, x, y)`: A row's menu: at the finger on a phone.
- `function closeForms()`: Every form and menu closed (the window's pictures).

### ItemRow {#qml-itemrow}

[`crates/sioul-app/qml/ItemRow.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ItemRow.qml) · based on [`StyleItemDelegate`](#qml-styleitemdelegate)

One thing in a list of days: What comes, a phone's Month (the unified agenda, §4.6): its time, its mark, its title and its line. The mark says what it is: a calendar's colour dot for an appointment or a pinned time, a diamond for a date asked (filled within seven days), a dose's mark from what is known of it ([DoseMark.qml](#qml-dosemark): never a medicine's name, never "not taken"), a tint for your own times (a meal, a nap, the night). A tap opens its card where you are; a right click or a long press its menu. A cancelled appointment is struck through, a tentative one in grey. An event's categories follow its line, each with its look ([TagChip.qml](#qml-tagchip)).

The keyboard: Tab reaches it; Up and Down go to the row above or below, across the list's days; Space or Enter opens its card. The row is Sioul's own ([StyleItemDelegate.qml](#qml-styleitemdelegate), which the window gives every ItemDelegate), named here so that the QML tests, which have no such interceptor, drive it as the window does.

**Required properties (whoever makes it must give them)**

- `required property var theme`

**Properties**

- `property string when: ""`: "09:00 – 10:30", "All day", "12:30".
- `property string title: ""`
- `property string line: ""`
- `property string kind: ""`: The item's kind ("event", "block", "step", "dated", "day-off", "meal", "nap", "night", "dose").
- `property string tone: "plain"`
- `property color colour: "transparent"`
- `property string known: ""`: A dose's state as the window knows it ("come", "check", "reading"…), "" when none is drawn.
- `property bool cancelled: false`
- `property bool tentative: false`
- `property bool ending: false`: An event over several days on its last day: its end mark's row, its line's end beside it ([SpanLine.qml](#qml-spanline)), so no mark of its own and its title quiet.
- `property bool compact: false`
- `property bool selected: false`
- `property var tags: []`: Its tags, each with its look ([docs/looks.md](looks.md)): an event's categories; none for the rest.
- `property string tagKind: "category"`: Their type's set: "category" for an event's.
- `property real timeWidth: 96`: The width the times take, the same for every row of a list (its widest time's, as the list measures it: AgendaPage's `timesWidth`).

**Signals**

- `signal open`
- `signal menu`

### JoinPanel {#qml-joinpanel}

[`crates/sioul-app/qml/JoinPanel.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/JoinPanel.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Joining your other devices through your Nextcloud's own sign-in ([docs/database.md](database.md), "Joining through your Nextcloud's sign-in"; join.rs): Murena's, or another Nextcloud by its address. Its page opens in the browser and Sioul waits for it (Cancel stops it); the sharing folder found there is proposed, or a place is typed; the passphrase typed once joins it (twice for a new sharing, offered only once every place was looked at and none found); a look that could not go through says so, with "Look again"; then what came is said, and what still needs a sign-in here. In Settings ▸ Sharing ([SharePanel.qml](#qml-sharepanel)), which the Porch's card opens on a device that does not share yet.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var stand: ({ step: "" })`: Where it stands (join.rs's `Stand`): \{step, host, signed, places, problem, lines, needs\}.
- `readonly property string step: join.stand.step || ""`
- `readonly property var places: join.stand.places || []`
- `readonly property bool busy: join.step !== ""`: Something under way, or its result to read: the panel's other ways wait meanwhile.
- `property bool other: false`: "Sign in to another Nextcloud" pressed: its address asked.
- `property string place: ""`: The place chosen among those found; "Another place" pressed: one typed.
- `property bool otherPlace: false`
- `readonly property bool typed: …`: A place typed: none found, the look incomplete, or "Another place".
- `readonly property bool starting: join.step === "none"`: A new sharing may start there (every place looked at, none found): the passphrase twice.
- `property var withheld: []`: Joined, on a phone: what Android has not allowed Sioul yet that it needs here, and the part Texts when it is off (access.rs's lines: \{what, said, info: Sioul's app info beside, switch: the part's own\}).

**Functions**

- `function readWithheld()`
- `function askAndroid(verb, what)`: Android's question, its page, or Sioul's app info: then read again for half a minute.
- `function setTexts(on)`: The part Texts turned on or off here, from its line: the lines read again.
- `function reload()`
- `function begin(how)`: From the Porch's card: Murena's sign-in at once, or another's address asked.
- `function signIn()`
- `function joinNow()`

### KeysHint {#qml-keyshint}

[`crates/sioul-app/qml/KeysHint.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/KeysHint.qml) · based on `Label`

The keys, in the status line ([StatusLine.qml](#qml-statusline)), when nothing else needs the room: wherever a hardware keyboard is attached (`sioul.keyboard`): a computer, a tablet with its keyboard, Android saying so and each change followed (devicekind.rs). Never decided by the width, which a phone held sideways passes (the case of a phone seen on 16 October 2026), nor by touch, which a tablet with a keyboard has too.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property bool room: true`: What the status line leaves for it: nothing else said, wide enough.

### LeaveSpam {#qml-leavespam}

[`crates/sioul-app/qml/LeaveSpam.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/LeaveSpam.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Leaving the lists of the mail you called spam, in Mail ▸ ⚙ ▸ Lists you left (crates/sioul-app/src/leave.rs, [docs/client.md](client.md), "Unsubscribing"): a row when there are some, found off the window's thread; it opens a small sheet with their names and the one button. What is done then waits ten seconds with Undo in the status line, and a failure of the last try is said under its list's name.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string about: ""`: What it does, in a sentence: the setting's own (settings.rs), said in the sheet.
- `property string title: ""`: The section's title, when the panel shows none for this row (no list left yet).
- `property var found: …`: leave.rs's `Found`.
- `property alias sheet: sheet`: The sheet with their names.

**Signals**

- `signal ended()`: A run ended: the lists you left changed.

### LetterDatesForm {#qml-letterdatesform}

[`crates/sioul-app/qml/LetterDatesForm.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/LetterDatesForm.qml) · based on [`SafeDialog`](#qml-safedialog)

A letter's dates, put right (the unified agenda, part 4; decision 19): its date asked and its appointment's day and time, read from its scan, while it has neither its task nor its event. Saved through `letterDates(id, edit)`: the letters' file under its lock, its other fields as they are then. A date read stays as read until you change it here.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string letterId: ""`
- `property string problem: ""`

**Signals**

- `signal saved`

**Functions**

- `function edit(id, item)`: `item`: \{deadline, appointment, time\}, each "" for none.
- `function save()`

### LetterEditor {#qml-lettereditor}

[`crates/sioul-app/qml/LetterEditor.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/LetterEditor.qml) · based on [`SafeDialog`](#qml-safedialog)

The letters' editor ([docs/letters.md](letters.md), "The editor in the window"): a written letter's header as a form in four headed sections (To, From, Letter, Page) or as the text it is, and its body as Markdown; beside it on a computer, under a "Page" tab on a phone, the page rendered shortly after the typing stops, and the remarks, one line each. The page is rendered into the cache (writing.rs, `preview`): nothing is written in the letters' folder until the editor leaves the letter, exports it, or marks it as sent. A sent letter shows read-only: it stays as it left.

Nothing asks to confirm or review; a remark is a line of text, with no count and no badge. No letter or digit key is a shortcut.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs), or a test's stand-in.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var window: null`: The window ([main.qml](#qml-main)), for the PDF viewer's links.
- `property string letterId: ""`: The letter: its id ("" until a new one is first saved), its source as it stands.
- `property string source: ""`
- `property string letterState: "draft"`
- `property string pdf: ""`
- `property string folder: ""`: The folder of the person's own a new letter is made in ("" for none).
- `property var fields: ({})`: What the form shows, and the body.
- `property string body: ""`
- `property bool textMode: false`: The header shown as the text it is, rather than as the form.
- `property string problem: ""`: What went wrong last (a header that does not read, a save refused), said in one line.
- `property var remarks: []`
- `property string preview: ""`: The page rendered last, in the cache.
- `property bool dirty: false`
- `property bool showPage: false`: On a phone: the page shown rather than the form.
- `property var found: []`: The cards found for the recipient's field.
- `property var usual: …`
- `readonly property bool wide: editor.width >= 860`
- `readonly property bool frozen: editor.letterState !== "draft"`
- `readonly property string pageShown: …`
- `readonly property alias sentForm: sentDialog`: The "Mark as sent" card, for a test to fill.

**Signals**

- `signal saved(string id)`: Said when a letter was saved, so that the page lists it.

**Functions**

- `function openLetter(id)`: A letter of the list opened: its source read, its page rendered.
- `function newLetter(given, folder, body)`: A new letter, its fields given or none, its body given or empty.
- `function copyLetter()`: "Write again from this one": a new draft with the same header and body; this one kept as it is.
- `function load(text)`
- `function setField(key, value)`: One field of the form changed: the source written again over itself.
- `function setBody(text)`
- `function setSource(text)`: The whole source typed as text.
- `function showForm()`: Back to the form from the text: only when the header reads.
- `function render()`
- `function save()`: The draft written: its source and its PDF in the letters' folder.
- `function exportPdf()`: Export: saved, then the PDF opened in the system's reader, to print it or keep a copy.
- `function openFolder()`
- `function sendOnline()`: La Poste's page for an online registered letter, and the PDF's folder to drop it from.
- `function backToDraft()`
- `function pick(card)`: A card picked for the recipient: its name and address written out in the letter.

**Inline components (used inside this file)**

- `component Field: ColumnLayout`: One field of the form: its label, then a line or several. Given the editor (`host`): an inline component does not see this file's ids.
- `component Heading: Label`: A section's heading, as a modal card's.

### LettersSection {#qml-letterssection}

[`crates/sioul-app/qml/LettersSection.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/LettersSection.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Paper letters waiting, on the Letters page ([LettersPage.qml](#qml-letterspage)): each scan read, as a card. Who sent it, what it is, how much, by when (legal delays counted into a date); a task for that date, its appointment in the agenda, its scan one click away; done, it is filed with its project. A scan linked where it is says so; one moved or deleted since says so, calmly. The page's bar adds and links scans (`addScan`, `linkScans`); a phone reads none (a computer does): it shows the cards alone.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property var shown: …`: The letters as `letters::view` gives them, read by the page.
- `property string problem: ""`

**Signals**

- `signal settingsWanted`: No folder for scans yet: the page's settings, where one is chosen.
- `signal changed`: A letter acted on: the page reads the letters again.
- `signal moveWanted(var letter)`: "Move…" on a card: the page asks where it goes (its state, a folder of the person's own).
- `signal writeWanted(string id)`: A letter written in Sioul asked open in the letters' editor ([LetterEditor.qml](#qml-lettereditor)).
- `signal replyWanted(var letter)`: A reply by letter to a received one asked: a new draft to its sender.

**Functions**

- `function addScan()`: A scan chosen on this computer, copied into the folder (the New menu's "A paper letter (scan)…" too); without a folder, where to choose one.
- `function linkScans()`: Scans kept elsewhere, linked where they are: never copied.
- `function reload()`
- `function editTags(letter)`: A letter's tags changed on their own ([TagsDialog.qml](#qml-tagsdialog)): its card has no form.
- `function linkChosen(urls)`: Scans chosen to be linked where they are (their addresses): linked, and what happened said; those a phone cannot link there (`chosen::linkable`) are offered as copies instead.

### LevelMark {#qml-levelmark}

[`crates/sioul-app/qml/LevelMark.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/LevelMark.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

A level's mark ([docs/attention.md](attention.md), §1.8): ● at once (★ on the Always through row: whatever their list), ◑ shown, not told, ◐ when its event falls then, ◎ at the gathered times, ○ later, – not at all, = as their own list, ☆ through do-not-disturb at their own times. Drawn, not a font's glyph: the same on every system. Always beside words (the grid's legend, a cell's sentence), never alone.

**Properties**

- `property string value: ""`: The level it marks: "now", "quiet" (shown, not told), "event", "gathered", "later", "never", "as" (as their own list), "through" ([docs/attention.md](attention.md)).
- `property bool always: false`: On the Always through row: at once is a star.
- `property color tint: "black"`: Its colour.
- `property color hole: "white"`: The page's colour, to hollow the star of ☆.
- `readonly property bool star: …`: Drawn as a star: at once on the Always through row, or through do-not-disturb.
- `readonly property bool ring: …`: Drawn hollow: later, at the gathered times, when its event falls, or shown without a word.

### Link {#qml-link}

[`crates/sioul-app/qml/Link.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/Link.qml) · based on `Label`

The one link of the window ([docs/qt-quick.md](qt-quick.md), "The look of each kind of thing", rule 7): words that take you to another thing or place (the task a step belongs to, the time a task is pinned to, "The whole day"). In the accent and underlined, always, since a phone has no pointer to hover with; darker (light) or lighter (dark) while pressed; a ring with the keyboard's focus, which Tab gives it, and Enter, Return or Space follows it. A screen reader hears a link by its words, or by `name`. It says `activated()`; the page goes there. Nothing else in running text is underlined or in the accent. Its words are plain text: a title from outside stays words.

Link \{ Layout.fillWidth: true theme: page.theme text: page.sioul.textWith("task-step-of", "title", parent_title) elide: Text.ElideRight onActivated: page.open(parent) \}

A link may hold handlers of its own beside it (a right click's menu); a long press says `held`, where a page opens a menu on a touch screen.

**Required properties (whoever makes it must give them)**

- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property string name: link.text`: What a screen reader says of it: its words, unless they need more.
- `readonly property bool pressed: tap.pressed || link.keyDown`: Held down: by a pointer, a finger, or a key.
- `property bool keyDown: false`

**Signals**

- `signal activated`: Followed: by a click, a tap, Enter, Return, Space, or a screen reader.
- `signal held(point at)`: Held down a while (a long press): where, for a menu the page opens there.

### LinkLine {#qml-linkline}

[`crates/sioul-app/qml/LinkLine.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/LinkLine.qml) · based on [`RowLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-rowlayout.html)

A share's link (an agenda's read-only link, your availability's): the address in a read-only field that selects, from its start, and Copy beside it, which puts it on the clipboard (`copyText`) and then says "Copied." a moment. Where the clipboard did not take it, the address is selected, to copy by hand.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string link: ""`
- `readonly property bool copied: said.running`: Copied, and said so a moment.

### LinkPicker {#qml-linkpicker}

[`crates/sioul-app/qml/LinkPicker.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/LinkPicker.qml) · based on [`SafeDialog`](#qml-safedialog)

"Link to…": finds anything, by a few words of its title, of one kind or all, and ties it to the thing open. What is already tied says so. The kinds are one list, the same on every device: beside the results where the dialog is wide, above them on a phone, where it scrolls and each row stays a fingertip tall.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var source: null`
- `property string kind: ""`
- `property bool chooseOnly: false`: Choosing only (a supply's item's order mail): the thing chosen is given, nothing is tied.
- `property var found: []`
- `readonly property var kinds: …`: All, then every kind Sioul ties (`sioul.thingKinds`, `links::object_kinds`): the one list "Add" offers among too, never one kept here.
- `readonly property bool wide: picker.width >= 520`: The kinds beside the results, else above them (a phone held upright).
- `readonly property int kindHeight: picker.theme.touch ? 44 : 32`: A kind's row: a fingertip tall on a touch screen, a line's height with a mouse.

**Signals**

- `signal chosen(var item)`

**Functions**

- `function show(source, kind)`: `kind`: what to look among first ("task", "event", "project"…), else all.
- `function search()`
- `function type(text)`: For the window's tests: as if typed, and its picture (the dialog floats outside the page's).
- `function grab(path)`
- `function chooseKind(kind)`: Looked among one kind, or all ("").
- `function chooseFirst()`
- `function choose(item)`

### LoginChooser {#qml-loginchooser}

[`crates/sioul-app/qml/LoginChooser.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/LoginChooser.qml) · based on [`SafeDialog`](#qml-safedialog)

Which of the vault's logins to take, found by two fields, each optional, both matching when both are filled: Site (the logins' sites, else their names; never their user names) and User name (the user name only). Opened for a site, Site holds its domain, or that of the login chosen there last; for a mail account, User name holds the name it logs in with (its address, unless it names another). Names, user names and sites only here: a password leaves the vault for the one login chosen. A login not made for the page's own host says which host it is for; opened for a site's fill, its first line names the host that will be filled, which a phone's window covers (review of 22 November 2026, finding 7).

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property string url: ""`: The address the logins are for: a site's page, or a mail account's server.
- `property bool warnElsewhere: true`: A login not made for the page's own host said in the warm colour, so a look-alike or a sister site shows; not for a mail account, whose server is seldom where its provider's login is kept (imap.gmail.com, accounts.google.com).
- `property string fillsIn: ""`: The host the login chosen will be filled in, opened for a site's page; "" otherwise.
- `property var shown: …`: What the last search found, and what it asked.
- `property int waiting: 0`: A large vault is searched off the window's thread: the search waited for (its ticket, else 0, and what it asked), and whether Enter came first.
- `property var waitingFor: ({ site: "", user: "" })`: What the fields held when the search waited for: an answer for older fields is not shown.
- `property bool takeWhenFound: false`: Enter was pressed while the search waited: its first login is taken once found.
- `property alias site: siteField.text`: For the window's tests: what the fields hold.
- `property alias user: userField.text`: For the window's tests: what the User name field holds.
- `property string takeText: …`: What taking a login does: "Fill" in a site, "Use" for an account's password.

**Signals**

- `signal chosen(string item)`: A login taken, by its id in the vault.

**Functions**

- `function begin(url)`: Opened for a site's page: Site holds its domain, or the domain of the login chosen there last (one made for another site: a sign-in with Google); the first line names the page's host.
- `function beginForAccount(server, login)`: Opened for a mail account: User name holds the name it logs in with (its address, unless the account names another: [AccountPassword.qml](#qml-accountpassword)); Site the domain of the login chosen for it last, else nothing: a mail server's domain is seldom where its provider's login is kept (imap.gmail.com and accounts.google.com, mail.ecloud.global and murena.io), and with both fields matching it would hide the very login looked for. The server's own logins still come first.
- `function first(url)`: What the vault suggests for an address: its domain, and the login chosen there last.
- `function start(url, site, user)`: Opened for `url`, the fields holding `site` and `user`, searched at once.
- `function search()`: The search, for what the fields hold now: answered at once, or for a large vault later (`bitwardenFound`).
- `function show(answer, site, user)`: A search's answer shown: the logins found, how many more, or why none.
- `function take(index)`: The login at `index` taken: the chooser closes and says which (`chosen`).
- `function takeCurrent()`: Enter: the login in the list's highlight, the first unless moved; what was typed last searched first, should the pause not have come yet, and its first login taken once found.
- `function move(by)`: The highlight moved by `by` logins, within the list.

**Inline components (used inside this file)**

- `component EmptiableField: TextField`: A field with a button at its end that empties it, as PasswordField's eye sits in its field; not a Tab stop: Tab goes from one field to the other.

### MailFilters {#qml-mailfilters}

[`crates/sioul-app/qml/MailFilters.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/MailFilters.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

The mail filters, under "Filters" in Mail ▸ ⚙ (crates/sioul-app/src/filters.rs, [docs/client.md](client.md), "Filters"): one list for every address, each filter in words, narrowed to one address when you choose one; its editor opens in place, one condition and one action at first, the rest when asked for, each field once its kind is chosen; every change saved at once, as every setting. "Try it" counts what a filter takes in the inboxes now; "Run them on the inboxes…" says first what would change, then waits ten seconds with Undo. On a phone, the same in one column. Once the filters are rules (10 December 2026, `migrate::fold_here`), the page is a flat link to the rules on mail; until then it says when they become rules.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string about: ""`: What filters are, in a sentence: the setting's own (settings.rs), said first.
- `property var shown: …`: filters.rs's View: \{filters, accounts, folders, form\}.
- `property string narrowed: ""`: The address the list is narrowed to; "" for all of them.
- `property int editing: -1`: The filter open in the editor, by its place in the list; -1 for none.
- `property var draft: null`: That filter as the editor changes it, saved at each change.
- `property string draftSaid: ""`: Its sentence and what keeps it from running, said as it changes.
- `property string draftProblem: ""`
- `property string draftOnly: ""`
- `property string problem: ""`: What went wrong writing the list, else "".
- `property var deleted: null`: The filter last deleted and its place, for "Undo".
- `property var found: null`: What "Try it" (kind "try") or the preview (kind "preview") found; looking meanwhile.
- `property bool looking: false`
- `property string note: ""`: Under the editor of a filter a search made: what of the search a filter does not read.
- `property Item editorItem: null`: The editor's frame, while one is open: shown whole in the panel when a search opens it.
- `readonly property var locale: …`
- `readonly property bool narrow: filters.width < 460`
- `readonly property bool folded: filters.shown.folded === true`: The filters are rules now: the page leads to them.

**Functions**

- `function read()`: The list read again; a filter a search just made (`open`), opened in the editor.
- `function reveal(item)`: An item shown whole (the editor open, a preview's result), its top under the panel's top when it does not fit: the panel's own scrolling.
- `function tryIt()`: "Try it": what the filter open takes in the inboxes now.
- `function preview()`: "Run them on the inboxes…": what would change, said first.
- `function write(list, again)`: The list written, in its order, from the one shown: its change set over the filters as they are now; read again when `again` (its sentences said anew).
- `function copy(value)`
- `function shownHere(filter)`
- `function fieldOf(id)`
- `function testOf(fieldId, testId)`
- `function saveDraft(rebuilt)`: The draft saved into its place, its sentence said anew; `rebuilt`: the editor's parts follow (a part added, taken away, of another kind).
- `function open(index)`
- `function close()`
- `function add()`: A new filter: one condition and one action, to be filled; on the address the list is narrowed to.
- `function remove(index)`
- `function bringBack()`
- `function neighbour(index, by)`: The filter next to it in the list shown (narrowed to an address, the next of that address), -1 for none.
- `function move(index, by)`: Asked earlier or later: in the place of the filter above or below it, as shown.
- `function toggle(index, on)`
- `function setField(at, fieldId)`: A condition's field chosen: its usual test, and a value of its kind.
- `function setTest(at, testId)`
- `function folderNote(name)`: Who has a folder: its addresses, as the filter's addresses see it.

### MailOpener {#qml-mailopener}

[`crates/sioul-app/qml/MailOpener.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/MailOpener.qml) · based on [`QtObject`](https://doc.qt.io/qt-6/qml-qtqml-qtobject.html)

The window's one opener for a message (the unified mailbox's §3.3, part 2): the one way into a message from anywhere but Mail's own list and the Porch's own rows (a notification, a code, the home card, "Tied to it", a project's line of time, a task's source, a note's link, a money row, an event's invitation, the card table). It never opens a folder: Mail shows, its reader saying "Opening the message…" at once, while Rust finds the message off the window's thread (`findMessage`: this device first, then the servers, read only); then the message opens, or the reader says why not ([MailPage.qml](#qml-mailpage), [Reader.qml](#qml-reader)). Back and Escape return to the page it was opened from, one level, its card shown again (`back`).

**Required properties (whoever makes it must give them)**

- `required property var window`: The main window ([main.qml](#qml-main)): `page`, `cardHost`, `mailPage` (the Mail page, made when first shown).
- `required property var sioul`: Sioul's backend: `findMessage`, `messageFound`.

**Properties**

- `property int mailPageIndex: 2`: Mail's place among the pages.
- `property int ticket: 0`: The message last asked for: its answer alone is taken.
- `property var from: null`: Where it was asked from: \{page, card\}; null once Mail is Mail's own again.
- `property string asked: ""`: What was last asked of Rust, as JSON: asked again when a server could not be reached.
- `property Connections leaving: …`: Mail left any other way than this Back (the rail, a key, a notification): where the message came from is forgotten, and Mail's own Back is Mail's again (review of part 2, L14). `back` forgets it itself before it changes the page.
- `property Connections answers: …`: What Rust found, for the message last asked.

**Functions**

- `function refOf(item)`: A thing's reference as links, notifications and rows give it (\{kind: "mail", uri, key\}): its address (`uri`, else a key that is one: a notification's), the file this device last saw a hint.
- `function open(ref)`: The message of `ref` (\{address, file, account, folder, uid\}, or \{invitation, organizer\} for an event's), in Mail's reader.
- `function again()`: "It looks again when it can": a server that could not be reached, or a message on its way to a folder (its copy comes with that folder's sync), asked again once mail comes in (a sync's publish), while the reader still says so.
- `function back()`: Back from a message it opened: the page it came from, its card again.

### MailSearch {#qml-mailsearch}

[`crates/sioul-app/qml/MailSearch.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/MailSearch.qml) · based on `ScrollView`

The search by conditions, in the folders' place (MailPage): plain fields, one condition at first, more when asked. The conditions are the mail filters' own (a field, a test, a value; all of them or any), so a search can become a filter as it is. The list beside shows what they find and the reader beside it, so one goes back and forth; the sentence over the list says what is searched. "Clear" returns to the folder.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property bool compact: false`: On a phone the column is a page of its own: its results are one tap away.
- `property var words: null`: What the fields offer, in your language (`mailSearchFields`): read when the search opens.
- `property bool any: false`
- `property bool filterOffered: false`: The window can take a search to the filters' editor: "Make it a filter…" shows.

**Signals**

- `signal changed(bool now)`: A condition changed: the page searches (`now`: Enter was pressed).
- `signal clearRequested`
- `signal showRequested`
- `signal filterRequested(string conditions)`: "Make it a filter…": the conditions, as the filters write them.

**Functions**

- `function json(threads)`: The conditions as JSON, as the filters write them: \{conditions, match\}. `threads`: its results by conversation (the list's own switch, [MailPage.qml](#qml-mailpage)).
- `function start(text)`: Opened: one condition, anywhere, with what the quick search held.
- `function startWith(conditions, any)`: For the window's pictures: conditions given whole, \[\{field, test, value, until\}].
- `function fieldOf(id)`
- `function testOf(field, id)`
- `function kindOf(field, test)`: What a value is, under a field and a test: "nothing", "text", "date", "dates", "size", "kind", "who", and the search's own "account", "folder", "mark", "topic".
- `function firstValue(kind)`: A value to start with, for a kind of value.
- `function setField(index, field)`
- `function setTest(index, test)`
- `function setValue(index, key, value, now)`
- `function add()`
- `function remove(index)`

### MedicinesSection {#qml-medicinessection}

[`crates/sioul-app/qml/MedicinesSection.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/MedicinesSection.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

The medicines and the prescriptions, on the Health page: content, as tasks are, not settings. Each medicine: its name and dose, its times ("08:00 · 20:00"; each take with its amount when they differ, "08:00 · 1 tablet, 20:00 · 2 tablets"; every few days or hours in words), until when; paused or past its last day, quieter. Each prescription: who wrote it, the next visit to the pharmacy and the day to renew it by, in words, the medicines it covers, and "Fetched today". Add and Edit open their forms, the page's ([HealthPage.qml](#qml-healthpage)). Today's doses, and whether they were taken, are in the day's list, not here.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var medicines: []`: As the page's view gives them (`health::medicine_rows`, `prescription_rows`).
- `property var prescriptions: []`

**Signals**

- `signal openMedicine(var medicine)`: A form to open: a medicine's, a prescription's (null: a new one).
- `signal openPrescription(var prescription)`
- `signal openPaper(string file)`: A prescription's scanned paper, its file (TODO 32).
- `signal fetched(string id)`: A prescription's medicines fetched at the pharmacy today.
- `signal showProfessional(string id)`: Shown read-only to a doctor or a pharmacist: a prescription's (its id), or all taken now ("").

**Inline components (used inside this file)**

- `component Heading: RowLayout`: A group's name, and the button that adds to it.

### MicrosoftMail {#qml-microsoftmail}

[`crates/sioul-app/qml/MicrosoftMail.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/MicrosoftMail.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Microsoft's mail (Outlook.com, Hotmail, Live, MSN; Microsoft 365 for work or school) in the mail form: Microsoft takes no password from mail programs, app passwords included, so this form asks none. "Sign in with Microsoft" opens Microsoft's page in the system's browser, and Sioul keeps the access in the system keyring. A personal address is told of Outlook.com's IMAP switch, off until turned on; a work or school one, that its organisation may have to approve Sioul once, with what its administrator does, to copy and forward. An application of your own: its id, and its directory when it is registered for one organisation. When only the mailbox of another login than the address opened (the one Microsoft's page signed in), the form asks before anything is kept. Made the first time an address turns out to be Microsoft's ([AccountsPage.qml](#qml-accountspage)). [docs/microsoft.md](microsoft.md).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string address: ""`: The address, and what was found for it (backend's FoundView).
- `property var found: null`
- `property string againId: ""`: An account signed in again: its id; empty when adding one.
- `property bool ownApp: false`
- `property bool stepsShown: false`
- `property bool adminShown: false`
- `property bool unfoldAdmin: false`: "What your administrator does" unfolded from the start (the page's captures).
- `readonly property bool appKept: …`
- `readonly property bool builtIn: form.sioul.microsoftBuiltIn()`
- `readonly property string kind: …`: "personal", "work" or "unknown", as discovery found it.
- `readonly property bool phone: Qt.platform.os === "android"`
- `readonly property bool asksApp: …`: An application's id is asked: none built in, or yours chosen, and none kept here.
- `property string question: ""`: Microsoft's page signed in another login, and only its mailbox opened: the question, until answered.
- `property string asked: ""`: The same question put in from the page (its captures).

**Signals**

- `signal started`: Something was asked of the backend: the page shows its answer under this form.

**Functions**

- `function reset()`: A new address: its fields emptied.

### MoneyBudgets {#qml-moneybudgets}

[`crates/sioul-app/qml/MoneyBudgets.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/MoneyBudgets.qml) · based on `ListView`

The Budgets page's Budgets tab (the money ledger's design §6): every budget, whatever the hour, under its area's heading, the hour's areas first, each with its one sentence, opening its detail; the reserves; the bank accounts, each with its balance, when its bank's file was last read, "Take in an export…", its rules and, for a processor, how what it receives reaches the bank; the contracts. Made the first time the tab shows.

A list that makes only what is in sight (10 November 2026: on a phone the page reached 532 objects once this tab was opened, against Mail's budget of 400, and more with many budgets): the budgets are its rows, their areas its sections; the reserves, the bank accounts and the contracts follow under them, each made on a phone when it comes in sight, or when something on it is asked for (`bankNow`, `contractsNow`), and let go with the rows when the tab is left. On a computer all three are made with the tab and kept, as before.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property var view: null`: The page's view (`view::BudgetsView`).
- `property bool reservesMade: !tab.window.compact`: The parts under the budgets: on a phone each made once in sight or asked for, kept while the tab shows; on a computer made with it.
- `property bool bankMade: !tab.window.compact`
- `property bool contractsMade: !tab.window.compact`
- `readonly property var bank: …`: Made already, or null: `bankNow` and `contractsNow` make them.
- `readonly property var contracts: …`

**Signals**

- `signal openBudget(string id)`

**Functions**

- `function moodSign(mood)`: How a period should end, as a sign that is no arrow (an arrow folds or opens: rule 8 of the interface): more than planned, as planned, short. The sentence beside it says it in words.
- `function bankNow()`: The bank accounts, made now when they were not yet.
- `function contractsNow()`: The contracts, made now when they were not yet.
- `function showItem(item)`: An item of the tab in view (the bank accounts, the contracts): the list's end laid first, so that every row above it has its place.
- `function lookDown()`: What has come in sight under the budgets is made (a phone's; a computer's is made already).

**Inline components (used inside this file)**

- `component Lower: ColumnLayout`: Under the budgets: the reserves, the bank accounts, the contracts, each a part made once in sight or asked for; until then a place of about its height, so that each comes in sight in its turn.

### MoneyMailTab {#qml-moneymailtab}

[`crates/sioul-app/qml/MoneyMailTab.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/MoneyMailTab.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

The Budgets page's From mail tab ([docs/accounting.md](accounting.md), "From mail"; the money ledger's design §5): every mail about money kept on this device, Sent mail included, newest first, the days as the list's sections, in pages of 60. Each row says its kind, who, the amount (and the fee when the mail states one), its subject, and what became of it, in words. The search on top, the filters folded away and said as words when in use. "Tied or not" is a filter of its own, never the default, never counted. A row opens its message; its menu (a long press, a right click, "⋯"): Open the message, The same as…, Not the same, A payment…, Not a payment, Count it again, each with Undo. Read off the window's thread: a first look says calmly that older mail is still being read.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property var asked: …`: What the filters ask: \{text, from, to, address, account, budget, tied, way, at_least, at_most, kind\}.
- `property var shown: …`: The last page's answer without its rows.
- `property string problem: ""`
- `property string lastAsked: ""`: The question last asked, as sent: only its answer is taken.
- `readonly property bool compact: tab.window.compact === true`

**Functions**

- `function read(page)`: The page asked, read off the window's thread; it comes as `moneyMail`. The answer already there, when it is to the same question, is shown at once: an answer that comes the same changes nothing, and says nothing.
- `function take(text)`: An answer came: its rows put in the list (its first page in place of the list, a later one after it).
- `function moreRows()`
- `function ask(change)`
- `function forget(id)`
- `function plain(m)`: A row as plain data, kept by a menu or a form while the list's rows are reused.
- `function openMessage(row)`: A message in Mail's reader, by its address, else its file.
- `function done(text)`: An act's answer (\{said\} or \{problem\}): its line is the status line's, with Undo.
- `function menuOf(row, item, x, y)`: A row's menu, at the finger on a phone.
- `function named(row)`: What names the row for its acts.
- `function payment(row)`: "A payment…": the form filled from the message; mail kept out by its shape counts again first.

### MoneyOverview {#qml-moneyoverview}

[`crates/sioul-app/qml/MoneyOverview.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/MoneyOverview.qml) · based on `ScrollView`

The Budgets page's Overview ([docs/accounting.md](accounting.md), "The budgets page"; the money ledger's design §6), the tab the page always opens on and the only one that follows the hours: each account in a few sentences until its next income, when its bank's file was last read; what "left for everyday spending" means, once; the one chart, named after its account, whose name chooses another; what the hour leaves out, in words; each budget in words, a declaring one with its turnover; what is coming, week by week. No percentage, no colour, no bar; a shortfall on an account always shows.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property var view: null`: The page's view (`view::BudgetsView`).
- `property string said: ""`: What an act on a movement did, and the question asked once (\{payee, budget, title, way\}).
- `property var asking: null`
- `property string chartAccount: ""`: The account whose chart is drawn; "" for the first.
- `readonly property var chart: …`
- `readonly property alias coming: coming`

**Signals**

- `signal openBudget(string id)`: A budget opened: its ledger and its balance.
- `signal acted(string text, var ask)`: An act's effect, and its question, said here.
- `signal newBudget`

**Functions**

- `function showComing()`: What is coming in view, for the window's images.

### MovementActions {#qml-movementactions}

[`crates/sioul-app/qml/MovementActions.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/MovementActions.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

What a money movement's row offers ([docs/accounting.md](accounting.md), "Moving a movement", "Movements tab"): Change… in the fields its kind allows, where it goes (one budget, or split between two), "The same as…", "Not the same payment" beside a source joined as probably the same, Tie to…, its removal by what it is made from (Delete, asked once; Not this time; Leave out; Not a payout), Put back for one removed, and what tells of it opened (the mail, the letter, the contract). Change…, Tie to… and the removal come with a row that says what it allows (the Movements tab's). Opened by a long press on a phone, a right click or its "⋯" button on a computer. Each act says its effect, with Undo, and a move asks once whether the payee's next movements go there too: your act is the consent.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property var budgets: []`: Every budget, whatever the hour: \[\{id, title\}].
- `property var accounts: []`: The bank accounts, for Change…: \[\{id, title\}].
- `property string problem: ""`: What an act on a movement could not do, in words; "" for nothing.
- `readonly property var changing: changeForm.item`: The form of Change…, once made (the window's tests).
- `property var deleting: null`: The row Delete asks about, until its answer.

**Signals**

- `signal said(string text, var ask)`: An act done: its effect in words, and what to ask once (\{payee, budget, title, way\}, or null).

**Functions**

- `function show(row)`: The menu of a row: \{key, who, amount, cents, budget_id, sources: \[\{kind, words, address, probable, key\}], probable\}; from the Movements tab also \{address, gone, allowed: \{made, fields, removal\}, data\}.
- `function done(text)`: An act's answer (\{said\} or \{problem\}): its line is the status line's, with Undo.
- `function closeAll()`: Every menu and form of it closed (the window's pictures).
- `function changeNow(row)`: Change… from elsewhere than the menu (a movement's pane).
- `function removeRow(row)`: The removal of its kind: Delete asked once, the others at once (each with Undo).
- `function open(address)`: What tells of it opened, as a link to it opens.
- `function answered(text)`

### MovementsTab {#qml-movementstab}

[`crates/sioul-app/qml/MovementsTab.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/MovementsTab.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

The Budgets page's Movements tab ([docs/accounting.md](accounting.md), "Movements tab"; the money ledger's design §4): every movement, newest first, the days as the list's sections, in pages of 60 (one ListView, as Mail's). The search on top; the filters folded away under "Filters…", those in use said as words under the search, each with its ×; the hour's areas as the page's filter says, a typed search reaching every area. No running total, no count, no red: a sum only when the filters ask a question that has one. A row opens on a tap, in a pane of its own with Back: every field, where each fee was read, what told of it (each opens), what it is tied to. Its menu (⋮, a long press, a right click) runs the acts, each with Undo. New movement sits at the top; For the declaration shows the books of a declaration's period (sioul_core::books): what to declare and by when, the VAT summary, the thresholds, and the receipts book, saved as CSV and PDF; each declaration and each DES whose period is over has its "Declared" (kept in the invoices' life on every device, with Undo).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property var asked: …`: What the filters ask: \{text, from, to, account, budget, way, at_least, at_most, told_by\}.
- `property var shown: …`: The last page's answer without its rows: \{page, more, total, chips, filter, accounts, budgets, declares\}.
- `property var detail: null`: The movement open in its pane, as `movementDetail` gives it; null for the list.
- `property var declaration: null`: The declaration shown, as `declaration` gives it; null for none.
- `property string problem: ""`
- `readonly property bool compact: tab.window.compact === true`

**Signals**

- `signal declarationClosed`: The declaration view closed by its Back: the page gives back the tab it came from.

**Functions**

- `function reload()`: The list read again from its first page, as the filters ask.
- `function read(page)`
- `function moreRows()`: The list's end in sight: its next page, while there is one.
- `function ask(change)`: A filter changed: \{its field: its value\}.
- `function forget(id)`: A filter's × pressed: that filter forgotten.
- `function openMovement(address)`: A movement opened in its pane, by its address (a row, a link, a notice).
- `function menuOf(address, item, x, y)`: A row's menu, at the finger on a phone: its movement in full first, for what it allows.
- `function closeDeclaration()`: The declaration view closed: its Back, a phone's Back (BudgetsPage's `back`).
- `function showDeclaration(budget, anchor)`: "For the declaration": a declaring budget's period holding `anchor` ("" for today's).
- `function startNew()`: "New movement".
- `function moreNew()`: For the window's pictures: the form's More… unfolded; the first row with fees or a payout (else the first); every form and menu closed.
- `function firstTold()`
- `function closeForms()`
- `function open(address)`: Opens what a link names: a movement's address, a mail's.

### NeedCard {#qml-needcard}

[`crates/sioul-app/qml/NeedCard.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/NeedCard.qml) · based on [`CardFrame`](#qml-cardframe)

A meal's, a nap's or the night's card, where you are (the unified agenda, part 3): that day's row as Health's list has it (`needItem(date, key)`), read from the health file and the days' changes alone, never a dose record. Its name, its times ("12:10 – 13:00, eating from 12:30"), how that day has it; Edit opens its form for that day (NeedDayForm); its own actions are the menu's (NeedMenu): had already (today, not begun), later, moved, no notice that day, the alarm at the end of that night or nap (a switch), back to usual. A day gone by, or one over: as it was, said so. Health things have no address: no "Tied to it", no Add, no Link.

**Required properties (whoever makes it must give them)**

- `required property var window`

**Properties**

- `property string date: ""`: Its day ("2026-10-28") and its key ("meal:1", "nap:0", "sleep", "added-…").
- `property string key: ""`
- `property var need: null`: What `needItem` read: \{date, title, today, past, later, item: \{…\}\}.
- `readonly property var item: …`
- `readonly property bool changeable: …`
- `readonly property bool alarmOnly: …`: A night begun the day before and not over: its alarm alone.
- `readonly property string kind: …`: Its kind as the timeline names it (the health file's "sleep" is the night).

**Functions**

- `function read()`
- `function act(action)`: That day's change (`changeNeed`): the card, Health and the plan follow.
- `function edit(mode)`

### NeedDayForm {#qml-needdayform}

[`crates/sioul-app/qml/NeedDayForm.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/NeedDayForm.qml) · based on [`SafeDialog`](#qml-safedialog)

One day's meal, nap or night, for that day only ([docs/health.md](health.md)): moved to another time, its times changed (from, to; a meal's minutes to get it ready, a nap's to come back, the night's bedtime), or one added for that day alone, a meal or a rest, named as you like. The usual ones stay as they are, in the page's settings. Nothing about food is asked.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string mode: "times"`: "move", "times" or "add".
- `property var day: null`: The day (`health::DayView`) and its row (`DayItem`); none for "add".
- `property var item: null`
- `property string kind: "meal"`: "meal" or "nap": the kind of the one added.
- `property string problem: ""`
- `readonly property bool night: …`
- `readonly property string shownKind: …`
- `property var keeper: null`: What you typed, kept when the form closes without Save and given back at its next opening for the same day, block and form, until you save or cancel (the unified agenda, part 3): the card host's, \{forms: \{…\}\}.
- `property string loadedForm: ""`
- `property bool closedBySave: false`
- `property bool cancelled: false`
- `property string keptLine: ""`
- `readonly property string ownDate: …`: The day its change is kept under: the row's own (the night's evening: after midnight, today's list holds the night begun the evening before), else the day shown.
- `readonly property string keptKey: …`

**Signals**

- `signal saved`: Saved: the page reads its days again.

**Functions**

- `function typed()`
- `function typedFields()`: The fields typed, those that differ from what was read (`loadedForm`): its times (from, to, bedtime) one group, one typed and the three kept; given back over the day as it is read then, so that a block moved since stays where it went, but for times you typed (review of 590eb18, M2).
- `function keep()`
- `function forget()`
- `function edit(mode, day, item)`
- `function clock(text)`: "8:5" as typed, "08:05" as kept; "" when it reads as no time.
- `function save()`

### NewAgendaForm {#qml-newagendaform}

[`crates/sioul-app/qml/NewAgendaForm.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/NewAgendaForm.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

The form that makes a calendar, with its role (several agendas, part 5): its account, its name, whether it holds events, tasks or both, its colour, whose it is ([WhoseFields.qml](#qml-whosefields), the control of each agenda's line), what it is for and when a personal one reaches you. Used by Agenda ⚙ ▸ Your agendas ("New agenda…"), by Settings ▸ Extensions, when an extension's agenda gets a new calendar (its account and its name proposed, events only), and by the Tasks page ("New task list…", tasks only: `tasksOnly`; a Google account makes it in Google Tasks). Never on this device by itself: the place is chosen in the form (decided 27 November 2026). Made here and on its server by the next sync (`servers::make`, which writes the role's fields, `agendas::set_field`); a person chosen in the list is written as the line writes it (`setAgendaPerson`). `made` gives its place.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var accounts: []`: \[\{id, name, google\}]: the accounts a calendar can be made on (`agenda::setup`'s `accounts`).
- `property var persons: ({})`: The persons each role may name (`agenda::setup`'s `persons`).
- `property bool eventsOnly: false`: For an extension's agenda: events alone, its tasks not offered.
- `property bool tasksOnly: false`: A list of tasks alone (the Tasks page): events not offered.
- `property bool offersCancel: true`: Cancel offered (a form shown in place of nothing, the Tasks page's first list: none).
- `property string problem: ""`
- `property string colour: form.colours[0]`
- `property string whose: "yours"`: Whose it is, until Make: the role, the person chosen, a shared one's name.
- `property string personId: ""`
- `property string name: ""`
- `readonly property var colours: …`
- `readonly property var account: …`

**Signals**

- `signal made(string place)`: Made: its place. Kept: nothing made.
- `signal kept`

**Functions**

- `function begin(account, name)`: Opened afresh: on `account` (by id, "" the first) and named `name`.
- `function sioulWindow(): var`: Sioul's window, with its own properties (its locale), for the person's form.
- `function make()`

### NoteOutline {#qml-noteoutline}

[`crates/sioul-app/qml/NoteOutline.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/NoteOutline.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

The outline of a text note ([NotesPage.qml](#qml-notespage)): its headings in order, each indented by its depth in the heading tree (a level skipped does not widen the step: a heading under one two levels above it sits one step in, not two), each a flat line that leads to its place in the note (`chosen`). A line is as tall as its words — one line when they fit, two at most, cut with "…" — within the width the column gives (260 points beside the note), never widening it. A heading's words are the note's, words from outside: drawn as plain text.

**Required properties (whoever makes it must give them)**

- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var headings: []`: The headings, as Rust gives them: \[\{ level, text, line, drawn, block \}].
- `property int current: -1`: The heading being read, the one the block at the top of the note is under ([NotesPage.qml](#qml-notespage), `readHeading`): its line tinted as the rail's current place is. -1 for none.
- `readonly property int highest: …`: The highest level among them: its headings are not indented and are shown in bold.
- `readonly property var depths: …`: Each heading's depth in the tree: how many headings above it in the note open a level it sits under. A level skipped (an h3 straight under an h1) counts as one step, not two, so the indent follows the nesting, never the bare heading number.

**Signals**

- `signal chosen(var heading)`: A heading pressed: the note goes to it.

### NoticeOpener {#qml-noticeopener}

[`crates/sioul-app/qml/NoticeOpener.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/NoticeOpener.qml) · based on [`QtObject`](https://doc.qt.io/qt-6/qml-qtqml-qtobject.html)

The window's one route for a notice ([docs/notifications.md](notifications.md)): a click on a notice, or its "Open", names its thing by its address, and each scheme goes to the route that shows it ([main.qml](#qml-main)'s `open`). `hint` is where this device last saw the thing: a message's file, an event's file and the time it is for. The pause to move: "Where I stopped"; a meal, a nap or the night: its question; the end of the work day or of the whole day: its sheet; a site's notice: the site, then the web notice's own click (the site opens the conversation), the site alone when it is gone; a message: Mail's reader; an event: its card at that time; a dose: its route as before; a task, a paper, a contract, a budget's line, a letter: where it lives; a file a site offered (an opaque `sioul:download/<id>`): what Sioul kept for it this session, the file, its folder, or the thing in Sioul ([docs/sites.md](sites.md), "Downloads").

**Required properties (whoever makes it must give them)**

- `required property var window`: The main window ([main.qml](#qml-main)): `openThing`, `openSite`, `showParameters`, `sitesPage`, `openFile`, `downloadOpened`.

**Functions**

- `function open(address, hint)`

### NoticeRow {#qml-noticerow}

[`crates/sioul-app/qml/NoticeRow.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/NoticeRow.qml) · based on [`StyleItemDelegate`](#qml-styleitemdelegate)

One row of the Porch ([docs/porch.md](porch.md), "Notices"): a notice, or several of one conversation, said the same way whatever it is: who, what and when on one line on a computer, on two on a phone; an amount, right-aligned in tabular figures; the kind's main action in words (Open, Reply, Call back, See the scan, Open in Budgets); and two quiet actions, Mark read where its item has a read state, and Dismiss, which act at once, the page offering ten seconds to undo them. On a computer each action keeps a column of its own, the same on every row, so that ✕ never moves from row to row; the menu (⋮, a right click, the Menu key or Shift+F10) holds the kind's other actions. On a phone Mark read and Dismiss are in that menu, in words, behind a ⋮ every row shows (a long press opens it too). What a kind shows under its row (a voicemail, a reply's box) is the row's own content. Each entry of the menu is named by its act ("act:read", "act:dismiss", "act:&lt;id>" for the kind's own, Add…'s "add:&lt;kind>", "act:link"), which the Porch's tests check appears once.

The keyboard: Tab reaches the row, then its buttons; Up and Down go to the row above or below, its section's header included, past the row's own buttons; Space or Enter opens it; the Menu key or Shift+F10 its menu. The row is Sioul's own ([StyleItemDelegate.qml](#qml-styleitemdelegate), which the window gives every ItemDelegate), named here so that the QML tests, which have no such interceptor, drive it as the window does.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var notice`: The row's notice (`notices::Notice`): \{id, kind, who, what, when, readable, state\}.

**Properties**

- `property bool compact: false`: Two lines, the quiet actions in the menu: a phone, or a window as narrow.
- `property string iconName: ""`: Its icon, beside who ("" none), and what resting on it says.
- `property string iconTip: ""`
- `property string amount: ""`: An amount, as Budgets writes it ("€62.00"): right-aligned, tabular.
- `property var chips: []`: A few quiet words beside what (an account ranked above, "maybe spam").
- `property bool veiled: false`: Its words kept from view (hostile mail): what in italics, muted.
- `property string note: ""`: A quiet line under it, when its kind has one to say (a code's warning).
- `property string mainText: ""`: The kind's main action, beside it ("" none: a click is its Open).
- `property real mainColumn: 120`: On a computer, the main action's column: as wide on every row, so that the dates end at one place (a longer action widens its own row only).
- `property string mainIcon: ""`
- `property var more: []`: The kind's other actions, in the row's menu: \[\{id, text, icon\}].
- `property var source: null`: What it is, for something new tied to it ([AddMenu.qml](#qml-addmenu)) and a tie to something that exists: \{uri, kind, key, title, name, address, known\}; null: neither offered. `window` opens what is made.
- `property var window: null`
- `default property alias details: under.data`: What a kind shows under the row: its own items.
- `readonly property bool readable: …`

**Signals**

- `signal opened`
- `signal mainPressed`
- `signal readPressed`
- `signal dismissPressed`
- `signal chosen(string id)`

**Functions**

- `function showMenu(at)`: The row's menu, made the first time it opens: at its ⋮, else where the pointer or the finger is.

### OpeningHours {#qml-openinghours}

[`crates/sioul-app/qml/OpeningHours.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/OpeningHours.qml) · based on [`Section`](#qml-section)

An office's opening hours on its card (Contacts; opening.rs, offices.rs): what is true now ("Open until 12:00", "Closed: opens Monday at 9:00"), the hours day by day, when it answers the phone if that differs, the free line for what Sioul cannot count, and where the hours come from and when they were checked. Its buttons: "Look them up…" (only on a card that says it is an organisation's or already holds hours: never a person's name; nothing sent before the person reads what goes), "Change" ([OpeningHoursForm.qml](#qml-openinghoursform)) and "Call back…", a task that follows these hours. On any other card, one flat link, "This is an office, a shop or a practice", marks it as an organisation's (`markOffice`), said with Undo as the contacts' other changes are; the lookup is offered from then on. Read from the backend when the card opens, when the contacts change, and each minute while it shows, since what is true now moves on. Words from the card or a source are drawn as plain text.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var window`

**Properties**

- `property string key: ""`: The card's file.
- `property var shown: null`: What the backend said last (`contactHours`): null before it answers, or for a card gone.
- `readonly property bool has: …`
- `readonly property bool writable: …`
- `readonly property bool stale: …`

**Signals**

- `signal changeAsked(var shown)`: "Change" and "Look them up…" pressed: the page opens their dialog.
- `signal lookUpAsked(var shown)`
- `signal calledBack(var answer)`: "Call back…" made its task: \{uid\} or \{error\}.
- `signal marked(var answer)`: "This is an office…" pressed: \{ok\} or \{error\}.

**Functions**

- `function callBack()`: A second press of "Call back…" within a second makes nothing (two quick presses, one task).
- `function reload()`

### OpeningHoursForm {#qml-openinghoursform}

[`crates/sioul-app/qml/OpeningHoursForm.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/OpeningHoursForm.qml) · based on [`SafeDialog`](#qml-safedialog)

An office's opening hours changed by hand (opening.rs, offices.rs): a week to fill in, day by day, or the short form typed in the window's words ("lu-ve 9-12, 14-17; sa 9-12" in French), each following the other; what Sioul reads in it said under it. A day Sioul cannot count keeps its text in its field, said under it, and goes to the free line at Save; ";" typed in a day is read as ",". One tick, "Open on public holidays" (unticked: closed on those Sioul knows), which `24/7` or hours of their own on public holidays tick. When it answers the phone at other hours, those too; the free line for what Sioul cannot count. Save reads what was typed last first, a word still being composed by a phone's keyboard included. Saved through the contacts' own writer: what Sioul counts is written in OpenStreetMap's syntax, what it cannot goes to the free line, nothing dropped; hours that count the same as the card's are left as they are.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string key: ""`: The card's file.
- `property string name: ""`
- `property string problem: ""`
- `property var reading: …`: What the short form reads as (`readHours`), and the phone's.
- `property var phoneReading: …`
- `property string cardRest: ""`: What the card holds that Sioul cannot count, kept where it is while its hours do not change.
- `property var dayDoubts: …`: The days Sioul cannot count as typed, Monday first: their text stays in their field.
- `property bool daysTyped: false`: A day's field or the short form typed into since they were last read: Save reads them first.
- `property bool shortTyped: false`
- `readonly property var dayKeys: …`: The days' abbreviations in the window's words ("lu ma me je ve sa di").

**Signals**

- `signal saved`

**Functions**

- `function edit(key, shown)`: Opens on a card's hours as its section showed them.
- `function dayField(d)`: A day's field (its row's line's second item), or null before its row is made.
- `function readShort(keep)`: The short form read again, and the days filled from it: a day Sioul could not count keeps its text (`keep`, when the days made the short form).
- `function readPhone()`
- `function fromDays()`: A day changed: the short form made again from the days Sioul counts, in the window's words; ";" typed in a day read as ","; a day it cannot count kept in its field and said; what the short form held that Sioul cannot count (a sentence) kept after them.
- `function doubtfulDays()`: The days Sioul cannot count, as "Tuesday: 9-12 and 2-5", for the free line.
- `function save()`

### OpeningHoursLookup {#qml-openinghourslookup}

[`crates/sioul-app/qml/OpeningHoursLookup.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/OpeningHoursLookup.qml) · based on [`SafeDialog`](#qml-safedialog)

An office's opening hours looked up (hourslookup.rs, offices.rs): first what would be sent, the office's name and where it is, and to whom (the administration's directory for an office in France, the map's search service unless it is set to None or asked Sioul to wait), with what goes along (Sioul's name and version; the window's language to the map), which the person may correct; nothing leaves before they press "Look up", and then one request to each, both at once. Each press has its number: an answer to an earlier press never fills the list of a later one. The answer is a short list, "Is it this one?", each office with its address and hours as plain text, its source named ("© OpenStreetMap contributors"); the one picked has its hours written on the card with their source and the day ("kept on the card" said only when something was written). A number or an address the card lacks is offered after, never written by itself. Nothing found changes nothing; a source that did not answer is said.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string key: ""`
- `property var shown: null`: The card's section as it was (`contactHours`): its name, what it would send, to whom.
- `property string step: "ask"`: "ask", "asking", "answered", "picked".
- `property int press: 0`: The number of the last press of Look up: its answer alone fills the list.
- `property bool changed: false`: The pick wrote something on the card (else it said those hours already).
- `readonly property string sources: …`: Who would be asked, in words; "" when nobody can be.
- `property var found: []`
- `property var failed: []`
- `property bool examples: false`
- `property var offers: ({ phone: "", address: "" })`: What the card lacks that the office picked has: \{phone, address\}.
- `property string problem: ""`

**Signals**

- `signal picked`

**Functions**

- `function begin(key, shown)`
- `function ask()`: The person pressed Look up: the words they see, sent once, with this press's number.
- `function take(office)`
- `function add(what, value)`

### PageHead {#qml-pagehead}

[`crates/sioul-app/qml/PageHead.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/PageHead.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

The one head of a page ([docs/qt-quick.md](qt-quick.md), "The look of each kind of thing", rule 14): its tabs (`tabs`, [Tabs.qml](#qml-tabs)), then one row with the navigation at the left (`navigation`: Today ◂ ▸ and the title, a page's own few actions), the filters after it (written inside it), and the page's ⚙ last at the right (`settings`, [SettingsButton.qml](#qml-settingsbutton)), a page having one. The row wraps when the window is too narrow: each item that does not fit goes on the line under it (the navigation's buttons one by one too), the lines under the first using the head's whole width, each item at its own width (one wider than its line narrowed to it); the ⚙ stays at the right of the first line, never alone on a line of its own, never over an item (a Flow cannot keep its room on one line only: the row lays its items out itself, `lay()`). On a phone (`foldsFilters`), the filters fold behind one button, "Filters", with how many are set; the page hides its filters while `filtersFolded`.

PageHead \{ Layout.fillWidth: true sioul: page.sioul theme: page.theme filtersSet: page.filtersSet tabs: Tabs \{ … \} navigation: Button \{ … \} settings: SettingsButton \{ … \}

PlainComboBox \{ visible: !head.filtersFolded; … \} \}

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property alias tabs: tabsSlot.data`: Its tabs, across the page, above the row.
- `property alias navigation: navigationSlot.data`: At the left of the row: the navigation, a page's own few actions.
- `default property alias filters: row.data`: After them, on the same row while it has room: the filters.
- `property alias settings: settingsSlot.data`: At the right end of the first line: the page's ⚙.
- `property bool foldsFilters: false`: The filters fold behind one button (a phone).
- `property bool offersFilters: true`: That button shown at all (a page's view with no filter: none).
- `property int filtersSet: 0`: How many filters are set, said on that button.
- `property bool filtersShown: false`: Unfolded by that button.
- `readonly property bool filtersFolded: head.foldsFilters && !head.filtersShown`: The filters hidden behind it: the page's filters are not shown.
- `property string filtersName: "pageFilters"`: The button's name, for a page's tests and pictures.
- `readonly property alias row: row`: The row the navigation and filters are laid in, for a page's widths (`row.width`, `row.spacing`).
- `property var watched: []`: The row's items followed, whether a laying out is asked already, and the items narrowed to their line, with their own width (`lay()`).
- `property bool laying: false`
- `property var narrowed: []`

**Functions**

- `function items()`: The row's items in their order: the navigation's, then the Filters button and the filters.
- `function watch()`: Each item of the row followed: its size or its showing changed, the row is laid out again.
- `function layLater()`
- `function lay()`: Left to right, a line after another; the first line keeps the ⚙'s room at its right and is as tall as the ⚙ at least. An item wider than the line it starts is narrowed to it, and given its own width back once it fits (`narrowed`).

### Paths {#qml-paths}

[`crates/sioul-app/qml/Paths.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/Paths.qml) · based on [`QtObject`](https://doc.qt.io/qt-6/qml-qtqml-qtobject.html)

Where a thing moved on the agenda's timeline goes: each kind by its own writer, as its item says (`timeline::Can::drag`), never another. An appointment or a time block moves through its own file (`moveEvent`), a step of the plan is pinned there (`pinTask`), a meal, a nap or the night changes that day (`dragNeed`). Nothing else is ever sent: what may not move says so where it would. Each returns what went wrong, else "" (Rust's writers refuse what their rule refuses, whoever asks).

**Required properties (whoever makes it must give them)**

- `required property var sioul`

**Functions**

- `function wall(ms)`: An instant (ms) as a date whose own clock reads the time zone Sioul shows (`zone::current`, Settings ▸ Hours ▸ Time zone; `zoneOffset`, JavaScript's own offset back).
- `function clock(seconds)`: "09:30", on the clock, from Unix seconds.
- `function local(seconds)`: "2026-10-06T14:30", a time given, from Unix seconds.
- `function drop(thing, part, to, onlyThis)`: `thing` (a row of the timeline: its mover, `can.drag`; its source, its times in Unix seconds) moved: `to` is \{start, end\} of the thing itself in Unix seconds, `part` "body", "top" or "bottom", `onlyThis` for one time of a repeating event. Returns what went wrong, else "".
- `function needEdit(thing, part, to)`: What the day is asked (`health::drag_need`): a meal or a nap moved from its getting ready, or its times (either edge); the night's bedtime (its winding down kept as long) or its waking. `to` holds the new start and end of what was taken: for a meal or a nap its whole time, getting ready and coming back included; for the night its winding down and waking.

### PaymentForm {#qml-paymentform}

[`crates/sioul-app/qml/PaymentForm.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/PaymentForm.qml) · based on [`SafeDialog`](#qml-safedialog)

"A payment…" from a message or a paper letter ([docs/accounting.md](accounting.md), "A payment from any mail"): a short form filled from what it says (who, the amount, the day), any budget, whatever the hour; the message or the letter stays its source. From a sender not verified, it says to check it first.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var budgets: []`: Every budget, \{id, title\}: any may be chosen, whatever the hour.
- `property string source: ""`: The message or the letter it comes from: its address, and its subject or sender.
- `property string origin: ""`
- `property bool doubtful: false`: From a sender not verified: to check before it counts.
- `property string problem: ""`: What went wrong when saving, in words; "" for nothing.

**Functions**

- `function ask(read)`: The form filled from what `paymentFrom` read (`payments::from`), and opened; what could not be read said in the status line.
- `function save()`: Saved into the budget file; what went wrong said in the form, which stays open.

### PdfView {#qml-pdfview}

[`crates/sioul-app/qml/PdfView.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/PdfView.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

A PDF of the notes folder, read in place: pages one under the other, the width of the view (Ctrl and the wheel, or two fingers, zoom), its text selectable (Ctrl+C copies it). Loaded only when a PDF opens.

Its links (decided 3 November 2026), as a link in mail: one to another page of the document goes there; one to the web or to an address shows where it goes first, in a bar under the pages ("Opens example.org: https://…"), and opens only with Open (an address: Sioul's writing window); any other kind (file:, javascript:…) is not followed, and the bar says so. Built from QtQuick.Pdf's own parts (PdfDocument, PdfPageImage, PdfLinkModel, PdfSelection): Qt's PdfMultiPageView opens every link itself.

**Required properties (whoever makes it must give them)**

- `required property url source`

**Properties**

- `property var sioul: null`: Sioul's backend (backend.rs): its words in your language.
- `property var theme: null`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).
- `property var window: null`: The window ([main.qml](#qml-main)): its writing window, for an address.
- `property var openExternally: url => Qt.openUrlExternally(url)`: How a web link is opened, once you said Open: the system's browser (a test puts its own).
- `property real zoom: 1`: The pages' width against the view's: 1, the view's width.
- `property var asked: null`: The link shown in the bar: \{url, host, followed\}; null for none.
- `readonly property alias document: pdf`
- `readonly property alias pages: list`

**Functions**

- `function follow(url, page, location)`: A link tapped: another page at once; the web or an address, its address shown and asked about once; anything else refused, and said.
- `function open()`: Open pressed: an address goes to the writing window, a web link to the browser.
- `function hostOf(link)`: Where a link goes: its host, after any "name@" put before it to mislead; an address's own, decoded (as the Reader says it, [Reader.qml](#qml-reader) `linkHost`).
- `function words(id, args)`
- `function plain(text)`: A button's words as plain text: a button draws rich text otherwise ([Theme.qml](#qml-theme) `plain`).

### PeopleLine {#qml-peopleline}

[`crates/sioul-app/qml/PeopleLine.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/PeopleLine.qml) · based on `Row`

The people a message's header names on one line (To, Cc: [Reader.qml](#qml-reader)): the first ones, each selectable and copied as [PersonText.qml](#qml-persontext) copies, then "+N" for the others, which opens them all in a list, each copied the same way. A long list never stretches the header, and nobody is hidden.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var people: []`: The people, \[\{name, address\}], in the header's order.
- `property int shown: 1`: How many show on the line before "+N".
- `property string title: ""`: The words before them ("To", "Cc"), muted; "" for none.
- `property int pixelSize: 14`: Smaller words, as the header's right side says them.
- `property real maxWidth: 400`: The widest the line may be: each person's words are cut past their share of it.
- `readonly property int others: …`
- `readonly property real room: …`: The room left for the people's words, beside the title and "+N". Never the line's own width, which its words make: a width following them back would never settle.

### PersonChooser {#qml-personchooser}

[`crates/sioul-app/qml/PersonChooser.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/PersonChooser.qml) · based on [`PlainComboBox`](#qml-plaincombobox)

A person of the household chosen for something ([docs/persons.md](persons.md)): an agenda's "Whose name", a child agenda's "The other parent". Nobody said first (or the name an older text gave, when it names nobody here), then the persons of the right relation, then "New person…", which the caller opens.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var persons: []`: \{id, name\}, those this may be.
- `property string personId: ""`: The person chosen now, by id; "" none.
- `property string fallback: ""`: A name said with no person (written by an older Sioul): shown as it is.
- `readonly property var entries: …`

**Signals**

- `signal chosen(string id)`
- `signal newAsked`

### PersonSheet {#qml-personsheet}

[`crates/sioul-app/qml/PersonSheet.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/PersonSheet.qml) · based on [`SafeDialog`](#qml-safedialog)

How someone reaches you (« Comment Camille vous joint »; [docs/attention.md](attention.md)), from a contact's card, a message's sender or a call's line on the Porch: their list and why ("Safe, as the category Friends says"), the list chosen for them, Always through, what each channel does with them at each time, in sentences, and their calls of the month ([docs/porch.md](porch.md)). Blocked and Always through exclude each other: choosing one takes them off the other, and the sheet says so. No times of their own: a person has a list and Always through, the rest is the lists' (What reaches you ▸ By person).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string key: ""`: A card's file or UID, or "" for a sender known by their addresses alone.
- `property string addresses: ""`: A sender's addresses, a JSON array; "" for a card.
- `property var shown: …`: reaches.rs's `person`: \{title, name, who, said, choice, choices, own, always, always_help, lines, times, note, calls_title, calls, texts_title, texts\}.
- `readonly property int callsFirst: 3`: Their calls shown first, the others one choice away ("Their other calls of the month").
- `property bool allCalls: false`

**Signals**

- `signal changed`: Their list or Always through changed: the page that opened the sheet reads them again.
- `signal textsAsked(string id)`: texts: their conversation asked for ([main.qml](#qml-main) opens the Texts page).
- `signal callAsked(string address)`: A call of theirs to open on its card ([CallCard.qml](#qml-callcard)), by its address.

**Functions**

- `function ask(key, addresses)`: The sheet of someone: a card ("" addresses), or a sender's addresses ("" key).
- `function reload()`
- `function change(verb, value)`

**Inline components (used inside this file)**

- `component SheetCall: ItemDelegate`: A call of theirs (\{text, address\}): its sentence, which opens its card by a click, Enter or Space.

### PersonText {#qml-persontext}

[`crates/sioul-app/qml/PersonText.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/PersonText.qml) · based on [`CopyText`](#qml-copytext)

One person as a message's header names them ([Reader.qml](#qml-reader)): a name or an address you can select with the mouse and copy with the system's copy keys, as plain text. A right click, or a long press on a phone, opens a menu of three copies: the name, the address, and "Name &lt;address>"; with no name, the address alone. The long press selects the words too, as a phone selects text. What the message says of itself stays plain text: a "&lt;" opens no tag. The values of every card are copied the same way ([CopyText.qml](#qml-copytext), which this is with the kind "person").

### PhoneMessagesSection {#qml-phonemessagessection}

[`crates/sioul-app/qml/PhoneMessagesSection.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/PhoneMessagesSection.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

The texts and the other apps' notifications your phone brought, rows of the Porch's "From your phone" on a computer ([docs/porch.md](porch.md), "From your phone"; [docs/android.md](android.md), "Messages on your computers"): for the apps you chose there, once the phone let them through and while their sender may reach you; never counted, no badge, never a notification here. A text the Texts page holds is one row, opening it there. Another app's is a row per conversation and part of the day: who, the newest words (or "a picture", or only who and when; a code said, never shown), when, the earlier ones under it. Its main action replies, through the notification's own Reply on your phone while the phone says it works (replies.rs; a text from a number goes as one of Sioul's own texts where this computer reads them), your reply then under their messages with its state in words, Take back while it waits; else text back or call back (the system's app for such links, KDE Connect handing them to your phone; else copy the number). Mark read and Dismiss act at once on every device, with ten seconds to undo; neither touches the phone's notification. The rest is in the row's menu (⋮, a right click, a long press, the Menu key or Shift+F10): Mark as read in the app, with its warning, how they reach you, add to your contacts, block.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`
- `required property var porch`: The Porch ([PorchPage.qml](#qml-porchpage)): its words on notices (`say`), the rows still new (`newOnes`).

**Properties**

- `property var shown: …`: phonemsgs.rs's `view`: \{lines: \[\{ids (their notices), notice, head, what, when, app, said: \[\{time, from, text\}], note, number, dial, known, texted, code, who, answer\}], links: \{tel, sms\}, texts, notices: \[\{conversation, notice, ids, targets, who, first, when, count, sent, late\}]\}; `answer` (replies.rs's `Answer`): \{phone, notice, app, label, line, offered, read, texts, placeholder, note, read_item, read_warning, on_phone, limit, mine: \[\{key, time, text, said, waiting, again, texts\}]\}.
- `readonly property bool canCall: …`
- `readonly property bool canText: …`
- `property string replyingTo: ""`: The line whose reply box is open (by its first notice), and what is typed in each: kept as the lines are read again each minute.
- `property var drafts: ({})`
- `readonly property var textRows: …`: The rows shown: the Porch's section counts them.
- `readonly property var lineRows: …`
- `readonly property int count: …`

**Functions**

- `function act(verb, args)`
- `function reload()`: Made off the window's thread (`ask`): what was last made shows at once, and the new view comes by `answered` ([docs/store.md](store.md), "Threads").
- `function take(text)`
- `function answered(answer)`
- `function send(line, words)`: A reply from the box: through the notification's own Reply (a request the phone decides once), or as one of Sioul's own texts; its state then under their messages. What refused it is said in the box.
- `function takeBack(key)`: Taken back while it waits for the phone, said at once ("Taking it back…", no Take back again; too late, said, when the phone had taken it already); sent again (a new key) where that fits.
- `function sendAgain(answer, mine)`
- `function mainOf(line, canReply)`: A line's main action: Reply where offered; else text back, call back, or its number copied.
- `function moreOf(line, main)`: The rest, in its menu.
- `function chosen(id, row)`

### PlaceMark {#qml-placemark}

[`crates/sioul-app/qml/PlaceMark.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/PlaceMark.qml) · based on [`Icon`](#qml-icon)

Where a calendar, a list of tasks or an address book is kept, beside its name wherever it is listed (28 November 2026): a disk for one on this device only, a cloud for one on a server. Its words ("On this device only", "On example.org") are what a screen reader says of it and what its tip shows; nothing shows for something that is no such collection.

**Properties**

- `property var kept: null`: \{here, words\}, as Rust gives it (`vdir::Kept`); null: nothing shown.

### PlaceOrder {#qml-placeorder}

[`crates/sioul-app/qml/PlaceOrder.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/PlaceOrder.qml) · based on [`QtObject`](https://doc.qt.io/qt-6/qml-qtqml-qtobject.html)

The order of the places, the one list the column of places ([Places.qml](#qml-places)) draws and the keys Ctrl+1 to Ctrl+0 follow ([main.qml](#qml-main)): Porch, Health, Projects (the umbrella of what follows), Mail, Texts, Agenda, Tasks, Contacts, Notes, Papers, Sites, Bookmarks, Letters, Time, Budgets, Supplies; Clients last once they have a page of their own. Rules are not among them: their button is in the bar at the column's foot, after Accounts (the owner's word of 5 December 2026: Rules hold no object of their own, only actions between objects; [Places.qml](#qml-places)). Only the order the menu draws: each place keeps its page's number (`page`), which the code and the tour use everywhere. A place that is not here on this device is left out and the others keep their order: Texts where the device has telephony of its own (its SMS app has them), Bookmarks on a phone.

**Properties**

- `property bool telephony: false`: Whether the device has calls and texts of its own (`sioul.telephony`).
- `property bool android: Qt.platform.os === "android"`: Whether Sioul runs on Android.
- `readonly property var all: …`: Every place, in the menu's order.
- `readonly property var shown: …`: The places this device shows, in that order.

**Functions**

- `function keyAt(index)`: The key of the place at `index` among those shown: Ctrl+1 to Ctrl+9, then Ctrl+0; "" past the tenth.
- `function pageAt(index)`: The page of the place at `index` among those shown, -1 when there is none.

### PorchSection {#qml-porchsection}

[`crates/sioul-app/qml/PorchSection.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/PorchSection.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

One section of the Porch ([docs/porch.md](porch.md), "Sections"), every one alike: a one-line header, its title, a "?" that says the section's help once (on a computer as a tooltip, pressed or on a phone in a popup with what changes it), a chevron that folds it; its folding remembered on this device. Its rows under it ([NoticeRow.qml](#qml-noticerow)). A section with nothing to show is not there at all: no "nothing here".

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property string key`: What its folding is remembered by: "people", "project:&lt;id>", "phone".
- `required property string title`

**Properties**

- `property string help: ""`: What it holds and how things land there, said once.
- `property bool foldedByDefault: false`: Folded until unfolded by hand (Filed, less important, set aside).
- `property int count: 0`: Its rows shown: none, and it is not there.
- `property bool compact: false`: A phone: the "?" opens its popup, a tooltip never shows there.
- `default property alias rows: body.data`: Its rows.
- `readonly property string flag: …`: Unfolded or folded against its usual, on this device (`viewFlag`).
- `property bool turned: section.sioul.viewFlag(section.flag)`
- `readonly property bool folded: …`

**Signals**

- `signal helpAsked`: The "?" pressed: the page shows the help and what changes it.

**Functions**

- `function toggle()`
- `function unfold()`: Unfolded, for the window's pictures.

### ProjectMail {#qml-projectmail}

[`crates/sioul-app/qml/ProjectMail.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ProjectMail.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

A project's mail card: "Mail that comes here by itself", a face over the rules ([docs/rules.md](rules.md), "Faces"; the design of 11 December 2026, §6). Each block is one rule "when a message arrives … tie it to this project", one row of Mail on the Rules page, shown as the five lists a route had: words of its subject and the sender's domain first, then, folded while empty, the sender's address, words of its text, words of an attachment's name. Every list that is filled must hold; inside a list, any value is enough. A value is typed and entered (Enter or a comma); × takes it off, and Backspace in an empty field the last one. Each change is written at once (`setProjectMail`), with Undo in the status line; a new block makes its rule at its first value. The block's switch is its rule's; its menu ⋮: Make a task of each message…, More conditions… (the rules' own editor, what it does fixed to this project), Remove (Undo). A rule of the project the card cannot say is listed as its sentence with Edit in Rules. A route not converted yet shows as a block all the same: the first change made here converts the project's routes, as Rules' Convert does, in the same Undo. The foot says that replies follow, and "These as rules" opens Mail's section of the Rules page, searched for the project. Shown on the project's page ([ProjectsPage.qml](#qml-projectspage)); read again when the rules change.

The same card for a budget (`budget` set, [BudgetsPage.qml](#qml-budgetspage)): "Mail that counts here", one block per rule "when a message arrives … propose (or plan) a line in this budget" (`budgetMail`, `setBudgetMail`), each with its way (money in or out); a new block proposes money out, of the message's amount. Its budget's mail rules not folded into the rules yet are listed as their sentences, read-only. No task to make, no foot about replies; "These as rules" opens Mail's section of the Rules page.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var window: null`: The window, for the rules' editor ([main.qml](#qml-main)'s `editRuleScoped`); none in a test.
- `property string project: ""`: The project, by its id.
- `property string budget: ""`: Or a budget, by its id: the budget's mail card.
- `readonly property bool forBudget: card.budget !== ""`
- `property bool narrow: width < 520`: A phone's width.
- `property var shown: …`: What `projectMail` gives: \{blocks: \[\{id, on, lists, sentence, rule, route\}], others: \[\{id, on, sentence\}], routes, readOnly\}.
- `property bool adding: false`: A block being made, before its first value: shown, written at that value.
- `property string refused: ""`: What the last write refused, in words ("" none).
- `readonly property var lists: …`: The five lists, in their order: the first two always shown, the others folded while empty.
- `readonly property var blocks: …`

**Functions**

- `function reload()`
- `function write(block, field, values)`: A block's lists with one of them changed, written at once; a new block's rule made at its first value. Emptied, the block's rule goes (Remove, with its Undo).
- `function setMail(id, lists)`: One block written, the project's or the budget's.
- `function add(block, field, typed)`
- `function takeOff(block, field, at)`
- `function converted(block)`: A route not converted yet becomes its rule first (the same write, its lists as they are).
- `function switchTo(block, on)`
- `function remove(block)`
- `function moreConditions(block)`: The rules' editor, what it does fixed ([RuleEditor.qml](#qml-ruleeditor)'s `editScoped`).
- `function makeTask(block)`
- `function editInRules(id)`

### ReachesTab {#qml-reachestab}

[`crates/sioul-app/qml/ReachesTab.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ReachesTab.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Settings ▸ What reaches you (« Ce qui vous joint »; [docs/attention.md](attention.md), "The page"; the redesign of 24 November 2026): the rule once, then only the exceptions. On top, the sentence for now and the three states. Then: - The usual rule: a sentence per circle, with how many people and groups it holds, and the one drop-down "Start from"; its explanation behind "?". - Your exceptions: a sentence each, read from every store as differences from the usual (sioul_core::exceptions), with Edit and ✕ (Undo in the status line), and where it does nothing here, a line saying so; "Add an exception…" opens the one card ([ExceptionCard.qml](#qml-exceptioncard)). - What Sioul tells you about, folded: Sioul's own notices, read-only, each with its door, then your rules' (a switch each, a menu with "Add an exception for this…"), and "Tell me about something else…". - Do not disturb comes on by itself: its switches. - Other apps on your phones (on a computer, its own notifications): the switches of this phone for other apps, the gathered times. - Folded: Who is in which circle (Always through, your people by name, the lists of addresses and numbers), and What comes when, worked out: the whole grid, read-only, a press on a cell saying which line decides it, with "Add an exception for this…" ([AttentionGrid.qml](#qml-attentiongrid) on a computer, rows that open on a phone). The words come from the window's `reachesView` (reaches.rs); what is asked and changed goes through `reachesAct`.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var rows`: Settings' rows: this page's own switches (section "attention").

**Properties**

- `property var shown: …`
- `property string view: "rules"`: "rules", or "table" while What comes when, worked out, is open (Settings is wider then).
- `property string rowOpen: ""`: On a phone, What comes when: the row whose moments are open; "" for the list.
- `property string problem: ""`
- `property int removeAsked: -1`: An exception whose ✕ asks first (a phone's table of calls): its place in the list; -1 for none.
- `property string startAsked: ""`: A start that replaces exceptions, asked first: its id and the question.
- `property string startQuestion: ""`
- `property bool helpOpen: false`: The usual rule's explanation, behind its "?".
- `property var lists: []`: Who is in which circle's lists (Settings' "senders"): the addresses, numbers and domains.
- `property var apps: null`: On a phone, its own switches for other apps (appnotes.rs's `setup`: hold, people, shade).
- `readonly property bool narrow: tab.width > 0 && tab.width < 560`
- `readonly property var host: tab.Window.window`: The window ([main.qml](#qml-main)): its status line's button and a person's sheet.
- `readonly property var gridRows: tab.shown.grid.rows || []`: What comes when's rows, and the one open on a phone.
- `readonly property var openRowData: …`
- `readonly property var card: cardLoader.item`: The card that adds or changes an exception, once made.
- `readonly property Asked viewAsked: …`
- `readonly property Asked toldAsked: …`: The Rules page's rows (`ask("rules-view")`, wiring::view): those that tell you, for "What Sioul tells you about" (design of 11 December 2026, §7.5).
- `property var told: []`: What tells you: Sioul's own, kept by their modules, read-only here; then the rules' engine's, yours and its presets, each with its switch.
- `readonly property var toldOwn: …`
- `readonly property var toldRules: …`
- `readonly property Asked appsAsked: …`
- `readonly property Asked listsAsked: …`

**Signals**

- `signal save(string key, var value, var shown)`: A switch changed (Settings saves it, then reads its rows again).
- `signal toTop`: The page scrolled back to its top.
- `signal reveal(var item)`: A part asked for (a door from elsewhere): the page scrolled to it.

**Functions**

- `function reload()`: Made off the window's thread ([Asked.qml](#qml-asked), issue #4): what reaches you reads your contacts, your devices and the hours; the tab shows at once, its rows when they come.
- `function switchTold(row, on)`: A line of "By your rules" on or off: the rule's own switch, or its preset's.
- `function exceptForRule(row)`: "Add an exception for this…": the one card, its What the rule's notice as the card lists it.
- `function addTold()`: "Tell me about something else…": the rule's editor scoped to a notice; no "Then" to choose.
- `function setting(key)`
- `function act(verb, args)`: Asked of the backend (`reachesAct`): its answer, read; a change reads the page again.
- `function remove(line, index, sure)`: An exception taken out: said in the status line with Undo. One that takes more with it (a phone's whole table of calls: its groups' rows, its switches) asks first, under its line.
- `function openCard(exception, start)`: The card, for `exception` (as listed) or a new one starting from `start` (a cell's).
- `function chooseStart(id, sure)`: A start chosen: asked first when it replaces some of your exceptions (`sure` once asked).
- `function show(view, detail)`: A part of the page, from a door elsewhere or the pictures' steps. The older views' names lead to their part: "person", "people", a channel and "rules" to the usual rule; "own" and "exceptions" to your exceptions; "dnd" to do-not-disturb; "circles" to Who is in which circle, unfolded; "table", and a time or a layer ("pause", "sleep"), to What comes when, worked out, unfolded (on a phone at a row, by its id).
- `function openCard_()`: The status line's card, where the three states are pressed with their lengths.
- `function saveList(key, value, shown)`: One of the lists of addresses, numbers and domains changed, over the file as it is now.
- `function readLists()`
- `function openCell(rowId, columnId)`: A cell of What comes when, opened by its row's and column's ids: for the pictures.
- `function closeChoices()`
- `function findNamed(item, name)`: A shown item under this one, by its objectName.

**Inline components (used inside this file)**

- `component Said: Label`
- `component Note: Label`
- `component Strong: Label`
- `component Row_: SettingRow`: One of this page's settings (Settings' rows), by its key; none when the build has none.

### Reader {#qml-reader}

[`crates/sioul-app/qml/Reader.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/Reader.qml) · based on [`Panel`](#qml-panel)

One message, read: what you can do with it on top (reply, forward, file it away), then who wrote to whom apart from the text, its attachments folded, its text with quoted messages and repeated headers set off. Moving, deleting and junking happen at once, with "Undo" in the status line for ten seconds; nothing asks "are you sure?".

Each action has one place ([docs/client.md](client.md), "A message's menus"): Add… makes something new from the message (a task, a contract, a payment, its sender as a contact…), ⋮ acts on the message itself (mark, flag, move, its sender's contact and sheet, its source) and holds "For future mail like this one…", the one door to a rule. Each entry is named by its act (`objectName` "act:…", Add…'s "add:&lt;kind>"), which tst_mailopen.qml checks appears once.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var window`: The main window ([main.qml](#qml-main)), which opens what is asked of it. Drafts, tasks and notes made from the message open there.

**Properties**

- `property string key: ""`: The message, by its file; empty when none is open.
- `property var item: null`: Its entry in the list: trust, and on the Porch the reasons and the screener.
- `property var reading: null`: The message as the backend read it (`readMessage`): its headers, text, attachments and what it is tied to; null while none is read.
- `property bool opening: false`: The message is being read off the window's thread (`readMessage`): the pane says so meanwhile.
- `property bool missing: false`: The message asked for does not read here (moved, deleted, not on this device yet): the pane says so in its place, never a blank page.
- `readonly property string topicWords: …`: Its topic in words: "Chorale · given by you"; "" for none (`mailbox::Row::topic`).
- `readonly property string sureTopic: …`: The topic its menu ticks: the one given (by you, a rule, a folder, a category or the model sure of it), never a guess said "maybe", which a click there would take off (B81) instead of giving; as the mailbox's menu reads it ([MailPage.qml](#qml-mailpage), `sharedTopic`).
- `property var answer: null`: What the window's one opener found (`window.openMail`, openmail.rs), when the message was asked for from elsewhere: \{state, place, reused\}; null for one opened from its list. Until a copy is found, the reader's place says where things stand ("Opening the message…", "Looking for it on your servers…") or why it does not open (gone, unreachable, not here): never a blank page.
- `readonly property string answerWords: …`
- `readonly property bool waiting: …`: No file yet: the opener's sentence alone.
- `readonly property bool showing: …`: Something to show: the message, that it is opening, that it is not here, or the opener's sentence.
- `readonly property var sender: …`: Who wrote, its name apart from its address (`view::PersonView`): "" for a name that only repeats the address. A reading of before has no `sender`: its name and address then.
- `readonly property var toPeople: …`: The recipients, each name apart from its address; from the joined words where none are given.
- `readonly property var ccPeople: …`
- `readonly property bool wideHeader: …`: The header on two lines, the date and the recipients at the right of the sender's: on a computer whose reader has the room; a phone, and a narrow window, stack them.
- `readonly property string shieldWords: …`: What the shield says: the check's word, then what each check found (`view::checks`).
- `property var invite: null`: The invitation the message carries, if any.
- `property string senderContact: ""`: The sender's contact, by file; empty when the sender is not one.
- `readonly property var announces: …`: The site this message announces ("a new item in your secure mailbox"), when it is one of yours.
- `readonly property var source: …`: The message, as what new things are tied to.
- `property bool unread: false`: Read and flagged, as last done here: the server follows.
- `property bool readHereOnly: false`: Opened on a device that is not for its address: read here only, new on the device it is for ([docs/areas.md](areas.md), "Opened elsewhere"); "Mark as read" marks it read everywhere.
- `property bool flagged: false`: Flagged, as last done here: the server follows.
- `property alias reasonsShown: reasonsFold.open`: Why it is in its lane on the Porch, unfolded.
- `property bool attachmentsShown: false`: Attachments stay folded until asked for.
- `property bool historyShown: false`: The quoted history of an HTML message, folded.
- `property string hoveredLink: ""`: The link under the pointer, said in full before anyone clicks it.
- `property bool imagesLoading: false`: Its pictures of the network are being brought (`loadImages`), until the message is read again with them.
- `readonly property var remoteImages: …`: Its pictures of the network not shown: each address once, tracking pictures never among them (reading.rs).
- `readonly property bool imagesNever: …`: Settings ▸ Mail says none loads: the line says how many, and offers nothing.
- `property string linkWarned: ""`: A forged message's link pressed once: said where it really goes; a second press opens it.
- `property bool revealed: false`: What the message is tied to (tasks made from it, notes), read when it opens. A message set aside as hostile shows nothing of itself until you choose to read it.
- `readonly property bool gated: …`: Set aside as hostile and not yet asked for: nothing of it shows.
- `property bool ruleOffered: false`: A rule can start from the message open (its menu asked as it opens; the Porch never holds it).
- `readonly property string role: …`: Its folder's purpose ("inbox", "trash", "junk", "archive", "all"…), for the actions that fit there.
- `readonly property bool settles: …`: A message to settle, Spam or Not spam: your filter flagged it where it lies, a mailbox's row says spam, or it lies in a junk folder.
- `readonly property bool spamBelow: …`: The foot offers Spam: a message to settle, or one in the Porch's review queue. The row's Junk, the same act (mail.rs, `action_of`), is then not offered.
- `readonly property ActionFolds folds: …`: The actions keep their words. On a phone those the row has no room for wait in its ⋮, with their words too ([ActionFolds.qml](#qml-actionfolds)), the least used first: Reply, Archive and Delete stay in the row. On a computer each stays one press away: a row too narrow wraps them onto a second line.
- `readonly property var rowKeys: …`: A mailbox row held by several addresses: each one's copy, as one message.

**Signals**

- `signal closeRequested`: The message is done with here (filed away, deleted, Escape): its page closes the reader.

**Functions**

- `function chooseTopic(from)`: The topic chooser ([TopicMenu.qml](#qml-topicmenu)) under the control pressed, for this message or every copy of its row.
- `function trustColor(level)`: The colour of a sender's check: the accent when verified, the forged colour when forged, else muted.
- `function trustIcon(level)`: The icon of a sender's check, by its level.
- `function loadImages(always)`: Its pictures brought ([docs/client.md](client.md), "Pictures"): this message's, or always its sender's too.
- `function fitted(html, room)`: A message's pictures (reading.rs writes each `<img src="data:…" width="W" height="H">`) never wider than `room`, their height in proportion.
- `function withLinks(html)`: Links in the theme's colour: rich text would draw them pure blue, unreadable on a dark theme.
- `function follow(link)`: A link of the message is followed only to the web or to an address, and only once its address shows below: under the pointer, or after a first tap. An address is written to here, in Sioul, without what the link would fill in.
- `function linkHost(link)`: Where a link goes: its host, after any "name@" put before it to mislead.
- `function showAttachments()`: The attachments unfolded, and the reading scrolled to its end, where they are (the window's images).
- `function attachmentIcon(kind)`: An attachment's icon, by its kind.
- `function act(action, target)`: Filed away, the message leaves the list: the reader closes on it.

### RecentsGuard {#qml-recentsguard}

[`crates/sioul-app/qml/RecentsGuard.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/RecentsGuard.qml) · based on [`QtObject`](https://doc.qt.io/qt-6/qml-qtqml-qtobject.html)

Recents' picture of Sioul kept out while a health card is open (the unified agenda's part 8): on Android 13 and later the overview of apps then shows Sioul's icon and name, not a medicine (`sioul.recentsPicture`, android/main.cpp); back once it closes. Rust does nothing on Android 12 and earlier, whose only way (FLAG_SECURE) would stop your own screenshots too, nor on a computer. [main.qml](#qml-main) says when a health card is open: the Health page shown, a dose's question ([DoseTaken.qml](#qml-dosetaken)), a prescription's date in the card host, an errand's task card there (`isErrand`).

**Required properties (whoever makes it must give them)**

- `required property var sioul`

**Properties**

- `property bool health: false`
- `property bool shown: true`: The picture as last said; Android's own at start: shown.

**Functions**

- `function say()`: Said once at each change, however the change came: Sioul opened on a health card (a dose's notification brings Health) has its binding made true at start, which says it at once (tst_recents.qml).

### RefusedCard {#qml-refusedcard}

[`crates/sioul-app/qml/RefusedCard.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/RefusedCard.qml) · based on [`SafeDialog`](#qml-safedialog)

One item that did not reach its server ([docs/client.md](client.md), "What did not reach its server"; 10 December 2026), opened from its line in the log ([RefusedLog.qml](#qml-refusedlog)) and from the item's own card ("Not on its server yet · Why"): a headed card (the owner's rule 3) that says what happened (the item, where it lives, what Sioul tried, the server's answer in plain words, its status in small print, when and how often), the likely cause, and the ways out that apply, each in one sentence (`refused::view`). A way taken is said on the status line, with Undo where one exists; one refused is said here and the card stays open. Nothing is ever deleted on a server.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var entry: ({})`: The line shown (`refusedEntry`): \{key, title, what, place, tried, cause, cause_line, small, when, wait, held, held_line, ways: \[\{way, label, about\}], into, open\}.
- `property string problem: ""`: What went wrong with a way out, said in the card.
- `readonly property var ways: card.entry.ways || []`
- `readonly property var into: card.entry.into || []`

**Signals**

- `signal acted`: A way out taken: the log reads its lines again.

**Functions**

- `function show(key)`: Opened for one line, by its key, read afresh.
- `function showEntry(entry)`: Opened for one line as given (the item's card read it already).
- `function opener()`: The window, for "Open it" ([main.qml](#qml-main)'s `openThing`); none in a page's tests.
- `function take(way)`

### RefusedLog {#qml-refusedlog}

[`crates/sioul-app/qml/RefusedLog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/RefusedLog.qml) · based on [`SafeDialog`](#qml-safedialog)

What did not reach its server, item by item ([docs/client.md](client.md), "What did not reach its server"; 10 December 2026): this device's one log for every synced type (events, tasks, contacts, notes, papers, letters), opened from an account's card in Settings ▸ Accounts and from a list's "Did not go through" in Agenda ⚙. Each line: the item, its type and where it lives, and when it was last tried; a press opens its card ([RefusedCard.qml](#qml-refusedcard)) with the cause and the ways out. Calm: no count, no badge, no red; a line leaves by itself once its item reaches its server.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property string filter: ""`: Whose lines: all (""), an account's ("&lt;account>"), a calendar's or list's ("&lt;account>/&lt;id>").
- `property var lines: []`: The lines (`refusedLog`), the last tried first.
- `readonly property RefusedCard card: …`: A line's card: its cause and its ways out; a way taken, the lines read again.

**Functions**

- `function read()`
- `function show(filter)`: Opened afresh, for an account, a list, or everything.

### RelatedList {#qml-relatedlist}

[`crates/sioul-app/qml/RelatedList.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/RelatedList.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

What the thing open is tied to, both ways: its notes, the mail it came from, what it waits for and frees, the people, the project. One row each, with how it is tied; a click opens it where it lives, a right click can undo the tie. Read again whenever a tie is made or undone, and whenever what ties read may have changed (`tiesRead`): a new reading published, the tie index made. A thing just made is given to its card before it is written: its first read finds nothing, and the reading that holds it comes later (12 December 2026).

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does. The ties are read there (`related`).
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property string uri: ""`: The thing open, by its address.
- `property var leaveOut: []`: Ties shown elsewhere on the card, by how they read ("Step of"…).
- `property string title: ""`: Its heading; "" for none.
- `property var items: []`: The ties shown: each \{uri, how, title, …\}, those of the kinds left out (`leaveOut`) taken out.
- `property int atMost: 12`: Rows shown at most; "See them all" opens the chain of ties ([ChainPage.qml](#qml-chainpage)).
- `readonly property var shownIn: related.Window.window`: The window that opens the chain, when this list is in Sioul's main window.
- `readonly property var chainOpener: …`

**Signals**

- `signal openThing(var item)`: A tie clicked: the thing it names, to open where it lives.

**Functions**

- `function reload()`: The ties read again, for `uri`.

### RemovalAsked {#qml-removalasked}

[`crates/sioul-app/qml/RemovalAsked.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/RemovalAsked.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Before "Remove its files" ([docs/database.md](database.md), "Removing a device's files"): what goes, with its size, and what stays, in plain words; then the press, or Cancel. Asked where it was pressed: on a device's card ([DevicesTab.qml](#qml-devicestab)), among the devices that no longer count and in what waits to leave the server ([SharePanel.qml](#qml-sharepanel)). Its host says what would go (`removal`, read when it was pressed), which device is asked about (`removing`), and reads its list again once it is done (`reload`).

**Required properties (whoever makes it must give them)**

- `required property var host`: Where it is said: the sharing panel, or the devices' tab.
- `required property string deviceId`: The device's id.

### RemovalCard {#qml-removalcard}

[`crates/sioul-app/qml/RemovalCard.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/RemovalCard.qml) · based on [`SafeDialog`](#qml-safedialog)

Remove… for an agenda or a task list (9 December 2026; [docs/client.md](client.md), "Agendas on their servers"), opened from Agenda ⚙ ▸ Your agendas (its card) and Tasks ⚙ ▸ Task lists (its line): a headed card (the owner's rule 3) that says what it holds, by kind; offers to move every item first into another agenda or list of yours that takes them (the default one first), or to remove them with it; says where it goes (its server, and what that server keeps of it; your devices, for one of this device's own; this device alone, for an account no longer set up), why it cannot go now (meetings with others on a server), which extension's sets go into it and that they go nowhere once it is gone, and where the copy set aside first can be found. Someone else's is left, a calendar read by its address unsubscribed, one whose owner is not known hidden here: each with its own sentence and button. What it would do is read off the window's thread (`ask`'s "agenda-removal": it reads every item); the removal itself runs in Sioul's own thread and says what it did on the status line.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property string place: ""`: The agenda or list, by its place, and its name for the title.
- `property string name: ""`
- `property var removal: ({})`: What removing it would do (`agendaRemoval`): \{act, sentence, note, held, into, blocked, copy, devices\}.
- `property string problem: ""`: What went wrong, said in the card.
- `property bool moving: true`: Its items moved first (true), or removed with it.
- `readonly property var into: card.removal.into || []`
- `readonly property var held: …`
- `readonly property bool holds: …`
- `readonly property bool yours: …`
- `readonly property bool blocked: (card.removal.blocked || "") !== ""`
- `readonly property string target: …`: The place its items go, chosen.
- `readonly property Asked asked: …`

**Signals**

- `signal removed`: Done: the page reads its lists again.

**Functions**

- `function show(place, name)`: Opened afresh for one agenda or list.
- `function take(text)`
- `function confirmText()`: What the main button does, in its words.
- `function confirm()`

### RemovedCopies {#qml-removedcopies}

[`crates/sioul-app/qml/RemovedCopies.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/RemovedCopies.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Agenda ⚙ ▸ Copies of removed agendas (9 December 2026; [docs/client.md](client.md), "Agendas on their servers"): the copy set aside before each removal of an agenda or a list (the last one of each, `agendamoves::copies`), the way back since a removal has no Undo. Each one says what it held and when; it is put back into an agenda or a list of yours that takes its items (each keeps its UID; meetings with others and items already there stay out, and it says so), saved as a calendar file that any calendar program opens, or removed for good on a second press. Shown only when there is one. Read off the window's thread (`ask`'s "removed-copies": it reads every copy).

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var view: ({ copies: [], into: [] })`: \{copies: \[\{file, name, when, line, events, tasks\}], into: \[\{id, label, events, tasks\}]\}.
- `property string problem: ""`
- `property string forgetting: ""`: The copy whose removal is asked, by its file name.
- `readonly property Asked asked: …`

**Functions**

- `function read()`
- `function placesFor(copy)`: The places that take every kind a copy holds.

### RouteTask {#qml-routetask}

[`crates/sioul-app/qml/RouteTask.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/RouteTask.qml) · based on [`SafeDialog`](#qml-safedialog)

A route that makes a task of each message it takes ([docs/notes-folder.md](notes-folder.md), "Routes that make tasks"), modal, its sections headed: Which mail (the project, and the route: its words in one line when it is one of the project's, its sender and its subject's words when it comes from a message), The task (its model: a name, the title's prefix with the title a message gets, its list, the date asked in business days, required and filled with 3, the first estimate), and the supplies it will use. Opened from a route's switch "Make a task of each message" and its Change…, and from a message's ⋮ ▸ "Make a task of mail like this…" ([main.qml](#qml-main)), until both became rules ([docs/rules.md](rules.md), part 10; 13 December 2026: a message's "For future mail like this one…" opens the rule's editor). Saved, when mail already here is like it: "Also for the 12 messages already here", once, never by itself. The projects', the lists' and the supplies' names and the subject are outside words, drawn plain.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var shown: null`: The form as Rust gives it (`routetasks::form`).
- `property bool fromMail: false`: From a message: its route is new, its words typed here; else one of the project's.
- `property var uses: []`: The model's supplies, as the lines have them: \[\{id, quantity\}].
- `property string problem: ""`
- `property var saved: null`: Saved: \{project, route, model, already\}; null before.
- `readonly property var choices: …`: The project chosen among `choices`; the last is "A new project".
- `readonly property bool newProject: …`
- `readonly property bool canSave: …`: Saved only with a project: one chosen, or a new one's name.
- `readonly property var modelChoices: …`: The models to start from: a new one first, then the project's.
- `readonly property string titleShown: …`: The title a message like this gets, as the route would make it.

**Signals**

- `signal kept`: Something was saved: the projects' page reads its routes again.

**Functions**

- `function forRoute(project, route)`: A project's route: `route` as its row has it.
- `function forMail(key)`: A message, by its file: its sender and its subject's words between brackets.
- `function fill(got)`
- `function load(model)`: A model's fields in the form.
- `function words(text)`: Comma-separated words, as the routes' editor reads them.
- `function save()`

### RoutinePanel {#qml-routinepanel}

[`crates/sioul-app/qml/RoutinePanel.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/RoutinePanel.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

A routine played: a small panel on top, one step at a time, its time draining in a neutral colour, the next one said before it comes, the whole routine as a row of dots. When a step's time is up, the routine moves on by itself if it was asked to; else it waits, saying so, never ringing. Done, skip, five more minutes, pause, stop: none of them is counted. On a computer in a window of its own ([RoutinePlayer.qml](#qml-routineplayer)), on a phone over the main window's pages ([main.qml](#qml-main)), so that a phone's Sioul never has a second window ([docs/android.md](android.md), "One window").

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property bool inside: false`: Over the main window's pages (a phone): edged, as a card.
- `property var routine: null`: \{id, title, auto, step: \[\{title, minutes, open\}]\}; null when none plays.
- `property int index: 0`
- `property real stepStart: 0`
- `property real extra: 0`
- `property real pausedAt: 0`
- `property real pausedFor: 0`
- `property real now: Date.now()`
- `readonly property var steps: …`
- `readonly property var step: …`
- `readonly property bool finished: …`
- `readonly property bool paused: player.pausedAt > 0`
- `readonly property real elapsed: …`
- `readonly property real length: …`: At least a second: a step written "0 min" would share its time by zero.
- `readonly property real remaining: player.length - player.elapsed`
- `readonly property bool over: …`
- `property alias face: face`: What the window shows, for the window's images.

**Signals**

- `signal openThing(string what)`: What a step opens: "porch", "sioul:task/&lt;UID>".
- `signal wantsFront()`: Played: brought to the front (its window shown and raised).
- `signal stopped()`: Stopped: its window closes.

**Functions**

- `function play(routine)`
- `function begin(index)`
- `function pause()`
- `function stop()`

### RuleCombo {#qml-rulecombo}

[`crates/sioul-app/qml/RuleCombo.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/RuleCombo.qml) · based on [`PlainComboBox`](#qml-plaincombobox)

A drop-down of things a rule's editor offers ([RuleEditor.qml](#qml-ruleeditor)), as the core declares them (\{id, name, available\}): a type, what happens, a field, a test, an action, where a parameter is taken from. What is not available yet is in the list greyed, its name with "later", and cannot be chosen. Nothing chosen yet, it says `placeholder`. It says `picked(id)`; the editor changes the rule, and `chosen` follows it. Things that name a `section` are listed under it, its name above the first of each (the actions' groups: to this thing, make from it, tie it, tell me).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var things: []`: \[\{id, name, available, section\}]
- `property string chosen: ""`: The id chosen; "" none.
- `property string placeholder: ""`: Said while nothing is chosen.

**Signals**

- `signal picked(string id)`

**Functions**

- `function named(thing)`: A thing's name, with "later" when it cannot be chosen yet.

### RuleEditor {#qml-ruleeditor}

[`crates/sioul-app/qml/RuleEditor.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/RuleEditor.qml) · based on [`SafeDialog`](#qml-safedialog)

A rule, new or changed ([docs/rules.md](rules.md), "The view"): one card with two headed parts, When and Then, built entirely from what the core declares (`sioul_core::wiring::declare::catalogue`, asked once as `rulesCatalogue`): never a control written by hand for a pair of types. When: a type and what happens to it, then conditions, each a field, a test and a value whose control follows the value's kind (words, addresses, domains, a choice, a project, a topic, days, a time, a date, a size…). A new rule starts generic ([docs/rules.md](rules.md), "Making a rule"): its first step asks only what happens, the objects listed under the groups they declare (what others send you, what you keep, money, the moments; a type not built yet greyed with "later"), then what can happen to the one chosen; nothing about mail shows until mail is chosen. The presets wait in one closed fold at its foot, grouped by the type of what happens as the Rules page's sections are, narrowed to one type once it is chosen, and gone when that type has none ([RulePresets.qml](#qml-rulepresets): a sortable table on a computer, a drop-down on a phone), each filling the whole card. Once a message is the thing chosen, a folded line offers to start from a message of the last 30 days instead (the same draft as its menu's "Make a rule from this…"). Once what happens is chosen, the card is the rule's: one condition offered at once on that object's first field, then what it does. A rule opened from a row, a message or a preset skips that step. Then: one action of one type, its parameters each fixed or taken from what triggered the rule ("its subject", "its project"). What the core declares as not yet available is shown greyed with "later", and never chosen. Above the parts, the rule in words, made by the one function that words every rule (`ruleSentence`: the list and the status line say the same); under them, what the rule would have done in the last 30 days (`rulePreview`, off the window's thread), with "Also for these messages" unticked. Save writes it through the core's store; the dialog stays open, saying why, when the store refuses it. Made the first time it opens ([RulesTab.qml](#qml-rulestab), and [main.qml](#qml-main) for "Make a rule from this…"). A face opens it with a scope (`editScoped`): a fixed type of what happens (a project's mail) or a fixed action (a notice), each hidden once fixed and always in the rule saved; the sentence above says the whole rule as ever.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var catalogue: ({ types: [] })`: What the core declares (\{format, types\}), and what the values choose among (\{project, topic, account, list, model, level, contact\}: \[\{id, name\}]).
- `property var choices: ({})`
- `property var draft: null`: The rule as it is being changed (the core's JSON); null when closed.
- `property string sentence: ""`: The rule in words, and what keeps it from being saved ("" none).
- `property string problem: ""`
- `property string refused: ""`: What the store said when saving failed.
- `property var preview: null`: The preview: \{count, text, lines: \[\{subject, from, day, does\}]\}; looking meanwhile.
- `property bool looking: false`
- `property string previewAsked: ""`: The rule as the preview was asked for it: an answer for an older draft is left aside.
- `property bool alsoPast: false`: "Also for these messages" ticked.
- `readonly property bool narrow: form.width < 520`: A phone's width: each label above its control.
- `readonly property bool presetMode: …`: A preset's rule (`preset:<id>`): its "when" and its action are Sioul's, its parameters yours.
- `property bool viewOnly: false`: Shown only (a preset Sioul runs its own way today, a newer Sioul's rule): nothing changes here.
- `property var row: null`: The table's row it was opened from ([RulesTab.qml](#qml-rulestab)): what it did lately, and Remove; null for a new rule.
- `readonly property string step: …`: A new rule's first step ("start": what happens, until an event is chosen), then the rule's ("rule").
- `property string pickedType: ""`: The object chosen in the first step, whose events are shown ("" none yet).
- `property string fixedType: ""`: A face's scope (`editScoped`): the type of what happens ("" any), and the action (\{type, action\}, null any), fixed and hidden; reset by every opening without one.
- `property var fixedAction: null`
- `property var offered: ({ messages: [], presets: [] })`: What a new rule can start from, found off the window's thread: \{messages: \[\{key, subject, from, day\}], presets\}.
- `readonly property var presetsHere: …`: The presets the fold offers: all of them, or those of the type chosen.
- `property bool startsLooking: false`
- `property string find: ""`: A few words to find a message by, and the messages they find (a dozen at most).
- `readonly property var found: …`
- `readonly property var groups: …`: The objects something can happen to, under their groups, in the declarations' order: \[\{id, name, types: \[\{id, name, available\}]\}]; a group with no object left out.
- `readonly property var actions: …`: Every action of every type, as one list: \{type, action, name, available, phase, after\}. One done in its own place (declining a call: the phone's screening) is never offered.
- `readonly property var actionGroups: form.catalogue.action_groups || []`: The actions that can follow the rule's "when", in the declarations' groups: to this thing, make from it, tie it, tell me (`declare::ACTION_GROUPS`), each named once above its first.
- `readonly property var actionsHere: …`

**Signals**

- `signal saved(string id, string section, string said)`: Saved: the rule's id, its section on the Rules page and the status line's words (`saveRule`); the list reads its rules again and lands on it (the store's change says it too).
- `signal removeAsked(var row)`: Remove pressed at the foot: the table removes it (Undo in the status line), or asks first.
- `signal duplicateAsked(var rule)`: Duplicate pressed: the table opens the copy, new, in this editor.

**Functions**

- `function setOn(on)`: The card's switch: a rule of yours or a preset's row turned on or off at once, as its row's switch does (said, with Undo); a new rule, on or off once saved.
- `function putBack()`: "Put back as the preset has it": a preset's own details as shipped, or a rule made from a preset given the preset's "when" and "then" again (its id, its switch kept); saved with Undo.
- `function duplicate()`: A copy of the rule as it stands in the card, new, to change before saving.
- `function edit(rule, viewOnly, row)`: A rule to change (its JSON as the list gives it), or a draft to fill (a message's example, `rulesFromMessage`); none for a new one.
- `function editScoped(rule, scope, row)`: A rule within a face's scope (\{type, action: \{type, action\}\}): the type of what happens or the action fixed, hidden from the card, and kept in the rule whatever else changes.
- `function applyScope()`: The fixed parts put back in the draft: an action kept with its parameters while it is the one fixed.
- `function blank()`: A new rule: nothing chosen yet, not even what it watches (its first step asks).
- `function pickType(id)`: The first step: an object chosen, its events shown; one not built yet is never chosen.
- `function chooseWhen(type, event)`: What happens chosen: the rule's own step, one condition offered at once on its object's first field.
- `function fromPreset(id)`: A preset picked in the first step: the card filled from it (`ruleFromPreset`), every field left to change before saving; saved, a rule of yours that remembers its preset.
- `function fromMessage(key)`: A message chosen in the first step: its draft (`ruleFromMessage`) in this card.
- `function copy(value)`
- `function findIn(item, name)`: An item by its objectName under `item` (the keyboard's way back to an object).
- `function typeOf(id)`
- `function whenType()`
- `function fieldOf(id)`
- `function testOf(field, id)`
- `function valueKind(field, test)`: What a condition's value is: its test's own kind ("has the words" reads words), else its field's.
- `function follows(action)`: Whether an action can follow the rule's "when" (`declare::follows`): any when it says none; else its type ("message"), or its type and event ("call/is-missed").
- `function actionName(a)`: An action on another thing than the one watched (a task's, after a note) acts on those tied to it: said so ("A task tied to it: mark it done"), so that two "give it a tag" read apart.
- `function groupName(id)`
- `function actionOf()`
- `function changed()`: Something changed: the rule said again, its preview looked for again a moment later.
- `function setType(id)`
- `function setEvent(id)`
- `function dropUnfollowing()`: An action that cannot follow the new "when" is let go: the person chooses again.
- `function setMatch(any)`
- `function addCondition()`
- `function removeCondition(index)`
- `function setField(index, id)`
- `function setTest(index, id)`
- `function setValue(index, value, until)`
- `function setAction(type, action)`
- `function setParam(id, value)`: A parameter fixed (a value) or taken from what triggered the rule (\{from: field\}); undefined: unset.
- `function lookBack()`: What the rule would have done in the last 30 days, off the window's thread.
- `function save()`
- `function revealFocus()`: The field being typed in kept in view: a phone's keyboard takes half the screen, and the form scrolls under it. Asked as the focus moves and as the window shrinks.

### RulePresets {#qml-rulepresets}

[`crates/sioul-app/qml/RulePresets.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/RulePresets.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

The presets a new rule can start from ([docs/rules.md](rules.md), "Presets"), in the fold at the foot of a new rule's first step ([RuleEditor.qml](#qml-ruleeditor)), grouped by the type of what happens, in the names and order of the Rules page's sections, a quiet line above each group's first: on a computer a table, one row per preset and four columns, its name, what happens, what it does, and ★ when one of your rules already does exactly what it says; a click on a column's head sorts by it, a second click the other way round. The keyboard browses it without a letter (BÉPO): Tab to the heads and the rows, Up and Down, Home and End, Enter on a head sorts, on a row picks. On a phone, a drop-down of their names under the same groups, ★ first where it applies. Picking one says `picked(id)`: the card is filled from the preset, every field left to change before saving. Each preset is a read-only template here.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var presets: []`: \[\{id, name, when, then, sentence, star, type, group, groupOrder\}], as `rulesStartsFound` gives them.
- `property bool narrow: false`: A phone's width: the drop-down.
- `property string sortKey: "name"`: The column sorted by, and which way.
- `property bool sortUp: true`
- `readonly property var columns: …`
- `readonly property var sorted: …`: The presets by group, then in the order chosen; ties by name, then by id.
- `readonly property bool grouped: …`: More than one group: each named above its first preset.

**Signals**

- `signal picked(string id)`

**Functions**

- `function groupAbove(index)`: The group's name above the preset at `index` when it is its group's first, else "".
- `function sortBy(id)`: A column's head pressed: sorted by it, or the other way round.
- `function widthOf(id)`: A column's share of the width on a computer: the name and the two parts wide, the mark as narrow as its head allows, whole with its ▲ or ▼.

### RulesSection {#qml-rulessection}

[`crates/sioul-app/qml/RulesSection.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/RulesSection.qml) · based on [`Rectangle`](https://doc.qt.io/qt-6/qml-qtquick-rectangle.html)

A section's head on the Rules page ([RulesTab.qml](#qml-rulestab); [docs/rules.md](rules.md), "The page in sections"): open or closed (▾ ▸), the section's name, how many rules it holds and how many of them are off, nothing else: no count of problems, no colour, no switch. One band across the table's whole width, 48 points high on a phone, the whole of it a button. A click or a tap opens or closes it; Shift with a click opens it alone (the others closed); a right click or a long press asks for its menu (Open only this one, Open all, Close all, and for a type, Add a rule under it…). The keyboard is the table's ([RulesTab.qml](#qml-rulestab)): Enter or Space, Shift+Enter, Right and Left, the Menu key. A screen reader hears "Mail, 28 rules, 1 off, open" and gets the same three acts as its own, with no long press needed.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var section`: The section as the core gives it (\{id, name, order, add, type\}).

**Properties**

- `property bool open: false`
- `property int count: 0`: Its rules, how many of them are off, and while a search narrows the page, how many match.
- `property int off: 0`
- `property int matched: -1`
- `property bool current: false`: The keyboard is on it, in the table that has the focus.
- `property bool narrow: false`
- `readonly property string countText: …`: "Mail · 28 · 1 off", or "Mail · 3 of 28" while a search narrows the page.

**Signals**

- `signal toggled`: Pressed: opened or closed; with Shift, opened alone; its menu asked for at a point of it.
- `signal alone`
- `signal menuAsked(real x, real y)`

### RulesTab {#qml-rulestab}

[`crates/sioul-app/qml/RulesTab.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/RulesTab.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

The Rules page's table ([RulesPage.qml](#qml-rulespage), « Règles »; [docs/rules.md](rules.md), "The view"): one table, a row per rule and five columns: on or off, When (what happens), its conditions, Then (what it does), and a mark. A click on a column's head sorts by it, a second click the other way round; a search field and two filters (by what happens, by what it does) narrow the rows. On a phone the same columns fold into a row of two lines, and the column sorted by is chosen in a list. The keyboard browses it without a letter (BÉPO): Tab from the search to the filters, the heads and the table; in the table, Up and Down, Home and End, Page Up and Page Down, Enter to open, Space to turn on or off; the keyboard stays on its rule when the rows move. The table takes the page's whole width, its When column as wide as its words (one line when every rule shares what happens). Every row shows its switch; one kept elsewhere is switched there, its switch greyed here. The table is made off the window's thread (`ask("rules-view")`, [docs/store.md](store.md), "Threads"), and the switches are written there too. A row opens its card ([RuleEditor.qml](#qml-ruleeditor)): the rule, what it did lately, and at its foot Remove (Undo in the status line; a rule a newer Sioul wrote, which cannot be put back, asked first). A rule kept in its own place (a project's route, a budget's mail rule, Mail's filters, a topic's senders) is a row too, marked ↗, opened where it is kept. A rule another one does already is marked = and says so under its row. What Sioul does by itself through the rules' engine (a preset: the calls' tasks, a refused payment's task…) is a row too, its switch here, its one place; its card holds its details and its choices. There is no presets' tab: "Add a rule…" opens a new rule's card, generic at first ([RuleEditor.qml](#qml-ruleeditor)), whose first step offers the presets as templates that fill it. The mark column: ★ a rule as its preset has it, ☆ one made from a preset and changed since (its card offers "Put back as the preset has it"). A card also offers Duplicate: the copy opens new, to change before saving. A rule is turned off by its switch and stays in the table. Everything is done from the table alone: "Add a rule…" (Enter or Space on it) opens a new rule's card; a row opens its card (Enter, a click), which shows the rule, its switch and its parts, saves a change, duplicates or removes it; a row's menu (a right click, a long press, the Menu key or Shift+F10) opens it, turns it on or off, duplicates it or removes it; the Delete key removes the row the keyboard is on, or the rows chosen (asked once), each with Undo. Several rows at once: Shift with the arrows, Space or a click chooses from the row last chosen, Ctrl with Space or a click one more, Ctrl with the arrows moves without choosing, Escape chooses none; on a phone a check column, then a tap. A bar says how many and turns them on or off in one pass (one Undo), duplicates them (the copies off) or removes them, asked once, one Undo putting them all back; a preset's row is turned off, never removed, and a row kept elsewhere is never chosen. Every sentence comes from the core (`rulesView`, one function: the card and the status line say the same words).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var window: null`: The window, for the status line's "Show it" ([RulesPage.qml](#qml-rulespage)); none in a test without one.
- `property var view: …`: What `rulesView` gives: \{rows: \[\{id, kind, on, switchable, when, whenKey, whenOrder, conditions, then, thenKey, thenName, mark, markText, sentence, problem, unknown, rule, open, openText, lately\}], preset, choices, threshold\}], readOnly, note, count, migrate, migrateText\}.
- `property bool answered: false`: The first answer came: until then nothing says "no rule yet".
- `property string removing: ""`: A rule a newer Sioul wrote, waiting for its removal to be confirmed.
- `property var migratePlan: null`: What converting the older settings would do, once asked (`rulesMigratePlan`), and whether it is shown.
- `property bool migrateShown: false`
- `property var privatePreview: null`: A report computed in the app from an MCP request; never returned to the agent.
- `property var privatePreviewQueue: []`
- `property var landing: null`: A rule just saved, waiting for the list to hold it (\{id, section, said\}), then landed on (design of 11 December 2026, §4.4); the row tinted two seconds after, by its id.
- `property string tinted: ""`
- `property string query: ""`: The words searched for, and the action the rows are narrowed to ("" any). What happens has no filter of its own: the sections are that filter, "Open only this one" its gesture.
- `property string thenFilter: ""`
- `readonly property bool narrowed: …`: Narrowed by words or by what it does: a section with no match is hidden, one with matches open.
- `property string sortKey: "when"`: The column sorted by, and which way.
- `property bool sortUp: true`
- `property var selected: ({})`: The rows chosen for the bar's acts (several at once), by id; the row a Shift range starts from.
- `property string anchorId: ""`
- `readonly property var chosen: …`: The chosen rows still shown (the search or a filter may hide some: they are let go).
- `readonly property bool narrow: tab.width < 520`: On a phone: two lines a row, the sort chosen in a list.
- `readonly property var columns: …`: The table's columns, in order.
- `readonly property int cellGap: tab.theme.labelGap`
- `readonly property var editor: editorLater.item`: The editor, once made.
- `readonly property var rowsMenu: rowMenu`: A row's menu (tests and the window's pictures).
- `readonly property var headsMenu: headMenu`: A section's head's menu (tests).
- `readonly property var previewDialog: privatePreviewDialog`: The local-only report (also exercised by the Rules page's test).
- `readonly property var actions: …`: What happens and what is done, each once, for the filters: \{id, name, available\}.
- `readonly property var sectionsAll: …`: The page's sections (\{id, name, order, add, type\}, `rulesView`'s, in their order), and which are open on this device, by id: remembered there (`viewNumber("rules-open.<id>")`: 1 open, 2 closed), else open the first time when it holds a rule of yours (`settleSections`).
- `property var opened: ({})`
- `property var narrowClosed: ({})`: While the words or the filter narrow the rows, the sections closed by hand among those that match: forgotten when the search is cleared, never remembered.
- `readonly property var sectionsShown: …`: The sections on the page: the first two always, a type's while it holds a row; while the words or the filter narrow the rows, those with a match alone.
- `readonly property var matching: …`: The rows the words and the filters keep, whatever is open or closed.
- `readonly property var shown: …`: The rows shown: those kept in the sections open, section by section, in the order chosen inside each (the sections keep their order whatever column sorts).
- `readonly property var lines: …`: What the table draws, line by line: each section's head, then its rows shown while it is open (\{head: true, section\} or \{head: false, row, at: its place among the rows shown\}).
- `readonly property real whenNeed: …`: What the When column needs: its longest words among the rows shown, and its head's.
- `property string askedProject: ""`: A door from elsewhere: a section opened and brought into view (`section`, "" none; nothing else closed), a few words searched for, or one project's rules by its id (`project`), its name searched for once known.
- `property string askedSection: ""`
- `property string askedRule: ""`

**Functions**

- `function isOpen(id)`: A section open now: while narrowed, whenever it holds a match and was not closed during the search (what was open comes back after); else as this device left it.
- `function settleSections()`: Each section known once: open or closed as this device left it, else open when it holds a rule of yours.
- `function setOpen(id, open)`: A section opened or closed, remembered on this device (never shared); while a search narrows the rows, only for as long as it lasts.
- `function setOpenMany(ids, open)`
- `function keepOpen(id)`: A section Sioul opens for you (a door, a rule landed after its save): remembered open, and open in the search too.
- `function toggleSection(id)`
- `function openOnly(id)`: Only this one open, the others closed (Shift+click, Shift+Enter, "Open only this one").
- `function openAll(open)`
- `function matchedIn(id)`: How many of a section's rules the words and the filter keep ("3 of 28"); -1 when nothing narrows.
- `function above(index)`: The cell above a row's, in its section: its When and its Then are left empty when equal to it.
- `function countIn(id)`: A section's rules and those of them that are off, for its head.
- `function offIn(id)`
- `function head(id)`: A section's head, by its id (tests and the window's pictures).
- `function menuForHead(section, item, x, y)`: The section a head's menu was opened on.
- `function reload()`: The table asked again, made off the window's thread: the last one made shows at once, the new one comes by `answered` ([docs/store.md](store.md), "Threads").
- `function showPrivatePreview(found)`
- `function showNextPrivatePreview()`
- `function take(answer)`: The table's answer shown; a card open on a row given its row as it stands now.
- `function folded(text)`: Words compared without case or accents.
- `function distinct(key, name, order)`: Each value of a row's key once, named, in the order of `order`.
- `function widthOf(id)`: A column's width on a computer: the switch's and the mark's fixed; When as wide as its words need, at most a quarter of the room; the conditions and the action share the rest.
- `function headNeed(id, least)`: A fixed column's width: at least `least`, and its head whole with its ▲ or ▼.
- `function canSwitch(row)`: A row's switch can be pressed here: yours (unless the list is a newer Sioul's) or a preset's.
- `function switchText(row)`: What a row's switch says: on or off here, or where it is kept.
- `function markOrder(mark)`: The marks' order when sorted by them: as its preset has it, changed since, a twin, kept elsewhere, none.
- `function glyph(mark)`: A mark as the table draws it.
- `function sortBy(id)`: A column's head pressed: sorted by it, or the other way round.
- `function pageFlick()`: The page's Flickable that scrolls the tab, if any.
- `function reveal(item)`: A row kept in view in the page that scrolls it.
- `function selectable(row)`: Whether a row can be chosen for the bar: yours and presets' rows, never one kept elsewhere.
- `function choose(row, on)`: One row chosen or let go (Ctrl with Space or a click; a phone's check box).
- `function chooseTo(index)`: Every row from the anchor to `index` chosen (Shift with the arrows, Space or a click).
- `function chooseNone()`
- `function switchChosen(on)`: The bar's acts on the chosen rows: on or off where a switch can, copies, removal asked once. Turned on or off in one pass, said once with one Undo: only the rows that change.
- `function removable()`
- `function duplicateChosen()`
- `function removeChosen()`
- `function toggle(row)`: A row's switch: the rule on or off (a preset's in its own setting), said by Sioul; the table read again.
- `function openRow(row)`: A row opened: yours in its card; one kept elsewhere where it is kept; one with nowhere else to go (always on, or no page changes it yet) in its card, read-only, saying why.
- `function menuFor(row, item, x, y)`: A row's menu, at a point of the row (a right click, a long press) or under it (the keyboard).
- `function removeCurrent()`: The Delete key: the rows chosen (asked once), else the row the keyboard is on (Undo in the status line); a preset's row stays, said so; a row kept elsewhere is removed where it is kept.
- `function duplicateRow(row)`: A copy of a row's rule, new, in the card, to change before saving (as its card's Duplicate).
- `function showDoor(section, words, project, rule)`
- `function findRule()`: A rule asked for by its id (a project's mail card's "Edit in Rules"): its section opened, the keyboard on its row, its card open; waits for the list to hold it.
- `function findSection()`
- `function search(words)`
- `function landOn(id, section, said)`: After a save (the editor's answer: the rule's id, its section, the status line's words): its section opened, its row current and in view, tinted two seconds; a change from another device never comes here, so it moves without a tint or a word. Hidden by the search or the filter, the status line says so and offers "Show it", which clears them.
- `function land()`
- `function showLanded(id)`
- `function showOn(id)`
- `function findProject()`
- `function edit(rule)`: A rule to change, or a new one (null), or a draft made elsewhere.
- `function remove(row)`: Removed at once with Undo; one a newer Sioul wrote, which nothing here can put back, asked first.
- `function add()`: "Add a rule…": a new rule's card, generic at first (what happens, on any object).
- `function addAbout(type)`: "Add a rule under …" in a section's menu: the card with that type chosen, its presets one press away.
- `function line(id)`: A rule's row, by its id (tests and the window's pictures).

### RuleValue {#qml-rulevalue}

[`crates/sioul-app/qml/RuleValue.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/RuleValue.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

The value of a rule's condition or parameter, its control chosen by what the core declares the value to be (`value` in the catalogue, [docs/rules.md](rules.md)): words, addresses or domains as one field, several separated by commas; a text, a size or a time as one field; a date; days of the week to tick; a number; a text of several lines with its inserts (an automatic reply's); a switch (yes or no); a choice among declared things (a recognised kind, a circle, a kind of file) or among your own (a project, a topic, an address, a task list, a model of task, a level of notice, a contact) as a drop-down, what is not available yet greyed with "later". A test "between" gives a second control for where it ends. "none" (a test such as "exists") shows nothing. It says `edited(value, until)`, the value always a list; the editor ([RuleEditor.qml](#qml-ruleeditor)) keeps it.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string kind: "text"`: What the value is: "text", "words", "addresses", "domains", "choice", "days", "time", "date", "size", "number", "topic", "project", "contact", "account", "list", "model", "level", "file-type", "paper-kind", "person", "pattern", "paragraph", "flag", "none".
- `property var things: []`: What a choice chooses among: \[\{id, name, available\}].
- `property var value: []`: The value as the rule holds it: a list (any of them holds).
- `property string until: ""`: Where a "between" ends.
- `property bool between: false`
- `property bool single: false`: One value only (a parameter): a field holds it whole, commas and all.
- `property string name: ""`: Its name, for a screen reader.
- `readonly property bool typed: …`
- `readonly property bool listed: …`
- `readonly property bool chosen: …`
- `readonly property var days: …`: Days by their ids, Monday first, when the core gives none.

**Signals**

- `signal edited(var value, string until)`

**Functions**

- `function read(text)`: What a field holds, as the value: a list split at commas, trimmed, domains in small letters.

### SecurityKeyBand {#qml-securitykeyband}

[`crates/sioul-app/qml/SecurityKeyBand.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SecurityKeyBand.qml) · based on [`Rectangle`](https://doc.qt.io/qt-6/qml-qtquick-rectangle.html)

Your security key, asked where you are: a band at the bottom of the writing window when a message is signed at Send, or under the Reader's line when you open an encrypted message with it. What it says comes from Sioul (securitykey.rs): plug the key in (Sioul goes on as soon as it comes), its PIN in a password field with the tries left when some were lost, "Touch your security key" while it blinks, and what went wrong in plain words with what to do: Try again, Let GnuPG release it. No red, no pop-up; the PIN's field is emptied as soon as it is given.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property string context: ""`: Whose band this is: a draft's id, or a message's key.
- `property string purpose: "sign"`: "sign" in the writing window, "open" in the Reader.
- `property var said: band.quiet`: What Sioul says now: \{state, line, tries, warm, action\}.
- `readonly property var quiet: …`: What the band says when nothing is asked: nothing.
- `readonly property bool active: …`: Something is asked or said: the band shows.
- `readonly property bool signing: band.purpose === "sign"`: For a signature at Send (else, to open an encrypted message).

**Signals**

- `signal go(string pin)`: Go on, with the PIN typed ("" for the one Sioul holds).
- `signal unsigned`: "Send unsigned", in the writing window.
- `signal done`: Signed and scheduled, or opened.

**Functions**

- `function start()`: Sioul asks the key: what it says comes back in the band.
- `function say(line)`: Shows what Sioul said before anything was asked (an expired key).
- `function reset()`: Back to nothing asked, the PIN's field emptied.
- `function submit()`: The PIN typed, given to Sioul; nothing when the field is empty.
- `function notNow()`: Not now: what was asked is let go, the band emptied.
- `function release()`: GnuPG asked to let go of the key, which it holds; then Sioul goes on, or says why not.

### ShowMedicines {#qml-showmedicines}

[`crates/sioul-app/qml/ShowMedicines.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ShowMedicines.qml) · based on [`SafePopup`](#qml-safepopup)

"Show to a doctor or pharmacist": a prescription's medicines, or all those taken now, over the whole window, read-only, to hold out across a counter (`health::for_professional`). Large type, one medicine a block: its generic name and strength first, then its brand name, its takes with their amounts, how long it has been taken, who prescribed it. Nothing to tap by mistake: one button, Close; Escape and Back close it too ([HealthPage.qml](#qml-healthpage)).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var shown: …`: The view (`ForProfessional`): \{title, about, medicines, empty\}.

**Functions**

- `function show(json)`

### SiteDownloads {#qml-sitedownloads}

[`crates/sioul-app/qml/SiteDownloads.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SiteDownloads.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

The files the sites offer, on a computer ([docs/sites.md](sites.md), "Downloads"). Qt WebEngine fetches a file whether it is answered or not, so each request (`WebEngineDownloadRequest`, the sites' profile's `downloadRequested`) is accepted at once into a folder Sioul holds for it in its cache (`downloadHold`), where it waits for your answer and goes nowhere else. What the request says (its address, its page, its site, its name) is read once, as it is offered: never its view again, which Qt leaves dangling once the page is gone. Each is asked in its card ([DownloadCard.qml](#qml-downloadcard)), one after the other: over the pop-up that offered it while that shows, else over the Sites page while it is in view; one offered while neither shows waits, the status line saying so. Save says where (`downloadStart`); once the file came whole, Rust checks and places it (`downloadDone`), and a place that refuses it gives its question back (`downloadRefused`). Cancel cancels the request and deletes what came. Failed or cut, nothing is kept, said (`downloadFailed`). Bounds: three files of one site wait at most, more are refused; a file waiting unanswered past 1 GiB, or when less than 200 MiB would stay free, is let go; a site can be refused as a whole until it is closed or reloaded. As Sioul quits, every request under way is cancelled and its folder goes. The requests' states are read from the requests themselves (0 asked, 1 coming, 2 come whole, 3 cancelled, 4 cut: `WebEngineDownloadRequest.DownloadState`): this file does not import Qt WebEngine, so that its tests run without it.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var window: null`: Sioul's window ([main.qml](#qml-main)): its Letters page, shown and raised for a pop-up's file. null in tests.
- `property bool shown: true`: Whether a question may show over the Sites page now: the page in view, the window shown.
- `property var entries: []`: Every file offered and not over yet, in the order offered: \{download, site, popup, key, said, hold, held, answer, whole, over, problem\}.
- `property var asking: null`: The one asked now; null when none.
- `readonly property var card: cardLater.item`: The card, made the first time a file is offered (for the window's pictures too).
- `property alias saveAs: saveAsWindow`: The system's "Save as" window, for "A folder I choose…", and the file it was opened for.
- `property var saveAsFor: null`
- `readonly property var paperForm: paperFormLater.item`: The paper's form, opened once a file filed in Papers is a paper, to correct it.
- `property var refused: ({})`: Sites refused as a whole until closed or reloaded, those that had a file refused this session, those told their fourth file was refused: by key.
- `property var hadRefused: ({})`
- `property var tooManySaid: ({})`
- `readonly property int perSite: 3`: At most this many files of one site wait for an answer.
- `readonly property real largest: 1024 * 1024 * 1024`: A file waiting unanswered is let go past this size, or when less than `keptFree` would stay free.
- `readonly property real keptFree: 200 * 1024 * 1024`
- `readonly property int askedState: 0`: The request's states (WebEngineDownloadRequest.DownloadState).
- `readonly property int comingState: 1`
- `readonly property int whole: 2`
- `readonly property int cancelledState: 3`
- `readonly property int cut: 4`

**Functions**

- `function offer(download, site, page, popup)`: A file a site offers (`site`: the site in Sioul, or null; `page`: the address of the page that offers it; `popup`: the pop-up window it came from, or null), read once now and accepted at once into its held folder.
- `function hostOf(url)`: The host of an address, for the key of a page that is no site of Sioul's.
- `function popupShown(popup)`: A pop-up still there and shown (one gone reads as null).
- `function overPopup(entry)`: Whether the entry's question shows over its pop-up.
- `function canAsk(entry)`
- `function next()`: The next question, when none is asked: the oldest unanswered that can show.
- `function mayRefuseSite(entry)`: A site that had a file refused this session, or has others waiting: its card offers to refuse every file from it.
- `function ask(entry)`
- `function letCardGo()`: The card closed without an answer: its file still waits.
- `function closeSaveAs()`
- `function renamed(name)`: The name in the card's field changed: what the places can take, asked again.
- `function saved(place, name)`: Save pressed: "A folder I choose…" asks the system's window first.
- `function askFolder(entry, name)`: The system's "Save as" window, in the folder chosen last for this site (else Downloads), the name given.
- `function chosen(url)`: The file the system's window gave (a file:// address): its folder and its name, for the file it was opened for.
- `function start(entry, place, name, chosen)`: Where it goes, said: kept with the file; placed now if it came whole, else once it does.
- `function place(entry)`: Rust checks and places it (off the window's thread); `onDownloadFiled` or `onDownloadRefused` follows.
- `function moved(entry)`: A file as its request is now: come whole, placed once answered; failed or cut, nothing kept.
- `function finish(entry)`: Over: no longer followed, its request let go by this file.
- `function letGo(entry, word)`: Let go before it is placed: the request cancelled, what came deleted, said (`word`; "" nothing).
- `function cancel()`: Cancel: what came deleted, the site told when it still sends; its next file's card offers to refuse them all.
- `function refuseSite()`: "Refuse every file from this site": those waiting let go, the next refused until it is closed or reloaded.
- `function forgive(siteId)`: A site closed or reloaded by you: its files are asked again.
- `function closeAll()`: Sioul quits: every request under way cancelled, every held folder gone.
- `function byHold(hold)`
- `function nothingOpen()`: No card nor form open over Sioul's window now.
- `function correctPaper(id)`: A paper made of a file, its form opened to correct it, only while the Sites page is in view and nothing else is open; else its notice opens it.

### SiteFill {#qml-sitefill}

[`crates/sioul-app/qml/SiteFill.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SiteFill.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

A phone's site screen asks the window for a login from Bitwarden (SiteScreen.java, sitefill.rs). The window comes forward with its own cards, the very ones a computer's Sites page and the accounts' forms use: the vault's unlock card when it is locked ([VaultUnlock.qml](#qml-vaultunlock): the master password and a code; no security key on a phone), then, for Fill from Bitwarden, the site's only login at once, else the chooser ([LoginChooser.qml](#qml-loginchooser); Choose a login… always opens it). The login chosen, or the cancel, goes back to Rust once (`siteFillChosen`, `siteFillCancelled`), which brings the site back forward: only the login's id leaves here, never its password. A request is read as this is made (Android may have ended Sioul meanwhile, the site's screen alone made again) and at each `siteFillAsked`. A card closes once its request no longer waits (review of 22 November 2026, finding 8): its screen gone or another site opened (Rust forgot it), or its ten minutes over (Rust then brings the site back, saying that no login was chosen in time). Made on Android only ([main.qml](#qml-main)).

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var asked: null`: The request answered now: \{serial, url, mode ("fill" or "choose")\}; null when none.
- `property bool answered: true`: Its answer handed back already: a card closing after it hands nothing more.
- `property alias unlock: unlock`: For the window's tests: the unlock card and the chooser's holder.
- `property alias chooser: chooser`

**Functions**

- `function take()`: The request waiting, begun unless it is the one under way. An older one still open has its cards closed and needs no answer: Rust keeps the newer one alone. One that no longer waits, none newer coming, has its cards closed and is handed back as cancelled, once: Rust takes that only while it still holds the request (its ten minutes over), and then brings the site back.
- `function next()`: The vault open: Fill from Bitwarden takes the site's only login at once (unless another was chosen there last); else the chooser.
- `function expireIn(request)`: The request read again once its ten minutes are over ("left", in seconds).
- `function choose(item)`: A login chosen, by its id: handed back once.
- `function cancel()`: Nothing chosen: handed back once; the site comes back with nothing filled.
- `function closed()`: A card closed: cancelled once the closing is over, unless a login was chosen meanwhile, the next card opened (the chooser after the vault opened), or another request came.

### SiteRow {#qml-siterow}

[`crates/sioul-app/qml/SiteRow.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SiteRow.qml) · based on [`ItemDelegate`](https://doc.qt.io/qt-6/qml-qtquick-controls-itemdelegate.html)

One site in the Sites page's list ([SitesList.qml](#qml-siteslist)), on a computer and on Android alike: its own icon (its type's until fetched), its name, a quiet mark when silenced, a dot when it has news (never a number). Folded to its icon on a computer's narrow column. On Android, where it opens: in Sioul, or in the browser and why (`opens_line`, siteview.rs). A tap chooses it; its menu comes at a right click, or at a long press on a touch screen.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var site: ({})`: The site, as `sioul.siteList()` gives it.
- `property bool narrow: false`: The column folded to the sites' icons.
- `property bool later: false`: A site for other hours, shown unfolded: quieter.
- `readonly property var kindIcons: …`: Its type's icon, until its own is fetched (sioul_core::sites::TYPES).
- `readonly property string where: …`: Where it opens, on Android: "" on a computer, where every site opens here.

**Signals**

- `signal chosen()`: Chosen: the page opens it.
- `signal menuAsked()`: Its menu asked for, where it is.

### SitesList {#qml-siteslist}

[`crates/sioul-app/qml/SitesList.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SitesList.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

The Sites page's list, on a computer and on Android alike ([SitesPage.qml](#qml-sitespage), android/SitesPage.qml): the sites for these hours first, the others folded under one line ([docs/areas.md](areas.md)); filtered by what a site is for, its type, one of your categories; in your own order or grouped by type, as you left it; each with its icon and its news ([SiteRow.qml](#qml-siterow)). Under the list, Pin a site and the usual sites, as a menu (a whole group pinned at once). On a computer the column can fold to the sites' icons, and the page's ⚙ sits there too.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var sites: []`: The sites, as `sioul.siteList()` gives them.
- `property string openId: ""`: The site open, highlighted.
- `property bool canNarrow: false`: The column may fold to the sites' icons (a computer's).
- `property bool narrow: …`: Folded to their icons, as you left it.
- `property bool settings: false`: The page's ⚙ under the list (a computer's: its colours, Bitwarden).
- `property string note: ""`: Said under the title (Android: where sites open, and what they cannot do there).
- `readonly property var settingsButton: sitesSettings.item`: The ⚙, made on a computer alone (Android's page has none: review C2).
- `property alias presetsMenu: presetsMenu`
- `property alias filterMenu: filterMenu`
- `readonly property var kinds: …`: What a site is, as it behaves (sioul_core::sites::TYPES); your categories come on top.
- `property string areaFilter: ""`: The list filtered, each way at once: what a site is for, its type, one of your categories; "" for any.
- `property string kindFilter: ""`
- `property string categoryFilter: ""`
- `property bool byCategory: list.sioul.viewFlag("sites-by-category")`: The list by type, or in your own order, as you left it.
- `property bool laterShown: false`: The sites for other hours ([docs/areas.md](areas.md)), shown when asked.
- `property var presetTree: []`: The usual sites, as a menu: countries, their groups, the sites.
- `readonly property var categories: …`: The categories your sites have, by name.
- `readonly property string filterWords: …`
- `readonly property var rows: …`: The rows: the sites for these hours, then one line folding the others; each type named once when sorted by it.
- `readonly property var filterLines: …`: What the list shows: what a site is for, its type, one of your categories. One list of lines: a Repeater's lines land out of order in a menu once their model changes.

**Signals**

- `signal chosen(string id)`: A site chosen in the list.
- `signal menuAsked(string id)`: A site's menu asked for, where it is.
- `signal addAsked()`: "Pin a site".
- `signal pinned(string problem)`: Usual sites pinned: what went wrong, else "".

**Functions**

- `function showPresets()`
- `function showFilters()`
- `function pinAll(rows)`: Usual sites pinned: one, or a whole group; those already here stay as they are.
- `function filterOf(what)`
- `function setFilter(what, value)`

### SpamFilter {#qml-spamfilter}

[`crates/sioul-app/qml/SpamFilter.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SpamFilter.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Sioul's own spam filter, under its settings in Settings ▸ Mail (crates/sioul-app/src/spam.rs, [docs/spam-filter.md](spam-filter.md)): the table in use and what it measured; "Train now", the training's progress with "Stop", what the last training found, and what the corpus and the outside material hold; and this device's own switches, never shared: whether it trains by itself, once a week while it charges and is idle, and on which networks its download may go. Every device trains its own, phones included.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var shown: …`: spam.rs's `Status`: \{trains, train_about, train_named, table, measured, refused, running, stopping, progress, fraction, ended, by_itself, by_itself_here, by_itself_line, unmetered, last, corpus, outside\}.
- `property string about: ""`: What it is, in a sentence: the setting's own (settings.rs), said first.
- `property string problem: ""`: Why "Train now" did not start, else "".

**Functions**

- `function read(text)`

### SpanLine {#qml-spanline}

[`crates/sioul-app/qml/SpanLine.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SpanLine.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

One event over several days, as a list draws it through a day (What comes, a phone's Week and Month lists): a thin line in its calendar's colour down the list's left edge, in its lane (`ongoing::Line`, from Rust: the list computes no lane), from a dot at its row on its first day shown to a short bar across, its end mark, on its last day. A tap opens the event.

**Required properties (whoever makes it must give them)**

- `required property var theme`
- `required property var span`: \{id, uid, colour, lane, first, last\}.

**Properties**

- `property real fromY: 0`: Where it starts and ends in its day: its row's middle on its first day (else the day's top, through the gap above), its end mark's on its last (else the day's bottom).
- `property real toY: 0`
- `property string title: ""`: The event's title, for a screen reader.
- `readonly property color tint: …`

**Signals**

- `signal open`

### StoppedCard {#qml-stoppedcard}

[`crates/sioul-app/qml/StoppedCard.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/StoppedCard.qml) · based on [`Panel`](#qml-panel)

Where you stopped: the line left when something interrupted you (a pause, a meal, the night, a timer stopped), shown again until you say it is done, with the task it was about ([docs/tasks.md](tasks.md), "Where you stopped").

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var window`: The main window ([main.qml](#qml-main)), which opens what is asked of it. The line's task opens there.

**Properties**

- `property var stopped: null`: The line kept, as the backend gives it: its words (`text`), when, and the task it was about (`task`, `title`); null when none waits.

**Functions**

- `function reload()`: The line read again from the backend.

### StoreGateWindow {#qml-storegatewindow}

[`crates/sioul-app/qml/StoreGateWindow.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/StoreGateWindow.qml) · based on [`ApplicationWindow`](https://doc.qt.io/qt-6/qml-qtquick-controls-applicationwindow.html)

The screen before the window (storegate.rs; [docs/store.md](store.md), "At start"), shown only when what Sioul keeps on this device is not open yet or plain files wait to be sealed. Waiting for the keyring, it says so and goes on by itself; \*\*Use a way back…\*\* opens it with what the person kept, or starts again from the servers and the other devices. The move shows its progress. A first sealing seals nothing until the person has read what is sealed and what stays in clear, made a recovery code and said it is kept (required), then kept a passphrase or not (optional): only "Seal now" seals, with its progress (the field report of 8 December 2026: it sealed first, asked after, and nobody knew what). Every field has the fields' menu (Cut, Copy, Paste, Select all), the window naming its theme.

**Properties**

- `property bool waysShown: false`: The ways back shown under "Use a way back…".
- `property bool againAsked: false`: "Start again" asked: what it sets aside said, then confirmed.
- `readonly property var gateObject: sioul`: The screen's object (storegate.rs), named `sioul` as the backend is, which the ways back's component takes.
- `readonly property var theme: gateTheme`: The window's theme, which its fields' menus are made from (qml/style/).
- `property string firstStep: "what"`: A first sealing's step: "what" (what is sealed, what stays in clear), "code", "passphrase".
- `property bool codeKept: false`: The recovery code made in step 1, said kept.

### StyleToolButton {#qml-styletoolbutton}

[`crates/sioul-app/qml/style/StyleToolButton.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/style/StyleToolButton.qml) · based on `T.ToolButton`

Every ToolButton of Sioul's windows: cpp/style.cpp gives this file wherever Qt would load the Basic style's own ToolButton.qml ([docs/qt-quick.md](qt-quick.md), "Sioul's overrides of the Basic style"). Basic's tool button as Qt 6.9 and 6.10 write it, which Qt 6.11 loads too (the icon tinted by `icon.color`), but for how it looks, which is [StyleButton.qml](#qml-stylebutton)'s: Basic draws every tool button on a grey square, which reads as a field, and a checked one in the pressed tone. Here an icon alone (⚙, ?, a folder to make) is bare, with a light ground under the pointer, the pressed tone while pressed and a ring with the keyboard's focus; one with words ("Aa") or a lone arrow (◂ ▸) is outlined; checked, it has the selected look (the accent's frame, its tint, bold words, its icon in the words' colour); highlighted and not checked, the accent's fill. A colour icon keeps its own colours. Every size is Basic's.

**Properties**

- `readonly property var shownIn: control.Window.window`: The window's theme ([SioulWindow.qml](#qml-sioulwindow)); a window of Qt's own has none: its palette then.
- `readonly property var sioulTheme: …`
- `readonly property bool hasWords: …`: Words on it, outlined: a letter or a digit (× and ÷ are signs, not letters), or a lone arrow to go back and forth (◂ ▸ ‹ › « »), which is a button too, not a bullet. A cross, a sign or any other symbol alone is an icon, bare.
- `readonly property bool mainAction: …`: The main action; a page that also checks it means a state: it is drawn selected.
- `readonly property bool selected: control.checked`
- `readonly property bool choice: …`: One choice among several, said by the page (`autoExclusive`, or a ButtonGroup): a ✓ before its words when selected. A toggle on its own (Filters, Select) has none.
- `readonly property bool ownColours: …`: Its icon in its own colours: a colour icon would become a solid shape under a tint.
- `readonly property var caret: …`: A caret written at the start or the end of the words (▾ ▸ ▴ ◂, ▼ ▶ ▲ ◀), when the button has no icon of its own: drawn as Sioul's bundled arrow beside the rest of the words, never from a font (Windows 7 drew a box: a report of 5 December 2026; [Caret.qml](#qml-caret)). `text` stays as written, for tests and screen readers. \{name, rest, after\}; null none.
- `readonly property int caretSide: …`
- `readonly property font boldFont: …`: Its words selected: bold, in the family and size the page gave.
- `readonly property color ink: …`: The words' colour, the icon's when it is tinted.

### SuppliesUsed {#qml-suppliesused}

[`crates/sioul-app/qml/SuppliesUsed.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SuppliesUsed.qml) · based on [`SafeDialog`](#qml-safedialog)

A task just done, in one optional press from the status line ([docs/supplies.md](supplies.md)): what it really used ("Change…", or "Supplies used…" for a task that planned nothing), its lines each changeable, "Add a supply"; or, for a task to resupply, "How many came in?", filled with what it is usually bought by. Never asked by itself: the tick applied what was planned already.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string uid: ""`
- `property string mode: "used"`: "used": what it used; "arrived": how many came in.
- `property var info: null`: The task's supplies (`supplies::task_supplies`).
- `property var lines: []`: The lines as changed here, until Save.
- `property string problem: ""`

**Functions**

- `function ask(uid)`: What a task done used, its lines to change.
- `function arrive(uid)`: How many came in, for a task to resupply done: filled with what it is bought by.
- `function save()`

### SupplyCard {#qml-supplycard}

[`crates/sioul-app/qml/SupplyCard.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SupplyCard.qml) · based on [`SafeDialog`](#qml-safedialog)

A supply's card ([docs/supplies.md](supplies.md)), modal, its sections headed: What it is (the product: the fields most used first, the rest behind "More", its own fields among them; each saved as it changes; its EAN with "Read a code", "Look it up" and "Compare prices", each only on a press), From a code (what a code just read says, and what it can fill), In stock (the number, with Received… and Count again…), Items (each lot or box that came in, first expired first: its count, its day in, its expiry, its batch, its order and the order's mail; the used up folded), Planned (the open tasks that will use it, a flat list of links), History (its movements, newest first, each saying why, a task's as a link; the whole ledger one press away), and Archive. A new supply: its fields and its first count, made at Save, a code's expiry and batch with it. No colour of alarm anywhere: "low" and "none left" are quiet words. The supply's name, its category and the tasks' titles are the person's own words, drawn plain.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property var categories: []`: The categories in use, to choose one again; the projects: \[\{id, title\}].
- `property var projects: []`
- `property string supplyId: ""`: The supply shown; "" for a new one.
- `property var shown: null`: Its card as Rust gives it (`supplies::card`); null for a new one.
- `property string problem: ""`
- `property bool historyAll: false`: The whole history, past its last ten lines.
- `property string asking: ""`: The movement asked in place: "received", "count", "arrived" (a task to resupply done elsewhere), or "".
- `readonly property bool fresh: card.supplyId === ""`
- `readonly property int historyShort: 10`: Ten lines of history at first.
- `property bool more: false`: The fields behind "More", shown.
- `property var reading: null`: What a code just read says (`supplies::code_read`), until used or left; null none.
- `property var codeFilled: null`: What the code filled, said with Undo (\{line, before\}): before, the fields as they were; null none.
- `property var fieldDefs: []`: The supplies' own fields (`[supplies.field.<id>]`): the card's, or read for a new supply.
- `property var freshFields: ({})`: A new supply's own fields' values, kept until Save.
- `property var freshItem: ({})`: A new supply's first item, what a code said of it: \{expiry, batch\}.
- `property bool lookingUp: false`: "Look it up": asked and not answered yet; then its line ("Found on Open Food Facts.").
- `property string lookedUp: ""`
- `property var itemsOpen: ({})`: The items opened for their details, by id; the used up shown.
- `property bool usedUpShown: false`
- `property string countingItem: ""`: The item being counted again, by id; "" none.
- `property bool addingField: false`: A new field asked in place, its name and type.
- `readonly property string ean: …`
- `property string tie: ""`: A new supply's tie: the address of what Add… made it from, tied once made ("" for none).
- `property string freshPicture: ""`: A new supply's picture, from a lookup, kept until Save.

**Signals**

- `signal saved`: Something was saved: the page reads the supplies again.

**Functions**

- `function begin(fill)`: A new supply, its fields empty; from Add… (`fill`, `work::add_fill`), its name from the title and its tie.
- `function show(id)`: A supply's card, by its id.
- `function readCode()`: "Read a code": the camera on a phone, an image anywhere ([CodeScan.qml](#qml-codescan)).
- `function fromCode(read, lookUp)`: What a code read says, on this card (`supplies::code_read`), the code the person chose and used: an EAN fills an empty one at once; a new product's fields are filled; the rest is offered (an item, a link, a note). What was filled is said, with Undo (`codeFilled`). `lookUp`: the person asked to look the EAN up too.
- `function sameGtin(a, b)`: Whether two GTINs as typed or read name the same product (an EAN-13 and its GTIN-14 with a 0 before it).
- `function saidFilled(keys, before)`: What the code filled, in one sentence with Undo; nothing said when it filled nothing.
- `function undoFilled()`: Undo: the fields as they were before the code filled them.
- `function codeIsThis()`: Whether the code read names this product (or names none yet): an item of it may be added.
- `function itemFromCode()`: "Add an item" from what the code said: the item's fields filled.
- `function lookUp()`: "Look it up", on a press: asked of Open Food Facts and its sisters.
- `function found(ean, text)`: What the lookup found fills what is empty (a new supply's name too); nothing typed is replaced.
- `function compare()`: "Compare prices": the browser on a web search for the EAN (Settings ▸ Supplies says which).
- `function fieldChanged(id, value)`: A field of the supplies' own changed: kept until Save on a new supply.
- `function fieldValue(id)`
- `function toggleItem(id)`: An item's details opened or closed.
- `function itemChange(id, field, value)`: What is known of an item changed, one field at a time.
- `function countItem(id, quantity)`
- `function chooseMail(id)`: An item's order mail chosen among your mail ("Link to…" in its choosing mode).
- `function addField()`: A new field for every supply, asked in place: a name and a type of the clients' records.
- `function reload()`
- `function fill()`
- `function changeAll(change)`: Several fields changed at once (what a lookup found).
- `function change(field, value)`: One field changed: saved at once on a supply's card; kept in the form of a new one until Save.
- `function make()`: A new supply made of its form, with its first count (its first item, with what a code said of it).
- `function ask(what)`: Received… or Count again…, said in place: its field first.
- `function moved()`

### SupplyLines {#qml-supplylines}

[`crates/sioul-app/qml/SupplyLines.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SupplyLines.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

A task's lines of supplies ([docs/supplies.md](supplies.md)): a supply and how many, a line each, and "Add a supply". In the task's form, what it plans to use; on a task done, and in the status line's "Change…", what it really used. Each change gives every line back at once (`edited`), as \[\{id, quantity\}]; the names are the person's own words, drawn plain. Fits a phone's width: the supply takes what the quantity and × leave.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var choices: []`: The supplies to choose from: \[\{id, name, unit\}].
- `property var value: []`: The lines: \[\{id, quantity\}].
- `property bool editable: true`: Lines can be changed (a task you only read: shown, never changed).
- `readonly property var offered: …`: The choices, a supply a line names that is no longer kept among them too (archived, gone).

**Signals**

- `signal edited(var value)`: A line changed, added or taken off: every line as it is now.

**Functions**

- `function number(text)`: A quantity as typed, "1,5" or "2": its number, or NaN.
- `function shown(quantity)`
- `function changed(index, line)`

### TagChip {#qml-tagchip}

[`crates/sioul-app/qml/TagChip.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/TagChip.qml) · based on [`Rectangle`](https://doc.qt.io/qt-6/qml-qtquick-rectangle.html)

A tag as every list and card shows it ([docs/looks.md](looks.md)): its icon before its name, when it has one; its colour tinting the edge, the icon and the name, when one was chosen; else the text's colour (monochrome by default). One chip for every type's tags: a mail's topic, a task's or an event's category, a note's tag. × takes it off, where the card lets it.

**Required properties (whoever makes it must give them)**

- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)), with the tags' looks.

**Properties**

- `property string kind: ""`: Its type's tags, each type its own set (sioul_core::looks::KINDS): "topic", "category", "note", "bookmark", "group" (a contact's), "supply", "paper", "letter".
- `property string name: ""`: The name shown.
- `property string key: chip.name`: What its look is kept under: a topic's id; the name for any other tag.
- `property string prefix: ""`: Words before the name ("#" for a task's category, as before).
- `property bool framed: true`: Its edge: a chip in a card has one; a tag within a line of words, none.
- `property bool quiet: false`: Quieter, within a line of other quiet words (a row's place and topic).
- `property int pixelSize: 13`
- `property bool strong: false`: A heading's weight (a group of supplies under its category).
- `property color plain: …`: Its colour without a look: the text's, the muted one when quiet, or a heading's own.
- `property bool removable: false`: × shown, with what it says to a screen reader.
- `property string removeName: ""`
- `readonly property var look: chip.theme.tagLook(chip.kind, chip.key)`
- `readonly property bool coloured: …`
- `readonly property color tint: …`
- `readonly property string iconName: chip.look !== null ? chip.look.icon : ""`

**Signals**

- `signal removeAsked()`

### TagField {#qml-tagfield}

[`crates/sioul-app/qml/TagField.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/TagField.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

A thing's tags being written ([docs/looks.md](looks.md)): each a chip with its look ([TagChip.qml](#qml-tagchip)), × taking it off, then a field where more are typed, separated by commas, added on Enter. Each type keeps its own set of tags (`kind`). The form reads `written()`, what is still typed included.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string kind: ""`: Its type's tags: "paper", "letter"… (sioul_core::looks::KINDS).
- `property var tags: []`: The tags, each once.

**Functions**

- `function add(text)`: Tags added from `text`, "car, home": each trimmed, each once, compared without case.
- `function written()`: The tags as the form sends them, what is still typed included: "car, home".

### TagLookEditor {#qml-taglookeditor}

[`crates/sioul-app/qml/TagLookEditor.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/TagLookEditor.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

A tag's look, edited ([docs/looks.md](looks.md)): the one block every type's settings open (Mail ⚙ ▸ Topics, Tasks ⚙ and Agenda ⚙ ▸ Categories). The tag as it shows; its name, where the type lets it be renamed here; its icon (a search over Breeze's whole set, the results as a grid, "No icon"); its colour, off by default, then the theme's accessible palette and any other colour. Each choice is written at once, to the shared settings (`sioul.setTagLook`), and every device shows it.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string kind: ""`: Its type's tags ("topic", "category", "note", "bookmark"), the name shown, and the key its look is kept under (a topic's id; the name for others).
- `property string name: ""`
- `property string key: editor.name`
- `property bool renamable: false`: Its name may be changed here: `renameAsked` says the new one, the caller renames.
- `property string problem: ""`
- `property var found: []`: The icons found for the words typed (`sioul.iconSearch`): \[\{name, folder, coloured\}].
- `property bool colourAsked: false`: The colour switched on before one is chosen: the palette shows.
- `readonly property var look: …`
- `readonly property string icon: …`
- `readonly property string colour: …`

**Signals**

- `signal renameAsked(string name)`

**Functions**

- `function write(icon, colour)`: Written at once; what went wrong said under the block.
- `function search()`
- `function contrast(a, b)`: The contrast of a colour against the page, light or dark (WCAG's ratio).

### TagLooksSettings {#qml-taglookssettings}

[`crates/sioul-app/qml/TagLooksSettings.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/TagLooksSettings.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

A type's tags with their looks ([docs/looks.md](looks.md)), in that type's own settings: Tasks ⚙ and Agenda ⚙ show the categories tasks and events share; Notes ⚙ the notes' tags, Contacts ⚙ the contacts' categories, and so on for bookmarks, supplies, papers and letters, each type its own set. Each tag as every list shows it ([TagChip.qml](#qml-tagchip)), then "Icon and colour…", which opens the one editing block ([TagLookEditor.qml](#qml-taglookeditor) in [TagLookDialog.qml](#qml-taglookdialog)). The tags are those in use (the open tasks' categories; the others' `tagsInUse`) and those given a look already.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string kind: "category"`: Its type's tags: "category", "note", "group"… (sioul_core::looks::KINDS).
- `property string about: ""`: What it is, in a sentence: the setting's own, said first.
- `property var inUse: []`: The tags in use, read when the block shows.
- `readonly property var names: …`: In use, then those with a look only; each once, compared without case.

**Functions**

- `function read()`

### TakesEditor {#qml-takeseditor}

[`crates/sioul-app/qml/TakesEditor.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/TakesEditor.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

A medicine's takes at set times each day, as rows ([MedicineDialog.qml](#qml-medicinedialog), [PrescriptionDialog.qml](#qml-prescriptiondialog)): each its time, picked ([TimeField.qml](#qml-timefield)), and its own amount, only when it differs from the medicine's dose ("2 tablets" at 20:00, the dose "1 tablet" at the others); Add a take adds a row, each row can be taken out. The amounts and the times are read when the form saves (`takes()`): no take, two at one time, are said then (`health::apply_medicine`).

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property string usual: ""`: The medicine's dose, what a take with no amount of its own is given: its field's hint.

**Signals**

- `signal edited`: A take changed, added or taken out by hand (not when `load` fills the rows).

**Functions**

- `function takes()`: The takes now, \[\{time, amount\}], in the rows' order.
- `function load(takes)`: Rows for `takes` (\[\{time, amount\}]); one at 08:00 when there are none.
- `function add()`: A new take at a usual time not taken yet: morning, evening, noon, then the hours between.

### TaskPanel {#qml-taskpanel}

[`crates/sioul-app/qml/TaskPanel.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/TaskPanel.qml) · based on [`Panel`](#qml-panel)

One task, open on the right: its details first (its title, what to do with it now: start, done, not now; its steps, what it waits for and frees, its fields in words, its notes, everything tied to it), then "Edit" turns them into its form: every field, its dates, length, costs and gain, project and notes. Each change is saved as it is made: only the lines that changed are written. A task done asks, quietly, "How was it?".

A new task opens here too, every field unfolded, its list and what it is for first, preset (`startNew`; the list decides who can see it), then its title: the fields are kept in the form until the title is given (Enter, or leaving the field: another field, ✕, Escape, Back); the task is made then, with all of them, and the panel goes on as any task's. Left with no title, nothing is made.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var window`

**Properties**

- `property string uid: ""`
- `property var detail: null`
- `property var readEdit: null`: The form as the panel last read or saved the task: each save says it, and only what was changed since is written over the file as it is then (a tick or a drag elsewhere meanwhile stays: `TaskEdit::changed_over`).
- `property bool moreShown: false`
- `property var projects: []`: The projects a task can belong to: \[\{id, title\}].
- `property var kinds: []`: The kinds of task, as you named them: \{id, label\}.
- `property var categories: []`: Every tag in use, to choose one again.
- `property bool making: false`: A new task's form, not made yet: its title to give first.
- `property bool editing: false`: A task's form, its fields open to change ("Edit" on its details).
- `property alias feltShown: feltFold.open`: "How was it?" unfolded, on a task done: its fold's own state.
- `property string madeUid: ""`: The task just made from the form: its form stays until it is read back.
- `property bool areaByHand: false`: A new task's domain set by hand: a list chosen after no longer presets it.
- `property bool unsaved: false`: Fields changed after the making, before the reading: saved once it is read.
- `readonly property var card: panel.detail ? panel.detail.card : null`
- `readonly property var refused: …`: Its line among what did not reach its server, read with its details; null when it has none. (A page's stand-in for Sioul without it: none.)
- `readonly property var save: …`: Its writes under way or failed (backend `taskwrites`, `taskSaves`: \{saving, problem, failed, to\}): every change is written off the window's thread, on the task's own line.
- `readonly property bool saving: …`
- `readonly property bool busy: …`: Written, or written and waiting for the plan that reads it (`settling`): the form keeps what it asked, and no second order is sent; read again once its plan is published, or at once after a failure, which shows the file as it is (review F1).
- `readonly property bool fresh: …`: The form of a task not read yet: new, or just made (`newTaskForm`, no card).
- `readonly property bool canEdit: …`
- `readonly property bool form: …`: The form shows (a new task, one just made, or "Edit"); else its details.
- `readonly property bool done: …`
- `readonly property var costs: …`: The four costs; the gain apart.
- `readonly property var limited: …`: What its list does not keep (Google Tasks): greyed, never hidden.
- `readonly property int nextGap: …`: The gap the next wait added takes, in minutes (the form's "Then wait"): 0, none; in calendar months (`nextGapMonths`) when months are chosen, then 0 here.
- `readonly property int nextGapMonths: …`
- `readonly property real naturalWidth: …`: Its natural width, which the page gives it beside the list ([TasksPage.qml](#qml-taskspage)): its fields at about 70 characters of the body font, a readable line, or its tiles side by side, whichever is wider; no cap of its own ([docs/qt-quick.md](qt-quick.md), "An editing card's width").
- `readonly property alias costTiles: ratingsTop`: The costs' tiles (for the window's tests and pictures).
- `readonly property var marginMinutes: [0, 5, 10, 15, 20, 30, 45, 60, 90, 120]`
- `property string dragStep: ""`: Its steps in their order ([docs/tasks.md](tasks.md), "Steps in order"): one dragged with a mouse in the form, the step it is dropped before ("": after them all); moved by its menu, or Alt+↑ and Alt+↓.
- `property string dropBefore: ""`
- `property int menuStep: -1`: The step whose menu is open, by its place; the one to give the keys back to once read again.
- `property string focusStep: ""`
- `readonly property bool canMoveSteps: …`
- `property var composedAsk: null`: A change of a composed task that asks first (what it would lose): its sentence, and what goes on when asked again; null when none waits.

**Signals**

- `signal closed`
- `signal focusRequested(string uid, int minutes)`
- `signal made(string uid)`: A new task made from the form, once its title was given.
- `signal remakeAsked(var edit)`: A new task whose making failed (its list gone): its order set aside, its form again with its fields, to choose a list; the card host starts the form (`remakeAsked`).

**Functions**

- `function keeps(field)`
- `function reload()`
- `function startNew(source)`: A new task's form: blank, or what Add ▾ makes from `source` (a card's \{uri, key, start\}: its title, its tie). Returns what went wrong, else "".
- `function makeAgain()`
- `function restoreEdit(edit)`: A new task's form given back its fields (`makeAgain`): its list as the form starts, chosen again.
- `function make()`: The title given: the task made from the form, in the list chosen. The panel then goes on as any task's (the page opens it: `made`).
- `function leave()`: The form left (closed, another task opened): a title typed makes the task, as leaving its field does; the panel does not go on with it.
- `function commit()`: The field you are typing in (the title, the notes), saved now: the card goes to another task, whose read takes the field away before its own editingFinished could save it (review of 590eb18, later 9).
- `function confirmTitle(text)`: For the window's tests: the title typed (or the one given kept), then confirmed.
- `function showRatings()`: For the window's pictures: the costs and the gain in view.
- `function rate(name, value)`: For the window's tests: a rating given as by hand.
- `function askDoAt()`: For the window's tests: "Do at…" opened; then a time given there, as by hand ("2026-10-06T16:00", minutes): it says what went wrong, else "".
- `function pinAt(at, minutes)`
- `function rebind()`: The fields whose own editing undoes their binding, bound again to the task shown.
- `function dueOf(day, hour)`: The date asked as its two fields say it: "2026-10-30", or with its hour "2026-10-30T16:00"; "" without a day. An hour that does not read whole adds nothing.
- `function hourReads(hour)`
- `function hold(edit, more)`: The form's own copy changed: a task not made yet, or not read yet. What is typed in the title stays typed.
- `function chooseList(id)`: A new task's list, chosen before it is made: what that list keeps, greyed or not.
- `function waitFor(other, otherTitle, wait, gap, months)`: What it waits for, in the form of a task not read yet; with a gap in minutes, or in calendar months (`months`), written in the task waited for once this one is (work.rs, `write_gaps`).
- `function gapWords(minutes, months)`: A wait's gap in words, as the details say it (taskview.rs, `gap_words`): "two weeks after it", "two months after it" (calendar months).
- `function moveTo(list, confirmed)`: Into another list: asked first when it would not keep everything.
- `function tick(line, state)`: A box of its notes ticked ([docs/tasks.md](tasks.md), "Checklists"): shown at once, its notes as the tick leaves them in the card's own copy, then written off the window's thread on the task's own line (`tickItem`), said with Undo. Only its cards read it again once written (`onItemChanged`): no list, plan or agenda is made again for it. Not written: the task read again from its file puts the box back, and the line under its title says why.
- `function change(field, value)`: Saves the form with one field changed; a task not made or not read yet keeps it in its form.
- `function changeMargin(side, minutes)`: The time kept before or after it, saved.
- `function rating(name)`: A cost or the gain, 0 to 10; null when unsaid.
- `function changeRating(name, value)`
- `function changeRatings(values)`: Several at once ("Looks right": what was felt before, for what was unsaid), in one save.
- `function level()`: What it takes, from its ratings once a cost is said (the plan's rule, [docs/tasks.md](tasks.md)): light up to 3, the usual from 4 to 6, heavy from 7; it gives back with a gain of 5 or more and no cost above 3. "" when no cost is said: then it is chosen.
- `function dayText(text)`: A day as words: "Thursday 8 October".
- `function facts()`: Its fields in words, for its details: only what is said; the date asked, the length and what it waits for are said above, as the plan words them.
- `function wall(ms)`: An instant (ms) as a date whose own clock reads the time zone Sioul shows (`zone::current`, Settings ▸ Hours ▸ Time zone; `zoneOffset`, JavaScript's own offset back).
- `function today()`: Today, as the backend dates what is felt: "2026-10-06".
- `function feltToday()`: Today's "How was it?" as kept so far; null when none today (an older turn's stays out).
- `function keepFelt(values)`: How it was, kept as felt (only that, read from the file itself: what else the task says is left as it is on disk).
- `function minutesText(m)`
- `function addStep()`
- `function stepAt(sceneY)`: The step a drop at this height of the window comes before: the first whose middle is below it; "" after them all.
- `function moveStep(uid, before)`
- `function dropStep()`
- `function showStepMenu(index)`: The menu of the step at `index` (a right click, a long press; the window's pictures).
- `function composed(answer, again)`: A composed task's change done (\{"uid"\}, \{"error"\}, \{"losses", "said"\}): an error said, a question asked with `again` to go on.
- `function makeStepOf(bigger)`: This task a step of `bigger` ("": a task of its own again).
- `function foldStep(uid)`: A step of this task folded into its list.
- `function askStepOf()`: "Make it a step of…" from a list's menu: its form, the field to find the bigger task.
- `function stepMenuItem()`: The steps' menu, made (the window's pictures).
- `function shiftStep(index, by)`: The step at `index` one place earlier (by -1) or later (by 1).

### TaskRow {#qml-taskrow}

[`crates/sioul-app/qml/TaskRow.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/TaskRow.qml) · based on [`ItemDelegate`](https://doc.qt.io/qt-6/qml-qtquick-controls-itemdelegate.html)

One task: a circle to tick, its title, and below, quietly, what matters about it: the date asked as time left, how long it takes, what it waits for. Nothing is red; a date within a week is in a warmer tone. The same task looks the same everywhere: in the list, on the board, in a panel. A tick is written off the window's thread (backend `taskwrites`): the row shows it at once, says "Saving…" until it is written, and takes no second tick meanwhile; one that failed is said under the title, with Try again.

**Required properties (whoever makes it must give them)**

- `required property var task`: The task as the core's views give it (`taskview`): its uid, title, status and the words of its details.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var sioul: null`: For the circle's name, said by screen readers in words.
- `property bool selected: false`: Its details are open in the panel: the row is highlighted.
- `property bool compact: false`: Tighter, its words on one line: on the board, on a phone.
- `property int depth: 0`: Indent for steps, in levels.
- `property bool folds: false`: The view folds a task with steps into one row (List, Board: composed tasks §7.2): its arrow opens its steps under it, or folds them again.
- `property bool handle: false`: A step in its task's form (Edit): a handle drawn, by which it is dragged into its place.
- `property bool pickable: false`: The full list's selection, for batch edits (8 November 2026): its Select button, then a click or a tap; Ctrl or Shift with a click, a long press on a touch screen, pick it too (`pick`).
- `property bool picked: false`
- `property bool selecting: false`: Its list is choosing what to change (its Select, or something picked): a box to tick before it, and a click or a tap picks it.
- `property string modified: ""`: Pressed with Ctrl ("one") or Shift ("range"): the click that follows picks.
- `readonly property var save: …`: Its writes under way or failed, as the backend says them (`taskSaves`: \{saving, problem, failed, to\}); null in the usual case, read only when something is saved at all.
- `readonly property bool saving: …`: A tick of its notes being written (`quiet`) changes nothing the row shows: no "Saving…" for it.
- `readonly property bool settling: …`: Written, its plan not read yet: what was asked stays shown, and no second tick.
- `readonly property string status: …`: The status shown: a tick asked or written, until its plan is read, else the task's own.
- `readonly property bool done: …`: Done or dropped: its circle filled, its title quieter.
- `readonly property var details: …`: The words under its title that say something: the date asked, the length, the steps, what it waits for, where you stopped. Folded, its one line: its appointment's time and its next step, never a count.

**Signals**

- `signal open(string uid)`: A click: its details asked, by its UID.
- `signal tick(string uid)`: Its circle ticked: done, or open again.
- `signal menu(var task)`: A right click or a long press: its menu asked.
- `signal fold(string uid, bool open)`: Its arrow pressed: its steps shown (`open`), or folded again.
- `signal pick(string uid, bool range)`: Picked or let go for a batch edit; `range`, every row from the last one picked.

### TaskTimeline {#qml-tasktimeline}

[`crates/sioul-app/qml/TaskTimeline.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/TaskTimeline.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

The timeline (a Gantt chart): each open task on the days the plan gives it, from today on the left. Days without room for tasks are shaded; the date asked is a small diamond, never a red line; a task whose plan ends after its date has a warmer edge. A bigger task is a thin bar over its steps. Nothing here is a deadline in your face: it is the plan, on demand.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var timeline`

**Properties**

- `property string opened: ""`
- `property string today: …`: Today ("2026-10-06"): the window's clock ([main.qml](#qml-main)). The plan starts on the day it was made; past midnight, today's line moves to its own day before the plan is made again.
- `readonly property int todayIndex: …`
- `readonly property int dayWidth: …`: Narrower days when that shows the whole plan, never under 20 pixels.
- `readonly property int rowHeight: 30`
- `readonly property int titleWidth: …`: The titles' column: narrower on a phone, for the days.
- `readonly property var days: …`
- `readonly property var rows: …`

**Signals**

- `signal open(string uid)`
- `signal menu(var task)`: Right click, or a long press on a touch screen: the task's menu (its details, Add ▾, Link to…).
- `signal fold(string uid, bool open)`: A task with steps' arrow pressed: its steps shown (`open`), or folded into its one bar again.

### TextsSending {#qml-textssending}

[`crates/sioul-app/qml/TextsSending.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/TextsSending.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

The Texts page's ⚙ (« SMS »), on a device without telephony ([docs/texts.md](texts.md), "Multimedia messages sent from a computer"): how much a multimedia message written here may weigh, up to your carrier's limit or 300 kB (for older phones and some networks abroad), saved at once; and what your phone said its carrier takes, read only, a line for each SIM. The files attached on the Texts page are made for the smaller of the two.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var shown: ({ limit: null, phone: [], said: "" })`: texts.rs's `sending`: \{limit: a setting's row, phone: \[lines], said (a problem saving)\}.

**Functions**

- `function act(verb, args)`

**Inline components (used inside this file)**

- `component Line: Label`

### ThingSearch {#qml-thingsearch}

[`crates/sioul-app/qml/ThingSearch.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ThingSearch.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

The Search tab of Tasks and of the Agenda (8 November 2026): tasks and events found by words in their title, notes or place, and filtered by project, kind and category (each with "none"), dates (anytime or a range), an event's guests and status, a task's done and date asked. One engine in the core decides (`sioul_core::thingsearch`); this lays it out. A full list is a tool: everything found is shown, whatever the hour, grouped as what comes, the past and what has no date.

One view in both pages (20 November 2026): the page decides what is searched (Tasks its tasks, the Agenda its events), and nothing else differs. The words and Select on the first line; then one line of filters, project, type, category, dates, then the kind's own; on a phone and a narrow window they fold under one button that says how many are set, open while one is. Tasks gives the project, type and category of its other tabs (`upstream`): the search starts on them, and what is changed here stays here. The page's agenda filter holds here as in its other full views; what it leaves out and the search would have found is counted on one quiet line under the results, with a link that shows it all for this visit of the tab.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var window: null`
- `property string which: "tasks"`: What is searched, the page's: "tasks" in Tasks, "events" in the Agenda.
- `property var upstream: …`: The page's own project, type and category (Tasks' other tabs): each one chosen there since the search last took it is the search's when the tab shows; the others stay as the search has them.
- `property var taken: …`
- `readonly property bool narrow: search.width < 640`: On a phone and a narrow window: each filter half a line, all of them folded.
- `readonly property int half: Math.floor((search.width - 6) / 2)`: From the tab's width, never the filters' own: folded, a layout sizes them no more, and their width would follow what their filters ask, half of it each, without end.
- `property string words: ""`: The query as the core reads it (`thingsearch::Query`).
- `property string project: ""`
- `property string kind: ""`
- `property string category: ""`
- `property bool ranged: false`
- `property string from: ""`
- `property string to: ""`
- `property string guests: ""`: "", "yes", "no".
- `property var statuses: []`
- `property string done: ""`
- `property string deadline: ""`
- `property bool everyAgenda: false`: Every agenda, whatever the page's filter ("Show them all"): until the tab is left, the link takes it back, or the filter is changed.
- `property string filterSeen: ""`: The filter's agendas left out, as last read: a change is the person's word.
- `property var shown: …`: What the core answered: the choices, what was found, what the agendas left out hold, and the page's agenda filter as its full views show it.
- `readonly property var found: search.shown.found || []`
- `readonly property int leftOut: search.shown.left_out || 0`
- `readonly property var agendas: …`
- `property var picked: ({})`: What is selected for a batch edit, by file: its Select button, then a click or a tap on each row; Ctrl or Shift with a click, a long press on a touch screen, pick too.
- `property int anchor: -1`
- `readonly property var pickedList: …`
- `property bool selecting: false`: Select is on; choosing, either that or something picked another way: each row has its box, a click picks, the bar shows.
- `readonly property bool choosing: …`
- `readonly property bool asksEvents: search.which !== "tasks"`
- `readonly property bool asksTasks: search.which !== "events"`
- `readonly property int filtersSet: …`: The filters set, said on the fold's button.
- `property var unfolded: null`: The fold, by its button (true open, false closed); null, open while a filter is set.
- `readonly property bool folded: …`
- `property bool whole: false`: Made, its bindings set: its handlers act from here on.

**Functions**

- `function fit(wanted, most)`: A filter's width: as wide as its longest choice, `most` at most, so that the line holds them all at a computer's width; on a narrow width half a line, or the whole of it when its words need more ("Avec ou sans date demandée" was cut in half a phone's line).
- `function query()`
- `function takeUpstream()`: The tab shown: the page's choices made since the search last took them are the search's, shown as set; the others stay as they were here.
- `function showEveryAgenda(on)`: "Show them all" (true) or "Back to the agendas ticked" (false), for this visit of the tab.
- `function run()`: Asked again at once; words typed wait for a pause. Whole first: a Loader shows its item before its bindings give it Sioul.
- `function open(thing)`
- `function pick(index, range)`: A row picked or let go; with `range`, every row from the last one picked.
- `function stopChoosing()`: The selection emptied and Select off: after an act, or asked.
- `function toggleStatus(status, on)`
- `function line(thing)`: A row's line: its time, its projects, its place, and its status when it says something.

### TimeExport {#qml-timeexport}

[`crates/sioul-app/qml/TimeExport.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/TimeExport.qml) · based on [`SafeDialog`](#qml-safedialog)

A project's billable time over a stretch of days, as a spreadsheet: what was done, how many hours, at what rate, for how much, and the total. This week, last week, this month, last month, everything, or from one day to another.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property var projects: []`: The projects that can be chosen: \{id, title\}.
- `readonly property var ranges: …`
- `property string problem: ""`

**Functions**

- `function iso(d)`
- `function bounds(range)`: The first and last day of a range, around today.
- `function begin(project)`

### TimeField {#qml-timefield}

[`crates/sioul-app/qml/TimeField.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/TimeField.qml) · based on [`RowLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-rowlayout.html)

A time of day, picked rather than typed: its hour and its minute, each a short list (every five minutes, and the minute set when it falls between). The keyboard reaches both: Tab, then the arrows, or the list opened with Space. "08:00" in, "08:00" out (`time`, `edited`).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string time: "08:00"`: "08:00".
- `readonly property int hour: …`
- `readonly property int minute: …`
- `readonly property var hours: …`
- `readonly property var minutes: …`: Every five minutes, and the minute set when it is between two.

**Signals**

- `signal edited`: Picked by hand (not when `time` is set from outside).

**Functions**

- `function pad(n)`
- `function pick(h, m)`

### TopicFilter {#qml-topicfilter}

[`crates/sioul-app/qml/TopicFilter.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/TopicFilter.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

Mail's filter by topic ([docs/topics.md](topics.md), "Where topics show"), beside the filter by area: a drop-down ([DropDown.qml](#qml-dropdown)) saying which topic shows ("All topics" until one is chosen) that unfolds the topics, one tap each. A topic is a way to look at the one mailbox, never a place: nothing moves.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string chosen: ""`: The topic shown, by id; "" for all.
- `property var topics: []`: The topics (`topics::view`), read again each time the list unfolds.
- `readonly property var chosenTopic: …`

**Signals**

- `signal picked(string topic)`

**Functions**

- `function unfold()`

### TopicsSettings {#qml-topicssettings}

[`crates/sioul-app/qml/TopicsSettings.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/TopicsSettings.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Mail ▸ ⚙ ▸ Topics ([docs/topics.md](topics.md)): the topics, each with its seeds in words and its senders' rules (× takes one off), Rename and Remove; "Add a topic"; and on a computer the groups Sioul noticed in the mail no word of yours names yet (NMF on their words: crates/sioul-learn/src/groups.rs), each with its senders' names, its size and two subjects, and "Name it", which makes a topic and gives it to the whole group in one act; senders with much mail of their own, each with "Always a topic…", which gives them the rule "Always &lt;topic>". Every act is said with Undo; nothing here is counted, nothing asks.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string about: ""`: What it is, in a sentence: the setting's own, said first.
- `property var topics: []`: The topics (`topics::view`): \[\{id, name, seeds, senders: \[\[address, "always" | "never"]]\}].
- `readonly property var groups: …`: The groups found (`topicGroups`): \{state, waiting, groups: \[\{size, senders, names, subjects, proposed, proposed_by\}], senders: \[the same, one sender each, no name proposed], detail\}.
- `property string problem: ""`
- `property string renaming: ""`: The topic being renamed, by id; "" for none.
- `property int naming: -1`: The group being named, by its place; -1 for none.
- `property int namingSender: -1`: The sender being given a topic, by its place; -1 for none.
- `readonly property bool computer: page.sioul.deviceKind !== "phone"`: The groups are looked for on a computer or a tablet: a phone never reads all the mail for them (`sioul.deviceKind`, what the device is, never its system).
- `property var offered: []`: The topics Sioul knows, not started yet (`presets/topics.json`): one tap starts one.

**Functions**

- `function how(by)`: How a name offered was found, in one sentence; that none is, else.
- `function read()`

### VaultFill {#qml-vaultfill}

[`crates/sioul-app/qml/VaultFill.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/VaultFill.qml) · based on [`Button`](https://doc.qt.io/qt-6/qml-qtquick-controls-button.html)

"From Bitwarden…", under a password field of the forms that add an account or give one its password again ([AccountsPage.qml](#qml-accountspage), [GoogleMail.qml](#qml-googlemail), [AccountPassword.qml](#qml-accountpassword)): the vault opened first when it is locked ([VaultUnlock.qml](#qml-vaultunlock), the security key where the window can ask one), then its logins, found by the name the account logs in with as the user name ([LoginChooser.qml](#qml-loginchooser)); the one chosen fills the field, and only its password leaves the vault. The field is then the page's [VaultHeld.qml](#qml-vaultheld)'s for good, which purges it (and its undo) when the vault locks or the form is left; the button says which login filled it, until the hand changes it. Shown once a Bitwarden account is set (Accounts ▸ Your accounts ▸ Password manager). Another domain than the server's is no warning here: the password goes to the account's own server.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var keys: null`: What asks a security key ([VaultUnlock.qml](#qml-vaultunlock)'s `keys`): the window's on a computer, none on a phone.
- `property string vault: "missing"`: "missing" (no account set), "locked" or "unlocked": the page says it, and reads it again.
- `property string site: ""`: The account's server, as a site ("https://imap.example.org"), its logins first; "" for none.
- `property string user: ""`: The name the account logs in with: its own, else its address.
- `property PasswordField field: null`: The field a login chosen fills (a PasswordField), and the page's keeper of such fields ([VaultHeld.qml](#qml-vaultheld)), which empties it when the vault locks.
- `property var held: null`
- `property bool remember: false`: The login chosen is remembered for `site`, proposed first there next time, the Sites page's fills included: only for an account's own mail server ([AccountPassword.qml](#qml-accountpassword)), never for a form's, whose host may be a site's.
- `property string from: ""`: The name of the login that filled the field, while it holds its password.

**Signals**

- `signal taken(string name)`: A login chosen and its password in the field: the login's name, to say where it came from.
- `signal problem(string text)`: What went wrong, in words (the vault's answer).
- `signal opened`: The vault opened here: the page reads its state again.

**Functions**

- `function choose()`: The vault opened first when it is locked; then its logins.
- `function take(item)`

### VaultUnlock {#qml-vaultunlock}

[`crates/sioul-app/qml/VaultUnlock.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/VaultUnlock.qml) · based on [`SafeDialog`](#qml-safedialog)

Bitwarden, opened once for the session: by the master password (dropped once used), with a second step or a new device's code when asked, or by your security key alone. A security key is asked from Bitwarden's own page, held unseen in this dialog, which the window gives on computers to every dialog, from Sites or from Accounts ([SitesWeb.qml](#qml-sitesweb), with Qt WebEngine): its PIN comes in Sioul's own dialog, above this one. On Android, the steps without a key: an app's code, an e-mail's, a YubiKey's, a recovery code. Bitwarden's server is asked off the window's thread (sites.rs, `bitwarden_later`): the dialog says it waits, and the window stays free meanwhile.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var keys: null`: Where a security key can be asked: the window's `vaultKeys` ([main.qml](#qml-main)), a function that gives the component of Bitwarden's page held unseen ([SitesWeb.qml](#qml-sitesweb)'s `keyPage`), the web profile made the first time; null on Android, which has no Qt WebEngine, and on a stand-in.
- `readonly property bool keyCapable: unlock.keys !== null`: A security key can be asked here: something to hold Bitwarden's page was given.
- `property Component keyComponent: null`: Bitwarden's page, as `keys` gave it once a key was first asked.
- `property alias keyView: keyView`: Bitwarden's page held unseen while a security key is asked, for the window's tests.
- `property int provider: -1`: -1: the password only; else the step asked (0 app, 1 e-mail, 3 YubiKey OTP, 7 security key, 8 recovery, 100 new device).
- `property var offered: []`: The second steps the account offers, by Bitwarden's numbers.
- `property var key: null`: The security key's step, when the account has one: \{page, script\}.
- `property var keyAsk: null`: The key being asked: \{mode: "factor" or "passkey", page, script\}; else null.
- `property bool sent: false`: The e-mail code was sent for this try.
- `property bool passkeyFirst: false`: The security key alone opened the vault last time: proposed first.
- `property string problem: ""`: What went wrong, in words; "" for nothing.
- `property string note: ""`: What was done that you should know ("A code was sent…"); "" for nothing.
- `readonly property var order: [7, 3, 0, 1, 8]`: The steps Sioul can take, in the order Bitwarden's apps propose them: a security key, a YubiKey's code, an app, e-mail; a recovery code only when chosen.
- `property int waiting: 0`: Bitwarden's server asked: the ticket waited for (0: none), and what its answer does.
- `property var then: null`: What the answer of the call waited for does, once it comes.
- `readonly property bool busy: unlock.waiting !== 0`: A call to Bitwarden's server is waited for: the buttons wait too.

**Signals**

- `signal unlocked`: The vault is open: what asked for it goes on.

**Functions**

- `function ask(ticket, done)`: A call to Bitwarden's server begun (its ticket): `done` takes its answer once it comes.
- `function begin()`: The dialog opened afresh: every field and step forgotten, the security key proposed first when it opened the vault last.
- `function usePasskey()`: The security key alone: no master password.
- `function askKey(mode, ask)`: The key asked: Bitwarden's page loaded unseen below, the key asked there at once. A new page each time: each ask is a fresh one.
- `function keyAnswered(mode, result)`: What the key answered: the vault opened with it, or why not.
- `function choose(provider)`: A step chosen: e-mail sends its code now, once; the security key is asked at once.
- `function sendCode()`: Bitwarden asked to send the code by e-mail.
- `function tryIt()`: The vault opened with what was typed: the password, the step chosen and its code.
- `function answer(answer)`: What Bitwarden answered: open, a second step to take, a new device's code, or why not.

### WaysBack {#qml-waysback}

[`crates/sioul-app/qml/WaysBack.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/WaysBack.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

The ways back to what Sioul keeps on this device ([docs/store.md](store.md), "Ways back"): a passphrase, a recovery code, the person's security key, each with what it protects against, each an option, none needed. With none kept, what a lost keyring entry would cost, said plainly. Shown once at the first sealing ([StoreGateWindow.qml](#qml-storegatewindow); Settings ▸ Sealing, [StorePage.qml](#qml-storepage), has its own cards for the ways back); `sioul` is the screen's object, which answers `storeWays`, `keepPassphraseWay`, `makeRecoveryCode`, `saveRecoveryCode`, `keepCardWay`, `forgetWay` and `text`. A recovery code made is shown once, with Copy, Save as file… and Print… (a PDF written where you choose and opened in your PDF reader, to print from there): the field report of 8 December 2026 found no way to copy it but the keyboard.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var kept: ({ ways: [], sharing: false })`: What is kept, read again after each change (`storeWays`).
- `property string code: ""`: A recovery code just made: shown once, here.
- `property string said: ""`: What the last press said ("" when done quietly).
- `property bool codeOnly: false`: Only the recovery code's part: the first sealing's step 1 ([StoreGateWindow.qml](#qml-storegatewindow)).
- `property bool passphraseOnly: false`: Only the passphrase's part: the first sealing's step 2.
- `property bool addOnly: false`: Only adding what is not kept yet: after the first sealing (its stage "offer"), a way kept is changed or taken out in Settings ▸ Sealing, with a proof (review of store-settings).

**Functions**

- `function copyCode()`: The code on the clipboard, by its own field.
- `function printCode(url)`: The code as a page to print: a PDF where you chose, opened in your PDF reader.
- `function reread()`
- `function has(kind)`

### WeekPlanning {#qml-weekplanning}

[`crates/sioul-app/qml/WeekPlanning.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/WeekPlanning.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

The agenda's Day and Week (the unified agenda, part 2): one timeline that draws everything that has a time, from the one model (`timeline::Item`, placed and dressed in Rust: `timeline::days`, `timeline::dress`). The hours shown are Health's rule (from half an hour before waking to half an hour after bedtime), the same for every day, so that the hour lines stay in place; the night shades both ends. On each day: its hours by what they are for, faint behind; its doses on a narrow lane of their own; and one lane of cards, side by side where things overlap: appointments solid with their calendar's colour, a pinned task with its pin, the plan's steps outlined (the next one filled, the one under way marked), tasks done dimmed, meals, naps and the night tinted and named, what is kept around each thing (getting there and back, getting ready, coming back, winding down) lighter, time for you and the time kept free as quiet words; every step, whatever the hour (a full view hides nothing: [docs/areas.md](areas.md)). A dose's mark says what is known of it by the window's clock (the Health job's rows: `doseMarks`), never "not taken"; a day to come's are ticks, a day gone by has none. What falls inside the night shows at the edge with its time.

Each day's things live in one model keyed by their id, changed in place at each publish (`apply`): only what changed is made again, and nothing scrolls under you. A card says its title, and its place when it fits, never its times: a click (a tap) shows them over it and chooses it, with its two grips when its edges move; a double click opens the thing (the page says where, by its kind); a right click or a long press asks for its menu. A drag moves it when its item says it may (`can.drag`), by its own writer ([Paths.qml](#qml-paths)): an appointment or a block by its file, a step pinned there, a meal, a nap or the night that day; its edges change its start or its end, by five minutes, fifteen at least. With a mouse, press and drag; with a finger, a long press picks it up (a plain swipe scrolls), or a chosen block's grip at once. A click on an empty stretch shows a "+" as long as a new event, from its quarter; a second click there makes the event (`newRange`). The keyboard does each: the arrows from thing to thing, or the "+" by quarters; Alt+↑ and Alt+↓ move the thing by five minutes, with Shift its end. What moved is watched until the plan answers: how many tasks moved around it (`moveSaid`). One set of handlers for the whole timeline ([TimeDrag.qml](#qml-timedrag)): the cards carry none.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var locale`

**Properties**

- `property var days: []`: The days shown (the agenda's JSON, version 3), and the hours they show.
- `property var brackets: []`: Conflicting pairs of the days (`conflicts`): \{a, b, tight\}, each a row, a bracket between them.
- `property var frame: ({ from: 7 * 60, to: 22 * 60 })`
- `property var marks: null`: Today's doses as the Health job last read them (`doseMarks`, parsed), when it read them (`doseReadAt`), and when Sioul came back on the screen.
- `property real readAt: 0`
- `property real backAt: 0`
- `property var hide: ({})`: What Show leaves out on this device: \{steps, needs, doses, calendars: \[places, "account/id"]\}.
- `property string chosenId: ""`: The thing open beside the timeline, by its item's id: shown chosen (on each day it covers).
- `property string focusKey: ""`: The thing the keyboard is on (Up and Down), by its row's key.
- `readonly property bool single: daysModel.count === 1`: The Day: one day, its things named; the Week: seven, meals and naps as bands without words.
- `readonly property bool listed: false`: The Week as a list of days was a phone's until 6 December 2026: since then the Week is a day planner everywhere, its days going on sideways where seven do not fit (the person's word of 26 November: "a real agenda (day planner) for phones too, not a list"). The list's drawing stays behind this switch, never on.
- `property bool chipsHere: true`: The day's whole days drawn above the hours (a phone's Day says them on its head line instead).
- `readonly property bool narrow: planning.width < 600`: A phone's width: the hours' column narrower, so the days get the room.
- `readonly property int gutter: planning.narrow ? 40 : 52`
- `readonly property int lane: planning.narrow ? 16 : 18`: The doses' lane, left of each day's cards.
- `readonly property int hoursShown: …`
- `readonly property int dayLeast: 110`: A day's least width: where the Week's seven do not fit (a phone: three in view, a tablet held upright: six), they keep it and go on sideways, a swipe away (`sideways`).
- `readonly property real dayRoom: …`
- `readonly property int daysInView: …`
- `readonly property bool sideways: planning.daysInView < daysModel.count`
- `readonly property real dayWidth: …`
- `readonly property real sideX: hours.contentX`: How far the days are scrolled sideways: the heads above the hours follow it.
- `readonly property real slotWidth: planning.dayWidth - planning.lane - 4`
- `property real now: Date.now() / 1000`: Now on the clock (Unix seconds) and today ("2026-10-06"): the window's clock.
- `property string today: …`
- `property int revision: 0`: Each publish applied (`apply`): what reads the models' rows follows it.
- `readonly property int todayIndex: …`: Today's column among the days shown; -1 when today is not shown.
- `readonly property int minuteNow: …`: Now in minutes from today's midnight, for its line.
- `property string underKey: ""`: Today's step under way and the next one (`follow`), by their rows' keys.
- `property string nextKey: ""`
- `property string timesKey: ""`: The thing whose times show over it, chosen by a click, a tap or the keyboard: its row's key.
- `property var plus: null`: The "+" of an empty stretch: \{column, minute, length\}, its start on the quarter; null without.
- `property var nudge: null`: A move by the keyboard, drawn where it goes until the keys rest: \{row, part, shift\}.
- `property var watch: null`: A move written, watched for the plan's answer (`watchMove`).
- `readonly property real titleLine: …`: The cards' type, measured: the lines a title takes at its card's width.
- `readonly property real timeLine: …`
- `readonly property int cardPadding: 4`
- `readonly property real cardLeast: …`
- `property real zoomHour: …`: The zoom of the Day and the Week (the person's word of 26 November: "a zoom feature with a permanent setting remembered per device"): an hour's height chosen on this device, kept there (`viewNumber("agenda-hour")`, the window's own state, never shared); 0 until chosen: a working day (`workingHours`) fills the view's height. A pinch on a phone or a tablet, Ctrl and the wheel, − and + on a computer, Ctrl and + or −: each keeps the hour under the fingers, the pointer or the view's middle in place.
- `readonly property real zoomLeast: …`: Never under a time's line with room around it (the hours' words stay legible), never past four points a minute.
- `readonly property real zoomMost: 240`
- `property int workingHours: 10`
- `readonly property real hourLeast: …`: A phone's Day: an hour of 56 points at least at first (§4.9).
- `readonly property real fitHour: …`
- `readonly property var crowded: …`: How far each card's words may reach down before the next card under it in its slot: a card shorter than a line is drawn a line tall, and the next one, a few minutes later, would sit on its words (the Day's short blocks). Only the cards so crowded are listed: \{key: room\}.
- `readonly property real hourHeight: …`
- `property var spans: []`: The events over several days shown, each once (the agenda's `spans`), by their item's id.
- `property var bars: []`: The grid's bars (`ongoing::Bar`): an event of 24 hours or more, or of several whole days, across its days in the Week's head band, a head line in the Day; and, for each day, how many more beyond three ("+2"). From Rust: the grid computes no lane.
- `property var barsMore: []`
- `readonly property var barsShown: …`
- `readonly property int barLanes: …`
- `readonly property var spanEvents: …`
- `readonly property int lineRoom: …`: The room the lines take at the list's left edge, while a day shown has one.
- `readonly property var care: …`: The order of care: what a mark of several doses shows (§8.2).
- `readonly property var tentativeOutlines: …`: Each tentative event's own time as a closed line of points, for its dashed outline.
- `property var grab: null`: \{row, part, pressMinute, column\}; where the pointer is now.
- `property point pointer: Qt.point(0, 0)`
- `property var landed: null`: Let go, or waiting for "only this time / every time": drawn where it goes until the days come back.
- `property bool tellsOnlyThis: false`: That time alone (or every time), kept while "Moving it tells every guest" is asked.
- `property int landedFor: 4000`: What was let go stays drawn where it went until the days come back with it, while its re-plan is due (the days wait for it: `sioul.replanDue`), then `landedFor` more at most (review of 590eb18, later 2).
- `property string scrolledFor: ""`
- `property bool scrollPending: false`: Opened on its start once the hours have their height (they had none, hidden).
- `property string listedFor: ""`: The list opened on today's title (its days changed), never moved on a publish.

**Signals**

- `signal open(var row)`
- `signal menu(var row)`
- `signal edit(var row)`: Ctrl+E on the thing the keyboard is on: its own form.
- `signal newRange(string day, int from, int to)`: A new event asked on `day`, from `from` to `to`, minutes from its midnight (the "+").
- `signal openDay(string date)`
- `signal moveSaid(string line, string more, var everyDay)`: A move written, and the plan's answer once it came: the status line's `line` (its Undo's), what it says more ("2 tasks moved around it."), and for a meal, a nap or the night \{date, key\}, which "Every day" makes the usual time; else null.
- `signal turn(int steps)`: Page Up and Page Down: the day or the week before, the next.

**Functions**

- `function columnShown(index)`: Whether day `index`'s column shows at least in part (always, when the days all fit): a head's words out of sight are not drawn.
- `function linesOf(text, width)`: The lines `text` takes at `width`, as a card's title wraps it, in the titles' font as it is now: `titleFont.font` is read so that a binding calling this is computed again when it changes (a call to advanceWidth() alone is read once: 6f429ea).
- `function wordsFit(text, width)`: Whether every word of `text` fits within `width` in the titles' font: a card then wraps its title at words; else it keeps one line ended by "…", so that no word is ever broken inside (a narrow day of the Week, a crowded slot).
- `function zoomTo(height, at)`: The hour's height made `height` (within its bounds), the minute at `at` (a height in the hours' view: the fingers', the pointer's; its middle by default) staying where it is; kept on this device a moment after the last change.
- `function zoomBy(factor, at)`
- `function yOf(minute)`: Where a minute of a day sits in the hours' content, and the minute at `y`.
- `function minuteAt(y)`
- `function columnAt(x)`
- `function rowOf(placed, day, index)`: A placed item of `day` (its index `index`) as a flat row: what a card draws and a drag moves.
- `function barHue(bar)`: A bar's colour: its calendar's; days off quiet, as their line in a list; else the accent.
- `function openSpan(id, date)`: An event over several days, from its line: what a tap on its row does.
- `function spanRowOf(r, day, i)`: A list's row of an event over several days on day `i` (`ongoing::SpanRow`): its first row, its whole span under its title; "Ongoing since …"; its end mark's row.
- `function laySegments(out, first, lines)`: The lines passing through a day's rows of the list (`out`, from `first`): for each row, where each line runs there (from its row's middle on its first day, to its end mark's on its last), as `segments`.
- `function datedWords(row)`: A date asked's words beside its diamond: its title, its hour when it has one, its kind and the time left.
- `function shown(row)`: What Show leaves out on this device.
- `function diff(model, given)`: `model` changed to hold `rows`, in order, each by its key: what stayed is changed in place (only the roles that differ), what went is taken out, what came is put in. Nothing is made again for nothing.
- `function update(model, i, row)`
- `function apply()`: The days read again (a publish, Show): every model changed in place.
- `function listOf(days, rows, marks)`: The Week as a list (`listed`): each day's title (and its whole days), its things in time order, today's doses on one line, the lists' line, what today's plan could not place; "Nothing planned." for a free day.
- `function doseRows()`: The dose rows last laid (`apply`), for the marks made again when the Health job reads.
- `function markOf(key)`: A reading's row of a dose, by its key (`doseMarks`).
- `function doseState(key, day, now)`: What is known of a dose at `now` (seconds), as `health::dose_state` says it: a reading of another day is no reading; taken stays taken; none since Sioul came back: being read; a reading older than its hold turns an open dose into "check"; else its state given ahead for now. Never "not taken".
- `function marksOf(rows)`: The doses as marks: one per day and minute, each with the keys it holds; today's taken from the reading too, those it holds and the schedule no longer has (taken at another time) included.
- `function markState(keysJson, date)`: A mark's state: of its doses, the one asking the most care.
- `function follow()`
- `function boxOf(row)`: A row's card: \{x, y, width, height\} in the hours' content. The night's parts take the day's width; the rest its slot among what overlaps it; a thing inside the night sits at the edge, a line high.
- `function morning(row)`: The night's part that wakes this day (gone to bed before noon: last evening, or after midnight), not tonight's: `timeline::frame_of`'s rule.
- `function endsHere(row)`: Its end is on this day (not cut at midnight): its bottom edge is its end.
- `function startsHere(row)`: Its start is on this day (not begun the day before): its top edge is its start.
- `function chosenRow()`: The thing chosen (its times shown, `timesKey`), as a copy of its row (a binding that holds the model's own element would hold it past a publish); null without.
- `function edgesOf(row, box)`: Where a thing's edges that move are, in the hours' content: a meal's or a nap's its whole time's (getting ready, coming back), as its writer takes them; an event's and a step's the thing itself, its margins moving with it.
- `function gripsOf(row)`: The chosen thing's grips (its edges that move): where each is, in the hours' content.
- `function gripAt(p)`: A chosen thing's grip at `p`, the card's width: twelve points beyond its edge, and within it a quarter of its height at most, so that its body still moves it. \{row, part\}; else null.
- `function movable(row)`: What the hand may move: what its item says, never over, never a thing at the edge.
- `function thingAt(p)`: What lies at `p` (the hours' content): \{row, index, part: "body", "top" (the night's bedtime) or "bottom" (an end: an event's, a meal's, the night's waking)\}; cards over the night's shading; else null.
- `function dayStart(i)`: Midnight of the day shown at column `i`, Unix seconds.
- `function target(grab, p)`: Where the thing taken would go, by whole five minutes: \{start, end, column\} of the thing itself, Unix seconds (a meal, a nap or the night: with what is kept around it, as its writer moves it; a step and an event: proper, their margins moving with them). An edge keeps it fifteen minutes long at least.
- `function shifted(row, part, shift, x)`: `row` moved by `shift` seconds, `part` "body", "top" or "bottom"; to the day at `x` when it may go there.
- `function wall(ms)`: An instant (ms) as a date whose own clock reads the time zone Sioul shows (`zone::current`, Settings ▸ Hours ▸ Time zone; `zoneOffset`, JavaScript's own offset back).
- `function clock(seconds)`
- `function said(grab, to)`: "09:00 – 10:30"; on another day, its day first: "Tue 6, 09:00 – 10:30".
- `function copyOf(row)`: A row of the model as a plain object: what stays after a publish changes the model (a drag under way, a question on a repeating event waiting for its answer).
- `function take(thing, p)`
- `function drop(p)`
- `function save(onlyThis, told)`: The thing let go written, by its own writer ([Paths.qml](#qml-paths)): that time alone, or every time. A meeting you organize: said first that it tells every guest (`told` once answered).
- `function empty(row)`: Time for you and the time kept free: empty stretches, for the "+" and a double click.
- `function choose(row)`: A thing chosen: its times over it, the keyboard on it, its grips; the "+" gone.
- `function timesOf(row)`: Its times, as the card never says them: "14:00 – 15:30", and on a second line what is kept around it ("leave 13:35 · back 16:00"; a meal's getting ready, the night's winding down).
- `function newLength()`: How long a new event lasts (Agenda ⚙), in minutes.
- `function showPlus(p)`: The "+" at `p`, its start the quarter there, within the hours shown: whether there is one.
- `function placePlus(column, minute)`
- `function inPlus(p)`
- `function makePlus()`: The "+" made an event: its day, its range; the form opens for its title.
- `function firstOf(kind, ahead)`: Today's first thing of `kind` (one to come only, `ahead`), as a row of its own (a copy, never the model's); null without.
- `function dismiss()`: Esc: the "+" and the times shown, gone; whether anything was.
- `function revealSpan(top, bottom)`: A stretch of the hours brought into view.
- `function revealSide(left, right)`: A stretch of the days brought into view sideways (a phone's week): past the hours' gutter, which stays in place over them.
- `function announce(text)`: What screen readers are told, as a status line would be.
- `function nudgeBy(steps, end)`
- `function nudged()`: Where the keyboard's move goes: as `landed` says it.
- `function stepsOn(date, except)`: A day's steps, by task: their times, those of `except` (what was moved) left out.
- `function watchMove(row)`: `row` moved by your hand (a drag, an edge, the keyboard, "Had it"): watched.
- `function checkWatch()`
- `function ordered()`
- `function stepFocus(delta)`: The next thing (`delta` 1) or the one before (-1), from the one the keyboard is on.
- `function focused()`
- `function reveal(row)`: A thing brought into view, when the keyboard goes to it.
- `function scrolledDays()`: The dates shown, as one word: what the views follow to open on their start.
- `function scrollToStart(always)`
- `function sideToStart()`: Days going on sideways (a phone's week): today first in view; another week, its first day. Again when the days' width changes (the window laid out, turned, narrowed).
- `function zoomKey(event)`: Ctrl and + (or =), Ctrl and −: the zoom, by a fifth; never a key without its modifier (the keyboard rule: BÉPO, no letter or digit alone). 1 closer, -1 farther, 0 neither.
- `function openFocused()`
- `function enter()`
- `function arrow(event, dx, dy)`: An arrow: with Alt, the thing moved (with Shift, its end); the "+" by a quarter or a day; Left and Right show it where the keyboard is; else Up and Down from thing to thing.
- `function areaColor(kind)`
- `function tint(color, alpha)`
- `function kindColor(row)`: A thing's colour by its kind: a meal, a nap and the night as Health tints them (never red).
- `function listToToday()`
- `function marksOn(date)`: Today's marks, for the list's doses line.
- `function clockOf(minute)`: "08:30", from minutes of the day.
- `function markAt(p)`: A dose's mark under the hand: \{kind: "dose", date, key\} for its card's day, else null.

### WhichTimes {#qml-whichtimes}

[`crates/sioul-app/qml/WhichTimes.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/WhichTimes.qml) · based on [`SafeDialog`](#qml-safedialog)

One time of a repeating event, or every time: asked before it is moved or deleted, one question for both (the agenda's timeline, its details). Answered: `chosen(onlyThis)`; closed without: `dropped`, and nothing changes.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string question: ""`: What is asked, under the title: "Moved to 09:00 – 10:30", or nothing for a deletion.
- `property bool answered: false`: Answered: closed on its way; closed without: nothing moves.

**Signals**

- `signal chosen(bool onlyThis)`
- `signal dropped`

**Functions**

- `function ask(title, question)`
- `function answer(onlyThis)`

### WhoDoesWhat {#qml-whodoeswhat}

[`crates/sioul-app/qml/WhoDoesWhat.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/WhoDoesWhat.qml) · based on [`SafePopup`](#qml-safepopup)

Who does what (several agendas, part 4): a week of the children's agendas, one child or all, day by day, each event and task with who takes it ("You", "Sam", "Sam, asked", "Nobody yet"), and nothing more: no total per parent, no history of who did more (research/agendas.md §6, recommendation 11). "What I take" keeps those you take, across children. A tap opens the event's or the task's card, where it is answered. `children::who_does_what`; opened from the agenda filter, beside each child's agenda. On a phone, the same list in a sheet as wide as the screen.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var window: null`: The window, to open a card; none (the Tasks page's filter): rows read only.
- `property bool narrow: false`
- `property string child: ""`: One child's agenda by its place, "" every child; a day of the week, "" this one.
- `property string from: ""`
- `property bool mine: false`
- `property var shown: ({ days: [], children: [], week: "" })`: `children::who_does_what`: \{from, previous, next, week, children: \[\{id, name\}], days: \[\{label, items\}]\}.

**Functions**

- `function read()`
- `function openOn(child)`: Opened on one child (or all), this week.
- `function openRow(row)`

### WhoseFields {#qml-whosefields}

[`crates/sioul-app/qml/WhoseFields.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/WhoseFields.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Whose an agenda is, and whose name ([docs/client.md](client.md), "Several agendas"): the one control for it, used on each agenda's line in Agenda ⚙ ▸ Your agendas, which writes at once, and in the forms that make a calendar (Agenda ⚙'s "New agenda…", "Subscribe to a calendar…", and Settings ▸ Extensions when an extension's agenda gets a new calendar), which write the same fields once the calendar is made (`agendas::set_field`, `persons::set_agenda_person`). One uniform list of roles: yours, a child's, another parent's, a partner's, someone else's (a co-worker's, a friend's), shared. A child's, a partner's or another parent's: one of your people of that relation, chosen in the list or made with "New person…" (the caller opens the person's form); someone else's: any of your people, or a name typed, or nobody; a shared one's: a name typed. It says what it was told and keeps nothing: the host writes, then gives it back its new state.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var persons: ({})`: The persons each role may name, `agenda::setup`'s `persons`: \{child: \[\{id, name\}], partner: \[…], parent: \[…], someone: \[…]\}.
- `property string whose: "yours"`: "yours", "child", "parent", "partner", "someone" or "shared".
- `property string personId: ""`: Whose it is as a person, by id; "" none.
- `property string name: ""`: A name said with no person (an older Sioul's), or a shared agenda's name.
- `readonly property var choices: …`
- `readonly property bool namesPerson: …`: The roles that name one of your people ([docs/persons.md](persons.md)).
- `property bool roleShown: true`: The role's own control shown; off where the role is chosen beside it (an agenda's row, its card then holding whose name alone: [AgendaCard.qml](#qml-agendacard)).

**Signals**

- `signal whoseChosen(string whose)`: Its role chosen; one of your people chosen ("" none); a shared one's name typed; "New person…" asked, with the relation the person's form starts from.
- `signal personChosen(string id)`
- `signal nameGiven(string name)`
- `signal newPersonAsked(string relation)`

### WordsTab {#qml-wordstab}

[`crates/sioul-app/qml/WordsTab.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/WordsTab.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Settings ▸ Words (« Mots »; [docs/words.md](words.md)): the words Sioul recognises things by. On top, the languages read and the countries whose names are read, ticked. Then one line for each thing recognised, in four groups (mail; money and papers; the phone; tasks and a public address), each with how many words it holds and how many you changed; a line opens its own page, on a computer as on a phone (never a fold that pushes the list down): what its words do, its lists as word rows ([SettingRow.qml](#qml-settingrow): chips with ×, a field to add one), "Back to the defaults". The rows come from Settings (`settings::words_rows`, section "words"): each line's note (`words.about.<line>`, its group's name in `unit`), then its lists (`words.<list>`); a change is saved at once, written as its difference from the packs.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var rows`: Settings' rows of this tab (section "words").

**Properties**

- `property string open: ""`: The line whose page is open ("codes", "voicemail"…); "" for the list of lines.
- `readonly property var ticked: …`
- `readonly property var notes: …`
- `readonly property var openNote: …`
- `readonly property var openRows: …`: The open line's lists: the rows of its group, its note aside.

**Signals**

- `signal save(string key, var value, var shown)`: A list changed, or a line taken back (Settings saves it, then reads its rows again). `shown`: the value the row showed (`changeSetting`).
- `signal toTop`: A line opened or closed: the page scrolled back to its top.

**Functions**

- `function show(key)`: The line holding a list ("words.voicemail.operators"), opened: where another page sends you.

### ZonePicker {#qml-zonepicker}

[`crates/sioul-app/qml/ZonePicker.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ZonePicker.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

A time zone found by typing part of its name ("paris", "new y", "utc"): the matches listed under the field, at most twelve, those whose city starts with it first; a press picks one (`picked`), Enter the first. Settings ▸ Hours ▸ Time zone and an event's own clock ([EventDialog.qml](#qml-eventdialog)) use it; the names are the time zone database's (`zone::matching`).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string zone: ""`: The zone chosen, by its name; "" none yet.
- `property string typed: ""`: What is typed, read as it changes: the field's own text.
- `readonly property var matches: …`

**Signals**

- `signal picked(string name)`

**Functions**

- `function pick(name)`

## Settings

The settings panels, their rows, and the set-up shown under some settings.

### AddressBooksSetup {#qml-addressbookssetup}

[`crates/sioul-app/qml/AddressBooksSetup.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/AddressBooksSetup.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Contacts ⚙'s block of the address books (wave D): one line per book, its name, where it is kept, how many contacts, whose it is, whether it can be written; opened, with whom it is shared (asked of its server then) and what may be done with it: renamed, merged into another, removed (asked what becomes of its contacts: moved to another book, or deleted with it, the count said), shared with people or groups of its Nextcloud, or, when someone else's, no longer shown; exported as one vCard file, the copy to keep before a large batch (on a computer: a phone's picker gives no file to write). "New address book…" makes one on an account whose server makes them, or on this device alone. A server with one fixed book (Google) offers only what it allows, and says so. A merge, or a removal that moves the contacts, asks first: how many go where, what the target would not keep, who sees it. What is chosen or typed in a line is kept by its book while the lines are drawn again at each sync (review F4). The changes to many contacts of the last thirty days are a block of their own, under their heading ([ContactBatches.qml](#qml-contactbatches)). A book's line is a row (BareButton); what acts on it is an outlined button, Merge into…, Export… and Remove… in one row that wraps on a phone. Books say where contacts are kept and with whom they are shared; who may reach you is decided by a contact's groups, never by its book, with one switch about trust: "Its groups decide who may reach me", on for a book only you can write, off until you turn it on for one someone else can write (the line says so when its writers change), since they could otherwise add a card in a group a list lets through.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string about: ""`: The row's sentence, said once above the books.
- `property var view: ({ books: [], homes: [] })`: `addressbooks::setup`: \{books: \[line], homes: \[\{id, name\}]\}.
- `property string problem: ""`
- `property var opened: ({})`: The books opened, by place, while the panel lives.
- `property var sharing: ({})`: Each book's sharing as its server last answered (`bookShared`), by place.
- `property string removing: ""`: The removal asked of a book: its place, and what it would do (`addressBookRemoval`).
- `property var removal: ({})`
- `property string merging: ""`: "Merge into…" open for a book, by place.
- `property var chosen: ({})`: The book chosen in each line's "Merge into" and "Move them to", by the line's place.
- `property var typed: ({})`: The name typed in each line's rename field, by place, while it differs.
- `property var question: ({})`: The question before a merge (`mergeQuestion`), with its two places; \{\} when none.
- `property bool making: false`: "New address book…" open.

**Functions**

- `function read()`
- `function toggle(place)`
- `function askRemoval(place)`
- `function remove(place, how)`
- `function others(place)`: The other books a book's contacts can go to: \[\{place, name\}].
- `function choice(place, places)`: The place chosen in a line's chooser, kept by the line's book across redraws.
- `function choose(place, into)`
- `function ask(from, into)`: Asked before a merge: the count and the target, what it would not keep, who sees it.
- `function merge()`

### AgendasSetup {#qml-agendassetup}

[`crates/sioul-app/qml/AgendasSetup.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/AgendasSetup.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Agenda ⚙'s block of the agendas (several agendas), at a glance (26 November 2026): one table, one row per calendar and task list, every property in a column, no fold to open: its colour and name (its account under it), whose it is, what it is for, when it reaches you, what you may do with it, whether it counts as your busy time, who sees it, when it was synced. Each value whole, in a few words (the full words in its menu's list, a sentence as its tooltip), each column as wide as its widest value; wider than the page, the table scrolls sideways rather than cut one. Its colour, whose it is, what for, when and what you may do are changed on the row (its dot, its menus), busy time by its switch; the rest, which needs more room, in the agenda's card, Details… ([AgendaCard.qml](#qml-agendacard), headed sections), never a setting the row changes. On a phone, one block per agenda, each value under its label. What Sioul saw decides until you say; each change is saved at once, into the configuration, and travels with the settings (`agendas::set_field`). Nothing is asked of a server before the page shows: what this device knows comes at once, and who sees each agenda arrives into its row when its server answers, a quiet mark meanwhile (`readAgendaSharing`, asked once the page is drawn). "Counts as busy time" is the agenda's one switch (`busytime`): its server's own mark where it keeps one (Nextcloud's "transparent"). Below the agendas, where your stand-ins of each kind go and the follow-up tasks (`children`). Your availability is its own block ([AvailabilitySetup.qml](#qml-availabilitysetup)). Remove… opens its own card ([RemovalCard.qml](#qml-removalcard): what it holds, its items moved first or removed with it, a copy set aside); those copies are listed below the agendas, to put back or save as a file ([RemovedCopies.qml](#qml-removedcopies)).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string about: ""`: The row's sentence, said once above the agendas.
- `property var view: …`: `agenda::setup`: \{agendas: \[\{id, name, colour, place, events, tasks, whose, person, area, reaches, access, server_read_only, for_work, said\}], pairs\}.
- `property string viewText: ""`
- `property string problem: ""`
- `property var sharing: ({})`: Each agenda's sharing as its server last answered (`agendaShared`, else the row's `shared_with`, its last answer on this device), by place.
- `property var reading: ({})`: The agendas whose sharing is being asked of their server now, by place: a quiet mark on their row.
- `property bool making: false`: "New agenda…" open.
- `property bool subscribing: false`: "Subscribe to a calendar…" open ([SubscribeForm.qml](#qml-subscribeform)).
- `readonly property var colours: …`
- `readonly property bool wide: setup.width >= 760`: The table at a glance where there is room for it; else one block per agenda (a phone, a narrow window). The table where a computer gives room for it; on a phone, one block per agenda.
- `readonly property int gap: 10`
- `readonly property int labelWidth: 120`: A block's labels, on a phone.
- `readonly property var columns: …`: The table's columns, by their heading's words, each as wide as its widest value (`measure`), the room left shared among them; wider than the page, the table scrolls sideways rather than cut a word (the coordinator's notes of 26 November 2026).
- `property var need: []`: Each column's widest value now (`measure`), in pixels.
- `readonly property int needed: …`
- `readonly property int tableWidth: Math.max(setup.width, setup.needed)`: The table's own width: its columns', or the page's when it is wider.
- `readonly property var areas: ["work", "admin", "leisure"]`
- `readonly property Asked viewAsked: …`
- `property bool sharingAsked: false`: Who sees each agenda asked once, after the agendas first came.

**Signals**

- `signal availabilityAsked`: A calendar of busy blocks pressed: Agenda ⚙ ▸ Your availability, where it is kept, shown.

**Functions**

- `function columnWidth(index)`: A column's width in the table: its widest value, and its share of the room left (but the Details… column's).
- `function measure(text, kind)`: A text's width in a cell's font: `kind` "bold" (a name, a heading), "small" (under a name), else plain.
- `function measureColumns()`: Each column's widest value, its heading's among them: read again with the agendas and their sharing.
- `function read()`: Read again, off the window's thread ([Asked.qml](#qml-asked), issue #4: it reads every calendar's folder); the same answer changes nothing (its rows, their open menus, stay).
- `function take(text)`
- `function askSharing()`: Who sees each agenda on a server, asked once the page is drawn, each answer into its row.
- `function save(id, field, value)`: One field written ("" back to what Sioul saw); the agendas read again.
- `function setBusy(id, counts)`: "Counts as busy time" turned: kept where it is kept, and on its server where it keeps the mark.
- `function toggleArea(agenda, area, on)`: One of what it is for ticked or not, the others as they are.
- `function areaWords(on)`: A row's values in a few words, whole in their cell; the full words stay in each menu's list. What it is for: "Admin + Leisure".
- `function whoseWords(agenda)`: Whose it is: "Yours", "Child · Léa"; a calendar of busy blocks, what it is kept for.
- `function reachesWords(agenda)`: When it reaches you: "All day", "Outside work"; one for work alone, "Work hours".
- `function accessWords(agenda)`: What you may do: "Read, write", "Read only", "Busy only".
- `function sharedWords(agenda, share)`: Who sees it, in its row: the names its server gave, "Only you", a link; this device's own sharing for one here; by its address for a calendar read by it; "" before any answer (its quiet mark shows). The server's sentence is its tooltip, and its card's.
- `function recolour(agenda, colour)`: A colour chosen on its row: a calendar read by its address keeps it in its settings; yours, on its server.
- `function openCard(id)`: Its card, over the page.
- `function card()`: The card open now, or null (the window's pictures, the tests).
- `function sioulWindow(): var`: Sioul's window, with its own properties (its locale), for the person's form.
- `function setPerson(id, field, person)`: A person chosen for an agenda ("person", "parent_person"): the key and the name beside it.
- `function newPerson(agenda, field)`: "New person…" from an agenda's chooser: the person's form, its relation the agenda's; chosen once saved.
- `function askRemoval(id, name)`: Remove… (or Stop showing…): its card ([RemovalCard.qml](#qml-removalcard)), over the page; the agenda's card closed first.
- `function removalOpen()`: The removal card open now, or null (the tests).
- `function askNew(whose, name)`: "New agenda…" opened afresh, its role said (the window's pictures: someone else's, a name typed).
- `function askSubscribe()`: "Subscribe to a calendar…": its form, opened afresh (also from Settings ▸ Hours, through AgendaPage's `askSubscribe`).
- `function saveSubscription(id, field, value)`: One field of a subscribed calendar written; the agendas read again.
- `function accessChoices(agenda)`: What may be chosen of what you may do with it: never writing where its server keeps it read only.

**Inline components (used inside this file)**

- `component MenuCell: Button`: A value of the table changed in place: its words and a ▾, its choices in a menu; one chosen (`chosen`), or, for several (what it is for), each ticked or not (`toggledOne`).

### AllowList {#qml-allowlist}

[`crates/sioul-app/qml/AllowList.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/AllowList.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

"What Android must allow", in this phone's card in Settings ▸ Devices ([docs/android.md](android.md), "What Android withholds"): one line per access, in the order the core gives (the role for calls, contacts, the call log, notification access, the texts' permissions, do-not-disturb access, exact alarms, no battery restriction; the permission to modify contacts while starred people both ways is on), each with what it is for in a few words, its state in a word (given, not given, cannot tell) and one button, which asks Android or opens its page (`phonecard::checklist`, `phone_allow`). Never counted, never red: a state not given is said in the warm colour.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var lines: []`: The lines: \[\{what, label, for, state, said, button\}].
- `property bool narrow: false`: A phone's width: each line's state and button under its words.

**Signals**

- `signal ask(string what)`: A line's button pressed: its access's name.

### AppNotesSetup {#qml-appnotessetup}

[`crates/sioul-app/qml/AppNotesSetup.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/AppNotesSetup.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Other apps' notifications, on a phone ([docs/android.md](android.md), "Notifications from other apps"), in two parts (`part`). This phone ("phone"): what Sioul does with other apps' notifications and what it never does; Android's notification access and its two steps for an app installed from a file; when automatons come back (the switches for holding, people's messages and the line in the shade are in Settings ▸ What reaches you ▸ Other apps on your phones); what rang before Sioul held it, each with Android's page to make it silent, or made silent by Sioul itself once Android links it to your computer (what it made silent, each app's sound given back, Stop). The lists ("lists"): each app and conversation by time, a row of the matrix of what reaches you ([AttentionGrid.qml](#qml-attentiongrid): as usual, at once, gathered or held at each time), then each app, conversation and site seen, with its choice. On a computer, one sentence: this is the phone's; in Exceptions, the rows by time set on the phone, by name, changed here as there.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var shown: …`: appnotes.rs's `setup`: \{android, access, restricted, contacts, hold, people, shade, times, heard, rang, link, silenced, apps, conversations, sites, grid, more\}.
- `readonly property bool holding: …`: Holding is on: people's messages may be held too (`shown.people`, under it).
- `readonly property bool silencing: …`: Sioul makes the gathered apps silent itself: linked to your computer, and asked.
- `property string part: "all"`: "phone" (this phone's setup), "lists" (each app, conversation, site), or "all".
- `readonly property bool phonePart: …`: This phone's part shown: on a phone, with `part` "phone" or "all".
- `readonly property bool listsPart: …`: The lists' part shown: on a phone, with `part` "lists" or "all".
- `readonly property bool computerPart: …`: A computer, in Exceptions: the rows by time set on the phone, when there are some.
- `readonly property bool byTime: setup.listsPart || setup.computerPart`: The rows by time shown: the lists' part, or a computer's rows set on the phone.
- `readonly property Asked shownAsked: …`

**Functions**

- `function reload()`: What is shown read again from the backend (`appNotesSetup`). Off the window's thread ([Asked.qml](#qml-asked), issue #4).
- `function act(verb, args)`: A change asked of the backend (`appNotesChange`): `verb` and its arguments; its answer shown.

### AvailabilitySetup {#qml-availabilitysetup}

[`crates/sioul-app/qml/AvailabilitySetup.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/AvailabilitySetup.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Agenda ⚙ ▸ Your availability (design-availability-sharing §4; [docs/client.md](client.md), "Sharing your availability"): what you give of your time, and to whom. First, for each Nextcloud, what its users see without being asked, and whether your working hours go there. Then one card per availability: its name, its agendas (with their words), one line per share saying who sees what and who keeps it up to date, its link with Copy, Open for a booking page, and Stop (with Undo). "Share with…" asks only who: a person, a group, anyone with a link, a booking tool; Sioul names the way it will use and why (its server's own first), and Share makes it. "New availability…" gives a name and picks the agendas, none ticked. Every change is the window's (`servers`); the answers of the servers come as `agendaShared("availability", …)`.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string about: ""`: The row's sentence, said once above.
- `property var view: …`
- `property string viewText: ""`
- `property string problem: ""`
- `property string asking: ""`: The card whose "Share with…" is open, by id; "" none.
- `property bool making: false`: "New availability…" open.
- `readonly property var audiences: ["person", "group", "link", "booking"]`

**Functions**

- `function read(kept)`: Read again; `kept`, the same answer changes nothing (the open chooser stays).
- `function pageOf(way, account)`: A server's own page for a way you set up there: Nextcloud's Calendar (Appointments), Google's calendar (appointment schedules), Fastmail's.

### CallsLine {#qml-callsline}

[`crates/sioul-app/qml/CallsLine.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/CallsLine.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

One phone's calls, in its card in Settings ▸ Devices ([docs/android.md](android.md), "Calls, per phone"), set from any device: the profile to start from (Professional, Personal, Both, As Android does; "Your own" once changed by hand), with what it does in a line; one small table, Rings or Voicemail by row (Always through, fixed; Safe; Your contacts; the groups given a row; Restricted; Everyone else; hidden numbers) and by moment (work hours, the rest of the day, the night, while busy, where a cell may also be As usual); five switches, each one setting, two under "More"; a group given its row, or taken off; what "as usual" means while busy, what a pause and do-not-disturb do here; what always rings; the SIMs; on a phone that does not screen yet, what to do; on a phone whose Sioul reads no table yet, so. Your people's row, fixed (the matrix's, the same on every phone), where it is set, what do-not-disturb does with them where Sioul does not screen, and, on a phone whose Sioul does not know them yet, no row but a line. At a computer's width the table is a grid of buttons; at a phone's, a list of rows, each opening its four choices. The words are the core's (`calls_line::view`, through `share::devices`); each change is said as a field (`deviceSay(id, "calls.…", value)`) and written as the phone's whole table, the same on every device.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var view: …`: What the core says of this phone's calls (`calls_line::view`).
- `property bool here: false`: This phone's own card, on the phone itself: Android's SIM page offered.
- `property bool narrow: false`: A phone's width: a list of rows rather than a grid.
- `property string openRow: ""`: The row open, at a phone's width (its id).
- `property bool more: false`: The screening's other settings shown ("More": numbers that cannot be a caller's, a failed verification).
- `readonly property var chosen: …`
- `readonly property var shownProfile: …`: The profile chosen; the one offered while the table shows neither today's nor yours.
- `readonly property bool android: line.view.profile === "as-android"`
- `readonly property int labelWidth: …`: The rows' names' column, at a computer's width.

**Signals**

- `signal say(string field, string value)`: A field of the line to write ("calls.profile", "calls.cell.safe.night"…) and its value.
- `signal simsAsked`: Android's SIM page asked for (on the phone itself).

**Functions**

- `function focusOn(target)`: A door's cell or switch ("cell.unknown.work", "switch.twice": a call's Change, [CallCard.qml](#qml-callcard)): its row opened at a phone's width, its switch's "More" too, the keyboard's focus on it. Whether it was found (made once its fold opened: [PhoneCard.qml](#qml-phonecard) asks again until it is).

**Inline components (used inside this file)**

- `component Said: Label`
- `component Note: Label`
- `component Cell: Button`: One cell: Rings (the accent's fill) or Voicemail; a press turns it to the other. While busy a third value, As usual (`calls_line::Cell`): a press goes As usual, Rings, Voicemail, As usual. Today's cell that varies within its column (Varies): neither, and a press makes it ring.

### CallsSetup {#qml-callssetup}

[`crates/sioul-app/qml/CallsSetup.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/CallsSetup.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Settings ▸ Devices ▸ this phone's card ▸ Calls ([docs/android.md](android.md), "Calls"): what Sioul does with calls, what it never does, what always rings; then this phone: Sioul as Android's "Caller ID & spam app" (Android 10 and later, asked in Android's own dialog), reading the contacts, reading the call history (the calls missed, those of yours that did not reach them); the call screening, apart from do-not-disturb (its switch, its hours, what becomes of each kind of number nobody knows: calls.rs's `screening_rows`); where a declined call goes (the operator's voicemail, read with the codes the phone app dials), and what Sioul leaves to Android (texts, its own blocked numbers). When the people you know ring is What reaches you's (By person ▸ Calls; Exceptions ▸ Always through).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property bool inCard: false`: In this phone's card in Settings ▸ Devices: the role, the contacts and the call history are its checklist's ([AllowList.qml](#qml-allowlist)), and who may call when its section Calls: not said here again.
- `property var shown: …`: calls.rs's `setup`: \{android, state: \{api, available, held, contacts, history, table, emergency_at\}, moment, screening: \{title, intro, rows, line, hears, expecting\}\}; `line`, null unless this phone has its own calls line, which then decides alone: `rows` are its switches, `line` its two rows.
- `readonly property var phone: setup.shown.state || ({})`
- `readonly property var screening: setup.shown.screening || ({})`
- `readonly property bool held: setup.phone.held === true`
- `readonly property bool available: setup.phone.available === true`
- `readonly property bool tooOld: …`

**Functions**

- `function reload()`
- `function act(verb, args)`

**Inline components (used inside this file)**

- `component Heading: Label`
- `component Said: Label`
- `component Note: Label`

### ContactBatches {#qml-contactbatches}

[`crates/sioul-app/qml/ContactBatches.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ContactBatches.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Contacts ⚙'s changes to many contacts of the last thirty days (review F2), under their own heading (the panel's Section), the newest first: what each did and when, how far it went when it was stopped, and Undo… asked first, or why it can no longer be undone. Read off the window's thread (`readContactsBatches`, the list in `contactsBatches`); its sentence is the row's own, said above it.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `readonly property var batches: …`: The batches of the last thirty days (`contactsBatches`), and the one whose Undo is asked.
- `property string undoing: ""`
- `property string problem: ""`

### DndSetup {#qml-dndsetup}

[`crates/sioul-app/qml/DndSetup.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/DndSetup.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Do-not-disturb's parts ([docs/do-not-disturb.md](do-not-disturb.md)), each where it belongs (`part`): what this device's system lets Sioul do, with the pages it needs (What reaches you ▸ Do not disturb; this phone's card in Devices); the Always through list, the same on every device (What reaches you ▸ Exceptions), with starred people both ways (its switch; where each person is starred, and where they cannot be); on a phone, who on it is starred, with their contact opened, and Sioul kept in step in the background (this phone's card in Devices).

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var shown: …`: everywhere.rs's `setup`: \{here: \{on, line, lines, consent, offers\}, gnome, people, problem, said, android, stars, steps\}.
- `property var editing: null`: The person being written by hand, or changed: its id ("" new), or none.
- `property var found: []`: The people found by the search for Always through, to add.
- `property string none: ""`: What the search says when it found nobody; "" otherwise.
- `property string part: "all"`: Which parts: "device" (this device's system), "list" (Always through), "phone" (this device's system, the stars and the background), or "all".
- `readonly property bool deviceShown: …`: This device's part shown: `part` "device", "phone" or "all".
- `readonly property bool listShown: …`: The Always through list shown: `part` "list" or "all".
- `readonly property bool phoneShown: …`: A phone's own parts shown (its stars, the background): on a phone, `part` "phone" or "all".

**Functions**

- `function reload()`: What is shown read again from the backend (`dndSetup`).
- `function edit(person)`: Someone to write by hand ("" new) or to change: the fields filled anew.
- `function act(verb, args)`: A change asked of the backend (`dndChange`): `verb` and its arguments; its answer shown.

### ExtensionsTab {#qml-extensionstab}

[`crates/sioul-app/qml/ExtensionsTab.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ExtensionsTab.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

Settings ▸ Extensions ([docs/extensions.md](extensions.md)): what the signed list offers, each with what it brings, the sites it talks to and whether it keeps a sign-in, said before anything is enabled; then Enable, Sign in…, its state and its last problem in one sentence with that problem's own detail under it, Details… (the last lines of its log), the version that runs here and the one offered (Update to version …, or Take the update when it asks for more), each agenda it brought (a pupil's timetable) with the calendar of yours its lessons go into, chosen here (`extensionCalendar`), each set of contacts it brought (a business's clients) with the address book of yours they go into (`extensionBook`), each set of tasks it brought (issues assigned to you) with the task list of yours they go into or "Not brought" (`extensionList`), Disable, Remove (which asks whether to take its lessons out of your calendars, and says its contacts stay), and the yes an update asks when it wants more. At its foot, the list in use (its number, when it was read, its signature checked), where it is read from, and Read the list again; Update all when several updates wait, one question first when some ask for more. Opening it reads the list (`extensionsPage`); the view comes back as `sioul.extensions` (extensions.rs). A sign-in that needs a choice first (a platform) asks it here (`extensionChoices`).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `readonly property var view: …`
- `readonly property alias removeDialog: removing`: The questions and the credentials form, over the window (their tests reach them so).
- `readonly property alias chooseDialog: choosing`
- `readonly property alias signInFormDialog: signingIn`
- `readonly property alias logDialog: logCard`
- `readonly property alias updateAllDialog: updatingAll`
- `readonly property var blank: …`: The agenda whose new calendar is being made ("&lt;extension>/&lt;agenda>"), and what Agenda ⚙ knows to make one (`agenda::setup`: its accounts, the persons each role may name). An extension's every field, empty: what a section reads for the moment a shorter list takes its place away, before it goes.
- `property string making: ""`
- `property string makingOn: ""`: The account it is made on.
- `property var setup: ({ accounts: [], persons: {} })`
- `property string naming: ""`: A new address book or task list asked for a set ("book:&lt;extension>/&lt;set>" or "list:&lt;extension>/&lt;set>"), and the account it goes on: made only under the name typed, never one Sioul chooses (the hard rule of 3 December 2026).
- `property string namingOn: ""`

**Functions**

- `function named(kind, id, setId, name)`: The name typed for a new address book or list, sent as "new:&lt;account>/&lt;name>".
- `function choose(id, agenda, choice)`: A calendar chosen for an agenda: kept, unless it is "Choose…" or the one already chosen. A new one is made first with the form of Agenda ⚙'s New agenda… ([NewAgendaForm.qml](#qml-newagendaform)), which asks whose it is; once made, it is the one chosen.
- `function chooseBook(id, contactSet, choice)`: An address book chosen for a set of contacts: the same.
- `function chooseList(id, taskSet, choice)`: A task list chosen for a set of tasks, or "" for not brought: kept, unless it is the one already chosen.

### HealthSettings {#qml-healthsettings}

[`crates/sioul-app/qml/HealthSettings.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/HealthSettings.qml) · based on [`SafePopup`](#qml-safepopup)

The Health page's settings (its ⚙), set once or rarely, made the first time they open: where the pharmacy and renewal errands go, the pause to move, the limit on chats. The usual meals, naps and night are Settings ▸ Hours' alone, since every page reads the time now. The medicines and the prescriptions are the page's content, changed there ([MedicinesSection.qml](#qml-medicinessection)), as is a day that differs, that day only. On the right of the window, all of a phone's; Escape or a click outside closes it.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var shown: …`: As the backend gives it (`health::settings_view`).

**Signals**

- `signal changed`: Something changed that the page shows: it reads its days again.

**Functions**

- `function reload()`
- `function saved()`: A setting changed.
- `function setting(key, value)`
- `function showEnd()`: The panel's end brought into view: the pause to move and the limit on chats (the window's pictures).

### NeedsSection {#qml-needssection}

[`crates/sioul-app/qml/NeedsSection.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/NeedsSection.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

The usual meals, naps and night, set first, in Settings ▸ Hours under their own heading ([SettingRow.qml](#qml-settingrow)'s "needs" kind), since every page reads the time now: times kept free of tasks, the work planned around them ([docs/health.md](health.md), "Meals, rest and sleep"). Each block named as you like, on the weekdays you choose, its notices on or off; a day that differs is changed on the Health page, that day only. Nothing about eating or sleeping is recorded here, and nothing is said when one passes. Kept in the health file (part "health" of the sharing): saved, the Health page reads its days again (backend.rs, `save_needs`).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var shown: …`: \{needs, usual, gaps, wake\}, as the backend gives it.
- `property string problem: ""`
- `property string about: ""`: What they are, in a sentence, said first (the row's own, `settings::for_view`).
- `readonly property bool narrow: section.width < 560`: A narrow screen: each block's numbers under its name.

**Functions**

- `function reload()`
- `function edit(change)`: The settings changed by `change` (on a copy), saved, and read again.
- `function clock(text)`: "08:30" as typed, or nothing when it is no time.

**Inline components (used inside this file)**

- `component LabeledTime: RowLayout`: A time, typed: saved once it reads as one.
- `component LabeledMinutes: RowLayout`: Minutes, chosen. Its words wrap beside the box rather than run past the line it sits on (a phone's 360 points, in French: 10 November 2026).
- `component BlockEditor: Panel`: One meal or nap: its name, its time and minutes, its weekdays, its notices; a nap's alarm at its end, every day it is kept (rung by a phone).

### PauseSetup {#qml-pausesetup}

[`crates/sioul-app/qml/PauseSetup.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/PauseSetup.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

The pauses' setup, under their settings (Settings ▸ Pauses, [docs/pauses.md](pauses.md)): a try-out of the pause's screen, which holds nothing; the last pause forgotten. What this device's do-not-disturb can do, with the system's pages it needs, is What reaches you ▸ Do not disturb's and This phone's ([DndSetup.qml](#qml-dndsetup)); shown here only when `deviceShown`.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var report: …`: \{on, line, consent, offers: \[\{key, label\}], gnome, forgettable\}, read when shown.
- `property bool deviceShown: true`: What this device's do-not-disturb can do, said here too.

**Signals**

- `signal tried`: The pause's screen as it will be, nothing held.

**Functions**

- `function reload()`

### PhoneCard {#qml-phonecard}

[`crates/sioul-app/qml/PhoneCard.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/PhoneCard.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

A phone's own sections in its card in Settings ▸ Devices ([DevicesTab.qml](#qml-devicestab); design of 18 November 2026: the tab "This phone" merges into it). Every phone: its calls ([CallsLine.qml](#qml-callsline)), set from any device. This phone, on the phone itself: what Android must allow ([AllowList.qml](#qml-allowlist)), Android's restricted settings for an install from a file ([RestrictedCard.qml](#qml-restrictedcard)), other apps' notifications and each app, conversation and site by time ([AppNotesSetup.qml](#qml-appnotessetup), its two parts), messages on your computers ([PhoneMessagesSetup.qml](#qml-phonemessagessetup)), texts ([TextsSetup.qml](#qml-textssetup)), the call screening's own settings and where a declined call goes ([CallsSetup.qml](#qml-callssetup)), do-not-disturb on this phone ([DndSetup.qml](#qml-dndsetup)), Diagnosis (Sioul's files read from a computer over USB, its switch: phonecard.rs's `files_row`, UsbFiles.java), and its web view in one line (where sites open: siteview.rs). Another phone's card says that Android's accesses are set on that phone; on a computer, it lists each app, conversation and site with times of its own, read and changed there too ([AppNotesSetup.qml](#qml-appnotessetup)'s part "lists"). The card is in the device's Details ([DevicesTab.qml](#qml-devicestab)); at every width each section folds ([Fold.qml](#qml-fold)), and is made only once opened, then kept. A door lands in one card's part (`reveal`; [DevicesTab.qml](#qml-devicestab) chooses the card and opens its Details): Settings ▸ Devices ▸ Calls ("settings:devices.calls"), each app by time ("settings:devices.apps"), and what Android must allow (the card's line of missing accesses).

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property string deviceId: ""`: The device's id in the sharing.
- `property bool here: false`: This device's own card.
- `property var calls: null`: What the core says of its calls (`calls_line::view`); none for a device that is not a phone.
- `property var own: ({ phone: false })`: What this phone says of itself (`phonecard::view`): \{phone, allow, restricted, webview, files\}; \{phone: false\} elsewhere.
- `property bool narrow: false`: A phone's width: Calls as a list of rows, what Android must allow in a column.
- `property int lists: 0`: How many apps, conversations and sites have times of their own.
- `readonly property bool phoneHere: card.here && card.own.phone === true`
- `readonly property bool listsHere: …`: Each app, conversation and site by time: on this phone; on a computer, in every phone's card once some have times.
- `readonly property string blocks: …`: The blocks shown, in words: changed only when one comes or goes, so that a reload (what this phone says of itself, read again) keeps them and what is unfolded.

**Signals**

- `signal say(string field, string value)`: A field of the phone's line said ([DevicesTab.qml](#qml-devicestab) writes it, `deviceSay`).
- `signal ownSaid(var own)`: What this phone says of itself, again (an access asked, a step pressed).

**Functions**

- `function reveal(part, target)`: A door's part in view: its section unfolded, and returned to be scrolled to. For Calls, a `target` ("cell.unknown.work", "switch.twice": a call's Change) takes the keyboard's focus there, and on the phone itself its call screening is unfolded too (Settings ▸ Calls).
- `function find(item, name)`: An item of the card by its name.

### PhoneMessagesSetup {#qml-phonemessagessetup}

[`crates/sioul-app/qml/PhoneMessagesSetup.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/PhoneMessagesSetup.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Settings ▸ Devices ▸ this phone's card ▸ On your computers (« Sur vos ordinateurs »), on a phone ([docs/android.md](android.md), "Messages on your computers"): what this phone's notifications send to your computers' Porch, sealed through your sharing. The part's switch (off until you turn it on, here and on each computer that should show them), what never leaves the phone, then each app seen lately: not on your computers, who and when, or the words too. The SMS app sends its words unless you say otherwise; every other app sends nothing until you choose it. Nothing here touches what reaches you on the phone.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var shown: …`: phonemsgs.rs's `setup`: \{android, sharing, part: a SettingRow's row, apps: \[rows]\}.
- `property string said: ""`

**Functions**

- `function act(verb, args)`

### RestrictedCard {#qml-restrictedcard}

[`crates/sioul-app/qml/RestrictedCard.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/RestrictedCard.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Android's restricted settings, for Sioul installed from a file ([docs/android.md](android.md), "What Android withholds"; `access::restricted`), in this phone's card in Settings ▸ Devices: three steps, each a button, each ticked when its outcome is seen. 1. Let Android show its notice (from Android 15 the texts' question, before the page where Sioul's greyed switch shows it); 2. open Sioul's page in Android, with a drawing of where "Allow restricted settings" is (⋮, at the top right), drawn here, never a picture of a screen; 3. back in Sioul, each access asked again by itself. Sioul cannot see the setting itself, only whether each access works: the card follows that, and says so.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var view: ({ steps: [] })`: What the core says: \{intro, steps: \[\{step, said, button, done\}], works, cannot\}.

**Signals**

- `signal step(string id)`: A step's button pressed: "notice", "info", "back".

### SettingDoor {#qml-settingdoor}

[`crates/sioul-app/qml/SettingDoor.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SettingDoor.qml) · based on [`QtObject`](https://doc.qt.io/qt-6/qml-qtqml-qtobject.html)

A setting opened by its key, wherever it lives now: from a link (`settings:<key>`), a notice (`sioul:settings/<key>`) or a page ([main.qml](#qml-main)'s `showParameters`). A setting that one page reads lives behind that page's ⚙ (the core's `settings::page_of`, asked as `settingPage`): the page is shown, its ⚙ opened at the setting; Bitwarden's are the Accounts page's card. Every other one is in Settings, at its tab ([ParametersPage.qml](#qml-parameterspage)'s `showSetting`, which also knows the older keys). The rules are a page of their own since 5 December 2026 ([RulesPage.qml](#qml-rulespage)): "rules", and any key under it, opens that page, wherever the link was written before (Settings ▸ Rules). The window's pages are made the first time they are shown: each is asked for once its page number is set.

**Required properties (whoever makes it must give them)**

- `required property var window`: The window ([main.qml](#qml-main)): `page`, and the pages by name.
- `required property var sioul`: Sioul's backend (backend.rs): where a setting lives (`settingPage`).

**Properties**

- `readonly property var pages: …`: The pages whose ⚙ holds settings of their own, as `settings::PAGES` names them: the window's page number and its name there. Bitwarden's are Accounts' card, at the top of Your accounts.

**Functions**

- `function here(view)`: Whether this device has the page: a device with telephony (a phone, a tablet with a SIM) has no Texts page, as [main.qml](#qml-main)'s `openTexts` says.
- `function open(key)`

### SettingRow {#qml-settingrow}

[`crates/sioul-app/qml/SettingRow.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SettingRow.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

One setting: its name, the control that changes it, and a sentence on what it does. Used in a page's settings panel, Settings' tabs and a few cards. Each kind's control is made for a setting of that kind only (a Loader each): with every kind's controls in each row, hidden, the Porch's settings panel alone took some 18 MB, and each page has its panel.

**Required properties (whoever makes it must give them)**

- `required property var setting`: The setting, as the core describes it (`settings::Setting`): its key, kind, name, words, value and choices.
- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `readonly property var weekdays: …`: The days of a week, in the order the office hours and windows are listed.
- `property string vaultState: ""`: The vault's state as the card that holds a "vault" row reads it ("locked", "unlocked"), read again by the card at each change; "" where no card says it.
- `readonly property bool blank: …`: Nothing drawn at all: the row that leaves the lists of the mail you called spam while there are none (its panel then shows no frame for it, [SettingsPanel.qml](#qml-settingspanel)).

**Signals**

- `signal save(string key, var value, var shown)`: `shown`: the value the row showed, what its change is set over the files from (`changeSetting`), so that what another device added meanwhile stays.
- `signal goTo(string key)`: Another row of the panel asked for (a calendar of busy blocks opens Your availability).
- `signal changedElsewhere()`: What the panel shows changed behind its back (lists left, the vault locked): its rows read again.
- `signal unlockAsked()`: The vault's Unlock pressed: the card that shows it opens its dialog ([VaultCard.qml](#qml-vaultcard)).

**Functions**

- `function same(a, b)`: Whether two values are the same, compared as JSON.

### SettingsButton {#qml-settingsbutton}

[`crates/sioul-app/qml/SettingsButton.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SettingsButton.qml) · based on [`ToolButton`](https://doc.qt.io/qt-6/qml-qtquick-controls-toolbutton.html)

The small button that opens a page's settings, at the end of its first row. How long text reads is Settings ▸ Display's alone (24 November 2026: the "Aa" this button also was, in Notes, is gone).

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property string view: ""`: The page whose settings it opens: "tasks", "mail", "agenda"… (the core's `settings::for_view`).

**Functions**

- `function show(open)`: Its settings panel opened (made the first time), or closed.
- `function scrollTo(key)`: For the window's images: the panel scrolled to one of its settings.
- `function part(name, shown)`: For the window's images: one of the panel's parts, by its objectName, or null; `shown`, the first one shown.
- `function reveal(name)`: For the window's images: the panel floats over the page, out of its picture. For the window's images: the first part of that objectName shown, at the top of the panel.
- `function grab(path)`

### SettingsPanel {#qml-settingspanel}

[`crates/sioul-app/qml/SettingsPanel.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SettingsPanel.qml) · based on [`SafePopup`](#qml-safepopup)

The settings of one page, on the right of it: each with what it changes, in a sentence. A change is saved at once, into the configuration file, its comments kept. Escape or a click outside closes it.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string view: ""`: "porch", "mail", "agenda", "tasks", "notes", "contacts", "time", "general".
- `property var rows: []`
- `property string problem: ""`
- `readonly property var groups: …`: The rows, gathered by heading, in their order: one frame each ([Section.qml](#qml-section)).
- `readonly property Asked rowsAsked: …`
- `property string wanted: ""`: A setting at the top of the panel, its group's title above it (a door by its key, the window's images). The first time the panel opens its rows are not laid out yet: the setting asked for is kept in view while they are, then left to the hand (the first move of the hand ends it at once).
- `readonly property bool wide: …`: Two fifths of the window and a little more, 520 to 760 pixels; all of a phone's ([Theme.qml](#qml-theme)). A panel that holds a table at a glance (Agenda ⚙'s agendas, 26 November 2026) spans the view, a margin left on the page under it; its other settings keep a readable width.

**Functions**

- `function reload()`: The rows, made off the window's thread ([Asked.qml](#qml-asked), issue #4): the panel opens at once, its rows when they come, a line saying they are being read meanwhile.
- `function scrollTo(key)`
- `function placeOf(key)`: The setting's own row, or, when it is the first of its heading, its frame with the heading.
- `function place()`
- `function scrollToItem(item)`: An item of the panel (a part's own line) at the top of the panel (the window's images).
- `function save(key, value, shown)`: `shown`: the value the row showed: a list's change is set over the files as they are now.

### SharePanel {#qml-sharepanel}

[`crates/sioul-app/qml/SharePanel.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SharePanel.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Sharing with your other computers, on the Parameters page: what travels and how, the folder a sync carries, a passphrase typed once on each computer (twice on the first), then where things stand; what travels from this device, part by part; the versions kept before other devices' changes, to put back. Not shared yet: joining your other devices through your Nextcloud's own sign-in ([JoinPanel.qml](#qml-joinpanel)), beside the two ways. A phone sharing beside another phone: whether it replaces it, asked once. A computer that shares: what a new device needs ("Add a device"). Your devices themselves are listed in their own tab ([DevicesTab.qml](#qml-devicestab)), one line here leading to it; the devices that no longer count and what waits to leave the server stay here, with "Remove its files" ([RemovalAsked.qml](#qml-removalasked)). The notes folder, which the sharing carries notes and papers from, is the Notes page's: one line here says which it is, with a button to its row there.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var status: …`
- `readonly property var backup: panel.status.backup || ({})`: The other devices' files fetched from the server too: \{shown, line, on, given, found\}.
- `property string problem: ""`
- `property string asking: ""`: Notes or papers about to be switched on: what would travel, said first.
- `property string estimate: ""`
- `property bool showHistory: false`: The versions kept, shown on demand: part → file → versions; one being put back, said first.
- `property var history: []`
- `property string openFile: ""`
- `property var confirming: null`
- `property bool puttingBack: false`
- `property bool byServer: false`: How this device reaches the folder: through a folder a sync app carries, or Sioul keeping it in step with a Nextcloud itself, no sync app ([docs/database.md](database.md), "Kept in step by Sioul itself"); started off the window's thread.
- `property bool starting: false`
- `property bool sending: false`: "Send everything again" pressed, its answer not read yet, and what it said before.
- `property string againBefore: ""`
- `property bool stopping: false`: "Stop sharing" pressed: what stops and what stays, said first.
- `readonly property bool joining: joinPanel.busy`: A sign-in through the server under way, or its result to read: the two ways wait meanwhile.
- `readonly property bool setting: !panel.status.on && !panel.joining`: Not shared yet, nothing joining: the two ways and their form.
- `property bool adding: false`: "Add a device" pressed: what a new device needs, said.
- `property string bringingBack: ""`: "Put them back" pressed for held notes (their folder), its answer not come yet.
- `property string removing: ""`: "Remove its files" pressed for a device (its id): what goes and what stays, said first (\{text, live\}).
- `property var removal: ({ text: "", live: false })`
- `property string removingAt: ""`: Where it was pressed: "" in the list of the devices that no longer count, "leaving" in what waits to leave the server.
- `property alias join: joinPanel`: The sign-in's panel, for the window's pictures ([main.qml](#qml-main)'s grabber).
- `readonly property bool android: Qt.platform.os === "android"`: Android: no folder dialog (it hands out content:// addresses, not paths); the path typed, or one of the folders your other devices share through.
- `property bool filesAccess: true`
- `property var candidates: []`
- `readonly property Asked statusAsked: …`
- `readonly property Asked candidatesAsked: …`

**Signals**

- `signal storeAsked`: "What Sioul keeps here" asked for: Settings ▸ Sealing.

**Functions**

- `function askRemoval(id, at)`
- `function startJoin(how)`: The Porch's card ("Join your other devices"): Murena's sign-in, another Nextcloud's address, or the folder of a sync app.
- `function sendAgain()`: "Send everything again", off the window's thread: what it did is read a few seconds later.
- `function listHistory()`
- `function reload()`: Made off the window's thread ([Asked.qml](#qml-asked), issue #4): the state reads the sealed folder and the keyring, the candidates walk your synced folders; the panel shows at once, each when it comes.
- `function choose(folder)`: A folder typed or picked: what it holds is said at once.
- `function browse()`: On Android, Sioul's own browser ([FolderBrowser.qml](#qml-folderbrowser)): the system's picker refuses the phone's storage. It opens in Documents, where Murena's eDrive keeps what it syncs.

### SubscribeForm {#qml-subscribeform}

[`crates/sioul-app/qml/SubscribeForm.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SubscribeForm.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Agenda ⚙ ▸ Your agendas ▸ "Subscribe to a calendar…" (calendars by their address, 18 November 2026): a field for the address (https:// or webcal://), two lines saying where Moodle and PRONOTE show theirs, in the words of their own screens; or one of the official calendars of holidays (23 November 2026, `subscribed::offer`): the person's country's first, its public holidays then its school holidays; "Another country…" for the others, chosen by their names; where the person's country has none here, one sentence says so and the others are offered at once. Then its name, whose it is (a child's timetable goes to that child), what it is for, and whether it holds holidays: public ones count as your days off unless you say not, school ones do not unless you say so; the Ministry's school holidays begin after class. A calendar of events may be said your own busy time as it is added, off unless ticked, as its line says it afterwards (`engagements`, F41); a calendar of holidays never shows it. The address is a setting like any other, typed once and carried to your other devices; each device reads it by itself (`subscriptions::subscribe`).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var offer: ({})`: `subscriptions::officials`: \{home, home_name, countries: \[\{code, name\}], officials: \[\{id, country, holidays, name, hint, url, after_class, taken\}]\}, the person's country first.
- `property var officials: []`
- `property string problem: ""`
- `property string official: ""`: The official calendar chosen, its id; "" an address typed.
- `property string country: ""`: The country whose official calendars show; "" none chosen yet.
- `property bool elsewhere: false`: The countries offered to choose from: "Another country…" pressed, or the person's own has none here.
- `property var persons: ({})`: The persons each role may name (`agenda::setup`'s `persons`), and whose it is until Subscribe ([WhoseFields.qml](#qml-whosefields), the control of each agenda's line): the role, the person chosen, a name typed.
- `property string whose: "yours"`
- `property string personId: ""`
- `property string personName: ""`
- `readonly property bool anothers: …`: Another person's (a partner's, another parent's, a co-worker's): never your busy time.
- `readonly property var kinds: ["", "public", "school"]`
- `readonly property var countries: form.offer.countries || []`
- `readonly property string home: form.offer.home || ""`
- `readonly property bool homeHas: …`: The person's country has official calendars here: offered first.
- `readonly property var shown: …`
- `readonly property var publics: …`
- `readonly property var schools: …`

**Signals**

- `signal done(string id)`: Subscribed: its id; or put away.
- `signal cancelled`

**Functions**

- `function begin()`: Opened again: the official calendars read, the person's country's shown, every field emptied.
- `function showCountry(code)`: Another country's calendars: none chosen until one is, the person's own among the countries.
- `function choose(item)`: An official calendar chosen: its address, its name and its kind filled in.
- `function sioulWindow(): var`: Sioul's window, with its own properties (its locale), for the person's form.
- `function make()`

### TaskListsSetup {#qml-tasklistssetup}

[`crates/sioul-app/qml/TaskListsSetup.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/TaskListsSetup.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Tasks ⚙ ▸ Task lists (one canonical place per setting, 24 November 2026): each list that holds only tasks, where it comes from in words (its account and server, Sioul's own, an account no longer set up, the extensions that fill it), with what Agenda ⚙ ▸ Your agendas offers for a calendar, by the same calls: yours renamed here and on its server at the next sync (`renameAgenda`, `servers::rename`, with Undo); Remove… opens its card ([RemovalCard.qml](#qml-removalcard), 9 December 2026): what it holds, its tasks moved first into another list or removed with it, a copy set aside first; someone else's stopped showing, or hidden on this device when its server does not say whose it is; one of an account no longer set up removed from this device alone. New task list… makes one, on an account you choose, under the name you type (never by Sioul alone). A calendar that takes events too is renamed and removed in Your agendas; whose a list is, what it is for and who sees it stay there with the other agendas, where its card offers the same rename and Remove… (10 December 2026).

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var view: ({ agendas: [] })`: The agendas as Your agendas reads them (`agendasSetup`): \{agendas: \[\{id, name, place, colour, events, tasks, server\}]\}.
- `property string problem: ""`
- `property bool making: false`: "New task list…" open.
- `readonly property var shown: …`: The lists that hold only tasks; a calendar of busy blocks Sioul keeps is never one.
- `readonly property Asked viewAsked: …`

**Functions**

- `function read()`: Off the window's thread ([Asked.qml](#qml-asked), issue #4).
- `function askRemoval(agenda)`: Remove…: its card ([RemovalCard.qml](#qml-removalcard)), made the first time it is asked.
- `function card()`: The card open now, or null (the tests).

### TextsSetup {#qml-textssetup}

[`crates/sioul-app/qml/TextsSetup.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/TextsSetup.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Settings ▸ Devices ▸ this phone's card ▸ Texts (« SMS »), on a phone ([docs/texts.md](texts.md)): what Sioul does with the phone's texts once you allow it, each permission with the sentence that says why, Android's question for them, and the sharing's part "Texts" (off until you turn it on, here and on each computer that should read or write them); what the phone holds and how much has gone to your computers, read again while the import runs; the largest media file brought there; what its carrier takes for a multimedia message, read only. Sioul never asks to be the SMS app: the phone's messages app stays their record.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var shown: …`: texts.rs's `setup`: \{android, state: \{read, receive, send, phone_state, sms_app, sims\}, on, sharing, progress, importing, cap, limits, said\}.
- `readonly property var allowed: setup.shown.state || ({})`
- `readonly property bool all: …`

**Functions**

- `function act(verb, args)`

**Inline components (used inside this file)**

- `component Line: Label`

### VacationsCalendars {#qml-vacationscalendars}

[`crates/sioul-app/qml/VacationsCalendars.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/VacationsCalendars.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Settings ▸ Hours ▸ Vacations and holidays, under your vacations (18 November 2026): each calendar of holidays you subscribed to, with its switch "Its days count as my days off" (on by default for public holidays, off for school holidays), and what this device knows of it: a device that has not read it yet does not know its days, and says so (the calendar's events never travel between devices; `subscriptions::holidays`). This switch is the calendar's days off's one place (Agenda ⚙ ▸ Your agendas says what kind of holidays it holds, not whether they count: 24 November 2026). "Subscribe to a calendar of holidays…" opens the subscribe form ([SubscribeForm.qml](#qml-subscribeform), the one Agenda ⚙ ▸ Your agendas shows) over Settings, here, rather than sending you to the Agenda's ⚙: the act stays where the need is, and the subscription lands in Your agendas all the same.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var view: ({ calendars: [] })`: `subscriptions::holidays`: \{calendars: \[\{id, name, holidays, days_off, after_class, known, line\}]\}.
- `property string problem: ""`
- `property bool subscribing: false`: The subscribe form open over Settings (its tests).

**Functions**

- `function read()`

### VaultCard {#qml-vaultcard}

[`crates/sioul-app/qml/VaultCard.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/VaultCard.qml) · based on [`Section`](#qml-section)

Your password manager, at the top of Accounts ▸ Your accounts ([docs/sites.md](sites.md), "Logins from Bitwarden"): Bitwarden's account, its server, whether the vault is open on this device, with Unlock and Lock, and the lock after a time without use. One vault for the whole app: the Sites page fills logins from it, the account forms take passwords from it ([VaultFill.qml](#qml-vaultfill)). Its settings are the core's (`settings::for_view ("bitwarden")`), kept in the configuration and shared with the other settings; the vault itself never leaves this device's memory. Without an account set, the card itself asks for it: one line, its e-mail and its server (bitwarden.com when empty, bitwarden.eu, or your own, Vaultwarden too), and Add, which opens the vault at once. Its one place: Add an account lists no Bitwarden, the Sites page's ⚙ no line about it (one canonical place per setting, 24 November 2026). The vault opens as from the Sites page: by the security key where the window can ask one (`keys`, [VaultUnlock.qml](#qml-vaultunlock)), else by the master password and a code, as on a phone.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.

**Properties**

- `property var keys: null`: What asks a security key ([VaultUnlock.qml](#qml-vaultunlock)'s `keys`): the window's on a computer, none on a phone.
- `property string vault: "missing"`: "missing" (no account set), "locked" or "unlocked", as the backend says (`bitwardenState`).
- `property var rows: []`: Bitwarden's settings, as the core gives them, once an account is set.
- `property string problem: ""`: What went wrong saving one of them, in words.
- `property alias unlockDialog: unlockDialog`: The vault's dialog, for the window's pictures and tests.
- `readonly property Asked rowsAsked: …`: Its settings, made off the window's thread ([Asked.qml](#qml-asked), issue #4).

**Signals**

- `signal changed`: The vault opened, locked, or the account set or taken out: the forms' "From Bitwarden…" follow.

**Functions**

- `function reload()`: Read again: the vault's state and its settings.
- `function unlock()`: The vault opened from here (a link by key, the account just added).
- `function save(key, value, shown)`
- `function add()`: The account added here: Bitwarden's settings written, then the vault opened.

### VaultHeld {#qml-vaultheld}

[`crates/sioul-app/qml/VaultHeld.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/VaultHeld.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

The password fields that a password taken from the Bitwarden vault ever filled ("From Bitwarden…", [VaultFill.qml](#qml-vaultfill)), one place for a page and its forms. A field told here once stays here until it is destroyed, whatever the hand does to it after. At each release (the vault locks, by Lock or its time without use: the backend's `bitwardenLocked`; the vault read as not open; the page or the form left; the account added) every such field is purged: emptied when it still holds what the vault gave, else left with the person's own text; either way set by code twice, which clears the field's undo and redo (QQuickTextInput::setText, Qt 6.9 to 6.11: any change of the text by code empties its history; a text set to what it holds already is no change, so the first set always differs). The vault's value is kept here only from the fill to the release, as the vault itself keeps it while open. Until the release, the field shows it only while the vault is open, the eye and "Show passwords as you type" included ([PasswordField.qml](#qml-passwordfield)'s `veiled`). A field the vault never filled is the person's alone: nothing here touches it. Sioul closing takes the window's memory with it.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): the vault's state, and its word when it locks.

**Properties**

- `property var fields: []`: Every field the vault filled, with what it gave it while not yet released: \[\{field, value\}].
- `property bool open: false`: The vault is open on this device, as last asked or said.

**Signals**

- `signal purged(var field)`: A field let go (its password purged): its "From Bitwarden…" no longer names a login.

**Functions**

- `function took(field, value)`: A field just filled from the vault, open to have given it.
- `function follow(vault)`: The vault's state as the page reads it: not open, its passwords go.
- `function purge(entry)`: One field purged: its text set by code twice, which leaves nothing in its undo and redo; what the vault gave dropped from here, the field kept.
- `function letGo(field)`: A field let go alone (a dialog closed), if the vault ever filled it.
- `function release()`: Every field the vault ever filled purged; those destroyed meanwhile forgotten.

## Dialogs and pop-ups

Forms and questions shown over a page.

### BankAccountDialog {#qml-bankaccountdialog}

[`crates/sioul-app/qml/BankAccountDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/BankAccountDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

A bank account ([docs/accounting.md](accounting.md), "Bank accounts"): its name and kind (a bank, PayPal, Stripe), the budgets it fills (the first takes what nothing else places), the balance kept on it at least, and the reserves that top it up, in their order. Taking one out keeps its movements in sioul-bank.toml.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var budgets: []`
- `property var reserves: []`
- `property string accountId: ""`
- `property string problem: ""`
- `property bool removing: false`
- `readonly property var kinds: ["bank", "paypal", "stripe", "other"]`
- `property var fills: []`: In their order: the first budget takes what nothing else places; the first reserve tops up first.
- `property var toppedUpBy: []`

**Signals**

- `signal done`

**Functions**

- `function edit(account)`: `account` is a card of the bank view, or null for a new one.
- `function amount(text)`: An amount as typed, "1 500,50 €": its number, 0 when nothing is typed, NaN when it is no number (never a silent 0).
- `function toggled(list, id, on)`: Ticked: added at the end; unticked: taken out.
- `function earlier(list, id)`: One place earlier in its list.
- `function save()`

### BankRulesDialog {#qml-bankrulesdialog}

[`crates/sioul-app/qml/BankRulesDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/BankRulesDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

Where a bank account's movements go ([docs/accounting.md](accounting.md), "Bank accounts"): a movement whose label holds one of a rule's words goes where the rule says, a budget, a reserve (money moved with a savings account), or another of your accounts (in no budget). The first rule that holds wins; each is saved as soon as it is changed.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var budgets: []`
- `property var reserves: []`
- `property var accounts: []`
- `property var account: null`: The bank account's card, from the bank view.
- `property string problem: ""`
- `readonly property var directions: ["", "debit", "credit"]`
- `readonly property var places: …`: Where a movement can go, for every rule.

**Signals**

- `signal changed`

**Functions**

- `function show(account)`
- `function refresh(accounts)`: The card again, once the rules were written.
- `function words(text)`
- `function save(rule, wordsText, direction, to, everywhere)`: `rule`: the rule as shown (named by its id, or its place while it holds the same); null for a new one.

### BudgetDialog {#qml-budgetdialog}

[`crates/sioul-app/qml/BudgetDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/BudgetDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

A budget: its name, its period and the day it starts (the 1st, or an income's day: from one pay to the next), the balance to reach by the end of each period, what it is for: work, your admin, leisure, any of them together ([docs/areas.md](areas.md)), which says the hours it is in view; for work, the share of each income set aside for taxes and how often it is declared. Taking one out keeps its lines in the file.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property string budgetId: ""`: The budget changed, by its id; "" for a new one.
- `property string problem: ""`: What went wrong when saving, in words; "" for nothing.
- `property bool removing: false`: "Take it out" pressed once: the next press takes it out.
- `readonly property var periods: ["month", "year"]`: The periods offered, in their order.
- `property string area: ""`: "work", "admin+leisure"…; "" when none is ticked: your admin.
- `property var incomes: []`: The incomes a period may start with: \[\{id, title\}] (`view::incomes`), for a new budget the page's.
- `property var persons: []`: Whom it is for ([docs/persons.md](persons.md)): the household's persons, and the one chosen ("" nobody said).
- `property string personId: ""`
- `readonly property var startChoices: …`: The first choice is the calendar month.
- `property string tie: ""`: A new budget's tie: the address of what Add… made it from, tied once saved ("" for none).

**Signals**

- `signal saved(string id)`: Saved: the budget's id.
- `signal removed`: The budget was taken out.

**Functions**

- `function edit(id, shown, fill)`: `shown` is the budget's page, or null for a new one; a new one made by Add… starts with `fill`'s title and its tie (`work::add_fill`).
- `function amount(text)`: An amount as typed, "1 234,50 €" or "−650": its number, 0 when nothing is typed, NaN when it is no number (never a silent 0).
- `function save()`: The form saved: its amount read first (said when unreadable), then the budget kept by the backend.

### CalendarFileDialog {#qml-calendarfiledialog}

[`crates/sioul-app/qml/CalendarFileDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/CalendarFileDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

A calendar file (.ics) opened in Sioul (calendarfile.rs): its events, the agenda they go into and the categories they take, then Add to the agenda or Cancel. What the file says (titles, places, its organizer) is drawn as plain text; nothing in it is followed. One already in the chosen agenda is written over, and the dialog says so before.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var shown: …`: calendarfile.rs's view: \{problem, events: \[\{uid, title, when, there, place, organizer, notes\}], calendars: \[\{id, name\}], categories\}.
- `property var tags: []`: The categories chosen for its events.
- `property var known: []`: The UIDs the chosen agenda holds already.
- `property string problem: ""`
- `property bool added: false`

**Functions**

- `function show(json)`
- `function calendarId()`
- `function readKnown()`
- `function addTag(text)`
- `function add()`

### ClientProfileDialog {#qml-clientprofiledialog}

[`crates/sioul-app/qml/ClientProfileDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ClientProfileDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

A client's profile ([docs/projects.md](projects.md), "Client profiles"): who you bill, as invoices need it, kept in the notes folder's sioul-clients.toml beside the projects, tied to its contact, never written into the card on your contacts' server. A business, a person or a public body; its legal name; its billing address with its country, and a delivery address when it differs; its identifiers (a SIREN, a VAT number); its invoices' language, currency and terms; the address they are mailed to; a purchase order to print. Opened from a contact's page, a project's, or the editor. Saving writes only what the form changed, key by key: what the file holds besides (comments, keys a newer Sioul wrote, an identifier left unprinted) stays as written (the review of phase 3, F6).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var profile: null`: The profile as `clientProfile` gives it (a new one filled from the card when there is none).
- `property var ids: []`: Its identifiers as typed: \[\{kind, value, printed\}].
- `property var initial: ({})`: The form as it opened: what Save compares to send only what changed.
- `property string problem: ""`
- `readonly property var kinds: ["business", "consumer", "public"]`
- `readonly property var languages: ["", "en", "fr"]`

**Signals**

- `signal saved`: Saved: the page reads the profile again.

**Functions**

- `function edit(reference)`: The profile of `reference` (a contact's address, a name), to change or to make.
- `function linesOf(text)`: An address's street lines as typed, one a line.
- `function formNow()`: The form as it is now, as `clients::ProfileChange` names its fields.
- `function save()`: Only what changed (a new profile: all of it), with the profile's id.

### ConfirmDialog {#qml-confirmdialog}

[`crates/sioul-app/qml/ConfirmDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ConfirmDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

Asked once, before something that cannot be undone: what happens, in a sentence, and the action named by what it does. "Cancel" is the default.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property string sentence: ""`: What happens, in a sentence.
- `property string action: ""`: The button that does it, named by what it does ("Delete for good").
- `property bool commands: false`: The sentence holds commands in backticks, Sioul's own (how to install an antivirus): each shown to copy ([CommandText.qml](#qml-commandtext)). Off unless asked: a name from a message is never taken for a command.

**Signals**

- `signal confirmed`: The action was chosen.

**Functions**

- `function ask(heading, sentence, action, commands)`: Asks, then calls `confirmed` if the action is chosen. The heading and the sentence may name what came in a message (an attachment): plain text.

### ContractDialog {#qml-contractdialog}

[`crates/sioul-app/qml/ContractDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ContractDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

A contract, new or changed: what it is, with whom, your number with them, the payment that pays it, when it renews and the notice it needs, how to stop it, what it covers. The notice proposed is the one usually asked for its kind; yours is what your contract says.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property var kinds: []`: \{id, label, notice\}.
- `property var presets: []`: \{id, title\}: the recurring payments to tie it to.
- `property string contractId: ""`
- `property string problem: ""`
- `property string tie: ""`: A new contract's tie: the address of what Add… made it from, tied once it is saved ("" for none).
- `property bool noticeTouched: false`: The notice was written by hand: a kind chosen after does not change it.

**Signals**

- `signal saved`

**Functions**

- `function begin(start)`
- `function edit(contract)`
- `function fill(c)`

### DoneDialog {#qml-donedialog}

[`crates/sioul-app/qml/DoneDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/DoneDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

After "Done for today": the day is already closed ("Undo" waits in the status line). Read in ten seconds: where work went and when it comes back, what got done if anything, the first step, what still gets through. No count of what was not done, no question, no judgement ([docs/tasks.md](tasks.md)).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property var closing: null`
- `property string firstStep: ""`
- `property bool changing: false`
- `property bool deadlineLeft: false`

**Functions**

- `function show(closing)`
- `function keepStep()`
- `function grab(path)`: For the window's tests: the dialog as an image, its frame included.

### DoseTaken {#qml-dosetaken}

[`crates/sioul-app/qml/DoseTaken.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/DoseTaken.qml) · based on [`Dialog`](https://doc.qt.io/qt-6/qml-qtquick-controls-dialog.html)

A dose marked more than half an hour past its time, or due while Sioul was closed: when it was taken (now, unless you say), or that it was not. For a medicine taken every few hours, the next dose comes that many hours after the time said: the hours between two doses are kept.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string key: ""`
- `property var info: null`
- `property string problem: ""`
- `readonly property string marked: …`: Marked taken already, when ("08:03"): said, the time field starting from it, Cancel the default: pressed as it is, the same take, nothing rewritten; a later time moves the next doses once, from that time; an earlier one leaves them (the check of 1b6795e, H2 and M4); "" when not.

**Signals**

- `signal answered`: Answered, taken or not: the pages showing doses read them again.

**Functions**

- `function ask(key)`
- `function taken()`

### EventDialog {#qml-eventdialog}

[`crates/sioul-app/qml/EventDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/EventDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

An event's form: the title, whole days or hours, when, where; folded underneath, notes, how it repeats, the time kept before and after it (getting there, getting ready, coming back), when it is reminded (as usual, not this one, or so long before: [docs/reminders.md](reminders.md)), what it costs and gives back (four costs and a gain as tiles, 0 to 10, unsaid until said: [CostTiles.qml](#qml-costtiles)), and the calendar when there are several. Opened from an event's details ("Edit"), or new.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string key: ""`: The event's file; empty for a new one.
- `property string geo: ""`: Its place's point, "48.856600;2.352200" (`GEO`), set when a suggested address is chosen, gone when the place is typed again; "" none.
- `property var suggestions: []`: The addresses suggested for the place typed: \[\{label, lat, lon\}] (`suggestAddresses`), and the one Up and Down are on (-1: none, the field's own text).
- `property int suggestionAt: -1`
- `property string suggestSaid: ""`: "What you type in a place is sent to … to suggest addresses.", the first time only.
- `property string taskUid: ""`: A task being made an appointment ("Make it an appointment", 21 October 2026): its UID, and the file of the time block it was opened from.
- `property string taskBlock: ""`
- `property string legOf: ""`: A leg of the appointment in `legOf` (part E5: "Add a ride or a walk…"), `legTitle` from `legAt` to `legUntil` (Unix seconds), from a timetable or not. Its side is its times': after the appointment once it starts from its end, else before (review of ab7daa4, later 7); `legLine` says it ("Before Doctor (14:00)").
- `property string legTitle: ""`
- `property real legAt: 0`
- `property real legUntil: 0`
- `property bool legTimetable: false`
- `property var legSteps: ({ offered: false, steps: [], why: "" })`: The steps the leg may be the time of (part 7): \{offered, steps: \[\{uid, title\}], why\}; the one chosen, "" for none.
- `property string legStep: ""`
- `readonly property string legSide: …`
- `readonly property string legLine: …`
- `property real keptLength: NaN`: How long the event lasts, in minutes as the form's clock reads them: what a moved start keeps. Measured when the form is filled and when its end is edited.
- `property string losses: ""`: What the task cannot keep as an appointment, said before Save (F5); else "".
- `property var calendars: []`
- `property string currentCalendar: ""`: The calendar of the event opened ("account/id"), its name, and whether it stays on this device alone.
- `property string calendarName: ""`
- `property string hereOnly: ""`
- `property string stays: ""`: Why it stays in its calendar: a meeting with others (F2, 22 October 2026); else "".
- `property bool withOthers: false`: A meeting with others (Rust's one rule, `agenda::may_change`): its time, title, place, notes and repeat are its organizer's and are not offered; your time around it, its costs and your reminder are.
- `property bool theirs: false`: An event of another person's agenda (`pim::EventView::theirs`): it reminds you of nothing, so no Remind.
- `property bool organized: false`: A meeting you organize (decision 7 of the event card): every field is yours, and its guests, written through its own door.
- `property var guests: []`: Its guests, as "Invite…" lists them: \[\{address, name\}].
- `property var guestSuggestions: []`: The guests suggested for what is typed (`guestCompletions`, this device's address books and Your people), and the one Up and Down are on.
- `property int guestAt: -1`
- `property bool inviteConfirmed: false`: Saving tells someone (`inviteSaid`): asked once, then saved.
- `readonly property string savedInto: …`: The calendar Save writes into ("account/id"), as `save` takes it.
- `readonly property var savedCalendar: …`
- `readonly property var senders: …`: Where Sioul's own mail tells the guests of a meeting not organized yet (`organized::from_choices`): the addresses its invitation may go from, the calendar's own first chosen (`fromDefault`); none where its server tells them, nor once the meeting is made (its organizer stays).
- `readonly property string fromDefault: …`
- `property string from: ""`: The address chosen in From; "" while untouched.
- `readonly property string fromChosen: …`
- `property bool moreShown: false`
- `property string problem: ""`
- `property string clock: ""`: The clock its times are on (`EventEdit::clock`): "" the time zone shown (`zoneName`), "UTC", or another zone by its name, kept by an edit; `clockOther` while "Another time zone…" is chosen, picked or not yet.
- `property bool clockOther: false`
- `property string zoneName: ""`
- `property var links: []`: What a new event is made from: links it carries ("mid:…", "sioul:task/…").
- `readonly property var repeats: …`
- `readonly property var endings: ["", "until", "count"]`: How a series ends (18 November 2026): never, on a day (UNTIL), after a number of times (COUNT).
- `property var pauses: []`: What it pauses during (`series::Source` ids), and what may be chosen (`pauseSources`): my vacations, public holidays, each school-holidays calendar by its name.
- `property var pauseChoices: []`
- `property string countSaid: ""`: A series counted in times, some of them in pauses: how many take place (`count_said`, F36).
- `readonly property bool pausable: …`: Not offered on a meeting with others, a meeting you organize or one given guests: each date left out would be sent to every guest.
- `readonly property var marginMinutes: [0, 5, 10, 15, 20, 30, 45, 60, 90, 120]`
- `readonly property var marginChoices: …`: The choices, with the event's own when another program wrote one not among them: what it keeps always shows, never as "unsaid" (22 October 2026).
- `property var around: ({ before: 0, after: 0 })`: Minutes before and after; the four costs and the gain, 0 to 10 or unsaid (null).
- `property var demands: …`
- `property string remind: ""`: Its reminder before it: "" as usual, "none", or minutes ("15"); and the choices offered.
- `property var reminds: []`
- `property bool busy: true`: Busy or free (`busy`, its TRANSP): a time busy, a whole day free, unless said otherwise; `busyTouched` once the switch was pressed, or when the event's file says it (review B13), after which "All day" no longer moves it. Untouched, the form says nothing of it, so that no mark is frozen when the kind changes (B6).
- `property bool busyTouched: false`
- `property var keeper: null`: What you typed, kept when the form closes without Save (Escape, Back, a press outside) and given back at its next Edit, until you save or cancel (the unified agenda, part 3): the card host's, \{forms: \{key: \{form, at\}\}\}. Only the fields typed, over the event as it is read then: a time moved since (a drag, the other device, its organizer) stays where it went, but for times you typed yourself (review of 590eb18, M2).
- `property string loadedForm: ""`
- `property bool closedBySave: false`
- `property bool cancelled: false`
- `property string keptLine: ""`
- `readonly property alias inviteQuestion: inviteAsk`: For the window's tests: the question asked before saving.

**Signals**

- `signal saved`

**Functions**

- `function addGuest(typed)`: A guest added from what is typed or a suggestion ("Anne &lt;anne@example.org>", or an address): once each; what does not read as an address stays typed.
- `function removeGuest(index)`
- `function typeGuest(text)`: For the window's tests: as if typed in "Invite…".
- `function choosePlace(suggestion)`: A suggestion chosen: its words in the place, its point kept on this device, and written into the event (its GEO) when the event is yours to write.
- `function wall(ms)`: An instant (ms) as a date whose own clock reads the time zone Sioul shows (`zone::current`, Settings ▸ Hours ▸ Time zone; `zoneOffset`, JavaScript's own offset back).
- `function legStart()`: The start typed, in Unix seconds, on the form's clock: the time zone Sioul shows, or the one a leg's form is on (review of 4e065b1, L1); NaN while it does not read.
- `function clockOf(seconds)`
- `function wallMinutes(day, time)`: A day and a time of the form as minutes, on the form's own clock whatever it is; NaN while they do not read.
- `function measureLength()`
- `function startMoved()`: The start moved by hand, by a day or a time: the end moves with it, and the event lasts as long as it did. While the start is half typed, or the end comes before it, no length is known: the end's day at least follows a later start.
- `function showFrom()`: The box says the address chosen, whatever was pressed in it before (a binding would break at the first press).
- `function typedFields(form)`: The fields of `form` that differ from what was read (`loadedForm`); its start, its end and "all day" one group: one typed, the three kept.
- `function keep()`
- `function forget()`
- `function setSeries(e)`: A series' end and pauses as the form shows them (`EventEdit::ends`, `until`, `count`, `pauses`).
- `function applyForm(given)`: Fields of a form as `form()` gives them, put back over the form as it is.
- `function pad(n)`
- `function minutesText(m)`
- `function rate(name, value)`: A cost or the gain, 0 to 10, or null when unsaid; kept until Save.
- `function rating(name)`
- `function edit(key, day, hour)`: Opens on an event, or on a new one on `day` ("2026-10-05"), at `hour` or the next full hour.
- `function newLength()`: How long a new event lasts, in minutes (Agenda ⚙; 30 unset).
- `function editRange(day, from, to)`: A new event on `day` ("2026-10-05"), from `from` to `to`, minutes from its midnight (the timeline's "+"); past midnight, the next day's times.
- `function typePlace(text)`: For the window's pictures and tests: `text` as if typed in its place.
- `function makeFrom(text, note, link, day, minutes)`: A new event made from something: its title and notes given, the link kept; as long as `minutes` when given (a task's estimate, Add… on a task).
- `function makeFromTask(uid, block, start, end)`: A task made an appointment: the form a new event's, filled from the task at its block's time (`start`, `end`), in the calendar for new events or another chosen; saved, the event replaces the task (`appointments`).
- `function makeLeg(key, title, at, until, day, from, to)`: A leg of the appointment in `key` (part E5), `title` from `at` to `until` (Unix seconds), its own times given ("YYYY-MM-DD", "HH:MM"). Saved, it moves with it. No repeat, no calendar to choose: the appointment's.
- `function placeLeg(side)`: The leg put on one side of its appointment, its length kept: ending five minutes before the appointment starts ("before", to get there), or starting five minutes after it ends ("after", to come back), as "Add a ride or a walk…" first places it. Its side stays its times' (`legSide`): this only moves them there.
- `function showRepeat()`: For the window's pictures: the repeat's end and its pauses in view.
- `function showRatings()`: For the window's pictures: the costs and the gain in view.
- `function fill(text, from, to, how)`: For the window's tests: as if typed, then saved.
- `function save()`
- `function form()`

### InvoiceCreditDialog {#qml-invoicecreditdialog}

[`crates/sioul-app/qml/InvoiceCreditDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/InvoiceCreditDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

"Credit note…" ([docs/projects.md](projects.md), "Invoices in the window"): a draft credit note citing the invoice, all its lines (to cancel it) or the ones ticked (to correct some), opened in the editor to be checked and issued. An issued invoice is never changed: a credit note answers it.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var invoice: null`: The invoice, as its pane gives it (\{number, title, lines: \[\{description, amount\}]\}).
- `property var ticked: []`: The places of the lines ticked; every one: the whole invoice cancelled.
- `property string problem: ""`

**Signals**

- `signal made(string id)`: The credit note's draft made: its id, for the editor.

**Functions**

- `function ask(invoice)`
- `function save()`

### InvoiceDepositDialog {#qml-invoicedepositdialog}

[`crates/sioul-app/qml/InvoiceDepositDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/InvoiceDepositDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

"Deposit invoice…" ([docs/projects.md](projects.md), "Invoices in the window"): a deposit invoice of an amount, or of a share of a draft's total (excluding VAT), for that draft's client and project; opened in the editor. The final invoice deducts it once it is issued (its "Deposits" in the editor).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string of: ""`: The draft it is taken from ("" for none: an amount alone, from New).
- `property bool byShare: true`: By a share of the draft's total rather than an amount.
- `property string problem: ""`
- `property var reading: ({ ok: false, value: 0, words: "" })`: What the amount (or the share) typed reads as, by the window's language (the review of phase 3, F8): \{ok, value, words\}.

**Signals**

- `signal made(string id)`: The deposit's draft made: its id, for the editor.

**Functions**

- `function read()`
- `function number(text)`
- `function ask(of)`
- `function save()`

### InvoicePaidDialog {#qml-invoicepaiddialog}

[`crates/sioul-app/qml/InvoicePaidDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/InvoicePaidDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

"Paid…" on an invoice, "Paid back…" on a credit note ([docs/projects.md](projects.md), "Invoices in the window"): the day (today), the means (a transfer), the amount (what is left, as the window's language writes it); a part of it is a partial payment, the payments adding up. The amount is read by the window's language, what it reads as said beside it as it is typed (the review of phase 3, F8). Said in the status line with Undo.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var invoice: null`: The invoice, as its pane gives it (\{number, kind, title, left, currency\}).
- `property string problem: ""`
- `readonly property var means: …`
- `property var reading: ({ ok: false, value: 0, words: "" })`: What the amount typed reads as: \{ok, value, words\}.

**Signals**

- `signal paid`: A payment written: the list reads again.

**Functions**

- `function today()`: Today, as 2026-10-05.
- `function read()`
- `function ask(invoice)`
- `function save()`

### LineDialog {#qml-linedialog}

[`crates/sioul-app/qml/LineDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/LineDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

A line of a budget changed in place: its label, amount and date. Its links, its budget and the comment saying where it came from stay.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property string uri: ""`
- `property string shown: ""`: The line as its row showed it (day, value, label): found again by it in the file, which may have changed meanwhile (budget.rs, `SeenLine`).
- `property string problem: ""`

**Signals**

- `signal changed`

**Functions**

- `function begin(line)`
- `function save()`: Written into the file when the amount is one; else said here, the form kept open.

### MedicineDialog {#qml-medicinedialog}

[`crates/sioul-app/qml/MedicineDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/MedicineDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

A medicine, new or changed, from the Health page: its name (its brand, or your word for it), its generic name (INN) and strength, optional, for a doctor or a pharmacist; its dose, when it is taken (at set times each day, its takes as rows, each its time and its own amount when it differs: [TakesEditor.qml](#qml-takeseditor); every few days; every few hours), until when, the prescription it comes with, paused for now; taken out after one question. Made the first time it opens ([HealthPage.qml](#qml-healthpage)).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var prescriptions: []`: The prescriptions it can come with, \{id, title\}, as they were when it opened: not bound to the page's view, which a minute's change would give again and the list's choice with it.
- `property string medicineId: ""`
- `property string problem: ""`
- `readonly property var everies: ["day", "days", "hours"]`
- `readonly property var dateLocale: Qt.locale(form.sioul.text("qt-locale"))`

**Signals**

- `signal saved`: Saved or taken out: the page reads its medicines again.

**Functions**

- `function edit(medicine, prescriptions)`: `medicine` as the page lists it, null for a new one; the prescriptions it can come with.
- `function save()`

### MoveDialog {#qml-movedialog}

[`crates/sioul-app/qml/MoveDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/MoveDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

Where messages go: every account with its folders, one button each, the folder they are in left out. Another account's folder takes a copy, and the original leaves its own once the copy is there.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property string fromAccount: ""`: The account and folder the messages are in, left out of the choices.
- `property string fromFolder: ""`: The folder the messages are in, on `fromAccount`.
- `property var accounts: []`: Every account with its folders, as the Mail page has them: where messages may go.

**Signals**

- `signal chosen(string account, string folder)`: A folder chosen: the account's id and the folder's name on its server.

### MovementDialog {#qml-movementdialog}

[`crates/sioul-app/qml/MovementDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/MovementDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

A movement made by hand ([docs/accounting.md](accounting.md), "Movements tab"; the money ledger's design §3.1): once (a day), or recurring (each month or year, on a day). Positive is money in, negative money out. Once, it can say what was paid and its fees (what arrived is what was paid less them), its account, the day it was paid at its processor, whether it is still to come, and a note: under "More…", so that the form stays short. The same form changes a movement, showing only the fields its kind allows (a bank line's amount and day are the bank's), and says why the others are not.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property string budget: ""`: The budget it goes into, by its id.
- `property var budgets: []`: Started from "New": the budget is chosen here, among \{id, title\}.
- `property var accounts: []`: The bank accounts it may be on, among \{id, title\}; none: the one that fills its budget.
- `property bool choosing: false`: The budget is chosen in the form (started from "New", or changing a movement).
- `property bool recurring: false`: Each month or year rather than once.
- `property string problem: ""`: What went wrong when saving, in words; "" for nothing.
- `property var editing: null`: Changing a movement: its row as the Movements tab gave it (\{address, allowed, data, …\}); null when making one.
- `readonly property var fields: …`: The fields shown when changing: those its kind allows.
- `property bool more: false`: What was paid, the fees, the account, the day paid, the note: shown.
- `property var started: ({})`: The values the form opened with, to send only what changed.
- `property var ties: []`: A new movement's ties: the address of what Add… made it from (\[] for none).
- `readonly property var feeKinds: …`

**Signals**

- `signal saved`: The movement was added.
- `signal changed(string text)`: A movement was made or changed: the act's answer (\{said\} or \{problem\}).

**Functions**

- `function has(field)`
- `function today()`: Today, as 2026-10-05.
- `function parse(text)`: "−1 234,50 €" as typed; NaN for nothing or what is no number.
- `function shown(value)`: An amount as the form shows it: "52.3", "-12".
- `function choose(fill)`: From "New": which budget first; from Add… (`fill`, `work::add_fill`), its title as the label and its tie.
- `function begin(budget)`: The form emptied and opened for `budget`.
- `function change(row)`: A movement changed: its row from the Movements tab, its fields filled from its data.
- `function values()`: What the form says now, as the core reads it.
- `function save()`: The form saved: made or changed by the backend, which says it with Undo; what went wrong said in the form, which stays open.

### PaperDialog {#qml-paperdialog}

[`crates/sioul-app/qml/PaperDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/PaperDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

A paper of the wallet, new or changed: what it is, its file, from when and until when it holds, whom it is for (you, or persons of your household, several at once: [docs/persons.md](persons.md)). A file from elsewhere is copied into the wallet's folder when saved; an end is proposed from the issue for a passport, an identity card or a warranty.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property var kinds: []`: The kinds: \{id, label\}.
- `property string paperId: ""`
- `property string problem: ""`
- `property string tie: ""`: A new paper's tie: the address of what Add… made it from, tied once it is saved ("" for none).
- `property string file: ""`: Its file: a path, or the address a dialog just gave: file:// on a computer, content:// on a phone (a document Android reads, copied when saved: chosen.rs).
- `property var choices: []`: Whom it may be for, \{id, name\}, you first (papers::view's `choices`).
- `property var chosen: ["me"]`: Whom it is for, by person id ("me" for you), and texts naming nobody, kept as written.
- `property var texts: []`

**Signals**

- `signal saved`

**Functions**

- `function readChoices()`
- `function toggle(id, on)`
- `function begin(file, title, kind, forIds, tie)`: A new paper, perhaps from a file (an attachment kept, a scan), perhaps for someone ("forIds"), perhaps tied to what it was made from (`tie`, an address: Add…, its message for an attachment).
- `function edit(paper)`: A paper of the wallet, changed.

### PersonDialog {#qml-persondialog}

[`crates/sioul-app/qml/PersonDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/PersonDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

A person of the household, new or changed, and you ([docs/persons.md](persons.md)): the same form for everyone, in headed sections. Names: their name, who they are to you, how papers write it, the name they go by, their date of birth (the ages papers follow), whether they live with you, and for a child's other parent, whose. Then their phones, e-mail addresses and places (home, work, school or a word of your own), each a line to fill, add or take out; "Fill from the card" copies what a linked card says into the form. Your own form ("me") has no relation and nothing required. A new name rewrites the papers' texts that named the old one.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property var relations: []`: \{id, label\}, from persons::household.
- `property var labels: ({ place: [], phone: [], email: [] })`: The labels offered, by list: \{place: \[\{id, label\}], phone: \[...], email: \[...]\}, from persons::household.
- `property var children: []`: The household's children, \{id, name\}: whose other parent this may be.
- `property string personId: ""`
- `readonly property bool isMe: form.personId === "me"`
- `property string card: ""`: A card to link at once (a contact's "This is a person in your household…").
- `property bool hasCards: false`: Cards linked to them: "Fill from the card" is offered.
- `property string problem: ""`
- `property string tie: ""`: A new person's tie: the address of what Add… made them from, tied once saved ("" for none).
- `property var chosenOf: []`
- `readonly property string relation: …`

**Signals**

- `signal saved(string id)`: Saved: the person's id.

**Functions**

- `function labelId(kind, text)`: A label typed or chosen, back to its id when it is one of the offered words.
- `function fill(details)`
- `function begin(name, card, relation, of, tie)`: A new person, perhaps from a contact's card (its name, its UID), perhaps a child's other parent ("of": the children's ids), perhaps tied to what Add… made them from (`tie`, an address).
- `function edit(person)`: A person's page's record, changed; yours too ("me").
- `function holds(model, role, value)`: Whether a list holds this value already, case aside.
- `function fillFromCard()`: What a linked card says, added to the form's lines it does not hold yet; nothing saved until Save.
- `function rows(model, place)`: A list's lines as Save gives them.

### PrescriptionDialog {#qml-prescriptiondialog}

[`crates/sioul-app/qml/PrescriptionDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/PrescriptionDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

A prescription, new or changed, from the Health page: what it is for, who wrote it, until when it is valid, how many days the pharmacy gives at a time and when it was last fetched (its errands come from these), a note; then its medicines as rows: each its name, its generic name (INN) and strength (beside it on a computer; folded under it on a phone, a tap away), its dose and its takes, each take its time and its own amount when it differs ([TakesEditor.qml](#qml-takeseditor)). Add a medicine adds a row; its scanned paper chosen among the wallet's (Papers), the Health papers first (TODO 32); a row taken out takes its medicine out on saving, said in the row with "Keep it" until then. A medicine taken every few days or hours says when, its schedule changed in its own form. Saved whole, or not at all (`health::apply_prescription`). The prescription itself taken out after one question, its medicines kept. Made the first time it opens ([HealthPage.qml](#qml-healthpage)).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string prescriptionId: ""`
- `property string problem: ""`
- `property bool focusNew: false`: A row just added: its name field takes the focus once it is made.
- `readonly property var dateLocale: Qt.locale(form.sioul.text("qt-locale"))`
- `property var papers: []`: The papers to tie it to, \{id, title\}: none first, then the wallet's, its Health family first; a paper tied that is not found here kept as it is.

**Signals**

- `signal saved`: Saved or taken out: the page reads its prescriptions again.

**Functions**

- `function edit(prescription)`: `prescription` as the page lists it, with its medicines; null for a new one.
- `function addMedicine()`: A row for a new medicine, at set times each day, its name to type.
- `function save()`: The rows as the form gives them (`health::PrescribedEdit`): each row writes what is typed into the list as it is typed.

### ProjectCloseDialog {#qml-projectclosedialog}

[`crates/sioul-app/qml/ProjectCloseDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ProjectCloseDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

Closing or archiving a project ([ProjectsPage.qml](#qml-projectspage): its page and its row's menu), asked in one calm line: where it goes and how it comes back; that its routes stop bringing new mail into it; and, when it has open tasks, how many and what becomes of them: left as they are (the default), marked done, or taken out of the project. One press does it, with Undo in the status line (`sioul.setProjectState`, [docs/projects.md](projects.md)).

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property string projectId: ""`
- `property string projectTitle: ""`
- `property string target: "closed"`: "closed" or "archived".
- `property int openTasks: 0`: Its open tasks, as its row or page counts them.
- `property bool current: true`: It was current (open or waiting): its routes stop with this; an archive of a closed one says nothing of them.
- `property string tasks: "leave"`: What becomes of its open tasks: "leave", "complete", "move".
- `property string problem: ""`

**Signals**

- `signal done(string said)`: Done: the status line says it, with Undo.

**Functions**

- `function ask(row, target)`: Asks to close (`target` "closed") or archive ("archived") the project of `row` (\{id, title, state, open_tasks\}).
- `function confirm()`

### ProjectDialog {#qml-projectdialog}

[`crates/sioul-app/qml/ProjectDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ProjectDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

A project: its name, and for work done for someone, who it is for, what an hour costs and which budget its invoices are expected in; what it is for, by three switches ([AreaSwitches.qml](#qml-areaswitches): work, your admin, personal, your own time; nothing ticked, none, whatever its client, [docs/areas.md](areas.md)); where it stands (open, waiting, closed, archived); for a new one, whether AI agents may read it and add to it (closed until opened, [docs/ai.md](ai.md)), changed afterwards on its page alone.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string projectId: ""`
- `property string problem: ""`
- `property string area: ""`: What it is for, its kinds as the form shows them ("work+personal"); "" for unsaid: none, client or not.
- `readonly property var budgets: …`
- `readonly property var statuses: …`: Where it stands (`projects::State`): a word no Sioul knows reads as closed, its state.
- `property string tie: ""`: A new project's tie: the address of what Add… made it from, tied once saved ("" for none).

**Signals**

- `signal saved(string id)`
- `signal removed`

**Functions**

- `function edit(id, page, fill)`: `page` is the project's page, or null for a new one; a new one made by Add… starts with `fill`'s title and its tie (`work::add_fill`).
- `function amount(text)`: An amount as typed, "62,50 €": its number, 0 when nothing is typed (the invoices' rate then), NaN when it is no number (never a silent 0).
- `function save()`

### ReachCard {#qml-reachcard}

[`crates/sioul-app/qml/ReachCard.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ReachCard.qml) · based on [`Popup`](https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html)

The card "What reaches you now" (part 5 of "What reaches you"; the proposal's 3.5 and 3.6), opened by the status line's button ([ReachButton.qml](#qml-reachbutton)): on a phone from the bottom, across the screen; on a computer under the title bar, at its end. In order: 1. now in two sentences: what the time is for, and what comes at once (`reaches::now_card`); 2. the three states side by side, Reachable, As usual, Do not disturb: choosing Reachable or Do not disturb shows its lengths, in rows that wrap; As usual applies at once; 3. what the phone holds, by app, with Let them through now, then its held conversations by their titles, each with Let it through now and Let them through then (part 6; the titles never leave the phone); on a computer, Let what your phone holds through, without saying what; 4. Mail every minute (Real time); 5. the call screening, under its own heading, while a phone of yours screens calls: its rule in a sentence, Expecting a call (1 h) or Screen calls again, and, on the phone, its settings. Its on/off switch stays in Settings ▸ Devices ▸ this phone's card: one tap in a card opened often never turns spam protection off. Every control is named for screen readers; nothing is drawn past the screen's edge at 412 points, in either language.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property Item anchor`: The button that opens it, which it is placed by.

**Properties**

- `property bool below: false`: Under the anchor (a computer's title bar), else above it (a phone's status line at the bottom).
- `property var moment: ({})`: The status line's moment and its `dnd` part, as the button reads them.
- `property var dnd: ({})`
- `property string reachState: "usual"`: "reachable", "usual" or "dnd", and the state with its end in a sentence.
- `property string stateLine: ""`
- `property var view: …`: What `reaches::now_card` said when it opened (\{now, held, realtime, screening, calls\}).
- `property string choosing: ""`: The state whose lengths are shown: "reachable", "dnd", or none.
- `readonly property bool android: Qt.platform.os === "android"`
- `readonly property bool paused: card.dnd.paused === true`
- `readonly property Item overlay: Overlay.overlay`
- `readonly property real room: card.overlay ? card.overlay.width : 412`

**Functions**

- `function read()`: Read again: when it opens, and when the moment changes while it is open.
- `function usual()`
- `function chooseLength(kind, length)`: A length chosen: the state pressed for it.
- `function lengths(kind)`: The lengths offered for a state (\{key, label, name\}), as the button's menu offered them.

### RemovePersonDialog {#qml-removepersondialog}

[`crates/sioul-app/qml/RemovePersonDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/RemovePersonDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

"Remove…" ([docs/persons.md](persons.md)): before anything is done, what points at the person now (their papers, letters, budgets, sites, agendas and ties, by count), what becomes of them (their papers, letters, sites and ties yours, or left to no one with the papers keeping the name as written), and what stays (budgets for nobody, agendas under their name, cards in the address book; their switches for agents go with them). Removed, the household says so with Undo. You are never offered here.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var shown: null`: persons::removal: \{id, name, papers, letters, budgets, sites, agendas, cards, links, health\}.
- `property string problem: ""`
- `readonly property var counted: …`
- `readonly property bool handed: …`: Something to hand over: you choose to whom.

**Signals**

- `signal removed(string id, string line, string undo)`: Removed: the line the household says, and its Undo's token.

**Functions**

- `function ask(id)`

### ReserveDialog {#qml-reservedialog}

[`crates/sioul-app/qml/ReserveDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ReserveDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

A reserve, a savings account ([docs/accounting.md](accounting.md), "Reserves"): its name, its balance on a day, the floor it is never planned below, and how many days money asked from it takes to arrive (a Livret A at once, an assurance vie in about ten).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string reserveId: ""`
- `property string problem: ""`

**Signals**

- `signal done`

**Functions**

- `function edit(reserve)`: `reserve` is one of the bank view's reserves, or null for a new one.
- `function amount(text)`: An amount as typed, "12 345,67 €" or "−650": its number, 0 when nothing is typed, NaN when it is no number (never a silent 0).
- `function save()`

### RoutinesDialog {#qml-routinesdialog}

[`crates/sioul-app/qml/RoutinesDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/RoutinesDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

The routines: the admin window's, made from what is there now, then yours; each played, changed or taken out; a new one written one step a line.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var list: []`
- `property var editing: null`: The routine being written: its id ("" for a new one); null while listing.
- `property string problem: ""`

**Signals**

- `signal play(var routine)`

**Functions**

- `function show()`
- `function edit(routine)`

### SafeDialog {#qml-safedialog}

[`crates/sioul-app/qml/SafeDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SafeDialog.qml) · based on [`Dialog`](https://doc.qt.io/qt-6/qml-qtquick-controls-dialog.html)

A dialog drawn over the whole window (Overlay.overlay), kept inside its safe area: never under Android's navigation buttons or its status bar, nor a notch, whichever side they are on (a phone held sideways has its buttons beside), the usual small gap within it (review of 4c77d0c, L9). The overlay covers the system bars too; Qt pushes a popup inside its margins and shrinks it when it is taller or wider (QQuickPopupPositioner), so a long form keeps its buttons in view and scrolls. Every dialog over the window is one of these, or a SafePopup: a check in Rust holds it (tests/safe_area.rs).

**Properties**

- `readonly property var safeArea: …`: The window's safe area, as the overlay knows it (Qt 6.9 and later).
- `property real safeGap: 8`: Kept between the dialog and the window's edges, inside that area.
- `readonly property real roomWidth: …`: The window less its safe area: what a dialog's own width and height are kept within (Qt pushes a popup inside its margins, but shrinks only a size it did not set).
- `readonly property real roomHeight: …`

### SafePopup {#qml-safepopup}

[`crates/sioul-app/qml/SafePopup.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SafePopup.qml) · based on [`Popup`](https://doc.qt.io/qt-6/qml-qtquick-controls-popup.html)

A popup drawn over the whole window (Overlay.overlay), kept inside its safe area: never under Android's navigation buttons or its status bar, nor a notch, whichever side they are on (a phone held sideways has its buttons beside), the usual small gap within it (review of 4c77d0c, L9). The overlay covers the system bars too; Qt pushes a popup inside its margins and shrinks it when it is taller or wider (QQuickPopupPositioner), so a long form keeps its buttons in view and scrolls. Every dialog over the window is one of these, or a SafeDialog: a check in Rust holds it (tests/safe_area.rs).

**Properties**

- `readonly property var safeArea: …`: The window's safe area, as the overlay knows it (Qt 6.9 and later).
- `property real safeGap: 8`: Kept between the dialog and the window's edges, inside that area.
- `readonly property real roomWidth: …`: The window less its safe area: what a dialog's own width and height are kept within (Qt pushes a popup inside its margins, but shrinks only a size it did not set).
- `readonly property real roomHeight: …`

### SiteAddDialog {#qml-siteadddialog}

[`crates/sioul-app/qml/SiteAddDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SiteAddDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

A site added, on a computer and on Android alike ([SitesPage.qml](#qml-sitespage), android/SitesPage.qml): from the sites people usually keep, by country (and state or province) and type, found by a word; or by hand. Only encrypted addresses. Pinned, it closes on the site (`added`); refused, it stays open with why, what you typed kept.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property real room: adding.roomWidth`: The width and height it keeps within: the page's.
- `property real roomTall: adding.roomHeight`
- `property alias findText: find.text`: The word looked for, for the window's images.
- `readonly property var kinds: …`
- `readonly property var kindIcons: …`
- `property var offered: …`
- `property string category: ""`: "type:chat", "category:Banque", or "" for all.
- `property string area: ""`: From the list: what it is for and which mail announces it; by hand, as its kind goes.
- `property var announced: []`
- `property string chosen: ""`
- `property string problem: ""`: What was refused (an address without https…): said here, the dialog kept open.
- `property string tie: ""`: The address of what Add… made it from, tied once pinned ("" for none).
- `readonly property var country: …`
- `readonly property var shownPresets: …`

**Signals**

- `signal added(string id)`: Pinned: the new site's id.

**Functions**

- `function load(country, region)`
- `function save()`: Pinned, it closes on the site; refused, it stays open with why, what you typed kept.
- `function take(preset)`

### SiteEditDialog {#qml-siteeditdialog}

[`crates/sioul-app/qml/SiteEditDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SiteEditDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

A site's name, address (https only), type and categories, and whom you open it for, changed: on a computer and on Android alike ([SitesPage.qml](#qml-sitespage), android/SitesPage.qml). Saved, it closes; refused, it stays open with why, what you typed kept.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property real room: editing.roomWidth`: The width it keeps within: the page's.
- `property var site: null`: The site changed, as `sioul.siteList()` gives it.
- `property string problem: ""`: What was refused (an address without https…): said here, the dialog kept open.
- `property var persons: []`
- `property string personId: ""`
- `readonly property var kinds: …`

**Signals**

- `signal saved()`: Saved: the page reads its sites again.

**Functions**

- `function begin(site)`
- `function save()`: Saved, it closes; refused, it stays open with why, what you typed kept.

### StorageMove {#qml-storagemove}

[`crates/sioul-app/qml/StorageMove.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/StorageMove.qml) · based on [`SafeDialog`](#qml-safedialog)

The window of the move of Sioul's lists out of the notes folder ([docs/notes-folder.md](notes-folder.md), "What lives where"): what moves and where, the papers' and the letters' folders to choose, what stays (the notes) and the copy kept, how the lists travel afterwards, and "Move now" or "Later". Shown by itself once, when every device that counts knows the new places (`storageMove.offer`, the view flag `storage-move-said`); opened again from Settings ▸ Sharing. Nothing moves before the press; while a device runs an older Sioul, it says which and what to do, and "Move now" waits. The move runs off the window's thread (`moveLists`): copied, checked, a dated copy kept, then switched; what went wrong is said in one sentence, and the lists stay where they were.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `readonly property var view: …`: Where Sioul's lists are and the move stands (`storage::view_json`).
- `property string papers: ""`: The folders chosen here, "" for the ones the view proposes.
- `property string letters: ""`
- `property bool carry: true`: The part "projects" switched on here with the move, when it is off: ticked unless you untick it.
- `property string choosing: ""`: Which folder the chooser is for: "papers" or "letters".
- `property bool ownChooser: Qt.platform.os === "android"`
- `property bool pressed: false`: The press made: the window stays to say how it went.
- `readonly property string papersShown: …`
- `readonly property string lettersShown: …`

**Functions**

- `function show()`: Opened (by itself once, [main.qml](#qml-main)'s `showStorageMove`, or from Settings ▸ Sharing).
- `function later()`
- `function moveNow()`
- `function toEnd()`: Its end in view (the window's pictures).
- `function choose(which)`
- `function take(path)`

### TagLookDialog {#qml-taglookdialog}

[`crates/sioul-app/qml/TagLookDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/TagLookDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

A tag's look in a card of its own ([docs/looks.md](looks.md)): the one editing block ([TagLookEditor.qml](#qml-taglookeditor)) under a head that names the tag, closed by its ✕. Opened from each type's own settings: Mail ⚙ ▸ Topics, Tasks ⚙ and Agenda ⚙ ▸ Categories.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string kind: ""`
- `property string name: ""`
- `property string key: card.name`
- `property bool renamable: false`

**Signals**

- `signal renameAsked(string name)`

**Functions**

- `function edit(kind, name, key, renamable)`: Opened for one tag.

### TagsDialog {#qml-tagsdialog}

[`crates/sioul-app/qml/TagsDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/TagsDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

A thing's tags changed on their own ([docs/looks.md](looks.md)): the tags as chips, the field to add more ([TagField.qml](#qml-tagfield)), Save. A letter's, whose card has no form of its own.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string problem: ""`
- `property var save: text => ""`: What Save says: the tags as typed ("car, home"); returns what went wrong, else "".

**Functions**

- `function edit(title, kind, tags, save)`: Its tags shown, `title` naming the thing.

### TimeDialog {#qml-timedialog}

[`crates/sioul-app/qml/TimeDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/TimeDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

Time noted by hand (a meeting, a call, work done away from the timer), or any stretch changed once noted, the timer's too: its task, its project, its day, from when to when, a word on what it was.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var projects: []`: "The task's own project" (`time-own-project`), then the open projects, and the one asked for even when closed: the choices.
- `property var tasks: []`: "No task", then the open tasks (and the stretch's own).
- `property string problem: ""`: What went wrong when saving, in words; "" for nothing.
- `property string replacing: ""`: The stretch being changed, by its key; "" for a new one.

**Signals**

- `signal saved`: The stretch was kept.

**Functions**

- `function minuteOf(text)`: "09:30" → minutes of the day; -1 when it is no time.
- `function lengthOf(fromText, toText)`: From one time to the other, past midnight when it ends before it begins.
- `function length()`: How long the stretch typed lasts, in minutes (`lengthOf`).
- `function clock(minutes)`: Minutes of the day as "09:30".
- `function wall(ms)`: An instant (ms) as a date whose own clock reads the time zone Sioul shows (`zone::current`, Settings ▸ Hours ▸ Time zone; `zoneOffset`, JavaScript's own offset back).
- `function today()`: Today, as 2026-10-05.
- `function change(entry)`: A stretch noted before, by the timer or by hand: its day, from, to, task, project, word.
- `function begin(project, task)`: The form opened for a new stretch, in `project` and on `task` when given.
- `function save()`: The form saved: the stretch kept by the backend, in the project and on the task chosen; what went wrong said in the form, which stays open.

### WebAuthDialog {#qml-webauthdialog}

[`crates/sioul-app/qml/WebAuthDialog.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/WebAuthDialog.qml) · based on [`SafeDialog`](#qml-safedialog)

A security key, asked for by a site (WebAuthn): which of its accounts, its PIN (entered, set, or changed when the key asks), touching it again, and in plain words why it failed, with Retry. After Qt's own example (Quick Nano Browser's WebAuthDialog). A plain touch shows nothing here: the key blinks and the page waits for it (Qt 6.11). On Windows, Windows' own dialog takes all of it.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var request: null`
- `readonly property int step: …`
- `readonly property var pin: …`
- `readonly property var failures: …`
- `readonly property var pinErrors: …`
- `property string account: ""`

**Functions**

- `function show(request)`
- `function go()`

## Menus

Sioul's menus, all made from SioulMenu.

### AddMenu {#qml-addmenu}

[`crates/sioul-app/qml/AddMenu.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/AddMenu.qml) · based on [`SioulMenu`](#qml-sioulmenu)

Something new, tied to the thing it is made from. One menu for every card, built from the one table of what Add… makes from what (`sioul.addOffers`, sioul_core::adding): every kind a person makes, each made from what the thing open gives for it (a message's sender as a contact, its attachment as a paper, a contact to write to), its words naming that when the table says so; any other pair starts from the title and the tie. A message makes no message here: Reply does that; nor a rule, which acts on mail to come: a message's ⋮ holds it ("For future mail like this one…"). Each entry is named "add:&lt;kind>", so that a card's test can check nothing in its other menus makes the same.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var window`: The main window ([main.qml](#qml-main)), which opens what is asked of it. What is made opens there, ready to fill.

**Properties**

- `property var kindIcons: ({})`: The window's icons for each kind ([Theme.qml](#qml-theme)'s `kindIcons`); none if not given.
- `property var source: null`: What the new thing is tied to: \{uri, kind, key, title, start, name, address\}.
- `readonly property string from: …`: The kind of thing it is made from ("mail", "event", "task"…), "" for none.
- `readonly property var entries: …`: What is offered from this thing, in the table's order: \{kind, uses, words\}.
- `readonly property var offered: addMenu.entries.map(e => e.kind)`: The kinds offered, in that order.
- `readonly property var ownIcons: ({ time: "chronometer-start" })`: Icons of what is no kind of thing Sioul ties ([NewMenu.qml](#qml-newmenu)'s).

**Signals**

- `signal made(string kind)`: A kind's form was asked for (`window.addLinked`): a card follows what changed by it (the reader, a sender made a contact).

### EventMenu {#qml-eventmenu}

[`crates/sioul-app/qml/EventMenu.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/EventMenu.qml) · based on [`SioulMenu`](#qml-sioulmenu)

An appointment's menu (a right click, a long press), one for every view and its card (the unified agenda, part 3): Details first, as a tap gives them, then Edit, Delete (never a meeting with others), "Make it a task" or "Make it an appointment", Add ▾ and Link to…. What it offers is what its writers allow, read from its file (`eventCard`); each action opens its card and acts there, so that a form and a question have one place.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var window`
- `required property var host`

**Properties**

- `property var ref: null`: The row it was asked on, and its event as its file says it now.
- `property var event: null`
- `readonly property bool there: …`
- `readonly property bool isTask: …`
- `readonly property var source: …`

**Functions**

- `function ask(ref)`
- `function inCard(then)`: Its card, then what was asked there.

### FieldMenu {#qml-fieldmenu}

[`crates/sioul-app/qml/FieldMenu.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/FieldMenu.qml) · based on [`Menu`](https://doc.qt.io/qt-6/qml-qtquick-controls-menu.html)

The menu of every field you type in, or select in ([Theme.qml](#qml-theme)'s `fieldMenuFor`, made by qml/style/'s fields at the first right click or long press): Cut, Copy, Paste, Select all, in Sioul's words, whatever the Qt version (Qt's own menu came with 6.10 and 6.11 only, in Qt's words, and a window without Sioul's theme, the screen before the window, had none: the field report of 8 December 2026). What cannot be done is shown greyed: nothing to cut or copy without a selection, a password's text never copied or cut, nothing changed in a field that is read only.

**Required properties (whoever makes it must give them)**

- `required property var field`: The field (a TextField or a TextArea, or anything with their editing calls).

**Properties**

- `property var words: …`: The words, from the window's theme (`fieldWords`).
- `readonly property bool hidden: …`
- `readonly property bool selected: (menu.field.selectedText || "") !== ""`

**Functions**

- `function plain(words)`: Words drawn as plain text ([Theme.qml](#qml-theme)'s `plain`: a word joiner after each "&lt;").

### NeedMenu {#qml-needmenu}

[`crates/sioul-app/qml/NeedMenu.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/NeedMenu.qml) · based on [`SioulMenu`](#qml-sioulmenu)

What can change a meal, a nap or the night that day, one menu for Health's list, the agenda and its card (the unified agenda, part 3): had already, just now or at a time, for a meal or a nap of today not begun; later by Health's minutes, moved, its times, no notice that day or back, the alarm at the end of that night or that nap (a switch, on or off for it alone), back to usual, taken out that day or put back. It changes nothing itself: `acted(action)`, `formAsked(mode)` and `hadAsked(at)` say what was chosen, and the one who opened it writes that day's change (`changeNeed`, `hadNeed`).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property int later: 15`: "N min later", as Settings ▸ Hours says (the usual meals, naps and night).
- `property var day: null`
- `property var item: null`
- `property bool alarmOnly: false`: A night begun on a past day, not over: its alarm alone (the rest of that day is as it was).
- `readonly property bool today: menu.day !== null && menu.day.today`
- `readonly property bool off: menu.item !== null && menu.item.off`
- `readonly property bool added: menu.item !== null && menu.item.added`

**Signals**

- `signal acted(string action)`
- `signal formAsked(string mode)`
- `signal hadAsked(string at)`: "Had it": `at` "now", or "pick" for a time picked ([HadAt.qml](#qml-hadat)).

**Functions**

- `function show(day, item, under, alarmOnly)`
- `function act(action)`

### NewMenu {#qml-newmenu}

[`crates/sioul-app/qml/NewMenu.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/NewMenu.qml) · based on [`SioulMenu`](#qml-sioulmenu)

Something new, of any kind, from anywhere: a message, a task, an event, a contact, a note, a budget movement, a paper, a paper letter's scan, time spent, a project, a rule. One button and one key (Ctrl+N) for all of them; each opens where that kind lives, a rule its new card over the page where you are ([RuleEditor.qml](#qml-ruleeditor)). A phone reads no scans: no paper letter there.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var window`

**Properties**

- `readonly property var kinds: …`: Each kind, its words and its icon (named `icon`, as the test of the bundled icons reads them: crates/sioul-app/tests/icons.rs).

### PresetGroupMenu {#qml-presetgroupmenu}

[`crates/sioul-app/qml/PresetGroupMenu.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/PresetGroupMenu.qml) · based on [`SioulMenu`](#qml-sioulmenu)

One group of usual sites (a country's offices, its banks…): all of them pinned at once, or one ([docs/sites.md](sites.md), "Presets").

**Required properties (whoever makes it must give them)**

- `required property var sioul`

**Properties**

- `property var group: ({ name: "", sites: [] })`: \{"name", "sites": \[row]\}; a row says whether it is already "kept".

**Signals**

- `signal pin(var rows)`

### PresetPlaceMenu {#qml-presetplacemenu}

[`crates/sioul-app/qml/PresetPlaceMenu.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/PresetPlaceMenu.qml) · based on [`SioulMenu`](#qml-sioulmenu)

A country's usual sites, or a state's: "All of them" first, then its groups; a place with a single group lists its sites at once ([docs/sites.md](sites.md), "Presets"). A country's states or provinces are added after, by the page.

**Required properties (whoever makes it must give them)**

- `required property var sioul`

**Properties**

- `property var place: ({ name: "", groups: [] })`: \{"name", "groups": \[\{"name", "sites"\}]\}.
- `readonly property var everything: …`: The sites of its own groups, not its states'.
- `readonly property bool single: placeMenu.place.groups.length === 1`

**Signals**

- `signal pin(var rows)`

### SioulMenu {#qml-sioulmenu}

[`crates/sioul-app/qml/SioulMenu.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SioulMenu.qml) · based on [`Menu`](https://doc.qt.io/qt-6/qml-qtquick-controls-menu.html)

Every menu of Sioul: as wide as its widest line, so that no label is cut; never narrower than a menu usually is, never wider than the window. Kept inside the window, never taller than it: a longer list scrolls (the wheel, a drag, the keys), its bar showing there is more.

**Properties**

- `readonly property var safeArea: …`: Inside the window's safe area (its system bars, a notch, whichever side they are on), 8 points within it (review of 4c77d0c, L9).

**Functions**

- `function sioulWindow(): var`: Sioul's window, with its own properties (not only a window's).

### SiteMenu {#qml-sitemenu}

[`crates/sioul-app/qml/SiteMenu.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SiteMenu.qml) · based on [`SioulMenu`](#qml-sioulmenu)

A site's menu, on a computer and on Android alike ([SitesPage.qml](#qml-sitespage), android/SitesPage.qml): what it is (its type), its ties, what it is for (the hours it comes forward in), its place in your order, a link, its address copied, its name and address, Remove. On a computer also what only Qt WebEngine carries: kept open to hear from it, the microphone, the camera, sharing the screen, the devices of calls, another login from Bitwarden (`calls`, `canChoose`). Every change is written at once (`sioul.setSite`); what went wrong is said (`said`), and the page reads its sites again (`changed`).

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var window`: The main window ([main.qml](#qml-main)): `openChain`, `linkFrom`.

**Properties**

- `property var site: null`: The site the menu acts on, as `sioul.siteList()` gives it; null when none.
- `property int index: -1`: Its place in your order, and how many sites there are.
- `property int total: 0`
- `property bool calls: true`: What only a computer's page carries: kept open, the call switches, the devices of calls.
- `property bool canChoose: false`: "Choose a login…": the site is the one open, on a computer.
- `readonly property string siteId: menu.site !== null ? menu.site.id : ""`
- `readonly property var kinds: …`

**Signals**

- `signal said(string problem)`: What went wrong, else "".
- `signal changed()`: A setting changed: the page reads its sites again.
- `signal editAsked()`
- `signal removeAsked()`
- `signal devicesAsked()`
- `signal chooseAsked()`
- `signal captureAsked()`: The page shown captured into a bookmark ([BookmarksPage.qml](#qml-bookmarkspage)'s view, the same web profile).

**Functions**

- `function set(field, value, reload)`: A setting written. Rust's sitesChanged reads the list again; `reload` false leaves it there, as the computer's page did for the type and "kept open" (review C1).

### TopicMenu {#qml-topicmenu}

[`crates/sioul-app/qml/TopicMenu.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/TopicMenu.qml) · based on [`SafePopup`](#qml-safepopup)

"Topic…" ([docs/topics.md](topics.md), "Your word"): the topics to give one message, or several chosen at once, the one they have ticked; "No topic"; "New topic…", which makes the topic and gives it in one act; for one message, "Always &lt;topic> for this sender" and "Never…". The topics themselves are renamed and removed in Mail ⚙ ▸ Topics alone ([TopicsSettings.qml](#qml-topicssettings): one editor, 24 November 2026; this menu did it too from 8 November). Each act is Rust's (crates/sioul-app/src/topics.rs), said in the status line with Undo.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property string keys: "[]"`: The messages: a JSON list of keys (a mailbox row's keys as a list within it).
- `property string key: ""`: One message alone: its key, for its sender's rules; "" for several.
- `property string current: ""`: The topic it has now, by id; "" for none or several.
- `property var topics: []`: The topics, as Rust lists them (`topics::view`): \[\{id, name, seeds, senders\}].
- `property string problem: ""`: Why "New topic…" did not make one, else "".
- `property bool naming: false`
- `readonly property var currentTopic: …`

**Functions**

- `function openAt(item, keys, key, current)`: Opened under `item` (a button), or in the window's middle without one; the topics read again.
- `function give(id)`
- `function make()`

## Other windows

Windows of their own, beside the main one.

### ComposeWindow {#qml-composewindow}

[`crates/sioul-app/qml/ComposeWindow.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ComposeWindow.qml) · based on [`SioulWindow`](#qml-sioulwindow)

A draft in a window of its own, on a computer: what is written is [Compose.qml](#qml-compose), which this window holds. Closing the window closes the draft (saved, as [Compose.qml](#qml-compose) says); sent or discarded, the draft closes its window. A phone has no such window: its drafts cover the main window's pages ([main.qml](#qml-main), `openDraft`), and this file is left out of its build (build.rs, `desktop_only`).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property string draftId`

**Properties**

- `property bool phoneSize: false`: The window's pictures at a phone's size ([main.qml](#qml-main)'s `phoneGrab`): 412 × 891, as the main window.
- `property bool ending: false`: Closing: the draft already asked, or asking now.
- `readonly property alias writing: writing`: What is written, for the window's pictures and tests.
- `property alias previewing: writing.previewing`

**Signals**

- `signal finished(string id)`

**Functions**

- `function fill(recipients, title, text)`
- `function prefill(recipients)`
- `function setSigned(on)`
- `function discard()`
- `function send()`
- `function grab(path)`

### FocusWindow {#qml-focuswindow}

[`crates/sioul-app/qml/FocusWindow.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/FocusWindow.qml) · based on [`SioulWindow`](#qml-sioulwindow)

The focus session in a small window of its own that stays on top, on a computer: what it shows is [FocusPanel.qml](#qml-focuspanel). Closing the window is stopping: the line to come back to first. A phone has no such window: the panel shows over the main window's pages ([main.qml](#qml-main)), and this file is left out of its build (build.rs, `desktop_only`).

**Required properties (whoever makes it must give them)**

- `required property var sioul`

**Properties**

- `property var session: null`: The session, as the core keeps it (`focusSession`), parsed.
- `property bool quitting: false`: The application is quitting: the session stays on disk, the window goes.
- `readonly property alias face: panel.face`: What the window shows, for the window's images.

**Signals**

- `signal closeDay()`: Stopped here, and the day closed: the main window says where everything went.

**Functions**

- `function leave()`: Quitting: the window goes, the session stays.

### RoutinePlayer {#qml-routineplayer}

[`crates/sioul-app/qml/RoutinePlayer.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/RoutinePlayer.qml) · based on [`SioulWindow`](#qml-sioulwindow)

A routine played in a small window of its own that stays on top, on a computer: what it shows is [RoutinePanel.qml](#qml-routinepanel). A phone has no such window: the panel shows over the main window's pages ([main.qml](#qml-main)), and this file is left out of its build (build.rs, `desktop_only`).

**Required properties (whoever makes it must give them)**

- `required property var sioul`

**Properties**

- `readonly property alias face: panel.face`: What the window shows, for the window's images.

**Signals**

- `signal openThing(string what)`: What a step opens: "porch", "sioul:task/&lt;UID>".

**Functions**

- `function play(routine)`
- `function stop()`

### SignInSite {#qml-signinsite}

[`crates/sioul-app/qml/SignInSite.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SignInSite.qml) · based on [`QtObject`](https://doc.qt.io/qt-6/qml-qtqml-qtobject.html)

The site named above an extension's sign-in page ([SignInWindow.qml](#qml-signinwindow), [docs/extensions.md](extensions.md), "A sign-in"): the host of the last page drawn, so that you see where a password is typed. Never the host of a navigation still under way: Chromium shows the address of a navigation the window itself starts (a pop-up turned into the window's own page) before its page comes, and the page drawn meanwhile is still the old one. So the name follows a load of the main frame that succeeded, and while a navigation is under way the page is covered and its name is "…". A load that failed stays covered (the page drawn may be the old one or an error page); one stopped leaves the old page, and its name, as they were.

The name is said in its ASCII form (`xn--…` for a label written in other letters: Qt prints an internationalized name in Unicode, where a look-alike of a platform's name would read as the real one), and the window cuts it on the left, so that its end, the registrable part, stays in sight. The address watched for counts only from the main frame, and only when what follows it ends its scheme and host (`watched`).

**Properties**

- `property string host: ""`: The host of the last page that came in the main frame; "" before the first.
- `property bool pending: true`: A navigation under way: the page is covered, its name not said.
- `property bool failed: false`: The last navigation failed: the page stays covered.
- `readonly property bool covered: …`: The page is covered, and nothing can be typed into it.
- `readonly property string shown: site.covered ? "…" : site.host`: What is said above the page.

**Functions**

- `function hostOf(address)`: The host of an address, with its port when it names one: no scheme, no user, lower case, each label in ASCII.
- `function punycode(label)`: A label in Punycode (RFC 3492, section 6.3), as a name's ASCII form writes it after "xn--".
- `function watched(address, watch)`: Whether `address` is the one watched for: it begins with `watch`, and what follows ends its scheme and host (nothing, a path, a query, a fragment).
- `function loading(status, address)`: A load of the main frame: "started", "succeeded", "failed" or "stopped", at `address`.

### SignInWindow {#qml-signinwindow}

[`crates/sioul-app/qml/SignInWindow.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SignInWindow.qml) · based on `Window`

A sign-in page an extension asked for, on a computer ([docs/extensions.md](extensions.md), "A sign-in"): a window of Sioul's own with Qt WebEngine, the site's name always in sight above the page, so that you see where a password is typed: the host of the last page drawn, never of a navigation still under way, the page covered meanwhile ([SignInSite.qml](#qml-signinsite)). Its profile is its own and kept in memory only (no storage name: off the record), gone with the window. Only https pages load; when a navigation reaches the address the extension watches for (an application's own scheme, such as `skoapp-prod://…`), it is stopped there, never loaded, and given back (`signInReturned`); closing the window gives back nothing. No scheme is registered with the system. Android has its own screen (SignIn.java); build.rs lists this file for computers only.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).
- `required property var page`: What the extension asked: \{open, watch, host\}.

**Properties**

- `readonly property SignInSite site: SignInSite {}`: The site of the page drawn now: what is said above it, and whether the page is covered.
- `property bool answered: false`: The answer given once: the address returned, or "" when closed.
- `property WebEngineProfile made: null`: The page's own profile, once made.

**Functions**

- `function answer(address)`
- `function allowed(address, mainFrame)`: Whether a navigation may load: https only; inside a page, its blank frames too.

### SitePopup {#qml-sitepopup}

[`crates/sioul-app/qml/SitePopup.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/SitePopup.qml) · based on [`SioulWindow`](#qml-sioulwindow)

A site's pop-up (a sign-in, a call): a window of its own for each, on the sites' profile, so it stays tied to the page that opened it and a sign-in answers it there. Closed, it goes: its page closed first, as a browser closes a tab (its beforeunload, pagehide and unload run), the window gone at once all the same.

**Required properties (whoever makes it must give them)**

- `required property WebEngineProfile profile`
- `required property var webFixes`

**Properties**

- `property var site: null`: The site that opened it, as it was then: what a call's window may use.
- `property alias view: popupView`
- `property int closeWait: 2000`: How long its page may take to close ([SitesPage.qml](#qml-sitespage)).
- `property bool pageClosed: false`: Its page closed: by `closePage`, or by itself (a sign-in done).
- `property var whenClosed: []`: Who waits for its page to close.
- `property int callCount: 0`: Its pages and frames with a call now ([SitesPage.qml](#qml-sitespage), `heard`).

**Signals**

- `signal webAuthAsked(var request)`
- `signal popupAsked(var request)`
- `signal screenAsked(var request)`: A call shares a screen: you choose which, or none, in Sioul's dialog. Unanswered, Qt WebEngine would share the whole first screen by itself.
- `signal consoleSaid(string message)`: A line of its page's console: the calls script's are read by [SitesPage.qml](#qml-sitespage) (`heard`).

**Functions**

- `function closePage(done)`: Its page closed as a browser closes a tab, then `done`, at most `closeWait` later.
- `function pageGone()`
- `function leave()`: Its window closed already: it goes; else it closes now (a sign-in done), and goes.

## Controls

Small pieces used across the pages: fields, buttons, a card, an icon, a player.

### ActionButton {#qml-actionbutton}

[`crates/sioul-app/qml/ActionButton.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ActionButton.qml) · based on [`Button`](https://doc.qt.io/qt-6/qml-qtquick-controls-button.html)

An action in a row of actions (a message's, the contacts' list): its icon and its words. In a row that runs short of room (`folds`, [ActionFolds.qml](#qml-actionfolds)) it waits in the row's ⋮ with its words, never as an icon alone; `compact` is for a lone sign the rules allow (◂ back, ⋮), its name on hover and to screen readers.

**Required properties (whoever makes it must give them)**

- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).
- `required property string iconName`: Its icon, by its freedesktop name.

**Properties**

- `property string label: ""`: Its name: beside the icon, or, `compact`, said on hover and to screen readers.
- `property bool compact: false`: Its icon alone: only for the signs that need no word (◂ back, ⋮).
- `property bool offered: true`: It applies here and now (its own condition): in the row, or in its ⋮.
- `property int rank: 0`: Its rank when the row runs short of room: the lowest stay the longest.
- `property ActionFolds folds: null`: Its row's folds ([ActionFolds.qml](#qml-actionfolds)), null for an action alone.
- `readonly property bool folded: …`: No room for its words in its row: it waits in the row's ⋮.
- `readonly property real wideWidth: …`: Its width with its name beside its icon, whatever it shows now: what a row of actions needs to show their names ([ActionFolds.qml](#qml-actionfolds)).
- `readonly property real narrowWidth: …`: Its width as its icon alone.

### AddressField {#qml-addressfield}

[`crates/sioul-app/qml/AddressField.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/AddressField.qml) · based on [`TextField`](https://doc.qt.io/qt-6/qml-qtquick-controls-textfield.html)

An address field that completes from the contacts: what is typed after the last comma is looked up by name and address; Up and Down go through the suggestions, Enter or Tab takes one, Escape leaves them.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`

**Properties**

- `property var suggestions: []`

**Signals**

- `signal picked`: A suggestion was taken: the text changed without typing.

**Functions**

- `function choose(index)`

### AudioPlayer {#qml-audioplayer}

[`crates/sioul-app/qml/AudioPlayer.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/AudioPlayer.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

A sound of the notes folder, an audio memo most often: play, pause, where it is, how long it lasts. No autoplay. Loaded only when a sound opens.

**Required properties (whoever makes it must give them)**

- `required property url source`: The sound's address (a file:// address of the notes folder).
- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Functions**

- `function clock(ms)`: `ms` milliseconds as minutes and seconds, "3:07".

### Avatar {#qml-avatar}

[`crates/sioul-app/qml/Avatar.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/Avatar.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

A person's picture, in a soft frame; their initials while it loads, or when the card has none. No shader: it shows the same on every graphics card.

**Required properties (whoever makes it must give them)**

- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property string source: ""`: The picture's address; "" for the initials alone.
- `property string name: ""`: Whose: their initials are made from it (two at most).
- `property int size: 40`: Its side, in pixels.
- `readonly property string initials: …`: A word's first letter as a whole character: an emoji or a rare letter is two UTF-16 halves.
- `readonly property int corner: Math.round(avatar.size / 5)`: How round its corners are: a fifth of its side.

### BareButton {#qml-barebutton}

[`crates/sioul-app/qml/BareButton.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/BareButton.qml) · based on `T.Button`

A button drawn as its words or its icon alone, for what is not an action of the page: a row of a list or a panel (Mail's addresses among their folders), a line of a menu made of buttons, a button inside a field (a password's eye), a state that answers a press (a dose taken). A fold line is [Fold.qml](#qml-fold), made of one. Sioul's buttons that hold words keep an outline (qml/style/StyleButton.qml); these do not. Basic's flat button, as Qt 6.9 to 6.11 write it: no ground at rest, a light one under the pointer, Basic's mid tone while pressed, and a ring in the highlight while the keyboard's focus is on it. Chosen (`checked` or `highlighted`: the topic shown, a line of a menu), it takes the window's one look for what is selected: the accent's frame, a light tint of it, bold words, and a ✓ before them among other lines that can be chosen. A colour icon keeps its own colours. The same properties and sizes as a Button.

**Properties**

- `readonly property var shownIn: control.Window.window`: The window's theme ([SioulWindow.qml](#qml-sioulwindow)); a window of Qt's own has none: its palette then.
- `readonly property var sioulTheme: …`
- `readonly property bool selected: control.checked || control.highlighted`
- `readonly property bool choice: …`: One line chosen among several, said by the page (`autoExclusive`, or a ButtonGroup): a ✓ before its words.
- `readonly property bool ownColours: …`
- `readonly property var caret: …`: A caret written at the start or the end of the words (▾ ▸ ▴ ◂, ▼ ▶ ▲ ◀), when the button has no icon of its own: drawn as Sioul's bundled arrow beside the rest of the words, never from a font (Windows 7 drew a box: a report of 5 December 2026; [Caret.qml](#qml-caret)). `text` stays as written, for tests and screen readers. \{name, rest, after\}; null none.
- `readonly property int caretSide: …`
- `readonly property font boldFont: …`
- `readonly property color ink: …`

### CostTiles {#qml-costtiles}

[`crates/sioul-app/qml/CostTiles.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/CostTiles.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

What a task or an event costs, and what it gives back ([docs/capacity.md](capacity.md), "The form"): four tiles, thinking, feelings, worry, body and senses, two by two, then "Gives back" under them. Each tile holds its name, its number, a gauge (a small cell for 0, then ten cells for 1 to 10), the word of its band on Borg's CR10 scale (moderate, hard…) and a concrete question in small print. Feelings are asked about through what stirs them, for whoever finds them hard to name.

A tap on a cell gives that value; a tap on the value given clears it: unsaid again, which is not 0. With the focus on a tile, a digit gives 0 to 9, + or = gives 10, the arrows step by one (given when the key comes up), Delete or Backspace clears.

Faint values (`proposed`): what was felt after the same task, else after tasks of its kind (`FeltIndex`, sioul-core's capacity.rs). They show on unsaid tiles only and are never given by themselves: "Looks right" takes them all, a tap sets one tile instead. "How was it?" (`felt`) has none: the forecast is a thin mark on each gauge there, never copied into the answer.

Two columns, or one: under `narrow`, and on a touch screen (`theme.touch`) wherever two columns would make a cell narrower than a fingertip (`fingerCell`). A narrower gauge still works: a tap picks the nearest cell.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var values: ({})`: What is said: \{cognitive, emotional, anxiety, body, gain\}, each 0 to 10, null or missing when unsaid.
- `property var proposed: ({})`: Faint values from before, the same shape (a task's `proposed`); (\{\}) for none.
- `property string proposedFrom: ""`: Where the faint values come from: "item" (this task), "kind" (tasks of its kind), "both".
- `property bool felt: false`: "How was it?": the forecast as thin marks, the gain asked in the past, no faint values.
- `property var forecast: ({})`: What was foreseen, the same shape as `values`: thin marks on the gauges, with `felt`.
- `property real narrow: 360`: One column under this width, whatever the device.
- `readonly property real fingerCell: 30`: A cell a fingertip hits among its neighbours (Android asks 48 dp for a lone target; cells side by side, tapped one at a time, do with less).
- `readonly property real mouseCell: 14`: The narrowest cell a mouse hits without care, with the word beside the gauge.
- `readonly property real comfortCell: 16`: A cell at the tiles' natural width.
- `readonly property bool touch: tiles.theme.touch === true`: A touch screen: cells as wide as a fingertip needs.
- `readonly property real gap: 8`: The room between two tiles, in pixels.
- `readonly property real pad: 10`: The room inside a tile, around what it holds.
- `readonly property var costs: …`: The four costs, by their names in a task's record.
- `readonly property var names: …`: The four costs and the gain, in the order the tiles show them.
- `readonly property var costWords: …`: The band words, after Borg's CR10: a word at fixed numbers, a number between two takes the word below it ([docs/capacity.md](capacity.md), "The form").
- `readonly property var costBands: [0, 1, 2, 3, 3, 4, 4, 5, 5, 5, 6]`: The band of each value of a cost, 0 to 10: which of `costWords` it takes.
- `readonly property var gainWords: …`: The gain's band words, as the costs have theirs (`tile-gain-…`).
- `readonly property var gainBands: [0, 1, 1, 2, 2, 3, 3, 4, 4, 4, 5]`: The band of each value of the gain, 0 to 10: which of `gainWords` it takes.
- `readonly property real wordRoom: …`: The widest word, for the gauges beside it to line up from tile to tile, in the font the words have now: `small.font` is read so that it is measured again when it changes (a call to advanceWidth() alone is read once: 6f429ea).
- `readonly property real tileInside: …`: A tile's inside, in one column or two.
- `readonly property bool beside: …`: The word beside the gauge where the cells keep their size, else above it, beside the number.
- `readonly property real gaugeWidth: …`: Every gauge as wide, the gain's too, so that their cells line up.
- `readonly property int columns: …`: The tiles two by two, or one under the other when the width (or a fingertip's cells) asks for it.
- `readonly property bool offered: …`: Whether a faint value waits on an unsaid tile.
- `readonly property real naturalWidth: …`: Its natural width: two tiles side by side, each gauge's cells at `comfortCell` with the word beside. A card is as wide as this, or as its text at a readable length, whichever is wider (a layout's own implicitWidth follows its children, so this one has a name of its own).

**Signals**

- `signal edited(string name, var value)`: A value given by hand: 0 to 10, or null (unsaid again).
- `signal taken(var values)`: "Looks right": the faint values of the unsaid tiles, \{name: value\}.

**Functions**

- `function cellOf(width)`: The width of a cell for 1 to 10 in a gauge `width` wide: the 0 cell is 0.6 of one, and ten gaps of 2 pixels part them.
- `function said(name)`: What a tile says: 0 to 10, or null when unsaid.
- `function faint(name)`: A faint value, rounded (a median may fall between two); null when none or in "How was it?".
- `function foreseen(name)`: What was foreseen for a tile, with `felt`: 0 to 10, or null.
- `function word(name, value)`: A tile's band word for `value`, or "unsaid".
- `function title(name)`: A tile's name, in your language.
- `function ask(name)`: A tile's question in small print, in your language.
- `function take()`: "Looks right": every faint value of an unsaid tile, given at once.
- `function tile(name)`: A tile by its name, for the tests.

**Inline components (used inside this file)**

- `component Tile: Rectangle`: One cost, or the gain: its name and number, its gauge and word, its question.

### DateField {#qml-datefield}

[`crates/sioul-app/qml/DateField.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/DateField.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

A date, typed as 2026-10-05 or picked from a month: the calendar button or Alt+Down opens the month, a click on a day closes it, a click outside keeps the date and Esc gives back the earlier one, as ClockField's panel does. Under the field on a computer, the focus left in the field; a bottom sheet on a touch screen, with no soft keyboard. Tab goes past the button: the field does all it does. Beside an hour (`hourField`), a day picked moves on to that hour.

**Required properties (whoever makes it must give them)**

- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var sioul: null`: The window's words, for the month arrows' names; without them, the month alone.
- `property var locale: Qt.locale()`: Month and day names in Sioul's language.
- `property string date: ""`: "2026-10-05".
- `property string pickLabel: ""`: The calendar button's name, said on hover and to screen readers.
- `property int shownYear: 2026`: The month shown by the picker (month 0 is January).
- `property int shownMonth: 0`: The month the picker shows, 0 for January, in `shownYear`.
- `property var hourField: null`: The ClockField beside this date, if any (EventDialog, the task form): a day picked moves on to it.
- `property string earlier: ""`: The date when the month opened, for Esc.
- `readonly property bool sheet: field.theme.touch === true`: Fingers rather than a mouse: a bottom sheet with no keyboard.
- `readonly property Popup monthPopup: pickerMaker.item as Popup`: The month's popup, once made (null until it first opens), and whether it shows.
- `readonly property bool monthOpen: …`

**Signals**

- `signal edited`: The date was typed or picked: the form saves it.

**Functions**

- `function pad(n)`: A number on two digits, "05".
- `function iso(d)`: A date as 2026-10-05.
- `function arrowName(step)`: A month arrow's name, for a screen reader and its tip: "Previous month: September 2026" (`step` -1), "Next month: November 2026" (+1).
- `function openMonth()`
- `function cancelMonth()`: Esc: the earlier date back, the month closed.

### Icon {#qml-icon}

[`crates/sioul-app/qml/Icon.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/Icon.qml) · based on `IconImage`

A desktop icon, by its freedesktop name, in its own colours. Decorative, unless it has a tip: then hovering it says what it stands for, and screen readers read the tip.

Its colours are those of the set of Sioul's bundled icons drawn for the window's (light or dark, desktop.rs `follow`), where the desktop's theme does not draw it. When the window turns dark or light while the icon shows, its name is read again, from the set now in use: the set drawn for light colours shows dark grey, which a dark window would hide.

**Required properties (whoever makes it must give them)**

- `required property string iconName`: The icon, by its freedesktop name ("mail-reply-sender").

**Properties**

- `property int size: 18`: Its side, in pixels.
- `property string tip: ""`: Said on hover, when set: what the icon stands for, in words.
- `readonly property var shownIn: Window.window`: The window it shows in, and whether that window's colours are dark (each of Sioul's windows has a theme: [SioulWindow.qml](#qml-sioulwindow)).
- `readonly property bool dark: …`
- `property int readFor: -1`: Whether its name was read for dark colours (1) or light (0): known once it shows in a window (`know`).
- `property bool named: true`: False a moment, for the name to be read again.

**Functions**

- `function know()`: The colours its name was read for: the window's when it first shows there.

### LabeledRows {#qml-labeledrows}

[`crates/sioul-app/qml/LabeledRows.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/LabeledRows.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

Values with what each is for ("work", "home", "cell"): one row each, a way to take one off, and one to add another.

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var labels`
- `required property ListModel model`
- `required property string addText`

**Properties**

- `property bool multiline: false`

### Later {#qml-later}

[`crates/sioul-app/qml/Later.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/Later.qml) · based on [`Loader`](https://doc.qt.io/qt-6/qml-qtquick-loader.html)

A form made the first time it is asked for, not with its page: a page holding a dozen forms would build them all as it opens (on a phone, most of a second). `now()` gives it, made; `close()` closes it if it was.

**Functions**

- `function now()`: The form, made the first time it is asked for.
- `function close()`: The form closed, if it was ever made.

### ListPlace {#qml-listplace}

[`crates/sioul-app/qml/ListPlace.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ListPlace.qml) · based on [`QtObject`](https://doc.qt.io/qt-6/qml-qtqml-qtobject.html)

A list keeps its place ([docs/qt-quick.md](qt-quick.md), "A list keeps its place"): when its rows are read again, an item added, changed or deleted, the row at the top of its view stays where it was, to the pixel; when that row is gone, the one beside it. Qt alone does not: a ListView given a new array goes back to its top, and the rows of a Repeater move by whatever changed above them.

One beside each scrolling view: `view` is the ListView, or the ScrollView or Flickable its rows scroll in; `source` the rows as the page has them; the view reads `rows`, never `source`. A change of `source` reaches the view through `apply`, which notes the place first, gives the view its rows and puts the place back. A ListView's rows are known by `key`; the rows in a Flickable, and the rows inside a ListView's own rows (a group's tasks, a day's events), say their key with a `placeKey` property on their delegate. A ListModel the page changes in place is given as `rows` itself, and changed inside `keep(() => …)`. When `scope` (what it lists: a filter, a search, a day) changes, the list goes to its top instead.

When: after the window has laid the new rows out (its `afterAnimating`, after Qt's polish and before the frame is drawn): a row whose words wrap learns its height only there, and a place put back before it is off by every such row above. A ListView, which goes back to its top at once, is also put back at once, its rows made there and laid out on the spot. Never while the person drags or flicks the view: new rows wait until the movement ends.

**Properties**

- `property Item view: null`: The view whose place is kept: a ListView, or a ScrollView or a Flickable whose rows are Repeaters'.
- `property var source: undefined`: The rows as the page has them now.
- `property var rows: []`: The rows the view shows: its model, or what its Repeaters read; a ListModel changed in place.
- `property var key: "key"`: A ListView's row known by this field of `rows` (or a ListModel's role), or by a function of the row.
- `property var scope: ""`: What the list lists (a filter, a search, a folder, a day, a tab): when it changes, the next rows go to the top, as a view of other things.
- `property bool topStays: true`: At its very top, the list stays at its top: what comes first shows there (a browser's rule).
- `readonly property Item flick: …`: The Flickable that scrolls, and whether it is a ListView.
- `readonly property bool isList: …`
- `property bool waiting: false`: New rows held while the person moves the view: `source` not given yet, changes not run yet.
- `property var held: []`
- `property string shownScope: ""`: The scope the rows shown were read under.
- `property var settling: null`: The place noted, put back once more after the window's layout.
- `property string wanted: ""`: A row the person just made from this list, brought into view when it comes.
- `readonly property Connections laidOut: …`: Once the window has laid the new rows out, the place put back again: a row's height known only then moved it.
- `readonly property Connections moves: …`: The movement over: the rows held meanwhile given. The person's own scrolling ends a correction still waiting.

**Signals**

- `signal fresh()`: The rows of another scope shown, the list at its top: a page that opens such a list elsewhere (the Agenda's What comes on today) places it here.

**Functions**

- `function apply()`: `source` given to the view, and the changes held meanwhile run, its place kept.
- `function keep(change)`: `change` run (it changes what the view shows), the view's place kept around it. While the person moves the view, it waits for the movement's end, after the changes held before it.
- `function leave()`: The page moves the view itself, on purpose (a row brought into view right after its rows changed): the place is not put back over it.
- `function toTop()`: The list at its top, as when it shows other things; the person's own ask too.
- `function reveal(key)`: The person just made the row known by `key` from this list: brought into view when it is there, by the smallest move, and only if it would be out of sight.
- `function keyOf(row)`: How a row of `rows` is known.
- `function rowAt(index)`: The ListView's row `index`, from `rows`: an array, or a ListModel.
- `function topOf(item)`: Where a row is, in the Flickable's content.
- `function keyed(item, path, out)`: The rows of `item`'s tree that say their key (`placeKey`), as \[path, item]: a row's own rows are walked too; hidden ones are not there.
- `function made()`: A ListView's rows made now (those in sight and around), as \[path, item, index, its row].
- `function settleList()`: A ListView's rows made now laid out at once, and the view with them: a row the view has just made (put in view by this) learns its height only in the window's layout, and the rows under it would move then.
- `function note()`: The place noted: the row at the view's top and how far the view's top is into it; the rows under it, in order, to take its place when it is gone; the rows over it, nearest first, each with its own distance, when none under it is left.
- `function most()`: The view's last place, its content's end at its bottom.
- `function scrollTo(y)`: The view at `y`, within its bounds.
- `function itemOf(path, where, keyedNow)`: The row noted as `path`, now: in a ListView, its row made first (with those ahead and behind) where it is now; in a Flickable, from the rows found once (`keyedNow`).
- `function indexes()`: A ListView's rows by key: where each is now.
- `function putBack(noted)`: The place noted, put back: the row that was at the top where it was; gone, the first row under it still there in its place; none, the nearest over it where it was. In a ListView, when none of the rows it had made is left, the next row still there in the top one's place.
- `function revealWanted(last)`: The row the person just made, in view by the smallest move once it is there; `last`: no correction comes after (else it is looked for again then).

### MemoRecorder {#qml-memorecorder}

[`crates/sioul-app/qml/MemoRecorder.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/MemoRecorder.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

An audio memo, recorded into the notes folder as Opus: it starts when loaded and ends with `stop()`, then opens as a note, to tie to anything. Loaded only while recording, so the microphone is never open otherwise. The system is asked for the microphone first (macOS asks you once; Linux has nothing to ask): refused, nothing is recorded and `refused` says so.

**Required properties (whoever makes it must give them)**

- `required property url location`

**Properties**

- `property int seconds: 0`
- `property bool started: false`

**Signals**

- `signal finished(url location)`
- `signal failed(string problem)`
- `signal refused`

**Functions**

- `function stop()`
- `function begin()`: Without a place in the notes folder, nothing is recorded ("" said as the problem): Qt would pick a folder of its own, where the memo is never found.

### PageColumn {#qml-pagecolumn}

[`crates/sioul-app/qml/PageColumn.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/PageColumn.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

A page's column ([docs/qt-quick.md](qt-quick.md), "A page's column"): text and forms keep a legible width, the theme's `readable` (720 points), centred in the room the page gives; tables, grids and cards in several columns (`wide`) take the whole room. Settings' sections, Papers, Letters and Tasks ▸ Now lay their content in one.

**Required properties (whoever makes it must give them)**

- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).
- `required property real room`: The width the page gives: its ScrollView's `availableWidth`, or its own.

**Properties**

- `property bool wide: false`: A table, a grid or cards side by side: the whole room.

### Panel {#qml-panel}

[`crates/sioul-app/qml/Panel.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/Panel.qml) · based on [`Pane`](https://doc.qt.io/qt-6/qml-qtquick-controls-pane.html)

A card: a soft surface with a thin border. With `accent`, a firmer border, for the one thing that cannot wait (a code).

**Required properties (whoever makes it must give them)**

- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property bool accent: false`: A firmer border, in the accent: the one thing that cannot wait.

### PasswordField {#qml-passwordfield}

[`crates/sioul-app/qml/PasswordField.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/PasswordField.qml) · based on [`TextField`](https://doc.qt.io/qt-6/qml-qtquick-controls-textfield.html)

A password, a passphrase, a key: hidden by default, shown while you ask (the eye at its end, reached with Tab too), for whoever needs to see what they type. Paramètres ▸ "Show passwords as you type" shows them from the start.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does. The choice to show passwords as you type is read there.

**Properties**

- `property bool shown: field.sioul.viewFlag("passwords-shown")`: What is typed shown as it is; hidden by default, unless Paramètres says to show passwords.
- `property bool veiled: false`: Kept hidden whatever the eye and Paramètres say: a password taken from the Bitwarden vault while the vault is not open ([VaultHeld.qml](#qml-vaultheld)).

### PlainComboBox {#qml-plaincombobox}

[`crates/sioul-app/qml/PlainComboBox.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/PlainComboBox.qml) · based on [`ComboBox`](https://doc.qt.io/qt-6/qml-qtquick-controls-combobox.html)

A ComboBox whose list shows its choices as they are written. Basic's own list draws each choice on a button, and a button reads "&" as the mark of its shortcut key: "R&D" showed "RD", "Tom & Jerry" lost its "&" (the review of 5 October 2026). Each "&" is doubled for the list alone ("&&" is one); the closed box is a text field, which shows the text as it is. Every ComboBox of the window is one of these; one that brings its own delegate doubles the "&" itself (TaskPanel's list of task lists). Drawn as a field, not as a button: the theme's `field` and its firmer `edge`, as every text field (qml/style/StyleTextField.qml); Basic's size.

**Properties**

- `property var whereKept: []`: Where each choice is kept, choice by choice, when the choices are calendars, lists or address books (28 November 2026): \{here, words\} (Rust's `vdir::Kept`), null for a choice that is none. An icon before each choice and before the one shown, on this device only or on a server, its words for screen readers and in a tip ([PlaceMark.qml](#qml-placemark)).
- `readonly property var shownPlace: …`
- `readonly property var safeArea: …`: Its list kept inside the window's safe area, never under the system's bars, 6 points within it as Basic's own (review of 4c77d0c, L9).

### Section {#qml-section}

[`crates/sioul-app/qml/Section.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/Section.qml) · based on [`ColumnLayout`](https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html)

A heading and a frame around a group of fields, for cards and dialogs ([docs/qt-quick.md](qt-quick.md), "Sections"): the heading in strong words, in the accent, said as a heading to screen readers; under it the group, on a card's surface with its thin border, so that the fields on it stand out ([Theme.qml](#qml-theme)'s `field`). What it holds goes in its column, one under the other. Without its frame (`framed`), the group lies flat on what holds it: a device's Details on its card ([Fold.qml](#qml-fold)).

**Required properties (whoever makes it must give them)**

- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property string title: ""`: The heading's words, fixed (a translation) or made plain; none: the frame alone.
- `property string iconName: ""`: An icon before the heading, by its freedesktop name (a card's: the password manager's); none by default.
- `default property alias content: body.data`: What the frame holds, in a column.
- `readonly property alias body: body`: The column inside the frame, for its spacing.
- `property bool framed: true`: Its frame drawn: a card's surface, its thin border, room inside; else the group alone.

### StyleButton {#qml-stylebutton}

[`crates/sioul-app/qml/style/StyleButton.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/style/StyleButton.qml) · based on `T.Button`

Every Button of Sioul's windows: cpp/style.cpp gives this file wherever Qt would load the Basic style's own Button.qml ([docs/qt-quick.md](qt-quick.md), "Sioul's overrides of the Basic style" and "The look of each kind of thing"). Basic's button as Qt 6.9 and 6.10 write it, which Qt 6.11 loads too (no type, property or signal newer than 6.9: the icon tinted by `icon.color`, not 6.11's `IconLabel.defaultIconColor`; the system's high contrast read only where Qt has it), but for how it looks. Four looks, whatever the page sets `flat` to: - the main action (`highlighted`, not `checked`): filled with the accent; - selected (`checked`, whatever `highlighted` says): the accent's frame, a light tint of it, bold words, and a ✓ before them when the page says it is one choice among several (`autoExclusive`, or a ButtonGroup); its width is the selected one's at all times, so that nothing moves as the choice changes; - any other button with words, or a lone arrow to go back and forth (◂ ▸): outlined in the theme's `edge` on the page's own surface, never filled (a fill is what a field has); - an icon alone, a cross or a sign alone: bare, a light ground under the pointer, a ring with the keyboard's focus ([BareButton.qml](#qml-barebutton) for rows, fold lines and menus). Disabled, it shows it: muted words, a fainter outline, no fill. A colour icon ([Theme.qml](#qml-theme)'s `ownColours`) keeps its own colours; a symbolic one is tinted as the words, and in the words' colour whatever the page asks on the selected tint and the accent's fill. Every size is Basic's.

**Properties**

- `readonly property var shownIn: control.Window.window`: The window's theme ([SioulWindow.qml](#qml-sioulwindow)); a window of Qt's own has none: its palette then.
- `readonly property var sioulTheme: …`
- `readonly property bool hasWords: …`: Words on it, outlined: a letter or a digit (× and ÷ are signs, not letters), or a lone arrow to go back and forth (◂ ▸ ‹ › « »), which is a button too, not a bullet. A cross, a sign or any other symbol alone is an icon, bare.
- `readonly property bool mainAction: …`: The main action; a page that also checks it means a state: it is drawn selected.
- `readonly property bool selected: control.checked`
- `readonly property bool choice: …`: One choice among several, said by the page (`autoExclusive`, or a ButtonGroup): a ✓ before its words when selected. A toggle on its own (Filters, Select) has none.
- `readonly property bool ownColours: …`: Its icon in its own colours: a colour icon would become a solid shape under a tint.
- `readonly property var caret: …`: A caret written at the start or the end of the words (▾ ▸ ▴ ◂, ▼ ▶ ▲ ◀), when the button has no icon of its own: drawn as Sioul's bundled arrow beside the rest of the words, never from a font (Windows 7 drew a box: a report of 5 December 2026; [Caret.qml](#qml-caret)). `text` stays as written, for tests and screen readers. \{name, rest, after\}; null none.
- `readonly property int caretSide: …`
- `readonly property font boldFont: …`: Its words selected: bold, in the family and size the page gave.
- `readonly property color ink: …`: The words' colour, the icon's when it is tinted.

### StyleCheckBox {#qml-stylecheckbox}

[`crates/sioul-app/qml/style/StyleCheckBox.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/style/StyleCheckBox.qml) · based on `T.CheckBox`

Every CheckBox of Sioul's windows ([WrapCheckBox.qml](#qml-wrapcheckbox)'s too): cpp/style.cpp gives this file wherever Qt would load the Basic style's own CheckBox.qml ([docs/qt-quick.md](qt-quick.md), "Sioul's overrides of the Basic style"). Basic's box as Qt 6.9 to 6.11 write it, with nothing newer than 6.9, but for its box's border: the theme's `edge`, as every field's, and with the keyboard's focus 2 points of its `focusEdge`. Its fill is the palette's `base`, the theme's `field`. Every size is Basic's.

**Properties**

- `readonly property var shownIn: control.Window.window`: The window's theme ([SioulWindow.qml](#qml-sioulwindow)); a window of Qt's own has none: the palette's colours then.
- `readonly property var sioulTheme: …`
- `readonly property var hints: Qt.styleHints`: High contrast, as the system asks it (Qt 6.10's style hints; never with an older Qt).
- `readonly property bool highContrast: …`

### StyleItemDelegate {#qml-styleitemdelegate}

[`crates/sioul-app/qml/style/StyleItemDelegate.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/style/StyleItemDelegate.qml) · based on `T.ItemDelegate`

Every ItemDelegate of Sioul's windows (a row of a list: a message, an event, a contact, a note, a task, a Porch row): cpp/style.cpp gives this file wherever Qt would load the Basic style's own ItemDelegate.qml ([docs/qt-quick.md](qt-quick.md), "Sioul's overrides of the Basic style"). Basic's row as Qt 6.9 to 6.11 write it, with nothing newer than 6.9, but for its focus.

Qt gives a row no focus at all (Qt.NoFocus): no list could be reached with the keyboard, and a screen reader never heard a row (accessibility pass 1, December 2026). Here Tab reaches each row (Qt.TabFocus: a click still leaves the focus where it was, as Qt's rows do, so that a combo box's list keeps its own). Up and Down go to the row above or below, Home and End to the first and the last, Page Up and Page Down a screen up or down, never round from the last to the first, never to a row hidden (a message folded in its conversation) or disabled, and the focus follows: in a ListView by its `currentIndex`, the view keeping the row in view; elsewhere (the Porch's sections, what is coming, rows laid by a Repeater inside a list's days) among the rows shown in the nearest Flickable around, the row's own buttons skipped (the recheck of 11 December 2026: on the Porch, Down stopped on a row's first button and went nowhere; on the Agenda the list took the key and lost the focus). At either end the focus stays where it is, so that the page never takes the key and loses it. Space activates the row (`clicked`), as every button. Enter and the menu key stay the page's (`Keys.onReturnPressed` on its rows).

**Properties**

- `readonly property bool keyedRow: true`: Sioul's row: what Up and Down move among (`rowsIn`).
- `readonly property var listedIn: …`: The ListView the row is a row of: its delegate's own root only; null in a Repeater, a column, or a row laid inside a delegate (the Agenda's days).

**Functions**

- `function moveTo(event, to)`: The focus to the row `to` names ("previous", "next", "first", "last", "pageUp", "pageDown"); none there, it stays. A key with a modifier, a key a field or a button inside the row left (a reply's box under a Porch row), and a list laid sideways are not the row's.
- `function reachable(row)`: A row one can go to: shown, enabled, taking the focus.
- `function inList(view, to)`: In a ListView: by index, from this row's, the view making a row not made yet.
- `function scrolls(item)`: Whether an item is a Flickable (a ScrollView's, a ListView): a list of its own.
- `function inColumn(to)`: Elsewhere: the rows shown in the nearest Flickable around this one (a ScrollView's, a list of days), else in the window, beside it (each overlapping its width: a column of rows, not the one beside), by where they are.
- `function rowsIn(item, into)`: Sioul's rows that can take the focus under `item`, a row's own content and the lists inside it (another Flickable's rows) left out.

### StyleRadioButton {#qml-styleradiobutton}

[`crates/sioul-app/qml/style/StyleRadioButton.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/style/StyleRadioButton.qml) · based on `T.RadioButton`

Every RadioButton of Sioul's windows: cpp/style.cpp gives this file wherever Qt would load the Basic style's own RadioButton.qml ([docs/qt-quick.md](qt-quick.md), "Sioul's overrides of the Basic style"). Basic's as Qt 6.9 to 6.11 write it, with nothing newer than 6.9, but for its circle's border: the theme's `edge`, and with the keyboard's focus 2 points of its `focusEdge`. Its fill is the palette's `base`, the theme's `field`. Every size is Basic's.

**Properties**

- `readonly property var shownIn: control.Window.window`: The window's theme ([SioulWindow.qml](#qml-sioulwindow)); a window of Qt's own has none: the palette's colours then.
- `readonly property var sioulTheme: …`
- `readonly property var hints: Qt.styleHints`: High contrast, as the system asks it (Qt 6.10's style hints; never with an older Qt).
- `readonly property bool highContrast: …`

### StyleSpinBox {#qml-stylespinbox}

[`crates/sioul-app/qml/style/StyleSpinBox.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/style/StyleSpinBox.qml) · based on `T.SpinBox`

Every SpinBox of Sioul's windows: cpp/style.cpp gives this file wherever Qt would load the Basic style's own SpinBox.qml ([docs/qt-quick.md](qt-quick.md), "Sioul's overrides of the Basic style"). Basic's as Qt 6.9 to 6.11 write it, with nothing newer than 6.9, but for its border and its menu: a number you type is a field, the palette's `base` (the theme's `field`) within the theme's `edge`, and with the focus 2 points of its `focusEdge`; the menu (cut, copy, paste) as [StyleTextField.qml](#qml-styletextfield)'s. Every size is Basic's.

**Properties**

- `readonly property var shownIn: control.Window.window`: The window's theme ([SioulWindow.qml](#qml-sioulwindow)); a window of Qt's own has none: the palette's colours then.
- `readonly property var sioulTheme: …`
- `readonly property var hints: Qt.styleHints`: High contrast, as the system asks it (Qt 6.10's style hints; never with an older Qt).
- `readonly property bool highContrast: …`

### StyleTextArea {#qml-styletextarea}

[`crates/sioul-app/qml/style/StyleTextArea.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/style/StyleTextArea.qml) · based on `T.TextArea`

Every TextArea of Sioul's windows: cpp/style.cpp gives this file wherever Qt would load the Basic style's own TextArea.qml ([docs/qt-quick.md](qt-quick.md), "Sioul's overrides of the Basic style"). Basic's text area as Qt 6.9 to 6.11 write it, with nothing newer than 6.9, but for its background and its menu. Basic draws a text area as bare words, with no ground and no border but in high contrast; here one you can type in is a field, as a TextField: the palette's `base` (the theme's `field`), a border in the theme's `edge`, and with the focus 2 points of its `focusEdge`. A read-only one (a text to select and copy) stays bare. A text area that brings its own background keeps it; every size is Basic's (the background has no size of its own). The menu (cut, copy, paste) as [StyleTextField.qml](#qml-styletextfield)'s.

**Properties**

- `readonly property var shownIn: control.Window.window`: The window's theme ([SioulWindow.qml](#qml-sioulwindow)); a window of Qt's own has none: the palette's colours then.
- `readonly property var sioulTheme: …`

### StyleTextField {#qml-styletextfield}

[`crates/sioul-app/qml/style/StyleTextField.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/style/StyleTextField.qml) · based on `T.TextField`

Every TextField of Sioul's windows: cpp/style.cpp gives this file wherever Qt would load the Basic style's own TextField.qml ([docs/qt-quick.md](qt-quick.md), "Sioul's overrides of the Basic style"). Basic's field as Qt 6.9 to 6.11 write it, with nothing newer than 6.9, but for its border and its menu. The border is the theme's firmer `edge` at rest; with the focus, 2 points of its `focusEdge`, the accent's hue at 3:1 or more against the border at rest and the fill. The fill is the palette's `base`, which [SioulWindow.qml](#qml-sioulwindow) gives the theme's `field`. Cut, Copy, Paste and Select all come on a right click or a long press ([FieldMenu.qml](#qml-fieldmenu), by the window's theme): made at the first request, then kept; a window without Sioul's theme has none. Every size is Basic's.

**Properties**

- `readonly property var shownIn: control.Window.window`: The window's theme ([SioulWindow.qml](#qml-sioulwindow)); a window of Qt's own has none: the palette's colours then.
- `readonly property var sioulTheme: …`

### Tabs {#qml-tabs}

[`crates/sioul-app/qml/Tabs.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/Tabs.qml) · based on `Control`

A row of tabs: the one way a page switches between its views (Settings' sections, Tasks' views, Accounts, Money, the Agenda's views, Time's period; [docs/qt-quick.md](qt-quick.md), "Tabs"). Drawn as tabs, never as buttons: a thin rule under the whole row; the tab shown marked by a thick accent line under it and strong words; the others in muted words, darker with a fine line under the pointer; no fill. Not Qt's TabButton, whose Basic look fills the tabs not chosen with the accent under Sioul's palette.

It spans the width it is given, less what a page keeps at its end (`rightPadding`, for a ⚙). Each tab takes an equal share while every name fits in one; else each takes its name's width and the room left is shared among them, their padding narrowed before the row scrolls. When the names are wider than the row even so, it scrolls sideways (a finger, the wheel), and says so: the side that has more fades out, the tab at that edge shows cut, never whole, and on a computer a chevron there brings the next tab into view. The tab shown is kept in sight. The names are measured in the font the row has now: a font changed later is measured again.

The keyboard's focus is on the tab shown: Tab reaches it, Left and Right choose the tab before or after (around the ends), Home and End the first and the last, and the focus follows. Screen readers hear a list of page tabs named `name`, each tab by its words, the one shown checked and selected. Each tab is named `<objectName>:<id>` ("moneyTabs:overview"; "tab:&lt;id>" without one), for tests.

**Required properties (whoever makes it must give them)**

- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).

**Properties**

- `property var model: []`: The tabs, in order: \{ id, text \}. `text` is fixed words (a translation), or made plain (Theme.plain).
- `property string current: ""`: The id of the tab shown.
- `property string name: ""`: What the row switches, for screen readers: the page's name.
- `property color ground: tabs.theme.background`: What lies behind the row, which its cut edges fade into: the page's ground.
- `readonly property int sidePadding: tabs.theme.compact ? 10 : 14`: Each tab's room on either side of its name: narrower on a phone; at least `leastPadding` before the row scrolls (as many names in sight as a row of buttons had).
- `readonly property int leastPadding: 6`
- `readonly property int shownIndex: …`
- `readonly property var wordWidths: …`: Each name's width at its strongest (the tab shown is bold): the row never moves as you choose. `metrics.font` is read so that the names are measured again when the font changes: a call to advanceWidth() alone is read once, in the font of then (62a86f5f).
- `readonly property var naturals: …`
- `readonly property real naturalTotal: …`
- `readonly property var leasts: …`: The names at their least padding: what a row too narrow for their room shows.
- `readonly property real leastTotal: …`
- `readonly property real share: …`
- `readonly property string fit: …`: "equal": every name fits in an equal share; "spread": each its name's width and an equal part of what is left; "tight": the same at the least padding; "scroll": the names are wider than the row even so, which scrolls, at the least padding.
- `readonly property var widths: …`
- `readonly property bool scrolls: tabs.fit === "scroll"`: Whether the row scrolls sideways: the names do not fit.
- `readonly property bool moreBefore: tabs.scrolls && strip.contentX > 1`: More tabs out of sight before the first one shown whole, or after the last.
- `readonly property bool moreAfter: …`
- `readonly property bool chevrons: …`: A chevron at each end that has more: on a computer (a finger swipes).
- `readonly property int chevronWidth: 28`
- `readonly property alias strip: strip`: The row, for tests: how far it is scrolled, and its tabs.
- `readonly property alias tabRepeater: tabRepeater`

**Signals**

- `signal chosen(string id)`: A tab chosen (a click, a tap, an arrow key): its id. The page shows it, and sets `current`.

**Functions**

- `function peek(w: real): real`: How much of a neighbour shows, cut, beside a tab brought into view: past a chevron, short of whole.
- `function cutWidths(naturals: var, room: real): var`: The names' widths when they scroll, each widened alike so that the row's edge, at its start, falls in the middle of a tab: a tab whole at the edge would say the row ends there. `room`: the row's width up to its chevron.
- `function step(by: int)`: The tab before (-1) or after (1) the one shown, around the ends.
- `function startOf(index: int): real`: Where tab `index` starts in the row: from the widths, not from the row's items, which are laid out only before the next frame (a width just changed has not moved them yet).
- `function bring(index: int)`: Tab `index` brought whole into view, its neighbour on the side it came from shown cut.
- `function scrollOn(side: int)`: A chevron: the first tab out of view on that side (-1 before, 1 after) brought into it.
- `function focusInside(): bool`: Whether the keyboard's focus is on one of the tabs (it follows the tab shown).
- `function reveal()`: The tab shown brought into view.

**Inline components (used inside this file)**

- `component Chevron: AbstractButton`: On a computer, a chevron at each end that has more: the next tab out of view brought into it. Made only where they may show (a row that scrolls, not under a finger).

### ThingActions {#qml-thingactions}

[`crates/sioul-app/qml/ThingActions.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/ThingActions.qml) · based on `Flow`

The buttons every card ends with: something new tied to it, a tie to something that exists, and its ties as a chain ([ChainPage.qml](#qml-chainpage); Ctrl+G). Right click in a list offers the same. As wide as the layout it sits in, they go on to a second line when that is narrower than the three side by side (Notes' column beside the note, 260 points): a row of them would set the column's least width, and everything in it would pass its edge.

**Required properties (whoever makes it must give them)**

- `required property var sioul`: Sioul's backend (backend.rs): its words in your language and what it does.
- `required property var theme`: The window's colours, sizes and fonts ([Theme.qml](#qml-theme)).
- `required property var window`: The main window ([main.qml](#qml-main)), which opens what is asked of it. Its "Link to…" chooser ties the thing open to another.

**Properties**

- `property var source: null`: The thing open: \{uri, kind, key, title, start, name, address\}.

**Functions**

- `function told()`: The thing shown with these buttons: the one Ctrl+G opens the ties of.

### TimeDrag {#qml-timedrag}

[`crates/sioul-app/qml/TimeDrag.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/TimeDrag.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

What a hand does on a vertical timeline, said once for the three of them (Health's day and week, the agenda's day and week, the Tasks page's day): one set of handlers over the whole timeline, which finds nothing itself and asks its timeline what lies under the pointer. A timeline opens no slower for its blocks: none of them carries a handler of its own.

With a mouse or a touchpad: a press and a drag moves (`started`, `moved`, `released`); a click is a tap; a right click asks for the menu. With a finger: a plain swipe scrolls the timeline, as before; a long press is `held`, and the timeline says whether it picks something up (`pickUp`): then the finger drags it, the timeline holding still, and lifting the finger without moving asks for the menu, as a long press always did. Dragging near the top or the bottom of the view scrolls it. A finger pressed on a grip the timeline shows (`gripAt`: a chosen block's edges) takes it at once, without a long press. A tap is said once: the second tap of a double one is `doubleTapped` alone. Nothing moves but under the hand: the timeline draws where the thing would go, and changes it only when it is let go.

**Required properties (whoever makes it must give them)**

- `required property Flickable flick`: The timeline's view: still while a finger drags, scrolled at its edges.

**Properties**

- `property int cursorShape: Qt.ArrowCursor`: The pointer's look where it hovers, and while it drags (the timeline says).
- `property int dragCursor: Qt.ClosedHandCursor`: The pointer's look while it drags.
- `property real holdSeconds: 0.45`: A finger held this long picks up (seconds); it goes once moved this far (pixels).
- `property real threshold: 10`: A press goes once moved this far, in pixels.
- `readonly property bool dragging: area.going`: Picked up by a finger, or dragged with a mouse.
- `readonly property bool holding: area.armed`: A finger held: the timeline picked something up and the finger has it.
- `property var gripAt: null`: Whether a finger pressed at `position` takes a grip at once (the timeline says); null: none.
- `property real lastTap: 0`: A tap, or the second of two within the system's double-click time and a few points of each other: `tapped` for the first, `doubleTapped` alone for the second (the window's clock, never the events' counts).
- `property point lastTapAt: Qt.point(-100, -100)`
- `readonly property var hints: Qt.styleHints`: The system's double-click time (`QStyleHints`), as the person set it.
- `property bool armed: false`: A finger's long press picked something up (`pickUp`).
- `property bool going: false`: A drag under way.
- `property bool menuOnRelease: false`: Let go without moving after `pickUp(true)`: the menu is asked.
- `property point pressed: Qt.point(0, 0)`: Where the press began, in the timeline.
- `property point pressedScene: Qt.point(0, 0)`: Where the press began, on the screen.
- `property point lastScene: Qt.point(0, 0)`: Where the pointer was last, on the screen: the view may scroll under a still hand.
- `property real sideRoom: 0`: Left of the day columns (past the hours' gutter, `sideRoom`) or near the right edge, with more days that way: how far the view goes sideways this tick; 0 when it does not.

**Signals**

- `signal hovered(point position)`: The pointer over the timeline, in this item's coordinates; off it: (-1, -1).
- `signal tapped(point position, point scenePosition)`: A tap or a click, where it was in the timeline and on the screen.
- `signal doubleTapped(point position)`: A double click or a double tap.
- `signal menuAsked(point position, point scenePosition)`: A right click; a long press let go without moving, after `pickUp(true)`.
- `signal held(point position, point scenePosition)`: A finger held still: call `pickUp` to take what is under it.
- `signal gripped(point position)`: A finger pressed on a grip (`gripAt`): call `pickUp` to take it.
- `signal started(point position)`: A drag begins at `position` (where it was pressed), goes on, ends.
- `signal moved(point position)`: Where a drag is now, in the timeline.
- `signal released(point position)`: A drag let go: the timeline changes the thing now.
- `signal canceled`: Picked up or dragged, then not dropped (a long press let go in place, the grab taken away): nothing changes.

**Functions**

- `function tap(position, scenePosition)`
- `function pickUp(menuOnRelease)`: A finger's long press took something: the finger drags it now. With `menuOnRelease`, let go without moving it asks for the menu.
- `function finish(position, dropped)`: The hand let go: dropped where it is, or nothing (a long press let go in place, a grab taken away).
- `function follow(scene)`: The pointer at `scene`, on the screen: the drag goes there, and the view scrolls near its top or bottom, and near its sides when its days go on sideways (a phone's week).
- `function sideStep(inView)`

### WrapCheckBox {#qml-wrapcheckbox}

[`crates/sioul-app/qml/WrapCheckBox.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/WrapCheckBox.qml) · based on [`CheckBox`](https://doc.qt.io/qt-6/qml-qtquick-controls-checkbox.html)

A check box whose sentence wraps. In a layout, an item that does not fill the width keeps its own width, and the layout is then at least that wide: one long sentence (in French, on a phone) laid a whole settings panel wider than the screen. Give it Layout.fillWidth (or a width) where it sits.

## On Android

The phone's versions of two files, in `qml/android/`. Android has no Qt WebEngine and no Qt PDF: the phone's build takes these in place of the files of the same names (crates/sioul-app/build.rs).

### PdfView (Android) {#qml-android-pdfview}

[`crates/sioul-app/qml/android/PdfView.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/android/PdfView.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

A PDF of the notes folder, on Android: Qt PDF has no Android version, so nothing is shown here; the page's "Open with…" hands the PDF to the reader Android has for it. Same name and same properties as [qml/PdfView.qml](#qml-pdfview), every one of them: QML refuses a whole page that gives this view a property it lacks, and on the phone alone (from 3 to 26 November 2026 the Notes page gave it `sioul`, `theme` and `window`, which it did not declare, and the phone's Notes page showed nothing at all). tst_pdf.qml holds both files to the same properties; tst_androidset.qml makes the pages from the phone's own set of files.

**Required properties (whoever makes it must give them)**

- `required property url source`

**Properties**

- `property var sioul: null`: Given by the pages as to [qml/PdfView.qml](#qml-pdfview), which uses them; unused here.
- `property var theme: null`
- `property var window: null`
- `property var openExternally: url => Qt.openUrlExternally(url)`
- `property real zoom: 1`
- `property var asked: null`
- `readonly property var document: null`: No document nor pages here: nothing is drawn.
- `readonly property var pages: null`

### SitesPage (Android) {#qml-android-sitespage}

[`crates/sioul-app/qml/android/SitesPage.qml`](https://github.com/aurelienpierre/sioul/blob/main/crates/sioul-app/qml/android/SitesPage.qml) · based on [`Item`](https://doc.qt.io/qt-6/qml-qtquick-item.html)

The Sites page on Android. The computer's list, menu and forms ([SitesList.qml](#qml-siteslist), [SiteMenu.qml](#qml-sitemenu), [SiteEditDialog.qml](#qml-siteeditdialog), [SiteAddDialog.qml](#qml-siteadddialog)): a site added from the usual sites or by hand, changed, removed, its type and what it is for, the filter, the order, each site's icon and news. Qt WebEngine has no Android version: a site opens in a screen of Sioul's own around the system's web view (SiteScreen.java), or in the browser where this device's web view cannot carry it; each line says which, and why (siteview.rs). Same name and same calls as the computer's page, as far as the window uses them (open, clickNotice, openSettings, sites, menuId, siteMenu, presetsMenu, filterMenu).

**Required properties (whoever makes it must give them)**

- `required property var sioul`
- `required property var theme`
- `required property var window`

**Properties**

- `property var sites: []`
- `property string problem: ""`: What went wrong last, said above the list.
- `property string menuId: ""`: The site the menu acts on: the one long-pressed.
- `readonly property var menuSite: …`
- `readonly property int menuIndex: …`
- `property alias siteMenu: siteMenu`
- `property alias presetsMenu: list.presetsMenu`
- `property alias filterMenu: list.filterMenu`
- `property alias laterShown: list.laterShown`
- `property var outside: address => Qt.openUrlExternally(address)`: The browser, given an address (a test stands one in).
- `readonly property var look: …`

**Functions**

- `function reload()`
- `function open(id)`: A site asked for, by its line, a link, the Porch or a notice: in Sioul's own screen, over the window, or in the browser (siteview.rs decides). Its news is seen either way. The screen's bar takes Sioul's colours.
- `function clickNotice(id, key)`: A site's notice clicked: its web notice is a computer's; the site alone opens here.
- `function openSettings(open, key)`: This page has no ⚙ on Android: calmer colours are a computer's, and the vault's fill is in each site's screen (SiteScreen.java, [SiteFill.qml](#qml-sitefill)).
