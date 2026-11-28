/*
 * Pont entre Brawzer (Rust) et le moteur Ladybird (C++). Voir brawzer_bridge.h.
 *
 * Chaque onglet de Brawzer est une BrawzerWebView : une vue sans fenêtre (comme celles
 * des tests de Ladybird) dont les images sont lues en mémoire et passées à Rust, qui les
 * dessine dans son interface.
 */

#include "brawzer_bridge.h"

#include <AK/HashMap.h>
#include <AK/LexicalPath.h>
#include <AK/NonnullOwnPtr.h>
#include <AK/Utf16String.h>
#include <LibCore/EventLoop.h>
#include <LibGfx/Bitmap.h>
#include <LibGfx/Cursor.h>
#include <LibGfx/SharedImageBuffer.h>
#include <LibGfx/SystemTheme.h>
#include <LibMain/Main.h>
#include <LibURL/Parser.h>
#include <LibURL/URL.h>
#include <LibWebCommon/Page/InputEvent.h>
#include <LibWebCommon/Page/QueuedInputEvent.h>
#include <LibWebView/Application.h>
#include <LibWebView/ContentBlocking.h>
#include <LibWebView/HeadlessWebView.h>
#include <LibWebView/PageBackingStores.h>
#include <LibWebView/Settings.h>
#include <LibWebView/URL.h>
#include <LibWebView/Utilities.h>

#include <atomic>
#include <mutex>

namespace {

BrzCallbacks s_callbacks {};
std::atomic<BrzView> s_next_view_id { 1 };
std::mutex s_loop_mutex;
RefPtr<Core::WeakEventLoopReference> s_loop;

class BrawzerApplication final : public WebView::Application {
    WEB_VIEW_APPLICATION(BrawzerApplication)

public:
    BrawzerApplication() = default;

private:
    // Brawzer est sa propre fenêtre : pas de coordination avec un autre processus Ladybird.
    virtual bool should_coordinate_browser_process() const override { return false; }
};

class BrawzerWebView;
HashMap<BrzView, NonnullOwnPtr<BrawzerWebView>>& views()
{
    static auto* map = new HashMap<BrzView, NonnullOwnPtr<BrawzerWebView>>;
    return *map;
}

Core::AnonymousBuffer& theme()
{
    static Core::AnonymousBuffer buffer;
    return buffer;
}

class BrawzerWebView final : public WebView::HeadlessWebView {
public:
    static NonnullOwnPtr<BrawzerWebView> create(BrzView id, Web::DevicePixelSize size, WebView::IsPrivate is_private)
    {
        auto view = adopt_own(*new BrawzerWebView(id, size, is_private));
        view->initialize_tab(Web::HTML::VisibilityState::Visible);
        // Les images doivent être lisibles depuis la mémoire pour être copiées vers Rust (la page doit exister).
        view->set_presents_from_cpu_memory(true);
        return view;
    }

    static NonnullOwnPtr<BrawzerWebView> create_for_traversable(BrzView id, BrawzerWebView& opener, WebView::CanonicalTraversable& traversable)
    {
        auto view = adopt_own(*new BrawzerWebView(id, opener.viewport_size(), opener.is_private()));
        view->initialize_tab(Web::HTML::VisibilityState::Visible, traversable);
        view->set_presents_from_cpu_memory(true);
        return view;
    }

    BrzView id() const { return m_id; }

    void resize(Web::DevicePixelSize size, double device_pixel_ratio)
    {
        m_device_pixel_ratio = device_pixel_ratio;
        reset_viewport_size(size);
    }

private:
    BrawzerWebView(BrzView id, Web::DevicePixelSize size, WebView::IsPrivate is_private)
        : HeadlessWebView(theme(), size, is_private)
        , m_id(id)
    {
        on_ready_to_paint = [this] { send_frame(); };

        on_favicon_change = [this](Optional<Gfx::Bitmap const&> bitmap) {
            if (!s_callbacks.favicon)
                return;
            if (!bitmap.has_value() || bitmap->width() <= 0 || bitmap->height() <= 0) {
                s_callbacks.favicon(s_callbacks.user, m_id, nullptr, 0, 0, 0);
                return;
            }
            s_callbacks.favicon(s_callbacks.user, m_id, bitmap->scanline_u8(0), bitmap->width(), bitmap->height(), static_cast<int32_t>(bitmap->pitch()));
        };
        on_title_change = [this](Utf16String const& title) {
            if (s_callbacks.title)
                s_callbacks.title(s_callbacks.user, m_id, title.to_byte_string().characters());
        };
        on_url_change = [this](URL::URL const& url) {
            if (s_callbacks.url)
                s_callbacks.url(s_callbacks.user, m_id, url.to_byte_string().characters());
        };
        on_load_start = [this] {
            m_blocked_reported = 0;
            if (s_callbacks.load_start)
                s_callbacks.load_start(s_callbacks.user, m_id);
        };
        on_load_finish = [this](URL::URL const& url) {
            if (s_callbacks.load_finish)
                s_callbacks.load_finish(s_callbacks.user, m_id, url.to_byte_string().characters());
        };
        on_content_blocking_change = [this](WebView::ContentBlockingSnapshot const& snapshot) {
            // Le relevé est cumulatif pour la page : on ne transmet que les nouveautés.
            auto const& resources = snapshot.blocked_resources;
            if (resources.size() < m_blocked_reported)
                m_blocked_reported = 0;
            for (size_t i = m_blocked_reported; i < resources.size(); ++i) {
                if (s_callbacks.blocked) {
                    auto host = resources[i].host.to_byte_string();
                    auto kind = resources[i].kind.to_byte_string();
                    s_callbacks.blocked(s_callbacks.user, m_id, host.characters(), kind.characters());
                }
            }
            m_blocked_reported = resources.size();
        };
        on_cursor_change = [this](Gfx::Cursor const& cursor) {
            if (!s_callbacks.cursor)
                return;
            int32_t kind = 3;
            if (auto const* standard = cursor.get_pointer<Gfx::StandardCursor>()) {
                switch (*standard) {
                case Gfx::StandardCursor::Arrow:
                    kind = 0;
                    break;
                case Gfx::StandardCursor::Hand:
                    kind = 1;
                    break;
                case Gfx::StandardCursor::IBeam:
                    kind = 2;
                    break;
                default:
                    break;
                }
            }
            s_callbacks.cursor(s_callbacks.user, m_id, kind);
        };
        on_web_content_crashed = [this](auto) {
            if (s_callbacks.crashed)
                s_callbacks.crashed(s_callbacks.user, m_id);
        };
        // Une page qui ouvre une fenêtre : la nouvelle vue devient un onglet de Brawzer.
        on_new_web_view = [this](auto, auto, WebView::CanonicalTraversable& traversable) {
            auto id = s_next_view_id.fetch_add(1);
            auto view = create_for_traversable(id, *this, traversable);
            auto handle = view->handle();
            views().set(id, move(view));
            if (s_callbacks.new_view)
                s_callbacks.new_view(s_callbacks.user, m_id, id);
            return handle;
        };
    }

    void send_frame()
    {
        if (!s_callbacks.frame)
            return;
        auto frame = backing_stores().displayed_frame();
        if (!frame.has_value() || !frame->shared_image_buffer)
            return;
        auto bitmap = frame->shared_image_buffer->bitmap_if_present();
        if (!bitmap)
            return;
        auto width = min(bitmap->width(), frame->size.width());
        auto height = min(bitmap->height(), frame->size.height());
        if (width <= 0 || height <= 0)
            return;
        s_callbacks.frame(s_callbacks.user, m_id, bitmap->scanline_u8(0), width, height, static_cast<int32_t>(bitmap->pitch()));
    }

    BrzView m_id;
    size_t m_blocked_reported { 0 };
};

BrawzerWebView* find_view(BrzView id)
{
    auto it = views().find(id);
    return it == views().end() ? nullptr : it->value.ptr();
}

// Confie une tâche à la boucle du moteur. Sans effet si le moteur est arrêté.
void post(Function<void()> task)
{
    std::lock_guard lock(s_loop_mutex);
    if (!s_loop)
        return;
    auto loop = s_loop->take();
    if (loop.is_alive())
        loop->deferred_invoke(move(task));
}

void with_view(BrzView id, Function<void(BrawzerWebView&)> action)
{
    post([id, action = move(action)] {
        if (auto* view = find_view(id))
            action(*view);
    });
}

ByteString copy(char const* text)
{
    return text ? ByteString(text) : ByteString {};
}

}

extern "C" {

int32_t brz_run(int32_t argc, char const* const* argv, BrzCallbacks const* callbacks)
{
    s_callbacks = *callbacks;

    Vector<StringView> strings;
    strings.append("brawzer"sv);
    for (int32_t i = 1; i < argc; ++i)
        strings.append(StringView { argv[i], strlen(argv[i]) });

    auto app_or_error = BrawzerApplication::create(Main::Arguments { .argc = argc, .argv = const_cast<char**>(argv), .strings = strings.span() });
    if (app_or_error.is_error()) {
        warnln("Brawzer : démarrage de Ladybird impossible : {}", app_or_error.error());
        return 1;
    }
    auto app = app_or_error.release_value();

    auto theme_path = LexicalPath::join(WebView::s_ladybird_resource_root, "themes"sv, "Dark.ini"sv);
    if (auto loaded = Gfx::load_system_theme(theme_path.string()); !loaded.is_error())
        theme() = loaded.release_value();

    {
        std::lock_guard lock(s_loop_mutex);
        s_loop = Core::EventLoop::current_weak();
    }
    if (s_callbacks.ready)
        s_callbacks.ready(s_callbacks.user);

    auto result = app->execute();

    {
        std::lock_guard lock(s_loop_mutex);
        s_loop = nullptr;
    }
    views().clear();
    return result.is_error() ? 1 : result.value();
}

void brz_quit(void)
{
    post([] { Core::EventLoop::current().quit(0); });
}

BrzView brz_view_create(int32_t width, int32_t height, int32_t is_private)
{
    auto id = s_next_view_id.fetch_add(1);
    post([id, width, height, is_private] {
        auto size = Web::DevicePixelSize { max(width, 1), max(height, 1) };
        views().set(id, BrawzerWebView::create(id, size, is_private ? WebView::IsPrivate::Yes : WebView::IsPrivate::No));
    });
    return id;
}

void brz_view_close(BrzView id)
{
    post([id] { views().remove(id); });
}

void brz_view_load(BrzView id, char const* url)
{
    with_view(id, [url = copy(url)](auto& view) {
        if (auto parsed = URL::Parser::basic_parse(url); parsed.has_value())
            view.load_from_browser_ui(*parsed);
    });
}

void brz_view_traverse_history(BrzView id, int32_t delta)
{
    with_view(id, [delta](auto& view) { view.traverse_the_history_by_delta(delta); });
}

void brz_view_reload(BrzView id)
{
    with_view(id, [](auto& view) { view.reload(); });
}

void brz_view_stop(BrzView id)
{
    with_view(id, [](auto& view) { view.stop_loading(); });
}

void brz_view_resize(BrzView id, int32_t width, int32_t height, double device_pixel_ratio)
{
    with_view(id, [width, height, device_pixel_ratio](auto& view) {
        view.resize({ max(width, 1), max(height, 1) }, device_pixel_ratio);
    });
}

void brz_view_set_visible(BrzView id, int32_t visible)
{
    with_view(id, [visible](auto& view) {
        view.set_system_visibility_state(visible ? Web::HTML::VisibilityState::Visible : Web::HTML::VisibilityState::Hidden);
    });
}

void brz_view_mouse(BrzView id, int32_t type, int32_t x, int32_t y, int32_t button, int32_t buttons, int32_t modifiers,
    double wheel_x, double wheel_y, int32_t click_count)
{
    with_view(id, [=](auto& view) {
        Web::MouseEvent event {
            .type = static_cast<Web::MouseEvent::Type>(type),
            .position = { x, y },
            .screen_position = { x, y },
            .button = static_cast<Web::UIEvents::MouseButton>(button),
            .buttons = static_cast<Web::UIEvents::MouseButton>(buttons),
            .modifiers = static_cast<Web::UIEvents::KeyModifier>(modifiers),
            .wheel_delta_x = wheel_x,
            .wheel_delta_y = wheel_y,
            .wheel_tick_120ths_x = Web::wheel_tick_120ths_from_pixel_delta(wheel_x, Web::WheelDeltaPrecision::Discrete),
            .wheel_tick_120ths_y = Web::wheel_tick_120ths_from_pixel_delta(wheel_y, Web::WheelDeltaPrecision::Discrete),
            .click_count = click_count,
        };
        view.enqueue_input_event(Web::InputEvent { move(event) });
    });
}

void brz_view_key(BrzView id, int32_t type, uint32_t key, uint32_t code_point, int32_t modifiers, int32_t repeat)
{
    with_view(id, [=](auto& view) {
        auto mods = static_cast<Web::UIEvents::KeyModifier>(modifiers);
        bool has_shortcut_modifier = (modifiers & (Web::UIEvents::Mod_Ctrl | Web::UIEvents::Mod_Alt | Web::UIEvents::Mod_Super)) != 0;
        Web::KeyEvent event {
            .type = type == 0 ? Web::KeyEvent::Type::KeyDown : Web::KeyEvent::Type::KeyUp,
            .key = static_cast<Web::UIEvents::KeyCode>(key),
            .modifiers = mods,
            .code_point = code_point,
            .repeat = repeat != 0,
            .should_insert_text = type == 0 && code_point != 0 && !has_shortcut_modifier,
        };
        view.enqueue_input_event(Web::InputEvent { move(event) });
    });
}

void brz_view_run_javascript(BrzView id, char const* script)
{
    with_view(id, [script = copy(script)](auto& view) {
        if (auto source = String::from_byte_string(script); !source.is_error())
            view.run_javascript(source.release_value());
    });
}

void brz_view_set_force_dark(BrzView id, int32_t enabled)
{
    with_view(id, [enabled](auto& view) { view.set_force_dark_enabled(enabled != 0); });
}

void brz_set_force_dark_default(int32_t enabled)
{
    post([enabled] {
        auto& settings = WebView::Application::settings();
        auto content = settings.content_settings();
        if (content.enable_force_dark == (enabled != 0))
            return;
        content.enable_force_dark = enabled != 0;
        settings.set_content_settings(move(content));
    });
}

void brz_set_content_blocker_for_site(char const* host, int32_t enabled)
{
    post([host = copy(host), enabled] {
        if (auto result = WebView::Application::settings().set_content_blocker_enabled_for_site(host, enabled != 0); result.is_error())
            warnln("Brawzer : réglage du bloqueur pour {} impossible : {}", host, result.error());
    });
}

}
