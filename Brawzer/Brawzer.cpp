#include "Brawzer.h"
#include <LibWebView/URL.h>
#include <UI/Qt/BrowserWindow.h>
#include <QApplication>
#include <QKeyEvent>
#include <QLineEdit>

namespace Brawzer {

namespace {
class ZenSearch final : public QLineEdit {
public:
    ZenSearch(Ladybird::BrowserWindow& w)
        : QLineEdit(&w), m_window(w)
    {
        setPlaceholderText("Rechercher ou saisir une adresse");
        setStyleSheet("QLineEdit{background:#1b1b24;color:#eee;border:1px solid #7c5cff;border-radius:14px;padding:10px 16px;font-size:16px;}");
        connect(this, &QLineEdit::returnPressed, this, [this] {
            auto bytes = text().toUtf8();
            if (auto url = WebView::sanitize_url(StringView { bytes.constData(), static_cast<size_t>(bytes.size()) }); url.has_value())
                m_window.new_tab_from_url(*url, Web::HTML::ActivateTab::Yes, Ladybird::BrowserWindow::TabLocation::end());
            deleteLater();
        });
        int width = qMin(640, w.width() - 80);
        setGeometry((w.width() - width) / 2, w.height() / 4, width, 46);
        show();
        raise();
        setFocus();
    }
    void keyPressEvent(QKeyEvent* e) override
    {
        if (e->key() == Qt::Key_Escape) { deleteLater(); return; }
        QLineEdit::keyPressEvent(e);
    }
    void focusOutEvent(QFocusEvent* e) override { QLineEdit::focusOutEvent(e); deleteLater(); }

private:
    Ladybird::BrowserWindow& m_window;
};
}

bool open_zen_search(Ladybird::BrowserWindow& window)
{
    if (!window.tab_widget().vertical_tabs_collapsed())
        return false;
    new ZenSearch(window);
    return true;
}

}
