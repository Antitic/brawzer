#include <UI/Qt/Brawzer/Brawzer.h>
#include <UI/Qt/Brawzer/Tor.h>
#include <UI/Qt/ChromeStyle.h>
#include <UI/Qt/Tab.h>
#include <UI/Qt/TabBar.h>
#include <UI/Qt/Theme.h>

#include <QAbstractButton>
#include <QApplication>
#include <QActionGroup>
#include <QContextMenuEvent>
#include <QCursor>
#include <QInputDialog>
#include <QMenu>
#include <QMessageBox>
#include <QPainter>
#include <QPainterPath>
#include <QPushButton>
#include <QRandomGenerator>
#include <QTimer>

#include <cmath>

namespace Brawzer {

using namespace Ladybird;

namespace {

constexpr QColor ONION { 0x9d, 0x2f, 0x6b };
constexpr int FRAME_MS = 33;
constexpr int SLEEPS_AFTER_FRAMES = 25'000 / FRAME_MS;

class Eye final : public QAbstractButton {
public:
    explicit Eye(QWidget& parent)
        : QAbstractButton(&parent)
    {
        setObjectName(QStringLiteral("BrawzerEye"));
        setFocusPolicy(Qt::TabFocus);
        setFixedHeight(28);
        QObject::connect(this, &QAbstractButton::clicked, this, [] {
            auto& tor = Tor::the();
            if (tor.state() == Tor::State::Off)
                tor.connect_to_network();
            else
                tor.disconnect_from_network();
        });
        Tor::the().observe(this, [this] { tor_changed(); });
        tor_changed();
        QObject::connect(&m_timer, &QTimer::timeout, this, [this] { animate(); });
    }

private:
    virtual QSize sizeHint() const override { return { 40 + fontMetrics().horizontalAdvance(text()) + 8, 28 }; }
    virtual void showEvent(QShowEvent*) override { m_timer.start(FRAME_MS); }
    virtual void hideEvent(QHideEvent*) override { m_timer.stop(); }

    void tor_changed()
    {
        auto& tor = Tor::the();
        switch (tor.state()) {
        case Tor::State::Off:
            setText(QStringLiteral("Sans Tor"));
            break;
        case Tor::State::Connecting:
            setText(QStringLiteral("Tor %1 %").arg(tor.progress()));
            break;
        case Tor::State::On:
            setText(QStringLiteral("Via Tor"));
            break;
        case Tor::State::Cut:
            setText(QStringLiteral("Tor coupé"));
            break;
        }
        setToolTip(tor.protects() ? QStringLiteral("Tout passe par Tor. Recharge un onglet pour que le site te voie arriver par Tor.") : QStringLiteral("Activer Tor"));
        setAccessibleName(text());
        if (tor.take_needs_reload()) {
            for (auto* widget : QApplication::topLevelWidgets()) {
                if (auto* browser = qobject_cast<BrowserWindow*>(widget))
                    browser->for_each_tab([](auto& tab) { tab.view().reload(); });
            }
        }
        updateGeometry();
        update();
    }

    void animate()
    {
        auto state = Tor::the().state();
        auto cursor = QCursor::pos();
        m_idle_frames = cursor == m_last_cursor ? m_idle_frames + 1 : 0;
        m_last_cursor = cursor;

        double goal = 1;
        if (state == Tor::State::On || state == Tor::State::Cut)
            goal = 0;
        else if (state == Tor::State::Connecting)
            goal = 1 - (Tor::the().progress() / 125.0);
        else if (m_blink_frames > 0)
            goal = 0;
        else if (m_idle_frames > SLEEPS_AFTER_FRAMES)
            goal = 0.45;

        if (m_blink_frames > 0)
            --m_blink_frames;
        else if (QRandomGenerator::global()->bounded(210) == 0)
            m_blink_frames = 4;

        auto open = m_open + ((goal - m_open) * 0.38);
        if (std::abs(goal - open) < 0.01)
            open = goal;

        auto delta = QPointF(mapFromGlobal(cursor)) - QPointF(18, 14);
        auto distance = std::hypot(delta.x(), delta.y());
        auto reach = std::min(1.0, distance / 260);
        auto target = distance > 0 ? QPointF(delta.x() / distance * 5 * reach, delta.y() / distance * 2.5 * reach) : QPointF();
        auto look = m_look + ((target - m_look) * 0.3);

        // Rien ne bouge la plupart du temps, donc rien n'est redessiné.
        if (open == m_open && (look - m_look).manhattanLength() < 0.03)
            return;
        m_open = open;
        m_look = look;
        update();
    }

    // La couleur du site ouvert, prise dans son icône.
    QColor site_color()
    {
        auto* browser = qobject_cast<BrowserWindow*>(window());
        if (!browser)
            return QColor(0x55, 0x55, 0x55);
        auto* tabs = browser->tab_widget().tab_bar();
        auto icon = tabs->tabIcon(tabs->currentIndex());
        if (icon.cacheKey() == m_icon_key)
            return m_site_color;
        m_icon_key = icon.cacheKey();
        m_site_color = QColor(0x55, 0x55, 0x55);

        auto image = icon.pixmap(16, 16).toImage().convertToFormat(QImage::Format_ARGB32);
        double red = 0, green = 0, blue = 0, total = 0;
        for (int y = 0; y < image.height(); ++y) {
            for (int x = 0; x < image.width(); ++x) {
                auto color = image.pixelColor(x, y);
                auto weight = color.alphaF() * color.hsvSaturationF() * color.valueF();
                red += color.redF() * weight;
                green += color.greenF() * weight;
                blue += color.blueF() * weight;
                total += weight;
            }
        }
        if (total > 4)
            m_site_color = QColor::fromRgbF(red / total, green / total, blue / total);
        return m_site_color;
    }

    virtual void paintEvent(QPaintEvent*) override
    {
        auto palette = Theme::chrome_palette(*this);
        auto state = Tor::the().state();
        QPainter painter(this);
        painter.setRenderHint(QPainter::Antialiasing);

        auto background = Tor::the().protects() ? ONION : ChromeStyle::chrome_surface_hover(palette);
        if (Tor::the().protects() || underMouse() || hasFocus()) {
            painter.setPen(Qt::NoPen);
            painter.setBrush(background);
            painter.drawRoundedRect(rect(), height() / 2.0, height() / 2.0);
        }
        auto ink = Tor::the().protects() ? QColor(Qt::white) : ChromeStyle::chrome_text(palette);

        painter.save();
        painter.translate(18, 14);
        // Fermé, l'œil devient une paupière qui sourit vers le bas.
        auto top = -15 * m_open + 7 * (1 - m_open);
        auto bottom = 15 * m_open + 7 * (1 - m_open);
        QPainterPath outline;
        outline.moveTo(-12, 0);
        outline.quadTo(0, top, 12, 0);
        outline.quadTo(0, bottom, -12, 0);
        if (m_open > 0.06) {
            painter.fillPath(outline, Qt::white);
            painter.save();
            painter.setClipPath(outline);
            painter.setPen(Qt::NoPen);
            painter.setBrush(state == Tor::State::Connecting ? ONION : site_color());
            painter.drawEllipse(m_look, 5, 5);
            painter.setBrush(QColor(0x11, 0x11, 0x11));
            painter.drawEllipse(m_look, 2.4, 2.4);
            painter.setBrush(Qt::white);
            painter.drawEllipse(m_look + QPointF(1.5, -1.5), 1, 1);
            painter.restore();
        }
        painter.setPen(QPen(ink, 1.8, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
        painter.setBrush(Qt::NoBrush);
        painter.drawPath(outline);
        if (m_open < 0.15) {
            for (int x : { -6, 0, 6 })
                painter.drawLine(QPointF(x, 5 - (std::abs(x) / 6.0)), QPointF(x * 1.25, 8 - (std::abs(x) / 6.0)));
        }
        painter.restore();

        painter.setPen(ink);
        painter.drawText(rect().adjusted(36, 0, 0, 0), Qt::AlignVCenter | Qt::AlignLeft, text());
    }

    virtual void contextMenuEvent(QContextMenuEvent* event) override
    {
        auto& tor = Tor::the();
        QMenu menu(this);
        auto* group = new QActionGroup(&menu);
        for (auto const& [mode, label] : std::initializer_list<std::pair<char const*, char const*>> {
                 { "auto", "Automatique" },
                 { "obfs4", "Bridges obfs4" },
                 { "snowflake", "Bridges Snowflake" },
                 { "meek", "Bridges meek" },
                 { "custom", "Mes bridges (WebTunnel, obfs4…)" },
             }) {
            auto* action = menu.addAction(QString::fromUtf8(label));
            action->setCheckable(true);
            action->setChecked(tor.bridge_mode() == mode);
            action->setData(QString::fromUtf8(mode));
            group->addAction(action);
        }
        auto* chosen = menu.exec(event->globalPos());
        if (!chosen)
            return;
        auto mode = chosen->data().toString();
        if (mode == "custom") {
            bool accepted = false;
            auto text = QInputDialog::getMultiLineText(window(), QStringLiteral("Mes bridges"),
                QStringLiteral("Un bridge par ligne. Tu peux en demander sur bridges.torproject.org."), tor.custom_bridges().join('\n'), &accepted);
            if (!accepted)
                return;
            tor.set_custom_bridges(text.split('\n', Qt::SkipEmptyParts));
        }
        tor.set_bridge_mode(mode);
        if (tor.state() != Tor::State::Off)
            tor.connect_to_network();
    }

    QTimer m_timer;
    QPoint m_last_cursor;
    QPointF m_look;
    double m_open { 1 };
    int m_blink_frames { 0 };
    int m_idle_frames { 0 };
    qint64 m_icon_key { 0 };
    QColor m_site_color { 0x55, 0x55, 0x55 };
};

void ask_what_to_do_without_tor(QString const& reason)
{
    auto& tor = Tor::the();
    QMessageBox box(QApplication::activeWindow());
    box.setWindowTitle(QStringLiteral("brawzer"));
    if (!tor.protects()) {
        box.setText(reason);
        box.setInformativeText(QStringLiteral("La connexion est restée normale."));
        box.exec();
        return;
    }
    box.setText(reason);
    box.setInformativeText(QStringLiteral("Les pages sont bloquées : rien ne passe par ta connexion normale tant que tu n'as pas choisi."));
    auto* retry = box.addButton(QStringLiteral("Reconnecter Tor"), QMessageBox::AcceptRole);
    auto* leave = box.addButton(QStringLiteral("Continuer sans Tor"), QMessageBox::DestructiveRole);
    box.addButton(QStringLiteral("Rester bloqué"), QMessageBox::RejectRole);
    box.setDefaultButton(retry);
    box.exec();
    if (box.clickedButton() == retry)
        tor.connect_to_network();
    else if (box.clickedButton() == leave)
        tor.disconnect_from_network();
}

}

QWidget* eye_of(QWidget& toolbar)
{
    // Hors de la pile de Tor, qui a encore du ménage à finir quand il annonce la coupure.
    Tor::the().on_cut = [](QString const& reason) {
        QTimer::singleShot(0, qApp, [reason] { ask_what_to_do_without_tor(reason); });
    };
    static constexpr auto property = "BrawzerEye";
    if (auto* eye = toolbar.property(property).value<QWidget*>())
        return eye;
    auto* eye = new Eye(toolbar);
    toolbar.setProperty(property, QVariant::fromValue<QWidget*>(eye));
    QTimer::singleShot(0, eye, [] { Tor::the().resume(); });
    return eye;
}

}
