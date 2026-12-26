// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Text and images, made ready as the window starts. Sioul Symbols comes first
// in line after the text's own font for the few symbols Sioul writes (→ ▸ ▾ ✓),
// where Qt would otherwise look through the system's fonts for each
// (tools/make-symbols-font.py). Then, on a thread of its own, what Qt reads
// once before it draws text and images, while the QML engine reads the
// window's files, which the window waits for anyway: the list of the system's
// fonts (on a phone, a tenth of the start), and the image formats it can
// read, which Qt Quick asks for at the first icon, opening every image plugin
// of the system (KDE's, libheif's: 50 ms on a desktop).

#include <QByteArray>
#include <QChar>
#include <QColor>
#include <QFont>
#include <QFontDatabase>
#include <QGuiApplication>
#include <QImage>
#include <QImageReader>
#include <QPainter>
#include <QString>
#include <QStringList>
#include <QTextLayout>
#include <QtGlobal>

#include <cstring>
#include <thread>

extern "C" void sioul_warm_up()
{
    // Before the list of fonts is read: a font added afterwards has Qt read it all again.
    if (QFontDatabase::addApplicationFont(QStringLiteral(":/sioul/fonts/SioulSymbols.ttf")) != -1)
        QFontDatabase::addApplicationFallbackFontFamily(QChar::Script_Common, QStringLiteral("Sioul Symbols"));
    std::thread([] {
        QFontDatabase::families();
        QImageReader::supportedImageFormats();
    }).detach();
}

// The window's font, one of the two Sioul carries (Settings ▸ Display ▸ « Police »,
// `reading.face`; lib.rs `add_face`): its files (`files`, one name per line, in the
// window's resources: fonts/fonts.qrc) added to the fonts the window may draw in. At the
// start (`again` false), before the warm-up's thread reads the fonts, as Sioul Symbols:
// nothing is asked of the fonts here, so their list is read once, on that thread. When
// the setting changes (`again` true), on the settings' writer's thread or the
// configuration's listener's, never the window's (QFontDatabase's functions are
// thread-safe): added only when the family is not known yet, then the list read again
// here, so that the window, told afterwards, finds the family ready. Returns, at the
// start, whether a file was added; when it changes, whether the family is now known.
extern "C" bool sioul_add_face(const char *family, const char *files, bool again)
{
    // No application, no fonts (a test of the window's code without one): Qt would abort.
    if (qGuiApp == nullptr)
        return false;
    const QString name = QString::fromUtf8(family);
    if (again && QFontDatabase::families().contains(name))
        return true;
    bool added = false;
    const QStringList names = QString::fromUtf8(files).split(QLatin1Char('\n'), Qt::SkipEmptyParts);
    for (const QString &file : names) {
        if (QFontDatabase::addApplicationFont(QStringLiteral(":/sioul/fonts/") + file) != -1)
            added = true;
    }
    return again ? QFontDatabase::families().contains(name) : added;
}

// Emoji in black and white (Settings ▸ Display, `reading.emoji`). Qt (6.9 and
// newer) finds emoji sequences in the text and draws them with a colour font
// alone: its emoji fonts must be colour ones (qfontdatabase.cpp, `colorFont`),
// so `setApplicationEmojiFontFamilies` with the black and white Noto Emoji was
// passed over and the system's colour font drew them all the same (a report of
// 17 December 2026). In black and white, the program asks Qt not to look for
// emoji sequences (`QT_DISABLE_EMOJI_SEGMENTER`, set before the application is
// made: lib.rs, `emoji_before_application`), and here the bundled Noto Emoji
// comes last, after Sioul Symbols, among the fonts asked for a character the text's
// own font lacks: every emoji, in every text of the window, is drawn from it,
// sequences too (its own ligatures: families, flags, keycaps). In colour, the
// bundled font leaves that list. Writes the fonts then asked for such
// characters, one per line, into `families` (at most `size` bytes with the
// closing nul), and returns their length. On the window's thread, the
// application made, before the window's first text.
extern "C" int sioul_emoji_font(bool mono, char *families, int size)
{
    // The bundled font's family, as its file names it (tests/icons.rs checks it).
    QString bundled = QStringLiteral("Noto Emoji");
    QStringList fallbacks = QFontDatabase::applicationFallbackFontFamilies(QChar::Script_Common);
    fallbacks.removeAll(bundled);
    if (mono) {
        const int id = QFontDatabase::addApplicationFont(QStringLiteral(":/sioul/fonts/NotoEmoji-Regular.ttf"));
        const QStringList added = id == -1 ? QStringList() : QFontDatabase::applicationFontFamilies(id);
        if (!added.isEmpty())
            bundled = added.first();
        // Last, whenever it is called: Qt's own `add…` puts a family first, and Sioul
        // Symbols draws the window's symbols (→ ▸ ✓), never the emoji font's look of them.
        fallbacks.append(bundled);
    }
    QFontDatabase::setApplicationFallbackFontFamilies(QChar::Script_Common, fallbacks);
    // One text laid out now: Qt reads QT_DISABLE_EMOJI_SEGMENTER once, at the first text it
    // lays out (checked against Qt 6.11.2, review 5, R5-5), so that lib.rs may take it out
    // of the environment of the programs Sioul starts once this returns.
    {
        QTextLayout once(QStringLiteral("a"));
        once.beginLayout();
        once.createLine();
        once.endLayout();
    }
    const QByteArray said = QFontDatabase::applicationFallbackFontFamilies(QChar::Script_Common).join(QLatin1Char('\n')).toUtf8();
    if (families == nullptr || size <= 0)
        return int(said.size());
    const int length = int(qMin<qsizetype>(said.size(), size - 1));
    std::memcpy(families, said.constData(), size_t(length));
    families[length] = '\0';
    return length;
}

// For the test of the bundled fonts (tests/icons.rs): `text` (UTF-8) drawn
// black on white at 48 pixels, as the window draws text, and the strongest
// saturation of its pixels (HSV, 0 to 255): 0 when nothing of it is in colour.
static QImage sioul_text_drawn(const char *text)
{
    QImage image(1200, 120, QImage::Format_ARGB32);
    image.fill(Qt::white);
    {
        QPainter painter(&image);
        QFont font = painter.font();
        font.setPixelSize(48);
        // Grey edges only: a screen's coloured subpixel edges are not colour in the text.
        font.setStyleStrategy(QFont::NoSubpixelAntialias);
        painter.setFont(font);
        painter.setPen(Qt::black);
        painter.drawText(image.rect(), Qt::AlignLeft | Qt::AlignVCenter, QString::fromUtf8(text));
    }
    return image;
}

extern "C" int sioul_text_saturation(const char *text)
{
    const QImage image = sioul_text_drawn(text);
    int most = 0;
    for (int y = 0; y < image.height(); ++y) {
        const QRgb *line = reinterpret_cast<const QRgb *>(image.constScanLine(y));
        for (int x = 0; x < image.width(); ++x)
            most = qMax(most, QColor::fromRgb(line[x]).hsvSaturation());
    }
    return most;
}

// A variable Sioul sets for Qt alone (lib.rs `emoji_before_application`), through Qt's own
// qputenv: on Windows Qt reads the C runtime's copy of the environment, which Rust's
// set_var (the system's block alone) never reaches, and qunsetenv removes from that copy.
extern "C" void sioul_setenv(const char *name, const char *value)
{
    qputenv(name, QByteArray(value));
}

// A variable Sioul set for Qt alone, taken out once read (lib.rs `forget_own_environment`):
// under Qt's environment lock, which its own readers (qgetenv) take too.
extern "C" void sioul_unsetenv(const char *name)
{
    qunsetenv(name);
}

// For the same test: how many pixels of `text`, drawn as above, are not the white
// they were drawn on: 0 when nothing was drawn at all (no font, blanks), which
// would make a saturation of 0 mean nothing (review 5, R5-7).
extern "C" int sioul_text_ink(const char *text)
{
    const QImage image = sioul_text_drawn(text);
    int ink = 0;
    for (int y = 0; y < image.height(); ++y) {
        const QRgb *line = reinterpret_cast<const QRgb *>(image.constScanLine(y));
        for (int x = 0; x < image.width(); ++x)
            ink += (line[x] & 0xffffff) != 0xffffff ? 1 : 0;
    }
    return ink;
}
