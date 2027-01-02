// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

#include "textspacing.h"

#include <QTextBlock>
#include <QTextBlockFormat>
#include <QTextCursor>
#include <QTextDocument>

TextSpacing::TextSpacing(QObject *parent)
    : QObject(parent)
{
}

QQuickTextDocument *TextSpacing::document() const
{
    return m_document;
}

void TextSpacing::setDocument(QQuickTextDocument *document)
{
    if (m_document == document)
        return;
    if (m_document && m_document->textDocument())
        disconnect(m_document->textDocument(), nullptr, this, nullptr);
    m_document = document;
    if (m_document && m_document->textDocument())
        connect(m_document->textDocument(), &QTextDocument::contentsChanged, this, &TextSpacing::apply);
    apply();
    Q_EMIT documentChanged();
}

qreal TextSpacing::spacing() const
{
    return m_spacing;
}

void TextSpacing::setSpacing(qreal spacing)
{
    if (qFuzzyCompare(m_spacing, spacing))
        return;
    m_spacing = spacing;
    apply();
    Q_EMIT spacingChanged();
}

void TextSpacing::replace(QObject *field, int start, int end, const QString &text)
{
    Q_UNUSED(field)
    QTextDocument *document = m_document ? m_document->textDocument() : nullptr;
    if (!document)
        return;
    const int last = document->characterCount() - 1;
    QTextCursor cursor(document);
    // There before the step begins: Undo puts the cursor back where the step began.
    cursor.setPosition(qBound(0, start, last));
    cursor.beginEditBlock();
    cursor.setPosition(qBound(0, end, last), QTextCursor::KeepAnchor);
    cursor.insertText(text);
    cursor.endEditBlock();
}

QString TextSpacing::written(QObject *field, const QString &given) const
{
    Q_UNUSED(given)
    QQuickTextDocument *shown = field ? field->property("textDocument").value<QQuickTextDocument *>() : nullptr;
    QTextDocument *document = shown ? shown->textDocument() : nullptr;
    if (!document)
        return field ? field->property("text").toString() : QString();
    // As toPlainText, but for the no-break space (QTextDocument::toRawText's own words).
    QString text = document->toRawText();
    for (QChar &c : text) {
        switch (c.unicode()) {
        case 0xfdd0: // the start and the end of a frame
        case 0xfdd1:
        case QChar::ParagraphSeparator:
        case QChar::LineSeparator:
            c = QLatin1Char('\n');
            break;
        default:
            break;
        }
    }
    return text;
}

void TextSpacing::apply()
{
    if (m_applying || !m_document)
        return;
    QTextDocument *text = m_document->textDocument();
    if (!text)
        return;
    const qreal wanted = m_spacing * 100.0;
    m_applying = true;
    for (QTextBlock block = text->begin(); block.isValid(); block = block.next()) {
        const QTextBlockFormat current = block.blockFormat();
        if (current.lineHeightType() == QTextBlockFormat::ProportionalHeight && qFuzzyCompare(current.lineHeight(), wanted))
            continue;
        QTextBlockFormat format;
        format.setLineHeight(wanted, QTextBlockFormat::ProportionalHeight);
        QTextCursor cursor(block);
        cursor.mergeBlockFormat(format);
    }
    m_applying = false;
}
