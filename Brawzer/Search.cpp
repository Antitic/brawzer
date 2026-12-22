#include <LibWebView/URL.h>
#include <UI/Qt/Application.h>
#include <UI/Qt/Brawzer/Brawzer.h>
#include <UI/Qt/ChromeStyle.h>
#include <UI/Qt/LocationEdit.h>
#include <UI/Qt/SuggestionProvider.h>
#include <UI/Qt/Tab.h>
#include <UI/Qt/Theme.h>

#include <QEvent>
#include <QPainter>
#include <QPointer>
#include <QVBoxLayout>

namespace Brawzer {

using namespace Ladybird;

namespace {

constexpr int WIDTH = 640;
constexpr int PADDING = 10;
constexpr int CORNER_RADIUS = 22;

// Une fenêtre à part, car la page est dessinée dans une surface native qui passe au-dessus des widgets de la fenêtre.
class Search final : public QWidget {
public:
    Search(BrowserWindow& window, BrowserWindow::TabLocation location)
        : QWidget(&window, Qt::Tool | Qt::FramelessWindowHint)
        , m_window(window)
        , m_location(location)
    {
        setAttribute(Qt::WA_DeleteOnClose);
        setAttribute(Qt::WA_TranslucentBackground);
        setWindowTitle(QStringLiteral("Nouvel onglet"));

        auto* layout = new QVBoxLayout(this);
        layout->setContentsMargins(PADDING, PADDING, PADDING, PADDING);
        layout->setSpacing(0);
        layout->setSizeConstraint(QLayout::SetMinAndMaxSize);

        m_edit = new LocationEdit(this, Ladybird::Application::settings(), make<SuggestionProvider>(window.is_private()));
        m_edit->setFixedWidth(WIDTH - (2 * PADDING));
        m_edit->setMinimumHeight(36);
        layout->addWidget(m_edit);

        auto* suggestions = new QWidget(this);
        auto* suggestions_layout = new QVBoxLayout(suggestions);
        suggestions_layout->setContentsMargins(0, PADDING, 0, 0);
        layout->addWidget(suggestions);
        m_edit->set_suggestions_host(suggestions);

        m_edit->on_navigation = [this](String input, Optional<URL::URL> fallback_url, WebView::OmniboxDestinationKind kind) {
            navigate(input, fallback_url, kind);
        };
        connect(m_edit, &LocationEdit::focus_return_requested, this, &QWidget::close);

        auto width = min(WIDTH, window.width() - 40);
        move(window.mapToGlobal(QPoint((window.width() - width) / 2, window.height() / 5)));
        show();
        activateWindow();
        m_edit->setFocus();
    }

private:
    void navigate(String const& input, Optional<URL::URL> const& fallback_url, WebView::OmniboxDestinationKind kind)
    {
        if (m_done || input.is_empty())
            return;
        auto url = kind == WebView::OmniboxDestinationKind::Search
            ? fallback_url
            : WebView::sanitize_url(input, Ladybird::Application::settings().search_engine_settings().engine);
        if (!url.has_value())
            return;
        m_done = true;

        // L'onglet vide est là pour ça : la recherche s'y ouvre plutôt que d'en laisser un derrière elle.
        auto* tab = m_window.current_tab();
        if (tab && tab->is_loaded() && tab->url() == WebView::Settings::default_new_tab_page_url())
            tab->navigate(*url);
        else
            m_window.new_tab_from_url(*url, Web::HTML::ActivateTab::Yes, m_location);
        close();
    }

    virtual bool event(QEvent* event) override
    {
        if (event->type() == QEvent::WindowDeactivate)
            close();
        return QWidget::event(event);
    }

    virtual void paintEvent(QPaintEvent*) override
    {
        auto palette = Theme::chrome_palette(*this);
        QPainter painter(this);
        painter.setRenderHint(QPainter::Antialiasing);
        painter.setPen(ChromeStyle::chrome_border(palette));
        painter.setBrush(ChromeStyle::chrome_surface(palette));
        painter.drawRoundedRect(QRectF(rect()).adjusted(0.5, 0.5, -0.5, -0.5), CORNER_RADIUS, CORNER_RADIUS);
    }

    BrowserWindow& m_window;
    BrowserWindow::TabLocation m_location;
    LocationEdit* m_edit { nullptr };
    bool m_done { false };
};

}

bool open_search(BrowserWindow& window, BrowserWindow::TabLocation location)
{
    static QPointer<Search> s_search;

    if (window.tab_count() == 0)
        return false;
    // Cmd+T une seconde fois referme la barre.
    if (s_search) {
        s_search->close();
        return true;
    }
    s_search = new Search(window, location);
    return true;
}

}
