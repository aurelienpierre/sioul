// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

// Text put on the system's clipboard, for Copy buttons (backend.rs,
// `copy_text`): Qt Quick has no clipboard of its own. Read back after, so
// that the window says "Copied." only when the clipboard holds it.
// And the formatted text another application put there, for the writing
// window's paste (lib.rs, `clipboard_html`), or the picture (`clipboard_picture`).

#include <QBuffer>
#include <QByteArray>
#include <QClipboard>
#include <QGuiApplication>
#include <QImage>
#include <QMimeData>
#include <QString>

#include <cstddef>

extern "C" bool sioul_copy_text(const char *text, std::size_t length)
{
    QClipboard *clipboard = QGuiApplication::clipboard();
    if (clipboard == nullptr)
        return false;
    const QString wanted = QString::fromUtf8(text, static_cast<qsizetype>(length));
    clipboard->setText(wanted);
    return clipboard->text() == wanted;
}

extern "C" void sioul_clipboard_html(std::size_t longest, void (*take)(void *, const char *, std::size_t), void *into)
{
    const QClipboard *clipboard = QGuiApplication::clipboard();
    const QMimeData *data = clipboard != nullptr ? clipboard->mimeData() : nullptr;
    if (data == nullptr || !data->hasHtml())
        return;
    const QString html = data->html();
    if (html.isEmpty() || static_cast<std::size_t>(html.size()) > longest)
        return;
    const QByteArray bytes = html.toUtf8();
    take(into, bytes.constData(), static_cast<std::size_t>(bytes.size()));
}

extern "C" void sioul_clipboard_picture(void (*take)(void *, const char *, std::size_t), void *into)
{
    const QClipboard *clipboard = QGuiApplication::clipboard();
    const QMimeData *data = clipboard != nullptr ? clipboard->mimeData() : nullptr;
    // A spreadsheet's cells come with their picture: their words are what is meant.
    if (data == nullptr || !data->hasImage() || !data->text().trimmed().isEmpty())
        return;
    // As the other application wrote it, where the system gives it so.
    for (const char *kind : {"image/png", "image/jpeg"}) {
        const QByteArray bytes = data->data(QString::fromLatin1(kind));
        if (!bytes.isEmpty()) {
            take(into, bytes.constData(), static_cast<std::size_t>(bytes.size()));
            return;
        }
    }
    const QImage image = qvariant_cast<QImage>(data->imageData());
    QByteArray bytes;
    QBuffer buffer(&bytes);
    if (image.isNull() || !buffer.open(QIODevice::WriteOnly) || !image.save(&buffer, "PNG", 80))
        return;
    take(into, bytes.constData(), static_cast<std::size_t>(bytes.size()));
}
