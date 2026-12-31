// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

#include "pdfwriter.h"

#include <QBuffer>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QMarginsF>
#include <QPageLayout>
#include <QPageSize>
#include <QPdfWriter>
#include <QSaveFile>
#include <QTextDocument>

PdfWriter::PdfWriter(QObject *parent)
    : QObject(parent)
{
}

// `html` as a PDF's bytes; none when no page was made.
static QByteArray made(const QString &html, const QString &title)
{
    QBuffer buffer;
    if (!buffer.open(QIODevice::WriteOnly))
        return {};
    {
        QPdfWriter writer(&buffer);
        writer.setPageSize(QPageSize(QPageSize::A4));
        writer.setPageMargins(QMarginsF(18, 18, 18, 18), QPageLayout::Millimeter);
        writer.setResolution(300);
        writer.setTitle(title);
        writer.setCreator(QStringLiteral("Sioul"));
        QTextDocument document;
        document.setHtml(html);
        document.print(&writer);
    }
    return buffer.data().startsWith("%PDF-") ? buffer.data() : QByteArray();
}

QString PdfWriter::page(const QString &html, const QString &title) const
{
    return QString::fromLatin1(made(html, title).toBase64());
}

QString PdfWriter::write(const QString &html, const QString &path) const
{
    // No path (an address that names no file of this device) is a failure as any other, never "".
    if (path.trimmed().isEmpty())
        return QStringLiteral("?");
    const QFileInfo file(path);
    if (!QDir().mkpath(file.absolutePath()))
        return file.absolutePath();
    const QByteArray bytes = made(html, file.completeBaseName());
    if (bytes.isEmpty())
        return path;
    // Beside, then in its place: a file already there stays whole when the writing fails.
    QSaveFile out(path);
    // A folder that takes no new file but lets this one be written.
    out.setDirectWriteFallback(true);
    if (!out.open(QIODevice::WriteOnly) || out.write(bytes) != bytes.size() || !out.commit())
        return path;
    QFile there(path);
    return there.open(QIODevice::ReadOnly) && there.readAll() == bytes ? QString() : path;
}

// The same writing for a test of the program's own (tests/pdf.rs), without
// QML: `html` and `path` in UTF-8; 0 when the file was written.
extern "C" int sioul_pdf_write(const char *html, const char *path)
{
    return PdfWriter().write(QString::fromUtf8(html), QString::fromUtf8(path)).isEmpty() ? 0 : 1;
}
