// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Builds the QML module: the Rust object behind the window, and the pages.
//! Needs Qt 6's development files, Qt Declarative included (docs/building.md).

use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    // The Rust read alone, nothing linked (clippy on GitHub, docs/building.md):
    // no C++, no page, and Qt's own modules are not needed.
    println!("cargo::rerun-if-env-changed=SIOUL_RUST_ALONE");
    if std::env::var_os("SIOUL_RUST_ALONE").is_some_and(|on| !on.is_empty()) {
        return;
    }
    windows_details();
    through_ccache();
    qml_as_bytecode();
    // Android has no Qt WebEngine and no Qt PDF: the pages made of them have
    // Android versions of the same names in qml/android/ (the module's qmldir
    // finds them there). Elsewhere Qt WebEngine is not linked either: the
    // Sites page's import loads it (cpp/webengine.cpp).
    let android = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android");
    let pages = [
        "qml/main.qml",
        "qml/PorchPage.qml",
        "qml/MailPage.qml",
        "qml/Reader.qml",
        // A card's value: selectable, its copy button and its menu of copies by kind.
        "qml/CopyText.qml",
        "qml/CertificateDetails.qml",
        // One person a message names: a CopyText of the kind "person".
        "qml/PersonText.qml",
        // The recipients, the first ones and "+N" that opens them all.
        "qml/PeopleLine.qml",
        // Whom a task is assigned to: its people, and a field that adds one.
        "qml/AssigneesRow.qml",
        "qml/Compose.qml",
        "qml/Commands.qml",
        "qml/CommandPalette.qml",
        "qml/ComposeWindow.qml",
        "qml/BudgetsPage.qml",
        "qml/AccountsPage.qml",
        "qml/GoogleMail.qml",
        "qml/MicrosoftMail.qml",
        "qml/Panel.qml",
        "qml/WrapButton.qml",
        "qml/WrapCheckBox.qml",
        "qml/WrapRadioButton.qml",
        "qml/WrapSwitch.qml",
        "qml/PlainComboBox.qml",
        "qml/PlaceHere.qml",
        "qml/PlaceMark.qml",
        "qml/SafeDialog.qml",
        "qml/SafePopup.qml",
        "qml/StorageMove.qml",
        "qml/StoreGateWindow.qml",
        "qml/WaysBack.qml",
        "qml/RecoveryCode.qml",
        "qml/StorePage.qml",
        "qml/Icon.qml",
        "qml/Caret.qml",
        "qml/ActionButton.qml",
        "qml/ActionFolds.qml",
        "qml/ActsOff.qml",
        "qml/BackFrame.qml",
        "qml/WindowKeys.qml",
        "qml/RailButton.qml",
        "qml/PlaceSigns.qml",
        "qml/Places.qml",
        "qml/PlaceOrder.qml",
        "qml/AddressField.qml",
        "qml/AgendaPage.qml",
        "qml/AgendaFilter.qml",
        "qml/AgendasSetup.qml",
        "qml/AgendaCard.qml",
        "qml/RemovalCard.qml",
        "qml/RemovedCopies.qml",
        "qml/RemoveButton.qml",
        "qml/PopupGround.qml",
        "qml/BackButton.qml",
        // What did not reach its server, item by item, and each line's card with its ways out.
        "qml/RefusedLog.qml",
        // What does not work and needs fixing (Settings ▸ Problems), and its text to read and copy.
        "qml/IssuesTab.qml",
        "qml/KeysTab.qml",
        "qml/IssueText.qml",
        "qml/RefusedCard.qml",
        "qml/ChildrenEvents.qml",
        "qml/TaskListsSetup.qml",
        "qml/SubscribeForm.qml",
        "qml/VacationsCalendars.qml",
        "qml/LinkLine.qml",
        "qml/AvailabilitySetup.qml",
        "qml/AvailabilityChooser.qml",
        "qml/WhoDoesWhat.qml",
        "qml/ConflictMatrix.qml",
        "qml/ContactsPage.qml",
        "qml/ContactBlock.qml",
        "qml/ContactDuplicates.qml",
        "qml/ContactSelection.qml",
        "qml/ContactImport.qml",
        "qml/AddressBooksSetup.qml",
        "qml/ContactBatches.qml",
        "qml/DateField.qml",
        "qml/Later.qml",
        "qml/EventDialog.qml",
        "qml/CalendarFileDialog.qml",
        "qml/ItemRow.qml",
        "qml/SpanLine.qml",
        "qml/MailOpener.qml",
        "qml/NoticeOpener.qml",
        "qml/ThingOpener.qml",
        "qml/TextsDoor.qml",
        "qml/LinkTrail.qml",
        "qml/LinkBack.qml",
        "qml/DatedOpener.qml",
        "qml/SettingDoor.qml",
        "qml/PendingSettings.qml",
        "qml/WeekPlanning.qml",
        "qml/DayHead.qml",
        "qml/MoreChips.qml",
        "qml/TimeSpent.qml",
        "qml/AfterChooser.qml",
        "qml/DayPage.qml",
        "qml/PrepareSheet.qml",
        "qml/FindTime.qml",
        "qml/RotationForm.qml",
        "qml/Paths.qml",
        "qml/WhichTimes.qml",
        "qml/DoseMark.qml",
        "qml/CardHost.qml",
        "qml/CardFrame.qml",
        "qml/CardClose.qml",
        // A card's notes read or written in the same place (the light cards).
        "qml/CardNotes.qml",
        "qml/MarkdownField.qml",
        "qml/MarkdownBar.qml",
        "qml/MarkdownActions.qml",
        // Put off…: the same menu on a task's card and on Now's (the light cards).
        "qml/PutOffMenu.qml",
        "qml/CardEdge.qml",
        "qml/DialogHead.qml",
        "qml/TagChip.qml",
        "qml/TagLookEditor.qml",
        "qml/TagLookDialog.qml",
        "qml/TagLooksSettings.qml", "qml/EnvelopesSettings.qml",
        "qml/TagField.qml",
        "qml/TagsDialog.qml",
        "qml/EventCard.qml",
        "qml/ThingCard.qml",
        // Its pills' editors: its time, its place, its guests.
        "qml/EventWhenEditor.qml",
        "qml/EventPlaceEditor.qml",
        "qml/EventGuests.qml",
        "qml/Directions.qml",
        "qml/EventMenu.qml",
        "qml/NeedCard.qml",
        "qml/DoseCard.qml",
        "qml/NeedMenu.qml",
        "qml/HadAt.qml",
        "qml/CookForm.qml",
        "qml/DatedCard.qml",
        "qml/CallCard.qml",
        "qml/TextCard.qml",
        "qml/LetterDatesForm.qml",
        "qml/LetterRecordForm.qml",
        "qml/TimeDrag.qml",
        "qml/Clock.qml",
        "qml/TasksPage.qml",
        "qml/TaskRow.qml",
        "qml/TaskPanel.qml",
        "qml/Pill.qml",
        // A domain's mark in its colours, in a domain's pill (card-unity).
        "qml/AreaMark.qml",
        // The pills and headings every card shares (card-unity): a domain's, self-care or chore, a detail's heading.
        "qml/AreaPill.qml",
        "qml/MeaningPill.qml",
        "qml/DetailHead.qml",
        "qml/CardBar.qml",
        "qml/CardTitle.qml",
        "qml/CategoryPicker.qml",
        // A thing's categories as pills, with the one picker (card-unity step 6).
        "qml/CategoryPills.qml",
        // A card's pills in one order, the task's and the event's (card-unity §3.3).
        "qml/CardPills.qml",
        "qml/TaskTimeline.qml",
        "qml/AgendaList.qml",
        "qml/BatchBar.qml",
        "qml/CostTiles.qml",
        "qml/FeltRatings.qml",
        "qml/HowWasIt.qml",
        "qml/CaptureField.qml",
        "qml/RelatedList.qml",
        "qml/FocusPanel.qml",
        "qml/FocusWindow.qml",
        "qml/NotesPage.qml",
        "qml/NoteOutline.qml",
        // The folder tree: its lines, the tree itself (Notes, Mail, Bookmarks, Letters), its dialog and its drop-down.
        "qml/FolderNodes.qml",
        "qml/FolderTree.qml",
        "qml/TreeDialog.qml",
        "qml/TreeDrop.qml",
        // The views' one head (docs/qt-quick.md, rule 14) and its parts; the trees' scroll bar.
        "qml/ViewHead.qml",
        "qml/FilterDrop.qml",
        "qml/PassedDrop.qml",
        "qml/SortDrop.qml",
        "qml/AreaDrop.qml",
        "qml/FilterIcons.qml",
        "qml/MoreCriteria.qml",
        "qml/ListSelection.qml",
        "qml/TreeScrollBar.qml",
        "qml/Theme.qml",
        "qml/FieldMenu.qml",
        "qml/EditingShortcut.qml",
        "qml/Asked.qml",
        "qml/SioulWindow.qml",
        "qml/SettingsPanel.qml",
        "qml/SettingsButton.qml",
        "qml/SettingRow.qml",
        "qml/SpamFilter.qml",
        "qml/LeaveSpam.qml",
        "qml/ForgedBanner.qml",
        "qml/StandingControl.qml",
        "qml/RowSign.qml",
        "qml/WholeTip.qml",
        "qml/TrustShield.qml",
        "qml/UsurpedFolder.qml",
        "qml/MailFilters.qml",
        "qml/AttentionGrid.qml",
        "qml/ExceptionCard.qml",
        "qml/LevelMark.qml",
        "qml/ReachesTab.qml",
        "qml/WordsTab.qml",
        "qml/PersonSheet.qml",
        "qml/SenderCard.qml",
        "qml/SenderButton.qml",
        "qml/PhoneCard.qml",
        "qml/Fold.qml",
        "qml/Link.qml",
        "qml/DropDown.qml",
        "qml/DialogFoot.qml",
        "qml/PageHead.qml",
        "qml/CallsLine.qml",
        "qml/AllowList.qml",
        "qml/RestrictedCard.qml",
        // Settings ▸ Extensions (docs/extensions.md); a credentials sign-in form on every device, a sign-in web page on a computer;
        // an extension's log behind its Details….
        "qml/ExtensionsTab.qml",
        "qml/ExtensionSignIn.qml",
        "qml/ExtensionLog.qml",
        "qml/SignInWindow.qml",
        "qml/SignInSite.qml",
        "qml/MoveDialog.qml",
        "qml/MailSearch.qml",
        "qml/AreaFilter.qml",
        "qml/AreaSwitches.qml",
        "qml/TopicFilter.qml",
        "qml/TopicMenu.qml",
        "qml/TopicsSettings.qml",
        "qml/AddMenu.qml",
        "qml/ThingActions.qml",
        "qml/LinkPicker.qml",
        "qml/ProjectsPage.qml",
        "qml/ProjectMail.qml",
        "qml/HandOver.qml",
        "qml/ProjectCloseDialog.qml",
        "qml/TimePage.qml",
        "qml/BudgetDetail.qml",
        "qml/BalanceChart.qml",
        "qml/AgentsKept.qml",
        "qml/AheadChart.qml",
        "qml/ComingSection.qml",
        "qml/MovementActions.qml",
        "qml/MovementsTab.qml",
        "qml/MoneyOverview.qml",
        "qml/MoneyBudgets.qml",
        "qml/MoneyMailTab.qml",
        // Money ▸ Invoices: the list, the editor, its dialogs; client profiles; Settings ▸ Invoices.
        "qml/InvoicesTab.qml",
        "qml/ExternalInvoicePane.qml",
        "qml/InvoiceEditor.qml",
        "qml/InvoicePaidDialog.qml",
        // Where invoices marked for health go, asked once at the first one printed.
        "qml/CareFolderAsk.qml",
        "qml/InvoiceCreditDialog.qml",
        "qml/InvoiceDepositDialog.qml",
        "qml/InvoiceSettings.qml",
        "qml/ContactMap.qml",
        "qml/OpeningHours.qml",
        "qml/OpeningHoursForm.qml",
        "qml/OpeningHoursLookup.qml",
        "qml/JourneyEditor.qml",
        "qml/PlaceSearchDialog.qml",
        "qml/HoursLinks.qml",
        "qml/MapsElsewhere.qml",
        "qml/SitesPage.qml",
        "qml/SitesWeb.qml",
        "qml/SiteDownloads.qml",
        "qml/DownloadCard.qml",
        "qml/DoneDialog.qml",
        "qml/DayReview.qml",
        "qml/DayReviewLine.qml",
        "qml/PdfView.qml",
        "qml/AudioPlayer.qml",
        "qml/MemoRecorder.qml",
        "qml/ConfirmDialog.qml",
        "qml/HealthPage.qml",
        "qml/WeatherApplet.qml",
        // The air's level beside each hour of the weather.
        "qml/SoundsApplet.qml",
        "qml/NoisePlayer.qml",
        "qml/WebAuthDialog.qml",
        "qml/NewMenu.qml",
        "qml/NewTypes.qml",
        "qml/ParametersPage.qml",
        "qml/Avatar.qml",
        "qml/Face.qml",
        "qml/LineDialog.qml",
        "qml/TimeExport.qml",
        "qml/SharePanel.qml",
        "qml/DevicesTab.qml",
        "qml/DeviceGrid.qml",
        "qml/RemovalAsked.qml",
        "qml/ShareActs.qml",
        "qml/JoinPanel.qml",
        "qml/PapersPage.qml",
        // Supplies: the page, a supply's block on its side card, a task's lines of supplies, what a task done used.
        "qml/SuppliesPage.qml",
        "qml/SuppliesTable.qml",
        "qml/BoxesRead.qml",
        "qml/ScannedCode.qml",
        // Clients (docs/clients.md): the page, a client's own, the forms of a record and of a note, the templates.
        "qml/ClientsPage.qml",
        "qml/ClientFile.qml",
        "qml/ClientRowDialog.qml",
        "qml/ClientNoteDialog.qml",
        "qml/ClientPicker.qml",
        "qml/HealthMark.qml",
        "qml/ClientTemplates.qml",
        "qml/ClientProtections.qml",
        "qml/ClientsCount.qml",
        // Bookmarks (docs/bookmarks.md): the page, Sioul's view of a web page (a computer's; a phone's own file gives it to the browser), the card and the capture bar.
        "qml/BookmarksPage.qml",
        "qml/BookmarkView.qml",
        "qml/BookmarkBlock.qml",
        "qml/CaptureBar.qml",
        "qml/SupplyBlock.qml",
        "qml/BoxWhich.qml",
        // "Read a code": a barcode or a QR code from the camera (a phone) or an image (CodeReader, cpp/codereader.h).
        "qml/CodeScan.qml",
        "qml/CodeCamera.qml",
        "qml/SupplyLines.qml",
        "qml/NeedLines.qml",
        "qml/PayLines.qml",
        "qml/SuppliesUsed.qml",
        // A route that makes a task of each message: its form.
        // The Rules page (docs/rules.md): the page, its table, its editor, a value's control, a
        // declared thing's drop-down, the presets offered when adding.
        "qml/RulesPage.qml",
        "qml/RulesTab.qml",
        "qml/RuleEditor.qml",
        "qml/RulePresets.qml",
        "qml/RulesSection.qml",
        "qml/RuleValue.qml",
        "qml/RuleCombo.qml",
        "qml/Household.qml",
        "qml/PersonPage.qml",
        "qml/PersonBlock.qml",
        "qml/PhraseButton.qml",
        "qml/CallTaskCard.qml",
        "qml/ShowWords.qml",
        "qml/WrittenKit.qml",
        // PDF forms filled, and a signature drawn (docs/pdf-forms.md).
        "qml/PdfFormDialog.qml",
        "qml/SignaturePad.qml",
        "qml/SignatureForm.qml",
        "qml/PersonChooser.qml",
        // Whose an agenda is: its line in Agenda ⚙ and the forms that make a calendar; the form that makes one.
        "qml/WhoseFields.qml",
        "qml/NewAgendaForm.qml",
        // A new person's side card over the dialog or form that asked (« New person… », review 62 R62-6).
        "qml/NewPersonCard.qml",
        "qml/RoutinesDialog.qml",
        // The tab « Routines » of Tasks (chores-routines R5).
        "qml/RoutinesView.qml",
        // « Collectes »: the bins set up from the collection days (bins.rs).
        "qml/BinsForm.qml",
        "qml/RoutinePanel.qml",
        "qml/PlanRun.qml",
        "qml/FirstRun.qml",
        "qml/RoutinePlayer.qml",
        "qml/ContractsSection.qml",
        "qml/PasswordField.qml",
        "qml/SecurityKeyBand.qml",
        "qml/SioulMenu.qml",
        "qml/SitePopup.qml", "qml/SiteRefusal.qml", "qml/PresetPlaceMenu.qml", "qml/PresetGroupMenu.qml", "qml/BankAccountDialog.qml", "qml/BankRulesDialog.qml", "qml/ReserveDialog.qml",
        // The Sites page's list and menu: a computer's page and Android's alike (a site's fields on its side card).
        "qml/SitesList.qml",
        "qml/SiteRow.qml",
        "qml/SiteMenu.qml",
        "qml/LoginChooser.qml",
        "qml/VaultUnlock.qml",
        // A phone's site screen asking the window for a login (sitefill.rs).
        "qml/SiteFill.qml",
        // Bitwarden in Accounts: the password manager's card, which holds its form; "From Bitwarden…".
        "qml/VaultCard.qml",
        "qml/VaultFill.qml",
        "qml/VaultHeld.qml",
        "qml/AccountPassword.qml",
        "qml/AccountServers.qml",
        "qml/FolderBrowser.qml",
        "qml/FolderNeeded.qml",
        "qml/RestCover.qml",
        "qml/DoseTaken.qml",
        "qml/RecentsGuard.qml",
        "qml/DoubtLine.qml",
        "qml/Description.qml",
        "qml/BoxTap.qml",
        "qml/NeedsSection.qml",
        "qml/ForYouSettings.qml",
        "qml/ForYouMenu.qml",
        "qml/ForYouMove.qml",
        "qml/GesturesSection.qml",
        "qml/WayTime.qml",
        "qml/HealthSettings.qml",
        "qml/NeedDayForm.qml",
        "qml/MedicinesSection.qml",
        "qml/MedicineDialog.qml",
        "qml/PrescriptionDialog.qml",
        "qml/TakesEditor.qml",
        "qml/CommandText.qml",
        "qml/TimeField.qml",
        "qml/ClockField.qml",
        "qml/ClockWrong.qml",
        "qml/ZonePicker.qml",
        "qml/ShowMedicines.qml",
        "qml/SleepNoted.qml",
        "qml/StoppedCard.qml",
        "qml/CrashCard.qml",
        "qml/OfferCard.qml",
        "qml/AccessCard.qml",
        "qml/Interruption.qml",
        "qml/BankSection.qml",
        "qml/LettersSection.qml",
        "qml/LettersPage.qml",
        "qml/LetterEditor.qml",
        "qml/ChainPage.qml",
        "qml/ChainNode.qml",
        "qml/ChainBadge.qml",
        "qml/ChainOutline.qml",
        "qml/PauseCover.qml",
        "qml/PauseSetup.qml",
        // The bar's one door and its card « Maintenant », a list of lines.
        "qml/NowDoor.qml",
        "qml/NowCard.qml",
        "qml/SayRow.qml",
        // A pop-up of the status line, kept inside the window (the weather's, the sounds').
        "qml/LinePopup.qml",
        "qml/DndSetup.qml",
        "qml/AppNotesSetup.qml",
        "qml/CallsSection.qml",
        "qml/CallsSetup.qml",
        "qml/PhoneMessagesSection.qml",
        "qml/PhoneMessagesSetup.qml",
        // The Porch's notices: every section and every row alike.
        "qml/PorchSection.qml",
        "qml/NoticeRow.qml",
        // texts: SMS phase (b).
        "qml/TextsPage.qml",
        "qml/TextsSending.qml",
        "qml/TextsSetup.qml",
        "qml/LineButton.qml",
        "qml/StatusLine.qml",
        // The last connections, from the line's sentence and Settings ▸ Problems.
        "qml/ConnectionsPopup.qml",
        "qml/AgentChangesPopup.qml",
        // Settings ▸ AI agents: every permission in words, and one of its words.
        "qml/AgentsTab.qml",
        "qml/AgentWord.qml",
        // The accounts that need the person: the warm dots on the places' button and on Accounts.
        "qml/AccountTrouble.qml",
        "qml/KeysHint.qml",
        // A form's rows and text entries, kept while one types in them.
        "qml/KeptRows.qml",
        "qml/RowKeeper.qml",
        "qml/FormField.qml",
        "qml/FormArea.qml",
        "qml/WordsKept.qml",
        // The typing ended before another thing is shown in the same place.
        "qml/TypingEnds.qml",
        "qml/TitleBar.qml",
        "qml/WindowEdges.qml",
        // One tab component for every view switcher; a page's column; a heading and a frame; a list's place.
        "qml/Tabs.qml",
        "qml/PageColumn.qml",
        "qml/ListPlace.qml",
        // A page's scroll kept between starts.
        "qml/KeptScroll.qml",
        // The pages made and let go after a while unseen.
        "qml/PageKeeper.qml",
        "qml/ManualButton.qml",
        "qml/ManualHeading.qml",
        "qml/ManualSheet.qml",
        "qml/Section.qml",
        "qml/BareButton.qml",
        // Sioul's overrides of the Basic style, which cpp/style.cpp gives in place of Basic's own.
        "qml/style/StyleButton.qml",
        "qml/style/StyleToolButton.qml",
        "qml/style/StyleTextField.qml",
        "qml/style/StyleTextArea.qml",
        "qml/style/StyleCheckBox.qml",
        "qml/style/StyleRadioButton.qml",
        "qml/style/StyleSpinBox.qml",
        "qml/style/StyleItemDelegate.qml",
        "qml/style/StyleToolTip.qml",
        // colour: the effect drawing a site in the screen's colours (docs/colour.md), on computers only, as the Sites page.
        "qml/ColourEffect.qml",
    ];
    // On one line: tools/qml-test.sh reads it, to make the phone's set of files for the
    // tests that name "qml-test: android" (each file of qml/android/ in place of its
    // namesake, which must declare the same properties: tst_pdf.qml, tst_androidset.qml).
    // The screen before the window (storegate.rs): a phone keeps its files as they are (no sealed store there yet), so it never shows.
    // A phone has one window, the main one (docs/android.md, "One window"; tst_onewindow.qml): a draft,
    // the focus session and a routine played show in it (Compose.qml, FocusPanel.qml, RoutinePanel.qml),
    // never in the windows a computer gives them.
    let desktop_only = ["qml/ComposeWindow.qml", "qml/FocusWindow.qml", "qml/RoutinePlayer.qml", "qml/SitesPage.qml", "qml/SitesWeb.qml", "qml/SiteDownloads.qml", "qml/SitePopup.qml", "qml/SiteRefusal.qml", "qml/WebAuthDialog.qml", "qml/PdfView.qml", "qml/SignInWindow.qml", "qml/SignInSite.qml", "qml/ColourEffect.qml", "qml/StoreGateWindow.qml", "qml/BookmarkView.qml"];
    // The system tray (qml-desktop/Tray.qml), on desktops only, in a folder of its own: the
    // phone's build reads qml/ for the modules to carry (android/CMakeLists.txt,
    // QT_QML_ROOT_PATH), and Qt.labs.platform would bring Qt Widgets along.
    let pages: Vec<&str> = if android {
        pages.into_iter().filter(|page| !desktop_only.contains(page)).chain(["qml/android/SitesPage.qml", "qml/android/PdfView.qml", "qml/android/BookmarkView.qml"]).collect()
    } else {
        pages.into_iter().chain(["qml-desktop/Tray.qml"]).collect()
    };
    // Line spacing for editable text, which Qt Quick does not offer; PDFs written; the window's
    // icon; text and images made ready at the start; whether the palette is dark, for the icons;
    // the clipboard, for Copy buttons; the sounds made as they play, through Qt's audio output;
    // Sioul's overrides of the Basic style (a flat button's outline, a field's fill).
    // Qt's messages heard for the crash log (src/crash.rs).
    // Barcodes and QR codes read for supplies, from an image or the camera (ZXing-C++, `zxing` below).
    let mut cpp = vec!["cpp/textspacing.h", "cpp/textspacing.cpp", "cpp/pdfwriter.h", "cpp/pdfwriter.cpp", "cpp/appicon.cpp", "cpp/warmup.cpp", "cpp/palette.cpp", "cpp/clipboard.cpp", "cpp/livesound.cpp", "cpp/style.cpp", "cpp/codereader.h", "cpp/codereader.cpp", "cpp/sourcetext.cpp", "cpp/crashlog.cpp"];
    if !android {
        cpp.push("cpp/webengine.cpp");
        // SIGTERM and its kin end Sioul as its window's close does.
        cpp.push("cpp/signals.cpp");
        // A widgets application, for the system tray's menu.
        cpp.push("cpp/application.cpp");
    }
    // colour: each screen's profile and the tables of the sites' colours (docs/colour.md).
    if !android {
        cpp.extend(["cpp/screencolours.h", "cpp/screencolours.cpp"]);
    }
    // The window's log file, on Windows (src/lib.rs, `windows_log`).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        cpp.push("cpp/windowslog.cpp");
    }
    // texts: pictures made small for a multimedia message, on computers (src/attach.rs).
    if !android {
        cpp.push("cpp/pictures.cpp");
    }
    let cpp = headers_beside_moc(&cpp);
    let builder = CxxQtBuilder::new_qml_module(QmlModule::new("com.aurelienpierre.sioul").depend("QtQuick").qml_files(pages))
        .files(["src/backend.rs", "src/desktop.rs", "src/storegate.rs", "src/pdfforms.rs"])
        .cpp_files(cpp)
        // The headers are all in cpp/. By default CXX-Qt looks for them in the
        // whole crate and watches each of its folders: one line changed in any
        // Rust file made the window's C++ and its pages again, then compiled
        // the whole crate anew. The files that matter are each watched by name.
        .crate_include_root(Some("cpp".into()))
        .qt_module("Quick")
        // The sounds made as they play (cpp/livesound.cpp).
        .qt_module("Multimedia");
    // MSVC reads a source file without a byte order mark in the system's
    // code page (Windows-1252 on the build machines), and qmlcachegen writes
    // the QML's strings into its C++ as UTF-8: the caret "▸" of a folded
    // section came out as "â–¸" in the Windows window (issue #5). `/utf-8`
    // reads every file of the window's C++ as what it is, qmlcachegen's
    // among them; GCC and Clang read UTF-8 already. cpp/sourcetext.cpp is
    // the proof the window's tests check (`sioul_app::source_text_kept`).
    let builder = if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        // SAFETY: one compiler option added to CXX-Qt's own builder; none of its settings changed.
        unsafe {
            builder.cc_builder(|cc| {
                cc.flag("/utf-8");
            })
        }
    } else {
        builder
    };
    // A trial's build: its QML read from a folder (cpp/style.cpp).
    let builder = if std::env::var_os("CARGO_FEATURE_QML_FROM_FOLDER").is_some() {
        // SAFETY: one definition added to CXX-Qt's own builder; none of its settings changed.
        unsafe {
            builder.cc_builder(|cc| {
                cc.define("SIOUL_QML_FROM_FOLDER", None);
            })
        }
    } else {
        builder
    };
    // Qt Widgets on computers only: Plasma's system tray makes its menu of widgets
    // (cpp/application.cpp). A phone has no tray, and its build never carries them.
    let builder = if android { builder } else { builder.qt_module("Widgets") };
    // colour: the sites' colours: their shader (tools/make-shaders.sh). colord, which says on
    // Linux which screen a profile belongs to, is read by Rust (sioul_sync::colord), never
    // through Qt's D-Bus (docs/colour.md).
    let builder = if android { builder } else { builder.qrc("shaders/shaders.qrc") };
    builder
        // The Breeze icons Sioul uses, for systems without them (tools/bundle-icons.py).
        .qrc("icons/icons.qrc")
        // Breeze's whole set, for the icons tags take (tools/bundle-tag-icons.py, docs/looks.md).
        .qrc("tag-icons/tags.qrc")
        // Sioul's own icon, for its windows (tools/make-icons.py).
        .qrc("app.qrc")
        // The symbols the system's fonts may lack (tools/make-symbols-font.py).
        .qrc("fonts/fonts.qrc")
        .build();
    // After the window's C++, so that the linker finds ZXing's symbols for cpp/codereader.cpp.
    zxing();
}

/// With `SIOUL_CCACHE` set, the window's C++ goes through ccache: the tests' and
/// the trials' builds on GitHub, which keep nothing else of Sioul's own crates
/// from one run to the next (docs/building.md, "The tests on GitHub"). Told to
/// the compilers this script calls and to no other, so that none of the crates
/// Sioul is made of compiles again for it.
fn through_ccache() {
    println!("cargo::rerun-if-env-changed=SIOUL_CCACHE");
    if std::env::var_os("SIOUL_CCACHE").is_none_or(|on| on.is_empty()) {
        return;
    }
    let target = std::env::var("TARGET").unwrap_or_default();
    for (kind, usual) in [("CC", "cc"), ("CXX", "c++")] {
        // Where the crate `cc` looks for a compiler, in its order.
        let names = [format!("{kind}_{target}"), format!("{kind}_{}", target.replace('-', "_")), kind.to_owned()];
        let (name, compiler) = names.into_iter().find_map(|name| std::env::var(&name).ok().map(|compiler| (name, compiler))).unwrap_or_else(|| (kind.to_owned(), usual.to_owned()));
        // SAFETY: this script has no other thread yet.
        unsafe { std::env::set_var(name, format!("ccache {compiler}")) };
    }
    // rcc writes each file's date into its C++: a checkout's, new at each run.
    // SAFETY: as above.
    unsafe { std::env::set_var("QT_RCC_SOURCE_DATE_OVERRIDE", "1") };
}

/// Outside a release (`opt-level` 3), the QML goes into the program as bytecode
/// alone, not as C++ too: qmlcachegen writes 90 MB of C++ from the pages, whose
/// compiling is most of the window's build, and a test or a trial of the window
/// needs none of it (Qt runs the bytecode, a little slower). CXX-Qt finds
/// qmlcachegen by asking qmake where Qt's tools are, and passes it no option of
/// ours: so qmake is asked through a script that answers with a folder of
/// links to those tools, where qmlcachegen is called with `--only-bytecode`.
/// Not on Windows, which has no such script; nothing changes there.
#[cfg(unix)]
fn qml_as_bytecode() {
    use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf, process::Command};
    if std::env::var("OPT_LEVEL").as_deref() == Ok("3") {
        return;
    }
    let ask = |qmake: &PathBuf, name: &str| {
        let answer = Command::new(qmake).args(["-query", name]).env_clear().output().ok().filter(|o| o.status.success())?;
        Some(PathBuf::from(String::from_utf8(answer.stdout).ok()?.trim()))
    };
    let asked = std::env::var_os("QMAKE").map(PathBuf::from);
    let on_path = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect::<Vec<_>>();
    let Some(qmake) = asked.or_else(|| ["qmake6", "qmake-qt6", "qmake"].iter().find_map(|name| on_path.iter().map(|dir| dir.join(name)).find(|p| p.is_file() && ask(p, "QT_VERSION").is_some_and(|v| v.to_string_lossy().starts_with("6."))))) else {
        return;
    };
    let Some(tools) = ["QT_HOST_LIBEXECS/get", "QT_HOST_LIBEXECS", "QT_INSTALL_LIBEXECS"].iter().find_map(|name| ask(&qmake, name).filter(|dir| dir.join("qmlcachegen").is_file())) else {
        return;
    };
    let ours = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR")).join("qt-tools");
    let _ = fs::remove_dir_all(&ours);
    fs::create_dir_all(&ours).expect("the tools' folder in OUT_DIR");
    for tool in fs::read_dir(&tools).expect("Qt's tools").flatten() {
        if tool.file_name() != "qmlcachegen" {
            std::os::unix::fs::symlink(tool.path(), ours.join(tool.file_name())).expect("a link to a tool of Qt's");
        }
    }
    let script = |name: &str, text: String| {
        let path = ours.join(name);
        fs::write(&path, text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        path
    };
    script("qmlcachegen", format!("#!/bin/sh\nexec '{}' --only-bytecode \"$@\"\n", tools.join("qmlcachegen").display()));
    let answering = script("sioul-qmake", format!("#!/bin/sh\ncase \"$1 $2\" in\n    \"-query QT_HOST_LIBEXECS\"*|\"-query QT_INSTALL_LIBEXECS\"*) echo '{}' ;;\n    *) exec '{}' \"$@\" ;;\nesac\n", ours.display(), qmake.display()));
    // SAFETY: the build script has one thread, and this is its first act.
    unsafe { std::env::set_var("QMAKE", answering) };
}

#[cfg(not(unix))]
fn qml_as_bytecode() {}

/// The window's C++ files, each header (moc reads it) copied into the build
/// folder beside moc's output first. moc includes the header it read by a
/// path relative to its own output (`../../../../../../../crates/sioul-app/cpp/textspacing.h`
/// from the build folder in the tree), which leads nowhere when the build
/// folder is elsewhere, or reached through a link (`CARGO_TARGET_DIR`, a
/// `target` link to another disk: TODO 5ah, 8 December 2026): the compiler
/// climbs the link's real folders. Copied under `OUT_DIR`, the header and
/// moc's output share a folder, and the relative path stays inside it. The
/// `.cpp` files still include the header of `cpp/` beside them: the same
/// text. A header copied only when it changed, so that a build in place
/// is not made again for nothing.
fn headers_beside_moc(files: &[&str]) -> Vec<std::path::PathBuf> {
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR")).join("cpp-headers");
    std::fs::create_dir_all(&out).expect("the headers' folder in OUT_DIR");
    files
        .iter()
        .map(|file| {
            let path = std::path::Path::new(file);
            if path.extension().is_none_or(|e| e != "h") {
                return path.to_path_buf();
            }
            println!("cargo::rerun-if-changed={file}");
            let text = std::fs::read(path).unwrap_or_else(|e| panic!("{file}: {e}"));
            let copy = out.join(path.file_name().expect("a header's name"));
            if std::fs::read(&copy).ok().as_deref() != Some(text.as_slice()) {
                std::fs::write(&copy, &text).unwrap_or_else(|e| panic!("{}: {e}", copy.display()));
                // At its header's time: written later than this script began, a file it
                // watches has it run again at the next build, for no change at all.
                let modified = std::fs::metadata(path).and_then(|m| m.modified()).unwrap_or_else(|e| panic!("{file}: {e}"));
                std::fs::File::options().write(true).open(&copy).and_then(|c| c.set_modified(modified)).unwrap_or_else(|e| panic!("{}: {e}", copy.display()));
            }
            copy
        })
        .collect()
}

/// ZXing-C++, the barcode and QR code reader (docs/supplies.md, "Codes"),
/// pinned at the release kept in third_party/zxing-cpp (tools/vendor-zxing.sh):
/// its readers alone, compiled here with the compiler that compiles the
/// window's C++, on every system and on Android, as a static library. No
/// CMake, no system package (Fedora's is 2.2, too old for its API).
fn zxing() {
    const ZXING_VERSION: &str = "3.2.1";
    let root = std::path::Path::new("../../third_party/zxing-cpp/src");
    println!("cargo::rerun-if-changed={}", root.display());
    let mut sources: Vec<std::path::PathBuf> = Vec::new();
    for dir in [".", "oned", "datamatrix", "qrcode"] {
        let mut found: Vec<std::path::PathBuf> = std::fs::read_dir(root.join(dir)).expect("third_party/zxing-cpp").flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "cpp")).collect();
        found.sort();
        sources.extend(found);
    }
    let version = std::fs::read_to_string(root.join("Version.h")).unwrap_or_default();
    assert!(version.contains(&format!("\"{ZXING_VERSION}\"")), "third_party/zxing-cpp is not ZXing-C++ {ZXING_VERSION}");
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    let mut cpp = cc::Build::new();
    cpp.cpp(true).std("c++20").include(root).files(&sources).define("ZXING_INTERNAL", None).warnings(false);
    if msvc {
        cpp.define("NOMINMAX", None).define("_CRT_SECURE_NO_WARNINGS", None).flag("/utf-8").flag("/EHsc");
    }
    // Its text conversions (libzueci), C, to UTF-8 only.
    let mut c = cc::Build::new();
    c.file(root.join("libzueci/zueci.c")).include(root).define("ZUECI_EMBED_NO_TO_ECI", None).warnings(false);
    // Optimized even in a debug build: decoding a camera's frames is its whole work.
    cpp.opt_level(2);
    c.opt_level(2);
    // ZXing first, then what it uses: a static library comes after those that need it.
    cpp.compile("sioul_zxing");
    c.compile("sioul_zueci");
}

/// On Windows, the program's own icon and its details, as Explorer shows them
/// in its properties (tools/make-icons.py makes the icon). Nothing elsewhere.
fn windows_details() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("../../packaging/windows/sioul.ico")
        .set("ProductName", "Sioul")
        .set("FileDescription", "Sioul, admin that adapts to you")
        .set("CompanyName", "Aurélien Pierre")
        .set("LegalCopyright", "Copyright © 2026 Aurélien Pierre. GPL-3.0-or-later.");
    resource.compile().expect("the program's Windows resources (icon, details)");
    println!("cargo::rerun-if-changed=../../packaging/windows/sioul.ico");
}
