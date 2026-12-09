// Os componentes dos forms com as propriedades tipadas (frmX.componente.Propriedade).
// Gerado pela IDE do Aylis a cada "Gerar código": não edite.

#pragma once

#include <cstdio>
#include <cstdlib>
#include <memory>
#include <optional>
#include <sstream>
#include <string>
#include <vector>

#include "../aylis.hpp"

namespace aylis_components {

// Uma data do calendário (sem fuso).
struct LocalDate {
    int year = 0, month = 0, day = 0;
    static std::optional<LocalDate> parse(const std::string& s) {
        LocalDate d;
        if (std::sscanf(s.c_str(), "%d-%d-%d", &d.year, &d.month, &d.day) != 3) return std::nullopt;
        return d;
    }
    std::string to_string() const {
        char out[16];
        std::snprintf(out, sizeof out, "%04d-%02d-%02d", year, month, day);
        return out;
    }
};

// Uma hora do dia (sem fuso).
struct LocalTime {
    int hour = 0, minute = 0, second = 0;
    static std::optional<LocalTime> parse(const std::string& s) {
        LocalTime t;
        int n = std::sscanf(s.c_str(), "%d:%d:%d", &t.hour, &t.minute, &t.second);
        if (n < 2) return std::nullopt;
        return t;
    }
    std::string to_string() const {
        char out[16];
        if (second == 0)
            std::snprintf(out, sizeof out, "%02d:%02d", hour, minute);
        else
            std::snprintf(out, sizeof out, "%02d:%02d:%02d", hour, minute, second);
        return out;
    }
};

// O dia e a hora (sem fuso).
struct LocalDateTime {
    LocalDate date;
    LocalTime time;
    static std::optional<LocalDateTime> parse(const std::string& s) {
        auto at = s.find_first_of("T ");
        auto d = LocalDate::parse(s.substr(0, at));
        if (!d) return std::nullopt;
        auto t = at == std::string::npos ? std::optional<LocalTime>(LocalTime{}) : LocalTime::parse(s.substr(at + 1));
        return LocalDateTime{*d, t.value_or(LocalTime{})};
    }
    std::string to_string() const { return date.to_string() + "T" + time.to_string(); }
};

template <class T>
std::string text_of_(const std::optional<T>& v) { return v ? v->to_string() : std::string(); }

inline std::string trim_(const std::string& s) {
    auto a = s.find_first_not_of(' '), b = s.find_last_not_of(' ');
    return a == std::string::npos ? std::string() : s.substr(a, b - a + 1);
}

inline std::vector<std::string> list_of_(const aylis::Json& v) {
    std::vector<std::string> out;
    if (v.kind() == aylis::Json::Kind::Array) {
        for (const auto& x : v.items()) out.push_back(x.str());
        return out;
    }
    std::string s = v.str(), item;
    std::istringstream in(s);
    while (std::getline(in, item, ';')) {
        auto a = item.find_first_not_of(' '), b = item.find_last_not_of(' ');
        if (a != std::string::npos) out.push_back(item.substr(a, b - a + 1));
    }
    return out;
}

inline std::vector<double> numbers_of_(const aylis::Json& v) {
    std::vector<double> out;
    for (const auto& s : list_of_(v)) {
        char* end = nullptr;
        double d = std::strtod(s.c_str(), &end);
        if (end && *end == '\0') out.push_back(d);
    }
    return out;
}

inline std::vector<aylis::Color> colors_of_(const aylis::Json& v) {
    std::vector<aylis::Color> out;
    for (const auto& s : list_of_(v))
        if (!s.empty() && s[0] == '#') out.push_back(aylis::Color::hex(s));
    return out;
}

inline std::string join_(const std::vector<std::string>& v) {
    std::string out;
    for (size_t i = 0; i < v.size(); ++i) out += (i ? ";" : "") + v[i];
    return out;
}

inline std::string numbers_text_(const std::vector<double>& v) {
    std::string out;
    for (size_t i = 0; i < v.size(); ++i) {
        char n[32];
        std::snprintf(n, sizeof n, "%.15g", v[i]);
        out += (i ? ";" : "") + std::string(n);
    }
    return out;
}

inline std::string colors_text_(const std::vector<aylis::Color>& v) {
    std::string out;
    for (size_t i = 0; i < v.size(); ++i) out += (i ? ";" : "") + v[i].to_json();
    return out;
}

// O intervalo de datas (o `on_change` do DateRangePicker); vazio: sem a data.
struct DateRange {
    std::optional<LocalDate> start;
    std::optional<LocalDate> end;

    static DateRange from_text(const std::string& s) {
        DateRange r;
        auto i = s.find(';');
        r.start = LocalDate::parse(s.substr(0, i));
        if (i != std::string::npos) r.end = LocalDate::parse(s.substr(i + 1));
        return r;
    }
};

// O valor da tela como o enum (o primeiro, se não for um dos nomes).
template <class E, size_t N>
E enum_of_(const aylis::Json& v, const char* const (&names)[N]) {
    std::string s = v.str();
    for (size_t i = 0; i < N; ++i)
        if (s == names[i]) return static_cast<E>(i);
    return static_cast<E>(0);
}

template <class E, size_t N>
std::vector<E> enum_list_(const aylis::Json& v, const char* const (&names)[N]) {
    std::vector<E> out;
    for (const auto& x : v.items()) {
        std::string s = x.str();
        for (size_t i = 0; i < N; ++i)
            if (s == names[i]) out.push_back(static_cast<E>(i));
    }
    return out;
}

template <class E, size_t N>
aylis::Json enum_names_(const std::vector<E>& values, const char* const (&names)[N]) {
    std::vector<aylis::Json> out;
    for (E v : values) out.emplace_back(names[static_cast<int>(v)]);
    return aylis::Json::array(out);
}

// Os valores de um enum do acesso tipado.
enum class Align { None, Top, Bottom, Left, Right, MostTop, MostBottom, MostLeft, MostRight, Client, Contents, Center, VertCenter, HorzCenter, Horizontal, Vertical, Fit };
inline constexpr const char* Align_names[] = {"none", "top", "bottom", "left", "right", "most_top", "most_bottom", "most_left", "most_right", "client", "contents", "center", "vert_center", "horz_center", "horizontal", "vertical", "fit"};
inline const char* to_string(Align v) { return Align_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class Anchor { Left, Top, Right, Bottom };
inline constexpr const char* Anchor_names[] = {"left", "top", "right", "bottom"};
inline const char* to_string(Anchor v) { return Anchor_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class BlendMode { Normal, Multiply, Screen, Overlay, Darken, Lighten, ColorDodge, ColorBurn, HardLight, SoftLight, Difference, Exclusion, Hue, Saturation, Color, Luminosity };
inline constexpr const char* BlendMode_names[] = {"normal", "multiply", "screen", "overlay", "darken", "lighten", "color_dodge", "color_burn", "hard_light", "soft_light", "difference", "exclusion", "hue", "saturation", "color", "luminosity"};
inline const char* to_string(BlendMode v) { return BlendMode_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class BorderStyle { Sizeable, Single, None, Custom };
inline constexpr const char* BorderStyle_names[] = {"sizeable", "single", "none", "custom"};
inline const char* to_string(BorderStyle v) { return BorderStyle_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class ButtonStyle { Default, Accent, Danger, Elevated, Fab, FabExtended, Flat, Ghost, Glass, GlassProminent, Glossy, Icon, IconFilled, IconOutlined, IconTonal, Info, Link, Negative, Outline, Pill, Positive, Push, Reveal, Round, Rounded, Secondary, Success, Text, Tonal, Unelevated, Warning };
inline constexpr const char* ButtonStyle_names[] = {"", "accent", "danger", "elevated", "fab", "fab_extended", "flat", "ghost", "glass", "glass_prominent", "glossy", "icon", "icon_filled", "icon_outlined", "icon_tonal", "info", "link", "negative", "outline", "pill", "positive", "push", "reveal", "round", "rounded", "secondary", "success", "text", "tonal", "unelevated", "warning"};
inline const char* to_string(ButtonStyle v) { return ButtonStyle_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class CheckBoxStyle { Default, Round };
inline constexpr const char* CheckBoxStyle_names[] = {"", "round"};
inline const char* to_string(CheckBoxStyle v) { return CheckBoxStyle_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class CircleStyle { Default };
inline constexpr const char* CircleStyle_names[] = {""};
inline const char* to_string(CircleStyle v) { return CircleStyle_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class CloseAction { Hide, Free };
inline constexpr const char* CloseAction_names[] = {"hide", "free"};
inline const char* to_string(CloseAction v) { return CloseAction_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class ColorOutput { Standard, Deep, Hdr };
inline constexpr const char* ColorOutput_names[] = {"standard", "deep", "hdr"};
inline const char* to_string(ColorOutput v) { return ColorOutput_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class ComboArrow { Chevron, Triangle };
inline constexpr const char* ComboArrow_names[] = {"chevron", "triangle"};
inline const char* to_string(ComboArrow v) { return ComboArrow_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class ComboBoxStyle { Default, Outlined };
inline constexpr const char* ComboBoxStyle_names[] = {"", "outlined"};
inline const char* to_string(ComboBoxStyle v) { return ComboBoxStyle_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class ComboSearch { Auto, Always, Never };
inline constexpr const char* ComboSearch_names[] = {"auto", "always", "never"};
inline const char* to_string(ComboSearch v) { return ComboSearch_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class CursorConfine { None, Window, Monitor };
inline constexpr const char* CursorConfine_names[] = {"none", "window", "monitor"};
inline const char* to_string(CursorConfine v) { return CursorConfine_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class CursorShape { Default, Pointer, Text, Wait, Crosshair, Move, NotAllowed, ResizeHorizontal, ResizeVertical, ResizeNeSw, ResizeNwSe, Grab, Grabbing, None };
inline constexpr const char* CursorShape_names[] = {"default", "pointer", "text", "wait", "crosshair", "move", "not_allowed", "resize_horizontal", "resize_vertical", "resize_ne_sw", "resize_nw_se", "grab", "grabbing", "none"};
inline const char* to_string(CursorShape v) { return CursorShape_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class DialogKind { File, Folder };
inline constexpr const char* DialogKind_names[] = {"file", "folder"};
inline const char* to_string(DialogKind v) { return DialogKind_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class DividerStyle { Default };
inline constexpr const char* DividerStyle_names[] = {""};
inline const char* to_string(DividerStyle v) { return DividerStyle_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class FontWeight { Default, Thin, Light, Normal, Medium, Semibold, Bold, Black };
inline constexpr const char* FontWeight_names[] = {"default", "thin", "light", "normal", "medium", "semibold", "bold", "black"};
inline const char* to_string(FontWeight v) { return FontWeight_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class FormBlendCompositor { Project, Direct2d, Direct3d };
inline constexpr const char* FormBlendCompositor_names[] = {"project", "direct2d", "direct3d"};
inline const char* to_string(FormBlendCompositor v) { return FormBlendCompositor_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class FormOrientation { Project, Any, Portrait, Landscape, SensorPortrait, SensorLandscape };
inline constexpr const char* FormOrientation_names[] = {"project", "any", "portrait", "landscape", "sensor_portrait", "sensor_landscape"};
inline const char* to_string(FormOrientation v) { return FormOrientation_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class FormPosition { Center, ScreenCenter, Designed, Default, TopLeft, TopRight, BottomLeft, BottomRight, MainFormCenter };
inline constexpr const char* FormPosition_names[] = {"center", "screen_center", "designed", "default", "top_left", "top_right", "bottom_left", "bottom_right", "main_form_center"};
inline const char* to_string(FormPosition v) { return FormPosition_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class FormPresent { Project, Window, Composition, Composed };
inline constexpr const char* FormPresent_names[] = {"project", "window", "composition", "composed"};
inline const char* to_string(FormPresent v) { return FormPresent_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class FormStyle { Default };
inline constexpr const char* FormStyle_names[] = {""};
inline const char* to_string(FormStyle v) { return FormStyle_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class FullScreenMode { Borderless, Exclusive };
inline constexpr const char* FullScreenMode_names[] = {"borderless", "exclusive"};
inline const char* to_string(FullScreenMode v) { return FullScreenMode_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class GridLayoutStyle { Default };
inline constexpr const char* GridLayoutStyle_names[] = {""};
inline const char* to_string(GridLayoutStyle v) { return GridLayoutStyle_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class HighlightMode { Phrase, Words };
inline constexpr const char* HighlightMode_names[] = {"phrase", "words"};
inline const char* to_string(HighlightMode v) { return HighlightMode_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class IconPosition { Left, Right, Top };
inline constexpr const char* IconPosition_names[] = {"left", "right", "top"};
inline const char* to_string(IconPosition v) { return IconPosition_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class KeepAwake { Off, System, Display };
inline constexpr const char* KeepAwake_names[] = {"off", "system", "display"};
inline const char* to_string(KeepAwake v) { return KeepAwake_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class KeyCode { Unidentified, KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ, Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, Numpad0, Numpad1, Numpad2, Numpad3, Numpad4, Numpad5, Numpad6, Numpad7, Numpad8, Numpad9, F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12, F13, F14, F15, F16, F17, F18, F19, F20, F21, F22, F23, F24, F25, F26, F27, F28, F29, F30, F31, F32, F33, F34, F35, Lang1, Lang2, Lang3, Lang4, Lang5, Backquote, Backslash, BracketLeft, BracketRight, Comma, Equal, IntlBackslash, IntlRo, IntlYen, Minus, Period, Quote, Semicolon, Slash, AltLeft, AltRight, Backspace, CapsLock, ContextMenu, ControlLeft, ControlRight, Enter, MetaLeft, MetaRight, ShiftLeft, ShiftRight, Space, Tab, Convert, KanaMode, NonConvert, Delete, End, Help, Home, Insert, PageDown, PageUp, ArrowDown, ArrowLeft, ArrowRight, ArrowUp, NumLock, NumpadAdd, NumpadComma, NumpadDecimal, NumpadDivide, NumpadEnter, NumpadEqual, NumpadMultiply, NumpadSubtract, Escape, Fn, PrintScreen, ScrollLock, Pause, AudioVolumeDown, AudioVolumeMute, AudioVolumeUp, MediaPlayPause, MediaSelect, MediaStop, MediaTrackNext, MediaTrackPrevious, BrowserBack, BrowserFavorites, BrowserForward, BrowserHome, BrowserRefresh, BrowserSearch, BrowserStop, LaunchApp1, LaunchApp2, LaunchMail, Power, Sleep, WakeUp, NumpadBackspace, NumpadClear, NumpadClearEntry, NumpadHash, NumpadMemoryAdd, NumpadMemoryClear, NumpadMemoryRecall, NumpadMemoryStore, NumpadMemorySubtract, NumpadParenLeft, NumpadParenRight, NumpadStar, FnLock, Hiragana, Katakana, Again, Copy, Cut, Find, Open, Paste, Props, Select, Undo, Resume, Suspend };
inline constexpr const char* KeyCode_names[] = {"Unidentified", "KeyA", "KeyB", "KeyC", "KeyD", "KeyE", "KeyF", "KeyG", "KeyH", "KeyI", "KeyJ", "KeyK", "KeyL", "KeyM", "KeyN", "KeyO", "KeyP", "KeyQ", "KeyR", "KeyS", "KeyT", "KeyU", "KeyV", "KeyW", "KeyX", "KeyY", "KeyZ", "Digit0", "Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8", "Digit9", "Numpad0", "Numpad1", "Numpad2", "Numpad3", "Numpad4", "Numpad5", "Numpad6", "Numpad7", "Numpad8", "Numpad9", "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "F13", "F14", "F15", "F16", "F17", "F18", "F19", "F20", "F21", "F22", "F23", "F24", "F25", "F26", "F27", "F28", "F29", "F30", "F31", "F32", "F33", "F34", "F35", "Lang1", "Lang2", "Lang3", "Lang4", "Lang5", "Backquote", "Backslash", "BracketLeft", "BracketRight", "Comma", "Equal", "IntlBackslash", "IntlRo", "IntlYen", "Minus", "Period", "Quote", "Semicolon", "Slash", "AltLeft", "AltRight", "Backspace", "CapsLock", "ContextMenu", "ControlLeft", "ControlRight", "Enter", "MetaLeft", "MetaRight", "ShiftLeft", "ShiftRight", "Space", "Tab", "Convert", "KanaMode", "NonConvert", "Delete", "End", "Help", "Home", "Insert", "PageDown", "PageUp", "ArrowDown", "ArrowLeft", "ArrowRight", "ArrowUp", "NumLock", "NumpadAdd", "NumpadComma", "NumpadDecimal", "NumpadDivide", "NumpadEnter", "NumpadEqual", "NumpadMultiply", "NumpadSubtract", "Escape", "Fn", "PrintScreen", "ScrollLock", "Pause", "AudioVolumeDown", "AudioVolumeMute", "AudioVolumeUp", "MediaPlayPause", "MediaSelect", "MediaStop", "MediaTrackNext", "MediaTrackPrevious", "BrowserBack", "BrowserFavorites", "BrowserForward", "BrowserHome", "BrowserRefresh", "BrowserSearch", "BrowserStop", "LaunchApp1", "LaunchApp2", "LaunchMail", "Power", "Sleep", "WakeUp", "NumpadBackspace", "NumpadClear", "NumpadClearEntry", "NumpadHash", "NumpadMemoryAdd", "NumpadMemoryClear", "NumpadMemoryRecall", "NumpadMemoryStore", "NumpadMemorySubtract", "NumpadParenLeft", "NumpadParenRight", "NumpadStar", "FnLock", "Hiragana", "Katakana", "Again", "Copy", "Cut", "Find", "Open", "Paste", "Props", "Select", "Undo", "Resume", "Suspend"};
inline const char* to_string(KeyCode v) { return KeyCode_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class LabelStyle { Default, Caption, Error, Heading, Kbd, Link, Mono, Muted, Title };
inline constexpr const char* LabelStyle_names[] = {"", "caption", "error", "heading", "kbd", "link", "mono", "muted", "title"};
inline const char* to_string(LabelStyle v) { return LabelStyle_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class LayerCaching { Project, On, Off };
inline constexpr const char* LayerCaching_names[] = {"project", "on", "off"};
inline const char* to_string(LayerCaching v) { return LayerCaching_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class LayoutStyle { Default };
inline constexpr const char* LayoutStyle_names[] = {""};
inline const char* to_string(LayoutStyle v) { return LayoutStyle_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class MainMenuStyle { Default };
inline constexpr const char* MainMenuStyle_names[] = {""};
inline const char* to_string(MainMenuStyle v) { return MainMenuStyle_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class ModalResult { None, Ok, Cancel, Abort, Retry, Ignore, Yes, No, Close };
inline constexpr const char* ModalResult_names[] = {"none", "ok", "cancel", "abort", "retry", "ignore", "yes", "no", "close"};
inline const char* to_string(ModalResult v) { return ModalResult_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class Overscroll { Auto, Glow, Stretch, Bounce, None };
inline constexpr const char* Overscroll_names[] = {"auto", "glow", "stretch", "bounce", "none"};
inline const char* to_string(Overscroll v) { return Overscroll_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class PaintCanvasStyle { Default };
inline constexpr const char* PaintCanvasStyle_names[] = {""};
inline const char* to_string(PaintCanvasStyle v) { return PaintCanvasStyle_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class PaintTool { Pencil, Brush, Eraser, Line, Rectangle, Ellipse, Fill, Picker, Select, Arrow, Text };
inline constexpr const char* PaintTool_names[] = {"pencil", "brush", "eraser", "line", "rectangle", "ellipse", "fill", "picker", "select", "arrow", "text"};
inline const char* to_string(PaintTool v) { return PaintTool_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class PanelStyle { Default, Appbar, Card, Filled, Flat, Glass, Outlined, Overlay, Reveal, Sidebar };
inline constexpr const char* PanelStyle_names[] = {"", "appbar", "card", "filled", "flat", "glass", "outlined", "overlay", "reveal", "sidebar"};
inline const char* to_string(PanelStyle v) { return PanelStyle_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class ScrollBoxStyle { Default, Horizontal, Refresh };
inline constexpr const char* ScrollBoxStyle_names[] = {"", "horizontal", "refresh"};
inline const char* to_string(ScrollBoxStyle v) { return ScrollBoxStyle_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class SelfAlign { Stretch, Start, Center, End };
inline constexpr const char* SelfAlign_names[] = {"stretch", "start", "center", "end"};
inline const char* to_string(SelfAlign v) { return SelfAlign_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class SmoothScroll { Default, On, Off };
inline constexpr const char* SmoothScroll_names[] = {"default", "on", "off"};
inline const char* to_string(SmoothScroll v) { return SmoothScroll_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class StatusBarStyle { Default };
inline constexpr const char* StatusBarStyle_names[] = {""};
inline const char* to_string(StatusBarStyle v) { return StatusBarStyle_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class TextAlign { Leading, Center, Trailing, Justify };
inline constexpr const char* TextAlign_names[] = {"leading", "center", "trailing", "justify"};
inline const char* to_string(TextAlign v) { return TextAlign_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class TextCase { None, Upper, Lower };
inline constexpr const char* TextCase_names[] = {"none", "upper", "lower"};
inline const char* to_string(TextCase v) { return TextCase_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class ThemeName { Default, AylisLight, AylisDark, Material3Light, Material3Dark, Material2Light, Material2Dark, Android7Light, Android7Dark, IOS26Light, IOS26Dark, IOS13Light, IOS13Dark, IOS7Light, WinUI3Light, WinUI3Dark, Windows11Light, Windows11Dark, Windows10Light, Windows10Dark, Win32, Windows7, WindowsPhoneDark, WindowsPhoneLight, Vuetify3Light, Vuetify3Dark, Bootstrap5Light, Bootstrap5Dark, ShadcnUiLight, ShadcnUiDark, AntDesign5Light, AntDesign5Dark, ChakraUILight, ChakraUIDark, Quasar2Light, Quasar2Dark };
inline constexpr const char* ThemeName_names[] = {"", "Aylis Light", "Aylis Dark", "Material 3 Light", "Material 3 Dark", "Material 2 Light", "Material 2 Dark", "Android 7 Light", "Android 7 Dark", "iOS 26 Light", "iOS 26 Dark", "iOS 13 Light", "iOS 13 Dark", "iOS 7 Light", "WinUI 3 Light", "WinUI 3 Dark", "Windows 11 Light", "Windows 11 Dark", "Windows 10 Light", "Windows 10 Dark", "Win32", "Windows 7", "Windows Phone Dark", "Windows Phone Light", "Vuetify 3 Light", "Vuetify 3 Dark", "Bootstrap 5 Light", "Bootstrap 5 Dark", "shadcn/ui Light", "shadcn/ui Dark", "Ant Design 5 Light", "Ant Design 5 Dark", "Chakra UI Light", "Chakra UI Dark", "Quasar 2 Light", "Quasar 2 Dark"};
inline const char* to_string(ThemeName v) { return ThemeName_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class Transition { None, Fade, SlideLeft, SlideRight, SlideUp, SlideDown };
inline constexpr const char* Transition_names[] = {"none", "fade", "slide_left", "slide_right", "slide_up", "slide_down"};
inline const char* to_string(Transition v) { return Transition_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class Trimming { None, Character, Word };
inline constexpr const char* Trimming_names[] = {"none", "character", "word"};
inline const char* to_string(Trimming v) { return Trimming_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class WindowCorners { Default, Round, Small, Square };
inline constexpr const char* WindowCorners_names[] = {"default", "round", "small", "square"};
inline const char* to_string(WindowCorners v) { return WindowCorners_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class WindowShape { Rectangle, Rounded, Ellipse, Path };
inline constexpr const char* WindowShape_names[] = {"rectangle", "rounded", "ellipse", "path"};
inline const char* to_string(WindowShape v) { return WindowShape_names[static_cast<int>(v)]; }

// Os valores de um enum do acesso tipado.
enum class WindowState { Normal, Maximized, Minimized, FullScreen };
inline constexpr const char* WindowState_names[] = {"normal", "maximized", "minimized", "full_screen"};
inline const char* to_string(WindowState v) { return WindowState_names[static_cast<int>(v)]; }
struct ColorPick;
struct GestureEvent;
struct ImageSize;
struct KeyEvent;
struct PaintCursor;
struct PointerEvent;
struct SwipeEvent;
struct TopmostLost;
struct WheelEvent;

// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
struct ColorPick {
    aylis::Color color;
    bool secondary = false;

    static ColorPick from_json(const aylis::Json& v) {
        ColorPick r;
        r.color = aylis::Color::from_json(v["color"]);
        r.secondary = v["secondary"].boolean();
        return r;
    }

    aylis::Json to_json() const {
        auto o = aylis::Json::object();
        o.set("color", aylis::Json(color.to_json()));
        o.set("secondary", aylis::Json(secondary));
        return o;
    }

    static std::optional<ColorPick> from_text(const aylis::Json& v) {
        auto j = aylis::Json::parse(v.str());
        if (j.kind() != aylis::Json::Kind::Object) return std::nullopt;
        return from_json(j);
    }
    static std::vector<ColorPick> list_from_text(const aylis::Json& v) {
        // O JSON numa variável: o temporário do `parse` morreria antes do laço.
        const auto j = aylis::Json::parse(v.str());
        std::vector<ColorPick> out;
        for (const auto& x : j.items()) out.push_back(from_json(x));
        return out;
    }
    static std::string to_text(const std::optional<ColorPick>& r) { return r ? r->to_json().dump() : std::string(); }
    static std::string list_to_text(const std::vector<ColorPick>& items) {
        std::vector<aylis::Json> a;
        for (const auto& x : items) a.push_back(x.to_json());
        return aylis::Json::array(a).dump();
    }
};

// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
struct GestureEvent {
    std::string phase;
    double x = 0;
    double y = 0;
    double scale = 0;
    double delta_scale = 0;
    double rotation = 0;
    double delta_rotation = 0;
    double pan_x = 0;
    double pan_y = 0;

    static GestureEvent from_json(const aylis::Json& v) {
        GestureEvent r;
        r.phase = v["phase"].str();
        r.x = v["x"].number();
        r.y = v["y"].number();
        r.scale = v["scale"].number();
        r.delta_scale = v["delta_scale"].number();
        r.rotation = v["rotation"].number();
        r.delta_rotation = v["delta_rotation"].number();
        r.pan_x = v["pan_x"].number();
        r.pan_y = v["pan_y"].number();
        return r;
    }

    aylis::Json to_json() const {
        auto o = aylis::Json::object();
        o.set("phase", aylis::Json(phase));
        o.set("x", aylis::Json(x));
        o.set("y", aylis::Json(y));
        o.set("scale", aylis::Json(scale));
        o.set("delta_scale", aylis::Json(delta_scale));
        o.set("rotation", aylis::Json(rotation));
        o.set("delta_rotation", aylis::Json(delta_rotation));
        o.set("pan_x", aylis::Json(pan_x));
        o.set("pan_y", aylis::Json(pan_y));
        return o;
    }

    static std::optional<GestureEvent> from_text(const aylis::Json& v) {
        auto j = aylis::Json::parse(v.str());
        if (j.kind() != aylis::Json::Kind::Object) return std::nullopt;
        return from_json(j);
    }
    static std::vector<GestureEvent> list_from_text(const aylis::Json& v) {
        // O JSON numa variável: o temporário do `parse` morreria antes do laço.
        const auto j = aylis::Json::parse(v.str());
        std::vector<GestureEvent> out;
        for (const auto& x : j.items()) out.push_back(from_json(x));
        return out;
    }
    static std::string to_text(const std::optional<GestureEvent>& r) { return r ? r->to_json().dump() : std::string(); }
    static std::string list_to_text(const std::vector<GestureEvent>& items) {
        std::vector<aylis::Json> a;
        for (const auto& x : items) a.push_back(x.to_json());
        return aylis::Json::array(a).dump();
    }
};

// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
struct ImageSize {
    long long width = 0;
    long long height = 0;

    static ImageSize from_json(const aylis::Json& v) {
        ImageSize r;
        r.width = static_cast<long long>(v["width"].number());
        r.height = static_cast<long long>(v["height"].number());
        return r;
    }

    aylis::Json to_json() const {
        auto o = aylis::Json::object();
        o.set("width", aylis::Json(width));
        o.set("height", aylis::Json(height));
        return o;
    }

    static std::optional<ImageSize> from_text(const aylis::Json& v) {
        auto j = aylis::Json::parse(v.str());
        if (j.kind() != aylis::Json::Kind::Object) return std::nullopt;
        return from_json(j);
    }
    static std::vector<ImageSize> list_from_text(const aylis::Json& v) {
        // O JSON numa variável: o temporário do `parse` morreria antes do laço.
        const auto j = aylis::Json::parse(v.str());
        std::vector<ImageSize> out;
        for (const auto& x : j.items()) out.push_back(from_json(x));
        return out;
    }
    static std::string to_text(const std::optional<ImageSize>& r) { return r ? r->to_json().dump() : std::string(); }
    static std::string list_to_text(const std::vector<ImageSize>& items) {
        std::vector<aylis::Json> a;
        for (const auto& x : items) a.push_back(x.to_json());
        return aylis::Json::array(a).dump();
    }
};

// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
struct KeyEvent {
    std::string key;
    bool ctrl = false;
    bool shift = false;
    bool alt = false;
    bool meta = false;
    bool caps_lock = false;
    bool num_lock = false;
    bool scroll_lock = false;
    KeyCode code = static_cast<KeyCode>(0);
    long long scancode = 0;
    std::string form;
    long long form_id = 0;

    static KeyEvent from_json(const aylis::Json& v) {
        KeyEvent r;
        r.key = v["key"].str();
        r.ctrl = v["ctrl"].boolean();
        r.shift = v["shift"].boolean();
        r.alt = v["alt"].boolean();
        r.meta = v["meta"].boolean();
        r.caps_lock = v["caps_lock"].boolean();
        r.num_lock = v["num_lock"].boolean();
        r.scroll_lock = v["scroll_lock"].boolean();
        r.code = enum_of_<KeyCode>(v["code"], KeyCode_names);
        r.scancode = static_cast<long long>(v["scancode"].number());
        r.form = v["form"].str();
        r.form_id = static_cast<long long>(v["form_id"].number());
        return r;
    }

    aylis::Json to_json() const {
        auto o = aylis::Json::object();
        o.set("key", aylis::Json(key));
        o.set("ctrl", aylis::Json(ctrl));
        o.set("shift", aylis::Json(shift));
        o.set("alt", aylis::Json(alt));
        o.set("meta", aylis::Json(meta));
        o.set("caps_lock", aylis::Json(caps_lock));
        o.set("num_lock", aylis::Json(num_lock));
        o.set("scroll_lock", aylis::Json(scroll_lock));
        o.set("code", aylis::Json(KeyCode_names[static_cast<int>(code)]));
        o.set("scancode", aylis::Json(scancode));
        o.set("form", aylis::Json(form));
        o.set("form_id", aylis::Json(form_id));
        return o;
    }

    static std::optional<KeyEvent> from_text(const aylis::Json& v) {
        auto j = aylis::Json::parse(v.str());
        if (j.kind() != aylis::Json::Kind::Object) return std::nullopt;
        return from_json(j);
    }
    static std::vector<KeyEvent> list_from_text(const aylis::Json& v) {
        // O JSON numa variável: o temporário do `parse` morreria antes do laço.
        const auto j = aylis::Json::parse(v.str());
        std::vector<KeyEvent> out;
        for (const auto& x : j.items()) out.push_back(from_json(x));
        return out;
    }
    static std::string to_text(const std::optional<KeyEvent>& r) { return r ? r->to_json().dump() : std::string(); }
    static std::string list_to_text(const std::vector<KeyEvent>& items) {
        std::vector<aylis::Json> a;
        for (const auto& x : items) a.push_back(x.to_json());
        return aylis::Json::array(a).dump();
    }
};

// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
struct PaintCursor {
    long long x = 0;
    long long y = 0;
    long long width = 0;
    long long height = 0;
    bool inside = false;
    bool resizing = false;

    static PaintCursor from_json(const aylis::Json& v) {
        PaintCursor r;
        r.x = static_cast<long long>(v["x"].number());
        r.y = static_cast<long long>(v["y"].number());
        r.width = static_cast<long long>(v["width"].number());
        r.height = static_cast<long long>(v["height"].number());
        r.inside = v["inside"].boolean();
        r.resizing = v["resizing"].boolean();
        return r;
    }

    aylis::Json to_json() const {
        auto o = aylis::Json::object();
        o.set("x", aylis::Json(x));
        o.set("y", aylis::Json(y));
        o.set("width", aylis::Json(width));
        o.set("height", aylis::Json(height));
        o.set("inside", aylis::Json(inside));
        o.set("resizing", aylis::Json(resizing));
        return o;
    }

    static std::optional<PaintCursor> from_text(const aylis::Json& v) {
        auto j = aylis::Json::parse(v.str());
        if (j.kind() != aylis::Json::Kind::Object) return std::nullopt;
        return from_json(j);
    }
    static std::vector<PaintCursor> list_from_text(const aylis::Json& v) {
        // O JSON numa variável: o temporário do `parse` morreria antes do laço.
        const auto j = aylis::Json::parse(v.str());
        std::vector<PaintCursor> out;
        for (const auto& x : j.items()) out.push_back(from_json(x));
        return out;
    }
    static std::string to_text(const std::optional<PaintCursor>& r) { return r ? r->to_json().dump() : std::string(); }
    static std::string list_to_text(const std::vector<PaintCursor>& items) {
        std::vector<aylis::Json> a;
        for (const auto& x : items) a.push_back(x.to_json());
        return aylis::Json::array(a).dump();
    }
};

// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
struct PointerEvent {
    double x = 0;
    double y = 0;
    std::string button;
    long long clicks = 0;

    static PointerEvent from_json(const aylis::Json& v) {
        PointerEvent r;
        r.x = v["x"].number();
        r.y = v["y"].number();
        r.button = v["button"].str();
        r.clicks = static_cast<long long>(v["clicks"].number());
        return r;
    }

    aylis::Json to_json() const {
        auto o = aylis::Json::object();
        o.set("x", aylis::Json(x));
        o.set("y", aylis::Json(y));
        o.set("button", aylis::Json(button));
        o.set("clicks", aylis::Json(clicks));
        return o;
    }

    static std::optional<PointerEvent> from_text(const aylis::Json& v) {
        auto j = aylis::Json::parse(v.str());
        if (j.kind() != aylis::Json::Kind::Object) return std::nullopt;
        return from_json(j);
    }
    static std::vector<PointerEvent> list_from_text(const aylis::Json& v) {
        // O JSON numa variável: o temporário do `parse` morreria antes do laço.
        const auto j = aylis::Json::parse(v.str());
        std::vector<PointerEvent> out;
        for (const auto& x : j.items()) out.push_back(from_json(x));
        return out;
    }
    static std::string to_text(const std::optional<PointerEvent>& r) { return r ? r->to_json().dump() : std::string(); }
    static std::string list_to_text(const std::vector<PointerEvent>& items) {
        std::vector<aylis::Json> a;
        for (const auto& x : items) a.push_back(x.to_json());
        return aylis::Json::array(a).dump();
    }
};

// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
struct SwipeEvent {
    std::string direction;
    double x = 0;
    double y = 0;
    double dx = 0;
    double dy = 0;
    double vx = 0;
    double vy = 0;

    static SwipeEvent from_json(const aylis::Json& v) {
        SwipeEvent r;
        r.direction = v["direction"].str();
        r.x = v["x"].number();
        r.y = v["y"].number();
        r.dx = v["dx"].number();
        r.dy = v["dy"].number();
        r.vx = v["vx"].number();
        r.vy = v["vy"].number();
        return r;
    }

    aylis::Json to_json() const {
        auto o = aylis::Json::object();
        o.set("direction", aylis::Json(direction));
        o.set("x", aylis::Json(x));
        o.set("y", aylis::Json(y));
        o.set("dx", aylis::Json(dx));
        o.set("dy", aylis::Json(dy));
        o.set("vx", aylis::Json(vx));
        o.set("vy", aylis::Json(vy));
        return o;
    }

    static std::optional<SwipeEvent> from_text(const aylis::Json& v) {
        auto j = aylis::Json::parse(v.str());
        if (j.kind() != aylis::Json::Kind::Object) return std::nullopt;
        return from_json(j);
    }
    static std::vector<SwipeEvent> list_from_text(const aylis::Json& v) {
        // O JSON numa variável: o temporário do `parse` morreria antes do laço.
        const auto j = aylis::Json::parse(v.str());
        std::vector<SwipeEvent> out;
        for (const auto& x : j.items()) out.push_back(from_json(x));
        return out;
    }
    static std::string to_text(const std::optional<SwipeEvent>& r) { return r ? r->to_json().dump() : std::string(); }
    static std::string list_to_text(const std::vector<SwipeEvent>& items) {
        std::vector<aylis::Json> a;
        for (const auto& x : items) a.push_back(x.to_json());
        return aylis::Json::array(a).dump();
    }
};

// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
struct TopmostLost {
    std::string process;
    std::string window_class;
    std::string title;
    bool system = false;

    static TopmostLost from_json(const aylis::Json& v) {
        TopmostLost r;
        r.process = v["process"].str();
        r.window_class = v["window_class"].str();
        r.title = v["title"].str();
        r.system = v["system"].boolean();
        return r;
    }

    aylis::Json to_json() const {
        auto o = aylis::Json::object();
        o.set("process", aylis::Json(process));
        o.set("window_class", aylis::Json(window_class));
        o.set("title", aylis::Json(title));
        o.set("system", aylis::Json(system));
        return o;
    }

    static std::optional<TopmostLost> from_text(const aylis::Json& v) {
        auto j = aylis::Json::parse(v.str());
        if (j.kind() != aylis::Json::Kind::Object) return std::nullopt;
        return from_json(j);
    }
    static std::vector<TopmostLost> list_from_text(const aylis::Json& v) {
        // O JSON numa variável: o temporário do `parse` morreria antes do laço.
        const auto j = aylis::Json::parse(v.str());
        std::vector<TopmostLost> out;
        for (const auto& x : j.items()) out.push_back(from_json(x));
        return out;
    }
    static std::string to_text(const std::optional<TopmostLost>& r) { return r ? r->to_json().dump() : std::string(); }
    static std::string list_to_text(const std::vector<TopmostLost>& items) {
        std::vector<aylis::Json> a;
        for (const auto& x : items) a.push_back(x.to_json());
        return aylis::Json::array(a).dump();
    }
};

// Um registro do acesso tipado (no fio, um objeto JSON com os mesmos campos).
struct WheelEvent {
    double x = 0;
    double y = 0;
    double dx = 0;
    double dy = 0;

    static WheelEvent from_json(const aylis::Json& v) {
        WheelEvent r;
        r.x = v["x"].number();
        r.y = v["y"].number();
        r.dx = v["dx"].number();
        r.dy = v["dy"].number();
        return r;
    }

    aylis::Json to_json() const {
        auto o = aylis::Json::object();
        o.set("x", aylis::Json(x));
        o.set("y", aylis::Json(y));
        o.set("dx", aylis::Json(dx));
        o.set("dy", aylis::Json(dy));
        return o;
    }

    static std::optional<WheelEvent> from_text(const aylis::Json& v) {
        auto j = aylis::Json::parse(v.str());
        if (j.kind() != aylis::Json::Kind::Object) return std::nullopt;
        return from_json(j);
    }
    static std::vector<WheelEvent> list_from_text(const aylis::Json& v) {
        // O JSON numa variável: o temporário do `parse` morreria antes do laço.
        const auto j = aylis::Json::parse(v.str());
        std::vector<WheelEvent> out;
        for (const auto& x : j.items()) out.push_back(from_json(x));
        return out;
    }
    static std::string to_text(const std::optional<WheelEvent>& r) { return r ? r->to_json().dump() : std::string(); }
    static std::string list_to_text(const std::vector<WheelEvent>& items) {
        std::vector<aylis::Json> a;
        for (const auto& x : items) a.push_back(x.to_json());
        return aylis::Json::array(a).dump();
    }
};

// Um Button de um form.
struct Button : aylis::Component {
    Button() = default;
    explicit Button(const aylis::Component& c) : aylis::Component(c) {}
    std::string text() const { return get_prop_("text").str(); }
    void set_text(const std::string& v) const { set_prop_("text", v); }
    std::string icon() const { return get_prop_("icon").str(); }
    void set_icon(const std::string& v) const { set_prop_("icon", v); }
    std::string checked_icon() const { return get_prop_("checked_icon").str(); }
    void set_checked_icon(const std::string& v) const { set_prop_("checked_icon", v); }
    IconPosition icon_position() const { return enum_of_<IconPosition>(get_prop_("icon_position"), IconPosition_names); }
    void set_icon_position(IconPosition v) const { set_prop_("icon_position", aylis::Json(IconPosition_names[static_cast<int>(v)])); }
    double icon_size() const { return get_prop_("icon_size").number(); }
    void set_icon_size(double v) const { set_prop_("icon_size", v); }
    bool checkable() const { return get_prop_("checkable").boolean(); }
    void set_checkable(bool v) const { set_prop_("checkable", v); }
    bool checked() const { return get_prop_("checked").boolean(); }
    void set_checked(bool v) const { set_prop_("checked", v); }
    bool auto_check() const { return get_prop_("auto_check").boolean(); }
    void set_auto_check(bool v) const { set_prop_("auto_check", v); }
    ModalResult modal_result() const { return enum_of_<ModalResult>(get_prop_("modal_result"), ModalResult_names); }
    void set_modal_result(ModalResult v) const { set_prop_("modal_result", aylis::Json(ModalResult_names[static_cast<int>(v)])); }
    bool repeat_enter() const { return get_prop_("repeat_enter").boolean(); }
    void set_repeat_enter(bool v) const { set_prop_("repeat_enter", v); }
    bool default_button() const { return get_prop_("default_button").boolean(); }
    void set_default_button(bool v) const { set_prop_("default_button", v); }
    bool cancel_button() const { return get_prop_("cancel_button").boolean(); }
    void set_cancel_button(bool v) const { set_prop_("cancel_button", v); }
    TextAlign h_align() const { return enum_of_<TextAlign>(get_prop_("h_align"), TextAlign_names); }
    void set_h_align(TextAlign v) const { set_prop_("h_align", aylis::Json(TextAlign_names[static_cast<int>(v)])); }
    long long group_index() const { return static_cast<long long>(get_prop_("group_index").number()); }
    void set_group_index(long long v) const { set_prop_("group_index", v); }
    aylis::Bounds radius() const { return aylis::Bounds::from_json(get_prop_("radius")); }
    void set_radius(const aylis::Bounds& v) const { set_prop_("radius", v.to_json()); }
    std::string on_change() const { return get_prop_("on_change").str(); }
    void set_on_change(const std::string& v) const { set_prop_("on_change", v); }
    double left() const { return get_prop_("left").number(); }
    void set_left(double v) const { set_prop_("left", v); }
    double top() const { return get_prop_("top").number(); }
    void set_top(double v) const { set_prop_("top", v); }
    double width() const { return get_prop_("width").number(); }
    void set_width(double v) const { set_prop_("width", v); }
    double height() const { return get_prop_("height").number(); }
    void set_height(double v) const { set_prop_("height", v); }
    Align align() const { return enum_of_<Align>(get_prop_("align"), Align_names); }
    void set_align(Align v) const { set_prop_("align", aylis::Json(Align_names[static_cast<int>(v)])); }
    std::vector<Anchor> anchors() const { return enum_list_<Anchor>(get_prop_("anchors"), Anchor_names); }
    void set_anchors(const std::vector<Anchor>& v) const { set_prop_("anchors", enum_names_(v, Anchor_names)); }
    aylis::Bounds margins() const { return aylis::Bounds::from_json(get_prop_("margins")); }
    void set_margins(const aylis::Bounds& v) const { set_prop_("margins", v.to_json()); }
    aylis::Bounds padding() const { return aylis::Bounds::from_json(get_prop_("padding")); }
    void set_padding(const aylis::Bounds& v) const { set_prop_("padding", v.to_json()); }
    bool visible() const { return get_prop_("visible").boolean(); }
    void set_visible(bool v) const { set_prop_("visible", v); }
    bool enabled() const { return get_prop_("enabled").boolean(); }
    void set_enabled(bool v) const { set_prop_("enabled", v); }
    bool hit_test() const { return get_prop_("hit_test").boolean(); }
    void set_hit_test(bool v) const { set_prop_("hit_test", v); }
    bool clip_children() const { return get_prop_("clip_children").boolean(); }
    void set_clip_children(bool v) const { set_prop_("clip_children", v); }
    bool inherit_state() const { return get_prop_("inherit_state").boolean(); }
    void set_inherit_state(bool v) const { set_prop_("inherit_state", v); }
    bool translate() const { return get_prop_("translate").boolean(); }
    void set_translate(bool v) const { set_prop_("translate", v); }
    bool captures_wheel() const { return get_prop_("captures_wheel").boolean(); }
    void set_captures_wheel(bool v) const { set_prop_("captures_wheel", v); }
    bool captures_gesture() const { return get_prop_("captures_gesture").boolean(); }
    void set_captures_gesture(bool v) const { set_prop_("captures_gesture", v); }
    bool can_focus() const { return get_prop_("can_focus").boolean(); }
    void set_can_focus(bool v) const { set_prop_("can_focus", v); }
    bool draggable() const { return get_prop_("draggable").boolean(); }
    void set_draggable(bool v) const { set_prop_("draggable", v); }
    bool accepts_drops() const { return get_prop_("accepts_drops").boolean(); }
    void set_accepts_drops(bool v) const { set_prop_("accepts_drops", v); }
    bool drop_outline() const { return get_prop_("drop_outline").boolean(); }
    void set_drop_outline(bool v) const { set_prop_("drop_outline", v); }
    bool accepts_files() const { return get_prop_("accepts_files").boolean(); }
    void set_accepts_files(bool v) const { set_prop_("accepts_files", v); }
    bool captures_zoom_wheel() const { return get_prop_("captures_zoom_wheel").boolean(); }
    void set_captures_zoom_wheel(bool v) const { set_prop_("captures_zoom_wheel", v); }
    std::string drag_data() const { return get_prop_("drag_data").str(); }
    void set_drag_data(const std::string& v) const { set_prop_("drag_data", v); }
    std::string drag_label() const { return get_prop_("drag_label").str(); }
    void set_drag_label(const std::string& v) const { set_prop_("drag_label", v); }
    std::optional<aylis::Component> drag_image() const { return get_ref_("drag_image"); }
    void set_drag_image(const std::optional<aylis::Component>& v) const { set_ref_("drag_image", v); }
    std::string drop_types() const { return get_prop_("drop_types").str(); }
    void set_drop_types(const std::string& v) const { set_prop_("drop_types", v); }
    bool tab_stop() const { return get_prop_("tab_stop").boolean(); }
    void set_tab_stop(bool v) const { set_prop_("tab_stop", v); }
    CursorShape cursor() const { return enum_of_<CursorShape>(get_prop_("cursor"), CursorShape_names); }
    void set_cursor(CursorShape v) const { set_prop_("cursor", aylis::Json(CursorShape_names[static_cast<int>(v)])); }
    double opacity() const { return get_prop_("opacity").number(); }
    void set_opacity(double v) const { set_prop_("opacity", v); }
    BlendMode blend_mode() const { return enum_of_<BlendMode>(get_prop_("blend_mode"), BlendMode_names); }
    void set_blend_mode(BlendMode v) const { set_prop_("blend_mode", aylis::Json(BlendMode_names[static_cast<int>(v)])); }
    bool cache_layer() const { return get_prop_("cache_layer").boolean(); }
    void set_cache_layer(bool v) const { set_prop_("cache_layer", v); }
    double rotation() const { return get_prop_("rotation").number(); }
    void set_rotation(double v) const { set_prop_("rotation", v); }
    double scale() const { return get_prop_("scale").number(); }
    void set_scale(double v) const { set_prop_("scale", v); }
    double translate_x() const { return get_prop_("translate_x").number(); }
    void set_translate_x(double v) const { set_prop_("translate_x", v); }
    double translate_y() const { return get_prop_("translate_y").number(); }
    void set_translate_y(double v) const { set_prop_("translate_y", v); }
    double aspect_ratio() const { return get_prop_("aspect_ratio").number(); }
    void set_aspect_ratio(double v) const { set_prop_("aspect_ratio", v); }
    double max_width() const { return get_prop_("max_width").number(); }
    void set_max_width(double v) const { set_prop_("max_width", v); }
    double min_width() const { return get_prop_("min_width").number(); }
    void set_min_width(double v) const { set_prop_("min_width", v); }
    double min_height() const { return get_prop_("min_height").number(); }
    void set_min_height(double v) const { set_prop_("min_height", v); }
    double max_height() const { return get_prop_("max_height").number(); }
    void set_max_height(double v) const { set_prop_("max_height", v); }
    SelfAlign self_align() const { return enum_of_<SelfAlign>(get_prop_("self_align"), SelfAlign_names); }
    void set_self_align(SelfAlign v) const { set_prop_("self_align", aylis::Json(SelfAlign_names[static_cast<int>(v)])); }
    bool auto_size() const { return get_prop_("auto_size").boolean(); }
    void set_auto_size(bool v) const { set_prop_("auto_size", v); }
    bool auto_width() const { return get_prop_("auto_width").boolean(); }
    void set_auto_width(bool v) const { set_prop_("auto_width", v); }
    long long column_span() const { return static_cast<long long>(get_prop_("column_span").number()); }
    void set_column_span(long long v) const { set_prop_("column_span", v); }
    long long grid_row() const { return static_cast<long long>(get_prop_("grid_row").number()); }
    void set_grid_row(long long v) const { set_prop_("grid_row", v); }
    long long grid_column() const { return static_cast<long long>(get_prop_("grid_column").number()); }
    void set_grid_column(long long v) const { set_prop_("grid_column", v); }
    long long row_span() const { return static_cast<long long>(get_prop_("row_span").number()); }
    void set_row_span(long long v) const { set_prop_("row_span", v); }
    double grow() const { return get_prop_("grow").number(); }
    void set_grow(double v) const { set_prop_("grow", v); }
    std::optional<aylis::Shadow> shadow() const { return aylis::Shadow::from_json(get_prop_("shadow")); }
    void set_shadow(const std::optional<aylis::Shadow>& v) const { set_prop_("shadow", (v ? v->to_json() : std::string())); }
    ButtonStyle style() const { return enum_of_<ButtonStyle>(get_prop_("style"), ButtonStyle_names); }
    void set_style(ButtonStyle v) const { set_prop_("style", aylis::Json(ButtonStyle_names[static_cast<int>(v)])); }
    ThemeName theme() const { return enum_of_<ThemeName>(get_prop_("theme"), ThemeName_names); }
    void set_theme(ThemeName v) const { set_prop_("theme", aylis::Json(ThemeName_names[static_cast<int>(v)])); }
    aylis::Color fill() const { return aylis::Color::from_json(get_prop_("fill")); }
    void set_fill(const aylis::Color& v) const { set_prop_("fill", v.to_json()); }
    aylis::Color border_color() const { return aylis::Color::from_json(get_prop_("border_color")); }
    void set_border_color(const aylis::Color& v) const { set_prop_("border_color", v.to_json()); }
    aylis::Color text_color() const { return aylis::Color::from_json(get_prop_("text_color")); }
    void set_text_color(const aylis::Color& v) const { set_prop_("text_color", v.to_json()); }
    aylis::Color accent_color() const { return aylis::Color::from_json(get_prop_("accent_color")); }
    void set_accent_color(const aylis::Color& v) const { set_prop_("accent_color", v.to_json()); }
    aylis::Color success_color() const { return aylis::Color::from_json(get_prop_("success_color")); }
    void set_success_color(const aylis::Color& v) const { set_prop_("success_color", v.to_json()); }
    aylis::Color warning_color() const { return aylis::Color::from_json(get_prop_("warning_color")); }
    void set_warning_color(const aylis::Color& v) const { set_prop_("warning_color", v.to_json()); }
    aylis::Color danger_color() const { return aylis::Color::from_json(get_prop_("danger_color")); }
    void set_danger_color(const aylis::Color& v) const { set_prop_("danger_color", v.to_json()); }
    std::string font_family() const { return get_prop_("font_family").str(); }
    void set_font_family(const std::string& v) const { set_prop_("font_family", v); }
    double font_size() const { return get_prop_("font_size").number(); }
    void set_font_size(double v) const { set_prop_("font_size", v); }
    FontWeight font_weight() const { return enum_of_<FontWeight>(get_prop_("font_weight"), FontWeight_names); }
    void set_font_weight(FontWeight v) const { set_prop_("font_weight", aylis::Json(FontWeight_names[static_cast<int>(v)])); }
    bool font_italic() const { return get_prop_("font_italic").boolean(); }
    void set_font_italic(bool v) const { set_prop_("font_italic", v); }
    bool font_underline() const { return get_prop_("font_underline").boolean(); }
    void set_font_underline(bool v) const { set_prop_("font_underline", v); }
    bool font_strikeout() const { return get_prop_("font_strikeout").boolean(); }
    void set_font_strikeout(bool v) const { set_prop_("font_strikeout", v); }
    std::string hint() const { return get_prop_("hint").str(); }
    void set_hint(const std::string& v) const { set_prop_("hint", v); }
    long long tag() const { return static_cast<long long>(get_prop_("tag").number()); }
    void set_tag(long long v) const { set_prop_("tag", v); }
    std::string tag_string() const { return get_prop_("tag_string").str(); }
    void set_tag_string(const std::string& v) const { set_prop_("tag_string", v); }
    std::string accessible_name() const { return get_prop_("accessible_name").str(); }
    void set_accessible_name(const std::string& v) const { set_prop_("accessible_name", v); }
    std::optional<aylis::Component> popup_menu() const { return get_ref_("popup_menu"); }
    void set_popup_menu(const std::optional<aylis::Component>& v) const { set_ref_("popup_menu", v); }
    std::optional<aylis::Component> hover_card() const { return get_ref_("hover_card"); }
    void set_hover_card(const std::optional<aylis::Component>& v) const { set_ref_("hover_card", v); }
    double hover_delay() const { return get_prop_("hover_delay").number(); }
    void set_hover_delay(double v) const { set_prop_("hover_delay", v); }
    std::string on_click() const { return get_prop_("on_click").str(); }
    void set_on_click(const std::string& v) const { set_prop_("on_click", v); }
    std::string on_dbl_click() const { return get_prop_("on_dbl_click").str(); }
    void set_on_dbl_click(const std::string& v) const { set_prop_("on_dbl_click", v); }
    std::string on_long_press() const { return get_prop_("on_long_press").str(); }
    void set_on_long_press(const std::string& v) const { set_prop_("on_long_press", v); }
    std::string on_pointer_down() const { return get_prop_("on_pointer_down").str(); }
    void set_on_pointer_down(const std::string& v) const { set_prop_("on_pointer_down", v); }
    std::string on_pointer_up() const { return get_prop_("on_pointer_up").str(); }
    void set_on_pointer_up(const std::string& v) const { set_prop_("on_pointer_up", v); }
    std::string on_pointer_move() const { return get_prop_("on_pointer_move").str(); }
    void set_on_pointer_move(const std::string& v) const { set_prop_("on_pointer_move", v); }
    std::string on_pointer_enter() const { return get_prop_("on_pointer_enter").str(); }
    void set_on_pointer_enter(const std::string& v) const { set_prop_("on_pointer_enter", v); }
    std::string on_pointer_leave() const { return get_prop_("on_pointer_leave").str(); }
    void set_on_pointer_leave(const std::string& v) const { set_prop_("on_pointer_leave", v); }
    std::string on_wheel() const { return get_prop_("on_wheel").str(); }
    void set_on_wheel(const std::string& v) const { set_prop_("on_wheel", v); }
    std::string on_gesture() const { return get_prop_("on_gesture").str(); }
    void set_on_gesture(const std::string& v) const { set_prop_("on_gesture", v); }
    std::string on_swipe() const { return get_prop_("on_swipe").str(); }
    void set_on_swipe(const std::string& v) const { set_prop_("on_swipe", v); }
    std::string on_key_up() const { return get_prop_("on_key_up").str(); }
    void set_on_key_up(const std::string& v) const { set_prop_("on_key_up", v); }
    std::string on_enter() const { return get_prop_("on_enter").str(); }
    void set_on_enter(const std::string& v) const { set_prop_("on_enter", v); }
    std::string on_exit() const { return get_prop_("on_exit").str(); }
    void set_on_exit(const std::string& v) const { set_prop_("on_exit", v); }
    std::string on_resize() const { return get_prop_("on_resize").str(); }
    void set_on_resize(const std::string& v) const { set_prop_("on_resize", v); }
    std::string on_drag_move() const { return get_prop_("on_drag_move").str(); }
    void set_on_drag_move(const std::string& v) const { set_prop_("on_drag_move", v); }
    std::string on_drag_leave() const { return get_prop_("on_drag_leave").str(); }
    void set_on_drag_leave(const std::string& v) const { set_prop_("on_drag_leave", v); }
    std::string on_drag_drop() const { return get_prop_("on_drag_drop").str(); }
    void set_on_drag_drop(const std::string& v) const { set_prop_("on_drag_drop", v); }
    std::string on_drag_end() const { return get_prop_("on_drag_end").str(); }
    void set_on_drag_end(const std::string& v) const { set_prop_("on_drag_end", v); }
    std::string on_files_enter() const { return get_prop_("on_files_enter").str(); }
    void set_on_files_enter(const std::string& v) const { set_prop_("on_files_enter", v); }
    std::string on_files_over() const { return get_prop_("on_files_over").str(); }
    void set_on_files_over(const std::string& v) const { set_prop_("on_files_over", v); }
    std::string on_files_leave() const { return get_prop_("on_files_leave").str(); }
    void set_on_files_leave(const std::string& v) const { set_prop_("on_files_leave", v); }
    std::string on_files_drop() const { return get_prop_("on_files_drop").str(); }
    void set_on_files_drop(const std::string& v) const { set_prop_("on_files_drop", v); }
    void set_focus() const { tell_("focus", {{"target", aylis::Json(id_)}}); }
    double content_height(double width) const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "content_height"}, {"args", aylis::Json::array({width})}}).number(); }
    void begin_drag_files(const std::vector<std::string>& paths) const { tell_("invoke", {{"target", aylis::Json(id_)}, {"method", "begin_drag_files"}, {"args", aylis::Json::array({join_(paths)})}}); }
};

// Um CheckBox de um form.
struct CheckBox : aylis::Component {
    CheckBox() = default;
    explicit CheckBox(const aylis::Component& c) : aylis::Component(c) {}
    std::string text() const { return get_prop_("text").str(); }
    void set_text(const std::string& v) const { set_prop_("text", v); }
    bool checked() const { return get_prop_("checked").boolean(); }
    void set_checked(bool v) const { set_prop_("checked", v); }
    double box_size() const { return get_prop_("box_size").number(); }
    void set_box_size(double v) const { set_prop_("box_size", v); }
    std::string on_change() const { return get_prop_("on_change").str(); }
    void set_on_change(const std::string& v) const { set_prop_("on_change", v); }
    double left() const { return get_prop_("left").number(); }
    void set_left(double v) const { set_prop_("left", v); }
    double top() const { return get_prop_("top").number(); }
    void set_top(double v) const { set_prop_("top", v); }
    double width() const { return get_prop_("width").number(); }
    void set_width(double v) const { set_prop_("width", v); }
    double height() const { return get_prop_("height").number(); }
    void set_height(double v) const { set_prop_("height", v); }
    Align align() const { return enum_of_<Align>(get_prop_("align"), Align_names); }
    void set_align(Align v) const { set_prop_("align", aylis::Json(Align_names[static_cast<int>(v)])); }
    std::vector<Anchor> anchors() const { return enum_list_<Anchor>(get_prop_("anchors"), Anchor_names); }
    void set_anchors(const std::vector<Anchor>& v) const { set_prop_("anchors", enum_names_(v, Anchor_names)); }
    aylis::Bounds margins() const { return aylis::Bounds::from_json(get_prop_("margins")); }
    void set_margins(const aylis::Bounds& v) const { set_prop_("margins", v.to_json()); }
    aylis::Bounds padding() const { return aylis::Bounds::from_json(get_prop_("padding")); }
    void set_padding(const aylis::Bounds& v) const { set_prop_("padding", v.to_json()); }
    bool visible() const { return get_prop_("visible").boolean(); }
    void set_visible(bool v) const { set_prop_("visible", v); }
    bool enabled() const { return get_prop_("enabled").boolean(); }
    void set_enabled(bool v) const { set_prop_("enabled", v); }
    bool hit_test() const { return get_prop_("hit_test").boolean(); }
    void set_hit_test(bool v) const { set_prop_("hit_test", v); }
    bool clip_children() const { return get_prop_("clip_children").boolean(); }
    void set_clip_children(bool v) const { set_prop_("clip_children", v); }
    bool inherit_state() const { return get_prop_("inherit_state").boolean(); }
    void set_inherit_state(bool v) const { set_prop_("inherit_state", v); }
    bool translate() const { return get_prop_("translate").boolean(); }
    void set_translate(bool v) const { set_prop_("translate", v); }
    bool captures_wheel() const { return get_prop_("captures_wheel").boolean(); }
    void set_captures_wheel(bool v) const { set_prop_("captures_wheel", v); }
    bool captures_gesture() const { return get_prop_("captures_gesture").boolean(); }
    void set_captures_gesture(bool v) const { set_prop_("captures_gesture", v); }
    bool can_focus() const { return get_prop_("can_focus").boolean(); }
    void set_can_focus(bool v) const { set_prop_("can_focus", v); }
    bool draggable() const { return get_prop_("draggable").boolean(); }
    void set_draggable(bool v) const { set_prop_("draggable", v); }
    bool accepts_drops() const { return get_prop_("accepts_drops").boolean(); }
    void set_accepts_drops(bool v) const { set_prop_("accepts_drops", v); }
    bool drop_outline() const { return get_prop_("drop_outline").boolean(); }
    void set_drop_outline(bool v) const { set_prop_("drop_outline", v); }
    bool accepts_files() const { return get_prop_("accepts_files").boolean(); }
    void set_accepts_files(bool v) const { set_prop_("accepts_files", v); }
    bool captures_zoom_wheel() const { return get_prop_("captures_zoom_wheel").boolean(); }
    void set_captures_zoom_wheel(bool v) const { set_prop_("captures_zoom_wheel", v); }
    std::string drag_data() const { return get_prop_("drag_data").str(); }
    void set_drag_data(const std::string& v) const { set_prop_("drag_data", v); }
    std::string drag_label() const { return get_prop_("drag_label").str(); }
    void set_drag_label(const std::string& v) const { set_prop_("drag_label", v); }
    std::optional<aylis::Component> drag_image() const { return get_ref_("drag_image"); }
    void set_drag_image(const std::optional<aylis::Component>& v) const { set_ref_("drag_image", v); }
    std::string drop_types() const { return get_prop_("drop_types").str(); }
    void set_drop_types(const std::string& v) const { set_prop_("drop_types", v); }
    bool tab_stop() const { return get_prop_("tab_stop").boolean(); }
    void set_tab_stop(bool v) const { set_prop_("tab_stop", v); }
    CursorShape cursor() const { return enum_of_<CursorShape>(get_prop_("cursor"), CursorShape_names); }
    void set_cursor(CursorShape v) const { set_prop_("cursor", aylis::Json(CursorShape_names[static_cast<int>(v)])); }
    double opacity() const { return get_prop_("opacity").number(); }
    void set_opacity(double v) const { set_prop_("opacity", v); }
    BlendMode blend_mode() const { return enum_of_<BlendMode>(get_prop_("blend_mode"), BlendMode_names); }
    void set_blend_mode(BlendMode v) const { set_prop_("blend_mode", aylis::Json(BlendMode_names[static_cast<int>(v)])); }
    bool cache_layer() const { return get_prop_("cache_layer").boolean(); }
    void set_cache_layer(bool v) const { set_prop_("cache_layer", v); }
    double rotation() const { return get_prop_("rotation").number(); }
    void set_rotation(double v) const { set_prop_("rotation", v); }
    double scale() const { return get_prop_("scale").number(); }
    void set_scale(double v) const { set_prop_("scale", v); }
    double translate_x() const { return get_prop_("translate_x").number(); }
    void set_translate_x(double v) const { set_prop_("translate_x", v); }
    double translate_y() const { return get_prop_("translate_y").number(); }
    void set_translate_y(double v) const { set_prop_("translate_y", v); }
    double aspect_ratio() const { return get_prop_("aspect_ratio").number(); }
    void set_aspect_ratio(double v) const { set_prop_("aspect_ratio", v); }
    double max_width() const { return get_prop_("max_width").number(); }
    void set_max_width(double v) const { set_prop_("max_width", v); }
    double min_width() const { return get_prop_("min_width").number(); }
    void set_min_width(double v) const { set_prop_("min_width", v); }
    double min_height() const { return get_prop_("min_height").number(); }
    void set_min_height(double v) const { set_prop_("min_height", v); }
    double max_height() const { return get_prop_("max_height").number(); }
    void set_max_height(double v) const { set_prop_("max_height", v); }
    SelfAlign self_align() const { return enum_of_<SelfAlign>(get_prop_("self_align"), SelfAlign_names); }
    void set_self_align(SelfAlign v) const { set_prop_("self_align", aylis::Json(SelfAlign_names[static_cast<int>(v)])); }
    bool auto_size() const { return get_prop_("auto_size").boolean(); }
    void set_auto_size(bool v) const { set_prop_("auto_size", v); }
    bool auto_width() const { return get_prop_("auto_width").boolean(); }
    void set_auto_width(bool v) const { set_prop_("auto_width", v); }
    long long column_span() const { return static_cast<long long>(get_prop_("column_span").number()); }
    void set_column_span(long long v) const { set_prop_("column_span", v); }
    long long grid_row() const { return static_cast<long long>(get_prop_("grid_row").number()); }
    void set_grid_row(long long v) const { set_prop_("grid_row", v); }
    long long grid_column() const { return static_cast<long long>(get_prop_("grid_column").number()); }
    void set_grid_column(long long v) const { set_prop_("grid_column", v); }
    long long row_span() const { return static_cast<long long>(get_prop_("row_span").number()); }
    void set_row_span(long long v) const { set_prop_("row_span", v); }
    double grow() const { return get_prop_("grow").number(); }
    void set_grow(double v) const { set_prop_("grow", v); }
    std::optional<aylis::Shadow> shadow() const { return aylis::Shadow::from_json(get_prop_("shadow")); }
    void set_shadow(const std::optional<aylis::Shadow>& v) const { set_prop_("shadow", (v ? v->to_json() : std::string())); }
    CheckBoxStyle style() const { return enum_of_<CheckBoxStyle>(get_prop_("style"), CheckBoxStyle_names); }
    void set_style(CheckBoxStyle v) const { set_prop_("style", aylis::Json(CheckBoxStyle_names[static_cast<int>(v)])); }
    ThemeName theme() const { return enum_of_<ThemeName>(get_prop_("theme"), ThemeName_names); }
    void set_theme(ThemeName v) const { set_prop_("theme", aylis::Json(ThemeName_names[static_cast<int>(v)])); }
    aylis::Color fill() const { return aylis::Color::from_json(get_prop_("fill")); }
    void set_fill(const aylis::Color& v) const { set_prop_("fill", v.to_json()); }
    aylis::Color border_color() const { return aylis::Color::from_json(get_prop_("border_color")); }
    void set_border_color(const aylis::Color& v) const { set_prop_("border_color", v.to_json()); }
    aylis::Color text_color() const { return aylis::Color::from_json(get_prop_("text_color")); }
    void set_text_color(const aylis::Color& v) const { set_prop_("text_color", v.to_json()); }
    aylis::Color accent_color() const { return aylis::Color::from_json(get_prop_("accent_color")); }
    void set_accent_color(const aylis::Color& v) const { set_prop_("accent_color", v.to_json()); }
    aylis::Color success_color() const { return aylis::Color::from_json(get_prop_("success_color")); }
    void set_success_color(const aylis::Color& v) const { set_prop_("success_color", v.to_json()); }
    aylis::Color warning_color() const { return aylis::Color::from_json(get_prop_("warning_color")); }
    void set_warning_color(const aylis::Color& v) const { set_prop_("warning_color", v.to_json()); }
    aylis::Color danger_color() const { return aylis::Color::from_json(get_prop_("danger_color")); }
    void set_danger_color(const aylis::Color& v) const { set_prop_("danger_color", v.to_json()); }
    std::string font_family() const { return get_prop_("font_family").str(); }
    void set_font_family(const std::string& v) const { set_prop_("font_family", v); }
    double font_size() const { return get_prop_("font_size").number(); }
    void set_font_size(double v) const { set_prop_("font_size", v); }
    FontWeight font_weight() const { return enum_of_<FontWeight>(get_prop_("font_weight"), FontWeight_names); }
    void set_font_weight(FontWeight v) const { set_prop_("font_weight", aylis::Json(FontWeight_names[static_cast<int>(v)])); }
    bool font_italic() const { return get_prop_("font_italic").boolean(); }
    void set_font_italic(bool v) const { set_prop_("font_italic", v); }
    bool font_underline() const { return get_prop_("font_underline").boolean(); }
    void set_font_underline(bool v) const { set_prop_("font_underline", v); }
    bool font_strikeout() const { return get_prop_("font_strikeout").boolean(); }
    void set_font_strikeout(bool v) const { set_prop_("font_strikeout", v); }
    std::string hint() const { return get_prop_("hint").str(); }
    void set_hint(const std::string& v) const { set_prop_("hint", v); }
    long long tag() const { return static_cast<long long>(get_prop_("tag").number()); }
    void set_tag(long long v) const { set_prop_("tag", v); }
    std::string tag_string() const { return get_prop_("tag_string").str(); }
    void set_tag_string(const std::string& v) const { set_prop_("tag_string", v); }
    std::string accessible_name() const { return get_prop_("accessible_name").str(); }
    void set_accessible_name(const std::string& v) const { set_prop_("accessible_name", v); }
    std::optional<aylis::Component> popup_menu() const { return get_ref_("popup_menu"); }
    void set_popup_menu(const std::optional<aylis::Component>& v) const { set_ref_("popup_menu", v); }
    std::optional<aylis::Component> hover_card() const { return get_ref_("hover_card"); }
    void set_hover_card(const std::optional<aylis::Component>& v) const { set_ref_("hover_card", v); }
    double hover_delay() const { return get_prop_("hover_delay").number(); }
    void set_hover_delay(double v) const { set_prop_("hover_delay", v); }
    std::string on_click() const { return get_prop_("on_click").str(); }
    void set_on_click(const std::string& v) const { set_prop_("on_click", v); }
    std::string on_dbl_click() const { return get_prop_("on_dbl_click").str(); }
    void set_on_dbl_click(const std::string& v) const { set_prop_("on_dbl_click", v); }
    std::string on_long_press() const { return get_prop_("on_long_press").str(); }
    void set_on_long_press(const std::string& v) const { set_prop_("on_long_press", v); }
    std::string on_pointer_down() const { return get_prop_("on_pointer_down").str(); }
    void set_on_pointer_down(const std::string& v) const { set_prop_("on_pointer_down", v); }
    std::string on_pointer_up() const { return get_prop_("on_pointer_up").str(); }
    void set_on_pointer_up(const std::string& v) const { set_prop_("on_pointer_up", v); }
    std::string on_pointer_move() const { return get_prop_("on_pointer_move").str(); }
    void set_on_pointer_move(const std::string& v) const { set_prop_("on_pointer_move", v); }
    std::string on_pointer_enter() const { return get_prop_("on_pointer_enter").str(); }
    void set_on_pointer_enter(const std::string& v) const { set_prop_("on_pointer_enter", v); }
    std::string on_pointer_leave() const { return get_prop_("on_pointer_leave").str(); }
    void set_on_pointer_leave(const std::string& v) const { set_prop_("on_pointer_leave", v); }
    std::string on_wheel() const { return get_prop_("on_wheel").str(); }
    void set_on_wheel(const std::string& v) const { set_prop_("on_wheel", v); }
    std::string on_gesture() const { return get_prop_("on_gesture").str(); }
    void set_on_gesture(const std::string& v) const { set_prop_("on_gesture", v); }
    std::string on_swipe() const { return get_prop_("on_swipe").str(); }
    void set_on_swipe(const std::string& v) const { set_prop_("on_swipe", v); }
    std::string on_key_up() const { return get_prop_("on_key_up").str(); }
    void set_on_key_up(const std::string& v) const { set_prop_("on_key_up", v); }
    std::string on_enter() const { return get_prop_("on_enter").str(); }
    void set_on_enter(const std::string& v) const { set_prop_("on_enter", v); }
    std::string on_exit() const { return get_prop_("on_exit").str(); }
    void set_on_exit(const std::string& v) const { set_prop_("on_exit", v); }
    std::string on_resize() const { return get_prop_("on_resize").str(); }
    void set_on_resize(const std::string& v) const { set_prop_("on_resize", v); }
    std::string on_drag_move() const { return get_prop_("on_drag_move").str(); }
    void set_on_drag_move(const std::string& v) const { set_prop_("on_drag_move", v); }
    std::string on_drag_leave() const { return get_prop_("on_drag_leave").str(); }
    void set_on_drag_leave(const std::string& v) const { set_prop_("on_drag_leave", v); }
    std::string on_drag_drop() const { return get_prop_("on_drag_drop").str(); }
    void set_on_drag_drop(const std::string& v) const { set_prop_("on_drag_drop", v); }
    std::string on_drag_end() const { return get_prop_("on_drag_end").str(); }
    void set_on_drag_end(const std::string& v) const { set_prop_("on_drag_end", v); }
    std::string on_files_enter() const { return get_prop_("on_files_enter").str(); }
    void set_on_files_enter(const std::string& v) const { set_prop_("on_files_enter", v); }
    std::string on_files_over() const { return get_prop_("on_files_over").str(); }
    void set_on_files_over(const std::string& v) const { set_prop_("on_files_over", v); }
    std::string on_files_leave() const { return get_prop_("on_files_leave").str(); }
    void set_on_files_leave(const std::string& v) const { set_prop_("on_files_leave", v); }
    std::string on_files_drop() const { return get_prop_("on_files_drop").str(); }
    void set_on_files_drop(const std::string& v) const { set_prop_("on_files_drop", v); }
    void set_focus() const { tell_("focus", {{"target", aylis::Json(id_)}}); }
    double content_height(double width) const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "content_height"}, {"args", aylis::Json::array({width})}}).number(); }
    void begin_drag_files(const std::vector<std::string>& paths) const { tell_("invoke", {{"target", aylis::Json(id_)}, {"method", "begin_drag_files"}, {"args", aylis::Json::array({join_(paths)})}}); }
};

// Um Circle de um form.
struct Circle : aylis::Component {
    Circle() = default;
    explicit Circle(const aylis::Component& c) : aylis::Component(c) {}
    aylis::Color fill() const { return aylis::Color::from_json(get_prop_("fill")); }
    void set_fill(const aylis::Color& v) const { set_prop_("fill", v.to_json()); }
    aylis::Color stroke() const { return aylis::Color::from_json(get_prop_("stroke")); }
    void set_stroke(const aylis::Color& v) const { set_prop_("stroke", v.to_json()); }
    double stroke_width() const { return get_prop_("stroke_width").number(); }
    void set_stroke_width(double v) const { set_prop_("stroke_width", v); }
    double left() const { return get_prop_("left").number(); }
    void set_left(double v) const { set_prop_("left", v); }
    double top() const { return get_prop_("top").number(); }
    void set_top(double v) const { set_prop_("top", v); }
    double width() const { return get_prop_("width").number(); }
    void set_width(double v) const { set_prop_("width", v); }
    double height() const { return get_prop_("height").number(); }
    void set_height(double v) const { set_prop_("height", v); }
    Align align() const { return enum_of_<Align>(get_prop_("align"), Align_names); }
    void set_align(Align v) const { set_prop_("align", aylis::Json(Align_names[static_cast<int>(v)])); }
    std::vector<Anchor> anchors() const { return enum_list_<Anchor>(get_prop_("anchors"), Anchor_names); }
    void set_anchors(const std::vector<Anchor>& v) const { set_prop_("anchors", enum_names_(v, Anchor_names)); }
    aylis::Bounds margins() const { return aylis::Bounds::from_json(get_prop_("margins")); }
    void set_margins(const aylis::Bounds& v) const { set_prop_("margins", v.to_json()); }
    aylis::Bounds padding() const { return aylis::Bounds::from_json(get_prop_("padding")); }
    void set_padding(const aylis::Bounds& v) const { set_prop_("padding", v.to_json()); }
    bool visible() const { return get_prop_("visible").boolean(); }
    void set_visible(bool v) const { set_prop_("visible", v); }
    bool enabled() const { return get_prop_("enabled").boolean(); }
    void set_enabled(bool v) const { set_prop_("enabled", v); }
    bool hit_test() const { return get_prop_("hit_test").boolean(); }
    void set_hit_test(bool v) const { set_prop_("hit_test", v); }
    bool clip_children() const { return get_prop_("clip_children").boolean(); }
    void set_clip_children(bool v) const { set_prop_("clip_children", v); }
    bool inherit_state() const { return get_prop_("inherit_state").boolean(); }
    void set_inherit_state(bool v) const { set_prop_("inherit_state", v); }
    bool translate() const { return get_prop_("translate").boolean(); }
    void set_translate(bool v) const { set_prop_("translate", v); }
    bool captures_wheel() const { return get_prop_("captures_wheel").boolean(); }
    void set_captures_wheel(bool v) const { set_prop_("captures_wheel", v); }
    bool captures_gesture() const { return get_prop_("captures_gesture").boolean(); }
    void set_captures_gesture(bool v) const { set_prop_("captures_gesture", v); }
    bool can_focus() const { return get_prop_("can_focus").boolean(); }
    void set_can_focus(bool v) const { set_prop_("can_focus", v); }
    bool draggable() const { return get_prop_("draggable").boolean(); }
    void set_draggable(bool v) const { set_prop_("draggable", v); }
    bool accepts_drops() const { return get_prop_("accepts_drops").boolean(); }
    void set_accepts_drops(bool v) const { set_prop_("accepts_drops", v); }
    bool drop_outline() const { return get_prop_("drop_outline").boolean(); }
    void set_drop_outline(bool v) const { set_prop_("drop_outline", v); }
    bool accepts_files() const { return get_prop_("accepts_files").boolean(); }
    void set_accepts_files(bool v) const { set_prop_("accepts_files", v); }
    bool captures_zoom_wheel() const { return get_prop_("captures_zoom_wheel").boolean(); }
    void set_captures_zoom_wheel(bool v) const { set_prop_("captures_zoom_wheel", v); }
    std::string drag_data() const { return get_prop_("drag_data").str(); }
    void set_drag_data(const std::string& v) const { set_prop_("drag_data", v); }
    std::string drag_label() const { return get_prop_("drag_label").str(); }
    void set_drag_label(const std::string& v) const { set_prop_("drag_label", v); }
    std::optional<aylis::Component> drag_image() const { return get_ref_("drag_image"); }
    void set_drag_image(const std::optional<aylis::Component>& v) const { set_ref_("drag_image", v); }
    std::string drop_types() const { return get_prop_("drop_types").str(); }
    void set_drop_types(const std::string& v) const { set_prop_("drop_types", v); }
    bool tab_stop() const { return get_prop_("tab_stop").boolean(); }
    void set_tab_stop(bool v) const { set_prop_("tab_stop", v); }
    CursorShape cursor() const { return enum_of_<CursorShape>(get_prop_("cursor"), CursorShape_names); }
    void set_cursor(CursorShape v) const { set_prop_("cursor", aylis::Json(CursorShape_names[static_cast<int>(v)])); }
    double opacity() const { return get_prop_("opacity").number(); }
    void set_opacity(double v) const { set_prop_("opacity", v); }
    BlendMode blend_mode() const { return enum_of_<BlendMode>(get_prop_("blend_mode"), BlendMode_names); }
    void set_blend_mode(BlendMode v) const { set_prop_("blend_mode", aylis::Json(BlendMode_names[static_cast<int>(v)])); }
    bool cache_layer() const { return get_prop_("cache_layer").boolean(); }
    void set_cache_layer(bool v) const { set_prop_("cache_layer", v); }
    double rotation() const { return get_prop_("rotation").number(); }
    void set_rotation(double v) const { set_prop_("rotation", v); }
    double scale() const { return get_prop_("scale").number(); }
    void set_scale(double v) const { set_prop_("scale", v); }
    double translate_x() const { return get_prop_("translate_x").number(); }
    void set_translate_x(double v) const { set_prop_("translate_x", v); }
    double translate_y() const { return get_prop_("translate_y").number(); }
    void set_translate_y(double v) const { set_prop_("translate_y", v); }
    double aspect_ratio() const { return get_prop_("aspect_ratio").number(); }
    void set_aspect_ratio(double v) const { set_prop_("aspect_ratio", v); }
    double max_width() const { return get_prop_("max_width").number(); }
    void set_max_width(double v) const { set_prop_("max_width", v); }
    double min_width() const { return get_prop_("min_width").number(); }
    void set_min_width(double v) const { set_prop_("min_width", v); }
    double min_height() const { return get_prop_("min_height").number(); }
    void set_min_height(double v) const { set_prop_("min_height", v); }
    double max_height() const { return get_prop_("max_height").number(); }
    void set_max_height(double v) const { set_prop_("max_height", v); }
    SelfAlign self_align() const { return enum_of_<SelfAlign>(get_prop_("self_align"), SelfAlign_names); }
    void set_self_align(SelfAlign v) const { set_prop_("self_align", aylis::Json(SelfAlign_names[static_cast<int>(v)])); }
    bool auto_size() const { return get_prop_("auto_size").boolean(); }
    void set_auto_size(bool v) const { set_prop_("auto_size", v); }
    bool auto_width() const { return get_prop_("auto_width").boolean(); }
    void set_auto_width(bool v) const { set_prop_("auto_width", v); }
    long long column_span() const { return static_cast<long long>(get_prop_("column_span").number()); }
    void set_column_span(long long v) const { set_prop_("column_span", v); }
    long long grid_row() const { return static_cast<long long>(get_prop_("grid_row").number()); }
    void set_grid_row(long long v) const { set_prop_("grid_row", v); }
    long long grid_column() const { return static_cast<long long>(get_prop_("grid_column").number()); }
    void set_grid_column(long long v) const { set_prop_("grid_column", v); }
    long long row_span() const { return static_cast<long long>(get_prop_("row_span").number()); }
    void set_row_span(long long v) const { set_prop_("row_span", v); }
    double grow() const { return get_prop_("grow").number(); }
    void set_grow(double v) const { set_prop_("grow", v); }
    std::optional<aylis::Shadow> shadow() const { return aylis::Shadow::from_json(get_prop_("shadow")); }
    void set_shadow(const std::optional<aylis::Shadow>& v) const { set_prop_("shadow", (v ? v->to_json() : std::string())); }
    CircleStyle style() const { return enum_of_<CircleStyle>(get_prop_("style"), CircleStyle_names); }
    void set_style(CircleStyle v) const { set_prop_("style", aylis::Json(CircleStyle_names[static_cast<int>(v)])); }
    ThemeName theme() const { return enum_of_<ThemeName>(get_prop_("theme"), ThemeName_names); }
    void set_theme(ThemeName v) const { set_prop_("theme", aylis::Json(ThemeName_names[static_cast<int>(v)])); }
    aylis::Color border_color() const { return aylis::Color::from_json(get_prop_("border_color")); }
    void set_border_color(const aylis::Color& v) const { set_prop_("border_color", v.to_json()); }
    aylis::Color text_color() const { return aylis::Color::from_json(get_prop_("text_color")); }
    void set_text_color(const aylis::Color& v) const { set_prop_("text_color", v.to_json()); }
    aylis::Color accent_color() const { return aylis::Color::from_json(get_prop_("accent_color")); }
    void set_accent_color(const aylis::Color& v) const { set_prop_("accent_color", v.to_json()); }
    aylis::Color success_color() const { return aylis::Color::from_json(get_prop_("success_color")); }
    void set_success_color(const aylis::Color& v) const { set_prop_("success_color", v.to_json()); }
    aylis::Color warning_color() const { return aylis::Color::from_json(get_prop_("warning_color")); }
    void set_warning_color(const aylis::Color& v) const { set_prop_("warning_color", v.to_json()); }
    aylis::Color danger_color() const { return aylis::Color::from_json(get_prop_("danger_color")); }
    void set_danger_color(const aylis::Color& v) const { set_prop_("danger_color", v.to_json()); }
    std::string font_family() const { return get_prop_("font_family").str(); }
    void set_font_family(const std::string& v) const { set_prop_("font_family", v); }
    double font_size() const { return get_prop_("font_size").number(); }
    void set_font_size(double v) const { set_prop_("font_size", v); }
    FontWeight font_weight() const { return enum_of_<FontWeight>(get_prop_("font_weight"), FontWeight_names); }
    void set_font_weight(FontWeight v) const { set_prop_("font_weight", aylis::Json(FontWeight_names[static_cast<int>(v)])); }
    bool font_italic() const { return get_prop_("font_italic").boolean(); }
    void set_font_italic(bool v) const { set_prop_("font_italic", v); }
    bool font_underline() const { return get_prop_("font_underline").boolean(); }
    void set_font_underline(bool v) const { set_prop_("font_underline", v); }
    bool font_strikeout() const { return get_prop_("font_strikeout").boolean(); }
    void set_font_strikeout(bool v) const { set_prop_("font_strikeout", v); }
    std::string hint() const { return get_prop_("hint").str(); }
    void set_hint(const std::string& v) const { set_prop_("hint", v); }
    long long tag() const { return static_cast<long long>(get_prop_("tag").number()); }
    void set_tag(long long v) const { set_prop_("tag", v); }
    std::string tag_string() const { return get_prop_("tag_string").str(); }
    void set_tag_string(const std::string& v) const { set_prop_("tag_string", v); }
    std::string accessible_name() const { return get_prop_("accessible_name").str(); }
    void set_accessible_name(const std::string& v) const { set_prop_("accessible_name", v); }
    std::optional<aylis::Component> popup_menu() const { return get_ref_("popup_menu"); }
    void set_popup_menu(const std::optional<aylis::Component>& v) const { set_ref_("popup_menu", v); }
    std::optional<aylis::Component> hover_card() const { return get_ref_("hover_card"); }
    void set_hover_card(const std::optional<aylis::Component>& v) const { set_ref_("hover_card", v); }
    double hover_delay() const { return get_prop_("hover_delay").number(); }
    void set_hover_delay(double v) const { set_prop_("hover_delay", v); }
    std::string on_click() const { return get_prop_("on_click").str(); }
    void set_on_click(const std::string& v) const { set_prop_("on_click", v); }
    std::string on_dbl_click() const { return get_prop_("on_dbl_click").str(); }
    void set_on_dbl_click(const std::string& v) const { set_prop_("on_dbl_click", v); }
    std::string on_long_press() const { return get_prop_("on_long_press").str(); }
    void set_on_long_press(const std::string& v) const { set_prop_("on_long_press", v); }
    std::string on_pointer_down() const { return get_prop_("on_pointer_down").str(); }
    void set_on_pointer_down(const std::string& v) const { set_prop_("on_pointer_down", v); }
    std::string on_pointer_up() const { return get_prop_("on_pointer_up").str(); }
    void set_on_pointer_up(const std::string& v) const { set_prop_("on_pointer_up", v); }
    std::string on_pointer_move() const { return get_prop_("on_pointer_move").str(); }
    void set_on_pointer_move(const std::string& v) const { set_prop_("on_pointer_move", v); }
    std::string on_pointer_enter() const { return get_prop_("on_pointer_enter").str(); }
    void set_on_pointer_enter(const std::string& v) const { set_prop_("on_pointer_enter", v); }
    std::string on_pointer_leave() const { return get_prop_("on_pointer_leave").str(); }
    void set_on_pointer_leave(const std::string& v) const { set_prop_("on_pointer_leave", v); }
    std::string on_wheel() const { return get_prop_("on_wheel").str(); }
    void set_on_wheel(const std::string& v) const { set_prop_("on_wheel", v); }
    std::string on_gesture() const { return get_prop_("on_gesture").str(); }
    void set_on_gesture(const std::string& v) const { set_prop_("on_gesture", v); }
    std::string on_swipe() const { return get_prop_("on_swipe").str(); }
    void set_on_swipe(const std::string& v) const { set_prop_("on_swipe", v); }
    std::string on_key_up() const { return get_prop_("on_key_up").str(); }
    void set_on_key_up(const std::string& v) const { set_prop_("on_key_up", v); }
    std::string on_enter() const { return get_prop_("on_enter").str(); }
    void set_on_enter(const std::string& v) const { set_prop_("on_enter", v); }
    std::string on_exit() const { return get_prop_("on_exit").str(); }
    void set_on_exit(const std::string& v) const { set_prop_("on_exit", v); }
    std::string on_resize() const { return get_prop_("on_resize").str(); }
    void set_on_resize(const std::string& v) const { set_prop_("on_resize", v); }
    std::string on_drag_move() const { return get_prop_("on_drag_move").str(); }
    void set_on_drag_move(const std::string& v) const { set_prop_("on_drag_move", v); }
    std::string on_drag_leave() const { return get_prop_("on_drag_leave").str(); }
    void set_on_drag_leave(const std::string& v) const { set_prop_("on_drag_leave", v); }
    std::string on_drag_drop() const { return get_prop_("on_drag_drop").str(); }
    void set_on_drag_drop(const std::string& v) const { set_prop_("on_drag_drop", v); }
    std::string on_drag_end() const { return get_prop_("on_drag_end").str(); }
    void set_on_drag_end(const std::string& v) const { set_prop_("on_drag_end", v); }
    std::string on_files_enter() const { return get_prop_("on_files_enter").str(); }
    void set_on_files_enter(const std::string& v) const { set_prop_("on_files_enter", v); }
    std::string on_files_over() const { return get_prop_("on_files_over").str(); }
    void set_on_files_over(const std::string& v) const { set_prop_("on_files_over", v); }
    std::string on_files_leave() const { return get_prop_("on_files_leave").str(); }
    void set_on_files_leave(const std::string& v) const { set_prop_("on_files_leave", v); }
    std::string on_files_drop() const { return get_prop_("on_files_drop").str(); }
    void set_on_files_drop(const std::string& v) const { set_prop_("on_files_drop", v); }
    double content_height(double width) const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "content_height"}, {"args", aylis::Json::array({width})}}).number(); }
    void begin_drag_files(const std::vector<std::string>& paths) const { tell_("invoke", {{"target", aylis::Json(id_)}, {"method", "begin_drag_files"}, {"args", aylis::Json::array({join_(paths)})}}); }
};

// Um ComboBox de um form.
struct ComboBox : aylis::Component {
    ComboBox() = default;
    explicit ComboBox(const aylis::Component& c) : aylis::Component(c) {}
    std::vector<std::string> items() const { return list_of_(get_prop_("items")); }
    void set_items(const std::vector<std::string>& v) const { set_prop_("items", join_(v)); }
    std::string values() const { return get_prop_("values").str(); }
    void set_values(const std::string& v) const { set_prop_("values", v); }
    long long item_index() const { return static_cast<long long>(get_prop_("item_index").number()); }
    void set_item_index(long long v) const { set_prop_("item_index", v); }
    TextAlign h_align() const { return enum_of_<TextAlign>(get_prop_("h_align"), TextAlign_names); }
    void set_h_align(TextAlign v) const { set_prop_("h_align", aylis::Json(TextAlign_names[static_cast<int>(v)])); }
    Trimming trimming() const { return enum_of_<Trimming>(get_prop_("trimming"), Trimming_names); }
    void set_trimming(Trimming v) const { set_prop_("trimming", aylis::Json(Trimming_names[static_cast<int>(v)])); }
    ComboArrow arrow() const { return enum_of_<ComboArrow>(get_prop_("arrow"), ComboArrow_names); }
    void set_arrow(ComboArrow v) const { set_prop_("arrow", aylis::Json(ComboArrow_names[static_cast<int>(v)])); }
    bool sensitive() const { return get_prop_("sensitive").boolean(); }
    void set_sensitive(bool v) const { set_prop_("sensitive", v); }
    std::vector<std::string> groups() const { return list_of_(get_prop_("groups")); }
    void set_groups(const std::vector<std::string>& v) const { set_prop_("groups", join_(v)); }
    std::vector<std::string> disabled_items() const { return list_of_(get_prop_("disabled_items")); }
    void set_disabled_items(const std::vector<std::string>& v) const { set_prop_("disabled_items", join_(v)); }
    long long drop_down_count() const { return static_cast<long long>(get_prop_("drop_down_count").number()); }
    void set_drop_down_count(long long v) const { set_prop_("drop_down_count", v); }
    std::string label() const { return get_prop_("label").str(); }
    void set_label(const std::string& v) const { set_prop_("label", v); }
    bool clear_button() const { return get_prop_("clear_button").boolean(); }
    void set_clear_button(bool v) const { set_prop_("clear_button", v); }
    ComboSearch search() const { return enum_of_<ComboSearch>(get_prop_("search"), ComboSearch_names); }
    void set_search(ComboSearch v) const { set_prop_("search", aylis::Json(ComboSearch_names[static_cast<int>(v)])); }
    long long search_threshold() const { return static_cast<long long>(get_prop_("search_threshold").number()); }
    void set_search_threshold(long long v) const { set_prop_("search_threshold", v); }
    std::string search_placeholder() const { return get_prop_("search_placeholder").str(); }
    void set_search_placeholder(const std::string& v) const { set_prop_("search_placeholder", v); }
    bool free_text() const { return get_prop_("free_text").boolean(); }
    void set_free_text(bool v) const { set_prop_("free_text", v); }
    std::string placeholder() const { return get_prop_("placeholder").str(); }
    void set_placeholder(const std::string& v) const { set_prop_("placeholder", v); }
    long long max_length() const { return static_cast<long long>(get_prop_("max_length").number()); }
    void set_max_length(long long v) const { set_prop_("max_length", v); }
    std::string on_change() const { return get_prop_("on_change").str(); }
    void set_on_change(const std::string& v) const { set_prop_("on_change", v); }
    std::string value() const { return get_prop_("value").str(); }
    void set_value(const std::string& v) const { set_prop_("value", v); }
    double left() const { return get_prop_("left").number(); }
    void set_left(double v) const { set_prop_("left", v); }
    double top() const { return get_prop_("top").number(); }
    void set_top(double v) const { set_prop_("top", v); }
    double width() const { return get_prop_("width").number(); }
    void set_width(double v) const { set_prop_("width", v); }
    double height() const { return get_prop_("height").number(); }
    void set_height(double v) const { set_prop_("height", v); }
    Align align() const { return enum_of_<Align>(get_prop_("align"), Align_names); }
    void set_align(Align v) const { set_prop_("align", aylis::Json(Align_names[static_cast<int>(v)])); }
    std::vector<Anchor> anchors() const { return enum_list_<Anchor>(get_prop_("anchors"), Anchor_names); }
    void set_anchors(const std::vector<Anchor>& v) const { set_prop_("anchors", enum_names_(v, Anchor_names)); }
    aylis::Bounds margins() const { return aylis::Bounds::from_json(get_prop_("margins")); }
    void set_margins(const aylis::Bounds& v) const { set_prop_("margins", v.to_json()); }
    aylis::Bounds padding() const { return aylis::Bounds::from_json(get_prop_("padding")); }
    void set_padding(const aylis::Bounds& v) const { set_prop_("padding", v.to_json()); }
    bool visible() const { return get_prop_("visible").boolean(); }
    void set_visible(bool v) const { set_prop_("visible", v); }
    bool enabled() const { return get_prop_("enabled").boolean(); }
    void set_enabled(bool v) const { set_prop_("enabled", v); }
    bool hit_test() const { return get_prop_("hit_test").boolean(); }
    void set_hit_test(bool v) const { set_prop_("hit_test", v); }
    bool clip_children() const { return get_prop_("clip_children").boolean(); }
    void set_clip_children(bool v) const { set_prop_("clip_children", v); }
    bool inherit_state() const { return get_prop_("inherit_state").boolean(); }
    void set_inherit_state(bool v) const { set_prop_("inherit_state", v); }
    bool translate() const { return get_prop_("translate").boolean(); }
    void set_translate(bool v) const { set_prop_("translate", v); }
    bool captures_wheel() const { return get_prop_("captures_wheel").boolean(); }
    void set_captures_wheel(bool v) const { set_prop_("captures_wheel", v); }
    bool captures_gesture() const { return get_prop_("captures_gesture").boolean(); }
    void set_captures_gesture(bool v) const { set_prop_("captures_gesture", v); }
    bool can_focus() const { return get_prop_("can_focus").boolean(); }
    void set_can_focus(bool v) const { set_prop_("can_focus", v); }
    bool draggable() const { return get_prop_("draggable").boolean(); }
    void set_draggable(bool v) const { set_prop_("draggable", v); }
    bool accepts_drops() const { return get_prop_("accepts_drops").boolean(); }
    void set_accepts_drops(bool v) const { set_prop_("accepts_drops", v); }
    bool drop_outline() const { return get_prop_("drop_outline").boolean(); }
    void set_drop_outline(bool v) const { set_prop_("drop_outline", v); }
    bool accepts_files() const { return get_prop_("accepts_files").boolean(); }
    void set_accepts_files(bool v) const { set_prop_("accepts_files", v); }
    bool captures_zoom_wheel() const { return get_prop_("captures_zoom_wheel").boolean(); }
    void set_captures_zoom_wheel(bool v) const { set_prop_("captures_zoom_wheel", v); }
    std::string drag_data() const { return get_prop_("drag_data").str(); }
    void set_drag_data(const std::string& v) const { set_prop_("drag_data", v); }
    std::string drag_label() const { return get_prop_("drag_label").str(); }
    void set_drag_label(const std::string& v) const { set_prop_("drag_label", v); }
    std::optional<aylis::Component> drag_image() const { return get_ref_("drag_image"); }
    void set_drag_image(const std::optional<aylis::Component>& v) const { set_ref_("drag_image", v); }
    std::string drop_types() const { return get_prop_("drop_types").str(); }
    void set_drop_types(const std::string& v) const { set_prop_("drop_types", v); }
    bool tab_stop() const { return get_prop_("tab_stop").boolean(); }
    void set_tab_stop(bool v) const { set_prop_("tab_stop", v); }
    CursorShape cursor() const { return enum_of_<CursorShape>(get_prop_("cursor"), CursorShape_names); }
    void set_cursor(CursorShape v) const { set_prop_("cursor", aylis::Json(CursorShape_names[static_cast<int>(v)])); }
    double opacity() const { return get_prop_("opacity").number(); }
    void set_opacity(double v) const { set_prop_("opacity", v); }
    BlendMode blend_mode() const { return enum_of_<BlendMode>(get_prop_("blend_mode"), BlendMode_names); }
    void set_blend_mode(BlendMode v) const { set_prop_("blend_mode", aylis::Json(BlendMode_names[static_cast<int>(v)])); }
    bool cache_layer() const { return get_prop_("cache_layer").boolean(); }
    void set_cache_layer(bool v) const { set_prop_("cache_layer", v); }
    double rotation() const { return get_prop_("rotation").number(); }
    void set_rotation(double v) const { set_prop_("rotation", v); }
    double scale() const { return get_prop_("scale").number(); }
    void set_scale(double v) const { set_prop_("scale", v); }
    double translate_x() const { return get_prop_("translate_x").number(); }
    void set_translate_x(double v) const { set_prop_("translate_x", v); }
    double translate_y() const { return get_prop_("translate_y").number(); }
    void set_translate_y(double v) const { set_prop_("translate_y", v); }
    double aspect_ratio() const { return get_prop_("aspect_ratio").number(); }
    void set_aspect_ratio(double v) const { set_prop_("aspect_ratio", v); }
    double max_width() const { return get_prop_("max_width").number(); }
    void set_max_width(double v) const { set_prop_("max_width", v); }
    double min_width() const { return get_prop_("min_width").number(); }
    void set_min_width(double v) const { set_prop_("min_width", v); }
    double min_height() const { return get_prop_("min_height").number(); }
    void set_min_height(double v) const { set_prop_("min_height", v); }
    double max_height() const { return get_prop_("max_height").number(); }
    void set_max_height(double v) const { set_prop_("max_height", v); }
    SelfAlign self_align() const { return enum_of_<SelfAlign>(get_prop_("self_align"), SelfAlign_names); }
    void set_self_align(SelfAlign v) const { set_prop_("self_align", aylis::Json(SelfAlign_names[static_cast<int>(v)])); }
    bool auto_size() const { return get_prop_("auto_size").boolean(); }
    void set_auto_size(bool v) const { set_prop_("auto_size", v); }
    bool auto_width() const { return get_prop_("auto_width").boolean(); }
    void set_auto_width(bool v) const { set_prop_("auto_width", v); }
    long long column_span() const { return static_cast<long long>(get_prop_("column_span").number()); }
    void set_column_span(long long v) const { set_prop_("column_span", v); }
    long long grid_row() const { return static_cast<long long>(get_prop_("grid_row").number()); }
    void set_grid_row(long long v) const { set_prop_("grid_row", v); }
    long long grid_column() const { return static_cast<long long>(get_prop_("grid_column").number()); }
    void set_grid_column(long long v) const { set_prop_("grid_column", v); }
    long long row_span() const { return static_cast<long long>(get_prop_("row_span").number()); }
    void set_row_span(long long v) const { set_prop_("row_span", v); }
    double grow() const { return get_prop_("grow").number(); }
    void set_grow(double v) const { set_prop_("grow", v); }
    std::optional<aylis::Shadow> shadow() const { return aylis::Shadow::from_json(get_prop_("shadow")); }
    void set_shadow(const std::optional<aylis::Shadow>& v) const { set_prop_("shadow", (v ? v->to_json() : std::string())); }
    ComboBoxStyle style() const { return enum_of_<ComboBoxStyle>(get_prop_("style"), ComboBoxStyle_names); }
    void set_style(ComboBoxStyle v) const { set_prop_("style", aylis::Json(ComboBoxStyle_names[static_cast<int>(v)])); }
    ThemeName theme() const { return enum_of_<ThemeName>(get_prop_("theme"), ThemeName_names); }
    void set_theme(ThemeName v) const { set_prop_("theme", aylis::Json(ThemeName_names[static_cast<int>(v)])); }
    aylis::Color fill() const { return aylis::Color::from_json(get_prop_("fill")); }
    void set_fill(const aylis::Color& v) const { set_prop_("fill", v.to_json()); }
    aylis::Color border_color() const { return aylis::Color::from_json(get_prop_("border_color")); }
    void set_border_color(const aylis::Color& v) const { set_prop_("border_color", v.to_json()); }
    aylis::Color text_color() const { return aylis::Color::from_json(get_prop_("text_color")); }
    void set_text_color(const aylis::Color& v) const { set_prop_("text_color", v.to_json()); }
    aylis::Color accent_color() const { return aylis::Color::from_json(get_prop_("accent_color")); }
    void set_accent_color(const aylis::Color& v) const { set_prop_("accent_color", v.to_json()); }
    aylis::Color success_color() const { return aylis::Color::from_json(get_prop_("success_color")); }
    void set_success_color(const aylis::Color& v) const { set_prop_("success_color", v.to_json()); }
    aylis::Color warning_color() const { return aylis::Color::from_json(get_prop_("warning_color")); }
    void set_warning_color(const aylis::Color& v) const { set_prop_("warning_color", v.to_json()); }
    aylis::Color danger_color() const { return aylis::Color::from_json(get_prop_("danger_color")); }
    void set_danger_color(const aylis::Color& v) const { set_prop_("danger_color", v.to_json()); }
    std::string font_family() const { return get_prop_("font_family").str(); }
    void set_font_family(const std::string& v) const { set_prop_("font_family", v); }
    double font_size() const { return get_prop_("font_size").number(); }
    void set_font_size(double v) const { set_prop_("font_size", v); }
    FontWeight font_weight() const { return enum_of_<FontWeight>(get_prop_("font_weight"), FontWeight_names); }
    void set_font_weight(FontWeight v) const { set_prop_("font_weight", aylis::Json(FontWeight_names[static_cast<int>(v)])); }
    bool font_italic() const { return get_prop_("font_italic").boolean(); }
    void set_font_italic(bool v) const { set_prop_("font_italic", v); }
    bool font_underline() const { return get_prop_("font_underline").boolean(); }
    void set_font_underline(bool v) const { set_prop_("font_underline", v); }
    bool font_strikeout() const { return get_prop_("font_strikeout").boolean(); }
    void set_font_strikeout(bool v) const { set_prop_("font_strikeout", v); }
    std::string hint() const { return get_prop_("hint").str(); }
    void set_hint(const std::string& v) const { set_prop_("hint", v); }
    long long tag() const { return static_cast<long long>(get_prop_("tag").number()); }
    void set_tag(long long v) const { set_prop_("tag", v); }
    std::string tag_string() const { return get_prop_("tag_string").str(); }
    void set_tag_string(const std::string& v) const { set_prop_("tag_string", v); }
    std::string accessible_name() const { return get_prop_("accessible_name").str(); }
    void set_accessible_name(const std::string& v) const { set_prop_("accessible_name", v); }
    std::optional<aylis::Component> popup_menu() const { return get_ref_("popup_menu"); }
    void set_popup_menu(const std::optional<aylis::Component>& v) const { set_ref_("popup_menu", v); }
    std::optional<aylis::Component> hover_card() const { return get_ref_("hover_card"); }
    void set_hover_card(const std::optional<aylis::Component>& v) const { set_ref_("hover_card", v); }
    double hover_delay() const { return get_prop_("hover_delay").number(); }
    void set_hover_delay(double v) const { set_prop_("hover_delay", v); }
    std::string on_click() const { return get_prop_("on_click").str(); }
    void set_on_click(const std::string& v) const { set_prop_("on_click", v); }
    std::string on_dbl_click() const { return get_prop_("on_dbl_click").str(); }
    void set_on_dbl_click(const std::string& v) const { set_prop_("on_dbl_click", v); }
    std::string on_long_press() const { return get_prop_("on_long_press").str(); }
    void set_on_long_press(const std::string& v) const { set_prop_("on_long_press", v); }
    std::string on_pointer_down() const { return get_prop_("on_pointer_down").str(); }
    void set_on_pointer_down(const std::string& v) const { set_prop_("on_pointer_down", v); }
    std::string on_pointer_up() const { return get_prop_("on_pointer_up").str(); }
    void set_on_pointer_up(const std::string& v) const { set_prop_("on_pointer_up", v); }
    std::string on_pointer_move() const { return get_prop_("on_pointer_move").str(); }
    void set_on_pointer_move(const std::string& v) const { set_prop_("on_pointer_move", v); }
    std::string on_pointer_enter() const { return get_prop_("on_pointer_enter").str(); }
    void set_on_pointer_enter(const std::string& v) const { set_prop_("on_pointer_enter", v); }
    std::string on_pointer_leave() const { return get_prop_("on_pointer_leave").str(); }
    void set_on_pointer_leave(const std::string& v) const { set_prop_("on_pointer_leave", v); }
    std::string on_wheel() const { return get_prop_("on_wheel").str(); }
    void set_on_wheel(const std::string& v) const { set_prop_("on_wheel", v); }
    std::string on_gesture() const { return get_prop_("on_gesture").str(); }
    void set_on_gesture(const std::string& v) const { set_prop_("on_gesture", v); }
    std::string on_swipe() const { return get_prop_("on_swipe").str(); }
    void set_on_swipe(const std::string& v) const { set_prop_("on_swipe", v); }
    std::string on_key_up() const { return get_prop_("on_key_up").str(); }
    void set_on_key_up(const std::string& v) const { set_prop_("on_key_up", v); }
    std::string on_enter() const { return get_prop_("on_enter").str(); }
    void set_on_enter(const std::string& v) const { set_prop_("on_enter", v); }
    std::string on_exit() const { return get_prop_("on_exit").str(); }
    void set_on_exit(const std::string& v) const { set_prop_("on_exit", v); }
    std::string on_resize() const { return get_prop_("on_resize").str(); }
    void set_on_resize(const std::string& v) const { set_prop_("on_resize", v); }
    std::string on_drag_move() const { return get_prop_("on_drag_move").str(); }
    void set_on_drag_move(const std::string& v) const { set_prop_("on_drag_move", v); }
    std::string on_drag_leave() const { return get_prop_("on_drag_leave").str(); }
    void set_on_drag_leave(const std::string& v) const { set_prop_("on_drag_leave", v); }
    std::string on_drag_drop() const { return get_prop_("on_drag_drop").str(); }
    void set_on_drag_drop(const std::string& v) const { set_prop_("on_drag_drop", v); }
    std::string on_drag_end() const { return get_prop_("on_drag_end").str(); }
    void set_on_drag_end(const std::string& v) const { set_prop_("on_drag_end", v); }
    std::string on_files_enter() const { return get_prop_("on_files_enter").str(); }
    void set_on_files_enter(const std::string& v) const { set_prop_("on_files_enter", v); }
    std::string on_files_over() const { return get_prop_("on_files_over").str(); }
    void set_on_files_over(const std::string& v) const { set_prop_("on_files_over", v); }
    std::string on_files_leave() const { return get_prop_("on_files_leave").str(); }
    void set_on_files_leave(const std::string& v) const { set_prop_("on_files_leave", v); }
    std::string on_files_drop() const { return get_prop_("on_files_drop").str(); }
    void set_on_files_drop(const std::string& v) const { set_prop_("on_files_drop", v); }
    void set_focus() const { tell_("focus", {{"target", aylis::Json(id_)}}); }
    double content_height(double width) const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "content_height"}, {"args", aylis::Json::array({width})}}).number(); }
    void begin_drag_files(const std::vector<std::string>& paths) const { tell_("invoke", {{"target", aylis::Json(id_)}, {"method", "begin_drag_files"}, {"args", aylis::Json::array({join_(paths)})}}); }
};

// Um Divider de um form.
struct Divider : aylis::Component {
    Divider() = default;
    explicit Divider(const aylis::Component& c) : aylis::Component(c) {}
    bool vertical() const { return get_prop_("vertical").boolean(); }
    void set_vertical(bool v) const { set_prop_("vertical", v); }
    std::string text() const { return get_prop_("text").str(); }
    void set_text(const std::string& v) const { set_prop_("text", v); }
    double thickness() const { return get_prop_("thickness").number(); }
    void set_thickness(double v) const { set_prop_("thickness", v); }
    double left() const { return get_prop_("left").number(); }
    void set_left(double v) const { set_prop_("left", v); }
    double top() const { return get_prop_("top").number(); }
    void set_top(double v) const { set_prop_("top", v); }
    double width() const { return get_prop_("width").number(); }
    void set_width(double v) const { set_prop_("width", v); }
    double height() const { return get_prop_("height").number(); }
    void set_height(double v) const { set_prop_("height", v); }
    Align align() const { return enum_of_<Align>(get_prop_("align"), Align_names); }
    void set_align(Align v) const { set_prop_("align", aylis::Json(Align_names[static_cast<int>(v)])); }
    std::vector<Anchor> anchors() const { return enum_list_<Anchor>(get_prop_("anchors"), Anchor_names); }
    void set_anchors(const std::vector<Anchor>& v) const { set_prop_("anchors", enum_names_(v, Anchor_names)); }
    aylis::Bounds margins() const { return aylis::Bounds::from_json(get_prop_("margins")); }
    void set_margins(const aylis::Bounds& v) const { set_prop_("margins", v.to_json()); }
    aylis::Bounds padding() const { return aylis::Bounds::from_json(get_prop_("padding")); }
    void set_padding(const aylis::Bounds& v) const { set_prop_("padding", v.to_json()); }
    bool visible() const { return get_prop_("visible").boolean(); }
    void set_visible(bool v) const { set_prop_("visible", v); }
    bool enabled() const { return get_prop_("enabled").boolean(); }
    void set_enabled(bool v) const { set_prop_("enabled", v); }
    bool hit_test() const { return get_prop_("hit_test").boolean(); }
    void set_hit_test(bool v) const { set_prop_("hit_test", v); }
    bool clip_children() const { return get_prop_("clip_children").boolean(); }
    void set_clip_children(bool v) const { set_prop_("clip_children", v); }
    bool inherit_state() const { return get_prop_("inherit_state").boolean(); }
    void set_inherit_state(bool v) const { set_prop_("inherit_state", v); }
    bool translate() const { return get_prop_("translate").boolean(); }
    void set_translate(bool v) const { set_prop_("translate", v); }
    bool captures_wheel() const { return get_prop_("captures_wheel").boolean(); }
    void set_captures_wheel(bool v) const { set_prop_("captures_wheel", v); }
    bool captures_gesture() const { return get_prop_("captures_gesture").boolean(); }
    void set_captures_gesture(bool v) const { set_prop_("captures_gesture", v); }
    bool can_focus() const { return get_prop_("can_focus").boolean(); }
    void set_can_focus(bool v) const { set_prop_("can_focus", v); }
    bool draggable() const { return get_prop_("draggable").boolean(); }
    void set_draggable(bool v) const { set_prop_("draggable", v); }
    bool accepts_drops() const { return get_prop_("accepts_drops").boolean(); }
    void set_accepts_drops(bool v) const { set_prop_("accepts_drops", v); }
    bool drop_outline() const { return get_prop_("drop_outline").boolean(); }
    void set_drop_outline(bool v) const { set_prop_("drop_outline", v); }
    bool accepts_files() const { return get_prop_("accepts_files").boolean(); }
    void set_accepts_files(bool v) const { set_prop_("accepts_files", v); }
    bool captures_zoom_wheel() const { return get_prop_("captures_zoom_wheel").boolean(); }
    void set_captures_zoom_wheel(bool v) const { set_prop_("captures_zoom_wheel", v); }
    std::string drag_data() const { return get_prop_("drag_data").str(); }
    void set_drag_data(const std::string& v) const { set_prop_("drag_data", v); }
    std::string drag_label() const { return get_prop_("drag_label").str(); }
    void set_drag_label(const std::string& v) const { set_prop_("drag_label", v); }
    std::optional<aylis::Component> drag_image() const { return get_ref_("drag_image"); }
    void set_drag_image(const std::optional<aylis::Component>& v) const { set_ref_("drag_image", v); }
    std::string drop_types() const { return get_prop_("drop_types").str(); }
    void set_drop_types(const std::string& v) const { set_prop_("drop_types", v); }
    bool tab_stop() const { return get_prop_("tab_stop").boolean(); }
    void set_tab_stop(bool v) const { set_prop_("tab_stop", v); }
    CursorShape cursor() const { return enum_of_<CursorShape>(get_prop_("cursor"), CursorShape_names); }
    void set_cursor(CursorShape v) const { set_prop_("cursor", aylis::Json(CursorShape_names[static_cast<int>(v)])); }
    double opacity() const { return get_prop_("opacity").number(); }
    void set_opacity(double v) const { set_prop_("opacity", v); }
    BlendMode blend_mode() const { return enum_of_<BlendMode>(get_prop_("blend_mode"), BlendMode_names); }
    void set_blend_mode(BlendMode v) const { set_prop_("blend_mode", aylis::Json(BlendMode_names[static_cast<int>(v)])); }
    bool cache_layer() const { return get_prop_("cache_layer").boolean(); }
    void set_cache_layer(bool v) const { set_prop_("cache_layer", v); }
    double rotation() const { return get_prop_("rotation").number(); }
    void set_rotation(double v) const { set_prop_("rotation", v); }
    double scale() const { return get_prop_("scale").number(); }
    void set_scale(double v) const { set_prop_("scale", v); }
    double translate_x() const { return get_prop_("translate_x").number(); }
    void set_translate_x(double v) const { set_prop_("translate_x", v); }
    double translate_y() const { return get_prop_("translate_y").number(); }
    void set_translate_y(double v) const { set_prop_("translate_y", v); }
    double aspect_ratio() const { return get_prop_("aspect_ratio").number(); }
    void set_aspect_ratio(double v) const { set_prop_("aspect_ratio", v); }
    double max_width() const { return get_prop_("max_width").number(); }
    void set_max_width(double v) const { set_prop_("max_width", v); }
    double min_width() const { return get_prop_("min_width").number(); }
    void set_min_width(double v) const { set_prop_("min_width", v); }
    double min_height() const { return get_prop_("min_height").number(); }
    void set_min_height(double v) const { set_prop_("min_height", v); }
    double max_height() const { return get_prop_("max_height").number(); }
    void set_max_height(double v) const { set_prop_("max_height", v); }
    SelfAlign self_align() const { return enum_of_<SelfAlign>(get_prop_("self_align"), SelfAlign_names); }
    void set_self_align(SelfAlign v) const { set_prop_("self_align", aylis::Json(SelfAlign_names[static_cast<int>(v)])); }
    bool auto_size() const { return get_prop_("auto_size").boolean(); }
    void set_auto_size(bool v) const { set_prop_("auto_size", v); }
    bool auto_width() const { return get_prop_("auto_width").boolean(); }
    void set_auto_width(bool v) const { set_prop_("auto_width", v); }
    long long column_span() const { return static_cast<long long>(get_prop_("column_span").number()); }
    void set_column_span(long long v) const { set_prop_("column_span", v); }
    long long grid_row() const { return static_cast<long long>(get_prop_("grid_row").number()); }
    void set_grid_row(long long v) const { set_prop_("grid_row", v); }
    long long grid_column() const { return static_cast<long long>(get_prop_("grid_column").number()); }
    void set_grid_column(long long v) const { set_prop_("grid_column", v); }
    long long row_span() const { return static_cast<long long>(get_prop_("row_span").number()); }
    void set_row_span(long long v) const { set_prop_("row_span", v); }
    double grow() const { return get_prop_("grow").number(); }
    void set_grow(double v) const { set_prop_("grow", v); }
    std::optional<aylis::Shadow> shadow() const { return aylis::Shadow::from_json(get_prop_("shadow")); }
    void set_shadow(const std::optional<aylis::Shadow>& v) const { set_prop_("shadow", (v ? v->to_json() : std::string())); }
    DividerStyle style() const { return enum_of_<DividerStyle>(get_prop_("style"), DividerStyle_names); }
    void set_style(DividerStyle v) const { set_prop_("style", aylis::Json(DividerStyle_names[static_cast<int>(v)])); }
    ThemeName theme() const { return enum_of_<ThemeName>(get_prop_("theme"), ThemeName_names); }
    void set_theme(ThemeName v) const { set_prop_("theme", aylis::Json(ThemeName_names[static_cast<int>(v)])); }
    aylis::Color fill() const { return aylis::Color::from_json(get_prop_("fill")); }
    void set_fill(const aylis::Color& v) const { set_prop_("fill", v.to_json()); }
    aylis::Color border_color() const { return aylis::Color::from_json(get_prop_("border_color")); }
    void set_border_color(const aylis::Color& v) const { set_prop_("border_color", v.to_json()); }
    aylis::Color text_color() const { return aylis::Color::from_json(get_prop_("text_color")); }
    void set_text_color(const aylis::Color& v) const { set_prop_("text_color", v.to_json()); }
    aylis::Color accent_color() const { return aylis::Color::from_json(get_prop_("accent_color")); }
    void set_accent_color(const aylis::Color& v) const { set_prop_("accent_color", v.to_json()); }
    aylis::Color success_color() const { return aylis::Color::from_json(get_prop_("success_color")); }
    void set_success_color(const aylis::Color& v) const { set_prop_("success_color", v.to_json()); }
    aylis::Color warning_color() const { return aylis::Color::from_json(get_prop_("warning_color")); }
    void set_warning_color(const aylis::Color& v) const { set_prop_("warning_color", v.to_json()); }
    aylis::Color danger_color() const { return aylis::Color::from_json(get_prop_("danger_color")); }
    void set_danger_color(const aylis::Color& v) const { set_prop_("danger_color", v.to_json()); }
    std::string font_family() const { return get_prop_("font_family").str(); }
    void set_font_family(const std::string& v) const { set_prop_("font_family", v); }
    double font_size() const { return get_prop_("font_size").number(); }
    void set_font_size(double v) const { set_prop_("font_size", v); }
    FontWeight font_weight() const { return enum_of_<FontWeight>(get_prop_("font_weight"), FontWeight_names); }
    void set_font_weight(FontWeight v) const { set_prop_("font_weight", aylis::Json(FontWeight_names[static_cast<int>(v)])); }
    bool font_italic() const { return get_prop_("font_italic").boolean(); }
    void set_font_italic(bool v) const { set_prop_("font_italic", v); }
    bool font_underline() const { return get_prop_("font_underline").boolean(); }
    void set_font_underline(bool v) const { set_prop_("font_underline", v); }
    bool font_strikeout() const { return get_prop_("font_strikeout").boolean(); }
    void set_font_strikeout(bool v) const { set_prop_("font_strikeout", v); }
    std::string hint() const { return get_prop_("hint").str(); }
    void set_hint(const std::string& v) const { set_prop_("hint", v); }
    long long tag() const { return static_cast<long long>(get_prop_("tag").number()); }
    void set_tag(long long v) const { set_prop_("tag", v); }
    std::string tag_string() const { return get_prop_("tag_string").str(); }
    void set_tag_string(const std::string& v) const { set_prop_("tag_string", v); }
    std::string accessible_name() const { return get_prop_("accessible_name").str(); }
    void set_accessible_name(const std::string& v) const { set_prop_("accessible_name", v); }
    std::optional<aylis::Component> popup_menu() const { return get_ref_("popup_menu"); }
    void set_popup_menu(const std::optional<aylis::Component>& v) const { set_ref_("popup_menu", v); }
    std::optional<aylis::Component> hover_card() const { return get_ref_("hover_card"); }
    void set_hover_card(const std::optional<aylis::Component>& v) const { set_ref_("hover_card", v); }
    double hover_delay() const { return get_prop_("hover_delay").number(); }
    void set_hover_delay(double v) const { set_prop_("hover_delay", v); }
    std::string on_click() const { return get_prop_("on_click").str(); }
    void set_on_click(const std::string& v) const { set_prop_("on_click", v); }
    std::string on_dbl_click() const { return get_prop_("on_dbl_click").str(); }
    void set_on_dbl_click(const std::string& v) const { set_prop_("on_dbl_click", v); }
    std::string on_long_press() const { return get_prop_("on_long_press").str(); }
    void set_on_long_press(const std::string& v) const { set_prop_("on_long_press", v); }
    std::string on_pointer_down() const { return get_prop_("on_pointer_down").str(); }
    void set_on_pointer_down(const std::string& v) const { set_prop_("on_pointer_down", v); }
    std::string on_pointer_up() const { return get_prop_("on_pointer_up").str(); }
    void set_on_pointer_up(const std::string& v) const { set_prop_("on_pointer_up", v); }
    std::string on_pointer_move() const { return get_prop_("on_pointer_move").str(); }
    void set_on_pointer_move(const std::string& v) const { set_prop_("on_pointer_move", v); }
    std::string on_pointer_enter() const { return get_prop_("on_pointer_enter").str(); }
    void set_on_pointer_enter(const std::string& v) const { set_prop_("on_pointer_enter", v); }
    std::string on_pointer_leave() const { return get_prop_("on_pointer_leave").str(); }
    void set_on_pointer_leave(const std::string& v) const { set_prop_("on_pointer_leave", v); }
    std::string on_wheel() const { return get_prop_("on_wheel").str(); }
    void set_on_wheel(const std::string& v) const { set_prop_("on_wheel", v); }
    std::string on_gesture() const { return get_prop_("on_gesture").str(); }
    void set_on_gesture(const std::string& v) const { set_prop_("on_gesture", v); }
    std::string on_swipe() const { return get_prop_("on_swipe").str(); }
    void set_on_swipe(const std::string& v) const { set_prop_("on_swipe", v); }
    std::string on_key_up() const { return get_prop_("on_key_up").str(); }
    void set_on_key_up(const std::string& v) const { set_prop_("on_key_up", v); }
    std::string on_enter() const { return get_prop_("on_enter").str(); }
    void set_on_enter(const std::string& v) const { set_prop_("on_enter", v); }
    std::string on_exit() const { return get_prop_("on_exit").str(); }
    void set_on_exit(const std::string& v) const { set_prop_("on_exit", v); }
    std::string on_resize() const { return get_prop_("on_resize").str(); }
    void set_on_resize(const std::string& v) const { set_prop_("on_resize", v); }
    std::string on_drag_move() const { return get_prop_("on_drag_move").str(); }
    void set_on_drag_move(const std::string& v) const { set_prop_("on_drag_move", v); }
    std::string on_drag_leave() const { return get_prop_("on_drag_leave").str(); }
    void set_on_drag_leave(const std::string& v) const { set_prop_("on_drag_leave", v); }
    std::string on_drag_drop() const { return get_prop_("on_drag_drop").str(); }
    void set_on_drag_drop(const std::string& v) const { set_prop_("on_drag_drop", v); }
    std::string on_drag_end() const { return get_prop_("on_drag_end").str(); }
    void set_on_drag_end(const std::string& v) const { set_prop_("on_drag_end", v); }
    std::string on_files_enter() const { return get_prop_("on_files_enter").str(); }
    void set_on_files_enter(const std::string& v) const { set_prop_("on_files_enter", v); }
    std::string on_files_over() const { return get_prop_("on_files_over").str(); }
    void set_on_files_over(const std::string& v) const { set_prop_("on_files_over", v); }
    std::string on_files_leave() const { return get_prop_("on_files_leave").str(); }
    void set_on_files_leave(const std::string& v) const { set_prop_("on_files_leave", v); }
    std::string on_files_drop() const { return get_prop_("on_files_drop").str(); }
    void set_on_files_drop(const std::string& v) const { set_prop_("on_files_drop", v); }
    double content_height(double width) const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "content_height"}, {"args", aylis::Json::array({width})}}).number(); }
    void begin_drag_files(const std::vector<std::string>& paths) const { tell_("invoke", {{"target", aylis::Json(id_)}, {"method", "begin_drag_files"}, {"args", aylis::Json::array({join_(paths)})}}); }
};

// Um Form de um form.
struct Form : aylis::FormBase {
    Form() = default;
    using aylis::FormBase::FormBase;
    std::string caption() const { return get_prop_("caption").str(); }
    void set_caption(const std::string& v) const { set_prop_("caption", v); }
    FormPosition position() const { return enum_of_<FormPosition>(get_prop_("position"), FormPosition_names); }
    void set_position(FormPosition v) const { set_prop_("position", aylis::Json(FormPosition_names[static_cast<int>(v)])); }
    BorderStyle border_style() const { return enum_of_<BorderStyle>(get_prop_("border_style"), BorderStyle_names); }
    void set_border_style(BorderStyle v) const { set_prop_("border_style", aylis::Json(BorderStyle_names[static_cast<int>(v)])); }
    WindowCorners window_corners() const { return enum_of_<WindowCorners>(get_prop_("window_corners"), WindowCorners_names); }
    void set_window_corners(WindowCorners v) const { set_prop_("window_corners", aylis::Json(WindowCorners_names[static_cast<int>(v)])); }
    bool transparent() const { return get_prop_("transparent").boolean(); }
    void set_transparent(bool v) const { set_prop_("transparent", v); }
    WindowShape window_shape() const { return enum_of_<WindowShape>(get_prop_("window_shape"), WindowShape_names); }
    void set_window_shape(WindowShape v) const { set_prop_("window_shape", aylis::Json(WindowShape_names[static_cast<int>(v)])); }
    double shape_radius() const { return get_prop_("shape_radius").number(); }
    void set_shape_radius(double v) const { set_prop_("shape_radius", v); }
    aylis::Bounds shape_radii() const { return aylis::Bounds::from_json(get_prop_("shape_radii")); }
    void set_shape_radii(const aylis::Bounds& v) const { set_prop_("shape_radii", v.to_json()); }
    std::string shape_path() const { return get_prop_("shape_path").str(); }
    void set_shape_path(const std::string& v) const { set_prop_("shape_path", v); }
    WindowState window_state() const { return enum_of_<WindowState>(get_prop_("window_state"), WindowState_names); }
    void set_window_state(WindowState v) const { set_prop_("window_state", aylis::Json(WindowState_names[static_cast<int>(v)])); }
    Transition transition() const { return enum_of_<Transition>(get_prop_("transition"), Transition_names); }
    void set_transition(Transition v) const { set_prop_("transition", aylis::Json(Transition_names[static_cast<int>(v)])); }
    LayerCaching layer_cache() const { return enum_of_<LayerCaching>(get_prop_("layer_cache"), LayerCaching_names); }
    void set_layer_cache(LayerCaching v) const { set_prop_("layer_cache", aylis::Json(LayerCaching_names[static_cast<int>(v)])); }
    long long frame_reuse_kb() const { return static_cast<long long>(get_prop_("frame_reuse_kb").number()); }
    void set_frame_reuse_kb(long long v) const { set_prop_("frame_reuse_kb", v); }
    bool topmost() const { return get_prop_("topmost").boolean(); }
    void set_topmost(bool v) const { set_prop_("topmost", v); }
    bool bottommost() const { return get_prop_("bottommost").boolean(); }
    void set_bottommost(bool v) const { set_prop_("bottommost", v); }
    KeepAwake keep_awake() const { return enum_of_<KeepAwake>(get_prop_("keep_awake"), KeepAwake_names); }
    void set_keep_awake(KeepAwake v) const { set_prop_("keep_awake", aylis::Json(KeepAwake_names[static_cast<int>(v)])); }
    CursorConfine confine_cursor() const { return enum_of_<CursorConfine>(get_prop_("confine_cursor"), CursorConfine_names); }
    void set_confine_cursor(CursorConfine v) const { set_prop_("confine_cursor", aylis::Json(CursorConfine_names[static_cast<int>(v)])); }
    double window_opacity() const { return get_prop_("window_opacity").number(); }
    void set_window_opacity(double v) const { set_prop_("window_opacity", v); }
    FullScreenMode full_screen_mode() const { return enum_of_<FullScreenMode>(get_prop_("full_screen_mode"), FullScreenMode_names); }
    void set_full_screen_mode(FullScreenMode v) const { set_prop_("full_screen_mode", aylis::Json(FullScreenMode_names[static_cast<int>(v)])); }
    long long video_width() const { return static_cast<long long>(get_prop_("video_width").number()); }
    void set_video_width(long long v) const { set_prop_("video_width", v); }
    long long video_height() const { return static_cast<long long>(get_prop_("video_height").number()); }
    void set_video_height(long long v) const { set_prop_("video_height", v); }
    double video_refresh() const { return get_prop_("video_refresh").number(); }
    void set_video_refresh(double v) const { set_prop_("video_refresh", v); }
    bool show_in_taskbar() const { return get_prop_("show_in_taskbar").boolean(); }
    void set_show_in_taskbar(bool v) const { set_prop_("show_in_taskbar", v); }
    std::optional<aylis::Component> active_control() const { return get_ref_("active_control"); }
    void set_active_control(const std::optional<aylis::Component>& v) const { set_ref_("active_control", v); }
    std::vector<std::string> tab_order() const { return list_of_(get_prop_("tab_order")); }
    void set_tab_order(const std::vector<std::string>& v) const { set_prop_("tab_order", join_(v)); }
    std::string tab_keys() const { return get_prop_("tab_keys").str(); }
    void set_tab_keys(const std::string& v) const { set_prop_("tab_keys", v); }
    std::string back_tab_keys() const { return get_prop_("back_tab_keys").str(); }
    void set_back_tab_keys(const std::string& v) const { set_prop_("back_tab_keys", v); }
    std::string allowed_chars() const { return get_prop_("allowed_chars").str(); }
    void set_allowed_chars(const std::string& v) const { set_prop_("allowed_chars", v); }
    std::string blocked_chars() const { return get_prop_("blocked_chars").str(); }
    void set_blocked_chars(const std::string& v) const { set_prop_("blocked_chars", v); }
    bool only_allowed() const { return get_prop_("only_allowed").boolean(); }
    void set_only_allowed(bool v) const { set_prop_("only_allowed", v); }
    bool chars_override() const { return get_prop_("chars_override").boolean(); }
    void set_chars_override(bool v) const { set_prop_("chars_override", v); }
    std::string char_map() const { return get_prop_("char_map").str(); }
    void set_char_map(const std::string& v) const { set_prop_("char_map", v); }
    bool key_preview() const { return get_prop_("key_preview").boolean(); }
    void set_key_preview(bool v) const { set_prop_("key_preview", v); }
    double zoom() const { return get_prop_("zoom").number(); }
    void set_zoom(double v) const { set_prop_("zoom", v); }
    long long monitor() const { return static_cast<long long>(get_prop_("monitor").number()); }
    void set_monitor(long long v) const { set_prop_("monitor", v); }
    bool remember_placement() const { return get_prop_("remember_placement").boolean(); }
    void set_remember_placement(bool v) const { set_prop_("remember_placement", v); }
    std::string gpu() const { return get_prop_("gpu").str(); }
    void set_gpu(const std::string& v) const { set_prop_("gpu", v); }
    FormPresent present() const { return enum_of_<FormPresent>(get_prop_("present"), FormPresent_names); }
    void set_present(FormPresent v) const { set_prop_("present", aylis::Json(FormPresent_names[static_cast<int>(v)])); }
    FormBlendCompositor blend_compositor() const { return enum_of_<FormBlendCompositor>(get_prop_("blend_compositor"), FormBlendCompositor_names); }
    void set_blend_compositor(FormBlendCompositor v) const { set_prop_("blend_compositor", aylis::Json(FormBlendCompositor_names[static_cast<int>(v)])); }
    ColorOutput color_output() const { return enum_of_<ColorOutput>(get_prop_("color_output"), ColorOutput_names); }
    void set_color_output(ColorOutput v) const { set_prop_("color_output", aylis::Json(ColorOutput_names[static_cast<int>(v)])); }
    bool span_monitors() const { return get_prop_("span_monitors").boolean(); }
    void set_span_monitors(bool v) const { set_prop_("span_monitors", v); }
    bool physical_pixels() const { return get_prop_("physical_pixels").boolean(); }
    void set_physical_pixels(bool v) const { set_prop_("physical_pixels", v); }
    bool activate_on_show() const { return get_prop_("activate_on_show").boolean(); }
    void set_activate_on_show(bool v) const { set_prop_("activate_on_show", v); }
    bool force_foreground() const { return get_prop_("force_foreground").boolean(); }
    void set_force_foreground(bool v) const { set_prop_("force_foreground", v); }
    CloseAction close_action() const { return enum_of_<CloseAction>(get_prop_("close_action"), CloseAction_names); }
    void set_close_action(CloseAction v) const { set_prop_("close_action", aylis::Json(CloseAction_names[static_cast<int>(v)])); }
    double frame_rate() const { return get_prop_("frame_rate").number(); }
    void set_frame_rate(double v) const { set_prop_("frame_rate", v); }
    double max_paint_rate() const { return get_prop_("max_paint_rate").number(); }
    void set_max_paint_rate(double v) const { set_prop_("max_paint_rate", v); }
    FormOrientation orientation() const { return enum_of_<FormOrientation>(get_prop_("orientation"), FormOrientation_names); }
    void set_orientation(FormOrientation v) const { set_prop_("orientation", aylis::Json(FormOrientation_names[static_cast<int>(v)])); }
    std::optional<aylis::Component> host() const { return get_ref_("host"); }
    void set_host(const std::optional<aylis::Component>& v) const { set_ref_("host", v); }
    bool dockable() const { return get_prop_("dockable").boolean(); }
    void set_dockable(bool v) const { set_prop_("dockable", v); }
    std::string on_show() const { return get_prop_("on_show").str(); }
    void set_on_show(const std::string& v) const { set_prop_("on_show", v); }
    std::string on_window_created() const { return get_prop_("on_window_created").str(); }
    void set_on_window_created(const std::string& v) const { set_prop_("on_window_created", v); }
    std::string on_close() const { return get_prop_("on_close").str(); }
    void set_on_close(const std::string& v) const { set_prop_("on_close", v); }
    std::string on_activate() const { return get_prop_("on_activate").str(); }
    void set_on_activate(const std::string& v) const { set_prop_("on_activate", v); }
    std::string on_deactivate() const { return get_prop_("on_deactivate").str(); }
    void set_on_deactivate(const std::string& v) const { set_prop_("on_deactivate", v); }
    std::string on_minimize() const { return get_prop_("on_minimize").str(); }
    void set_on_minimize(const std::string& v) const { set_prop_("on_minimize", v); }
    std::string on_restore() const { return get_prop_("on_restore").str(); }
    void set_on_restore(const std::string& v) const { set_prop_("on_restore", v); }
    std::string on_navigate() const { return get_prop_("on_navigate").str(); }
    void set_on_navigate(const std::string& v) const { set_prop_("on_navigate", v); }
    std::string on_gpu_change() const { return get_prop_("on_gpu_change").str(); }
    void set_on_gpu_change(const std::string& v) const { set_prop_("on_gpu_change", v); }
    std::string on_dock() const { return get_prop_("on_dock").str(); }
    void set_on_dock(const std::string& v) const { set_prop_("on_dock", v); }
    std::string on_undock() const { return get_prop_("on_undock").str(); }
    void set_on_undock(const std::string& v) const { set_prop_("on_undock", v); }
    std::string on_files_drop() const { return get_prop_("on_files_drop").str(); }
    void set_on_files_drop(const std::string& v) const { set_prop_("on_files_drop", v); }
    std::string on_view_change() const { return get_prop_("on_view_change").str(); }
    void set_on_view_change(const std::string& v) const { set_prop_("on_view_change", v); }
    std::string on_topmost_lost() const { return get_prop_("on_topmost_lost").str(); }
    void set_on_topmost_lost(const std::string& v) const { set_prop_("on_topmost_lost", v); }
    std::string on_scale_change() const { return get_prop_("on_scale_change").str(); }
    void set_on_scale_change(const std::string& v) const { set_prop_("on_scale_change", v); }
    std::string on_monitor_change() const { return get_prop_("on_monitor_change").str(); }
    void set_on_monitor_change(const std::string& v) const { set_prop_("on_monitor_change", v); }
    std::string on_resize_end() const { return get_prop_("on_resize_end").str(); }
    void set_on_resize_end(const std::string& v) const { set_prop_("on_resize_end", v); }
    std::string on_visibility_change() const { return get_prop_("on_visibility_change").str(); }
    void set_on_visibility_change(const std::string& v) const { set_prop_("on_visibility_change", v); }
    double client_width() const { return get_prop_("client_width").number(); }
    void set_client_width(double v) const { set_prop_("client_width", v); }
    double client_height() const { return get_prop_("client_height").number(); }
    void set_client_height(double v) const { set_prop_("client_height", v); }
    double left() const { return get_prop_("left").number(); }
    void set_left(double v) const { set_prop_("left", v); }
    double top() const { return get_prop_("top").number(); }
    void set_top(double v) const { set_prop_("top", v); }
    double width() const { return get_prop_("width").number(); }
    void set_width(double v) const { set_prop_("width", v); }
    double height() const { return get_prop_("height").number(); }
    void set_height(double v) const { set_prop_("height", v); }
    Align align() const { return enum_of_<Align>(get_prop_("align"), Align_names); }
    void set_align(Align v) const { set_prop_("align", aylis::Json(Align_names[static_cast<int>(v)])); }
    std::vector<Anchor> anchors() const { return enum_list_<Anchor>(get_prop_("anchors"), Anchor_names); }
    void set_anchors(const std::vector<Anchor>& v) const { set_prop_("anchors", enum_names_(v, Anchor_names)); }
    aylis::Bounds margins() const { return aylis::Bounds::from_json(get_prop_("margins")); }
    void set_margins(const aylis::Bounds& v) const { set_prop_("margins", v.to_json()); }
    aylis::Bounds padding() const { return aylis::Bounds::from_json(get_prop_("padding")); }
    void set_padding(const aylis::Bounds& v) const { set_prop_("padding", v.to_json()); }
    bool visible() const { return get_prop_("visible").boolean(); }
    void set_visible(bool v) const { set_prop_("visible", v); }
    bool enabled() const { return get_prop_("enabled").boolean(); }
    void set_enabled(bool v) const { set_prop_("enabled", v); }
    bool hit_test() const { return get_prop_("hit_test").boolean(); }
    void set_hit_test(bool v) const { set_prop_("hit_test", v); }
    bool clip_children() const { return get_prop_("clip_children").boolean(); }
    void set_clip_children(bool v) const { set_prop_("clip_children", v); }
    bool inherit_state() const { return get_prop_("inherit_state").boolean(); }
    void set_inherit_state(bool v) const { set_prop_("inherit_state", v); }
    bool translate() const { return get_prop_("translate").boolean(); }
    void set_translate(bool v) const { set_prop_("translate", v); }
    bool captures_wheel() const { return get_prop_("captures_wheel").boolean(); }
    void set_captures_wheel(bool v) const { set_prop_("captures_wheel", v); }
    bool captures_gesture() const { return get_prop_("captures_gesture").boolean(); }
    void set_captures_gesture(bool v) const { set_prop_("captures_gesture", v); }
    bool can_focus() const { return get_prop_("can_focus").boolean(); }
    void set_can_focus(bool v) const { set_prop_("can_focus", v); }
    bool draggable() const { return get_prop_("draggable").boolean(); }
    void set_draggable(bool v) const { set_prop_("draggable", v); }
    bool accepts_drops() const { return get_prop_("accepts_drops").boolean(); }
    void set_accepts_drops(bool v) const { set_prop_("accepts_drops", v); }
    bool drop_outline() const { return get_prop_("drop_outline").boolean(); }
    void set_drop_outline(bool v) const { set_prop_("drop_outline", v); }
    bool accepts_files() const { return get_prop_("accepts_files").boolean(); }
    void set_accepts_files(bool v) const { set_prop_("accepts_files", v); }
    bool captures_zoom_wheel() const { return get_prop_("captures_zoom_wheel").boolean(); }
    void set_captures_zoom_wheel(bool v) const { set_prop_("captures_zoom_wheel", v); }
    std::string drag_data() const { return get_prop_("drag_data").str(); }
    void set_drag_data(const std::string& v) const { set_prop_("drag_data", v); }
    std::string drag_label() const { return get_prop_("drag_label").str(); }
    void set_drag_label(const std::string& v) const { set_prop_("drag_label", v); }
    std::optional<aylis::Component> drag_image() const { return get_ref_("drag_image"); }
    void set_drag_image(const std::optional<aylis::Component>& v) const { set_ref_("drag_image", v); }
    std::string drop_types() const { return get_prop_("drop_types").str(); }
    void set_drop_types(const std::string& v) const { set_prop_("drop_types", v); }
    bool tab_stop() const { return get_prop_("tab_stop").boolean(); }
    void set_tab_stop(bool v) const { set_prop_("tab_stop", v); }
    CursorShape cursor() const { return enum_of_<CursorShape>(get_prop_("cursor"), CursorShape_names); }
    void set_cursor(CursorShape v) const { set_prop_("cursor", aylis::Json(CursorShape_names[static_cast<int>(v)])); }
    double opacity() const { return get_prop_("opacity").number(); }
    void set_opacity(double v) const { set_prop_("opacity", v); }
    BlendMode blend_mode() const { return enum_of_<BlendMode>(get_prop_("blend_mode"), BlendMode_names); }
    void set_blend_mode(BlendMode v) const { set_prop_("blend_mode", aylis::Json(BlendMode_names[static_cast<int>(v)])); }
    bool cache_layer() const { return get_prop_("cache_layer").boolean(); }
    void set_cache_layer(bool v) const { set_prop_("cache_layer", v); }
    double rotation() const { return get_prop_("rotation").number(); }
    void set_rotation(double v) const { set_prop_("rotation", v); }
    double scale() const { return get_prop_("scale").number(); }
    void set_scale(double v) const { set_prop_("scale", v); }
    double translate_x() const { return get_prop_("translate_x").number(); }
    void set_translate_x(double v) const { set_prop_("translate_x", v); }
    double translate_y() const { return get_prop_("translate_y").number(); }
    void set_translate_y(double v) const { set_prop_("translate_y", v); }
    double aspect_ratio() const { return get_prop_("aspect_ratio").number(); }
    void set_aspect_ratio(double v) const { set_prop_("aspect_ratio", v); }
    double max_width() const { return get_prop_("max_width").number(); }
    void set_max_width(double v) const { set_prop_("max_width", v); }
    double min_width() const { return get_prop_("min_width").number(); }
    void set_min_width(double v) const { set_prop_("min_width", v); }
    double min_height() const { return get_prop_("min_height").number(); }
    void set_min_height(double v) const { set_prop_("min_height", v); }
    double max_height() const { return get_prop_("max_height").number(); }
    void set_max_height(double v) const { set_prop_("max_height", v); }
    SelfAlign self_align() const { return enum_of_<SelfAlign>(get_prop_("self_align"), SelfAlign_names); }
    void set_self_align(SelfAlign v) const { set_prop_("self_align", aylis::Json(SelfAlign_names[static_cast<int>(v)])); }
    bool auto_size() const { return get_prop_("auto_size").boolean(); }
    void set_auto_size(bool v) const { set_prop_("auto_size", v); }
    bool auto_width() const { return get_prop_("auto_width").boolean(); }
    void set_auto_width(bool v) const { set_prop_("auto_width", v); }
    long long column_span() const { return static_cast<long long>(get_prop_("column_span").number()); }
    void set_column_span(long long v) const { set_prop_("column_span", v); }
    long long grid_row() const { return static_cast<long long>(get_prop_("grid_row").number()); }
    void set_grid_row(long long v) const { set_prop_("grid_row", v); }
    long long grid_column() const { return static_cast<long long>(get_prop_("grid_column").number()); }
    void set_grid_column(long long v) const { set_prop_("grid_column", v); }
    long long row_span() const { return static_cast<long long>(get_prop_("row_span").number()); }
    void set_row_span(long long v) const { set_prop_("row_span", v); }
    double grow() const { return get_prop_("grow").number(); }
    void set_grow(double v) const { set_prop_("grow", v); }
    std::optional<aylis::Shadow> shadow() const { return aylis::Shadow::from_json(get_prop_("shadow")); }
    void set_shadow(const std::optional<aylis::Shadow>& v) const { set_prop_("shadow", (v ? v->to_json() : std::string())); }
    FormStyle style() const { return enum_of_<FormStyle>(get_prop_("style"), FormStyle_names); }
    void set_style(FormStyle v) const { set_prop_("style", aylis::Json(FormStyle_names[static_cast<int>(v)])); }
    ThemeName theme() const { return enum_of_<ThemeName>(get_prop_("theme"), ThemeName_names); }
    void set_theme(ThemeName v) const { set_prop_("theme", aylis::Json(ThemeName_names[static_cast<int>(v)])); }
    aylis::Color fill() const { return aylis::Color::from_json(get_prop_("fill")); }
    void set_fill(const aylis::Color& v) const { set_prop_("fill", v.to_json()); }
    aylis::Color border_color() const { return aylis::Color::from_json(get_prop_("border_color")); }
    void set_border_color(const aylis::Color& v) const { set_prop_("border_color", v.to_json()); }
    aylis::Color text_color() const { return aylis::Color::from_json(get_prop_("text_color")); }
    void set_text_color(const aylis::Color& v) const { set_prop_("text_color", v.to_json()); }
    aylis::Color accent_color() const { return aylis::Color::from_json(get_prop_("accent_color")); }
    void set_accent_color(const aylis::Color& v) const { set_prop_("accent_color", v.to_json()); }
    aylis::Color success_color() const { return aylis::Color::from_json(get_prop_("success_color")); }
    void set_success_color(const aylis::Color& v) const { set_prop_("success_color", v.to_json()); }
    aylis::Color warning_color() const { return aylis::Color::from_json(get_prop_("warning_color")); }
    void set_warning_color(const aylis::Color& v) const { set_prop_("warning_color", v.to_json()); }
    aylis::Color danger_color() const { return aylis::Color::from_json(get_prop_("danger_color")); }
    void set_danger_color(const aylis::Color& v) const { set_prop_("danger_color", v.to_json()); }
    std::string font_family() const { return get_prop_("font_family").str(); }
    void set_font_family(const std::string& v) const { set_prop_("font_family", v); }
    double font_size() const { return get_prop_("font_size").number(); }
    void set_font_size(double v) const { set_prop_("font_size", v); }
    FontWeight font_weight() const { return enum_of_<FontWeight>(get_prop_("font_weight"), FontWeight_names); }
    void set_font_weight(FontWeight v) const { set_prop_("font_weight", aylis::Json(FontWeight_names[static_cast<int>(v)])); }
    bool font_italic() const { return get_prop_("font_italic").boolean(); }
    void set_font_italic(bool v) const { set_prop_("font_italic", v); }
    bool font_underline() const { return get_prop_("font_underline").boolean(); }
    void set_font_underline(bool v) const { set_prop_("font_underline", v); }
    bool font_strikeout() const { return get_prop_("font_strikeout").boolean(); }
    void set_font_strikeout(bool v) const { set_prop_("font_strikeout", v); }
    std::string hint() const { return get_prop_("hint").str(); }
    void set_hint(const std::string& v) const { set_prop_("hint", v); }
    long long tag() const { return static_cast<long long>(get_prop_("tag").number()); }
    void set_tag(long long v) const { set_prop_("tag", v); }
    std::string tag_string() const { return get_prop_("tag_string").str(); }
    void set_tag_string(const std::string& v) const { set_prop_("tag_string", v); }
    std::string accessible_name() const { return get_prop_("accessible_name").str(); }
    void set_accessible_name(const std::string& v) const { set_prop_("accessible_name", v); }
    std::optional<aylis::Component> popup_menu() const { return get_ref_("popup_menu"); }
    void set_popup_menu(const std::optional<aylis::Component>& v) const { set_ref_("popup_menu", v); }
    std::optional<aylis::Component> hover_card() const { return get_ref_("hover_card"); }
    void set_hover_card(const std::optional<aylis::Component>& v) const { set_ref_("hover_card", v); }
    double hover_delay() const { return get_prop_("hover_delay").number(); }
    void set_hover_delay(double v) const { set_prop_("hover_delay", v); }
    std::string on_click() const { return get_prop_("on_click").str(); }
    void set_on_click(const std::string& v) const { set_prop_("on_click", v); }
    std::string on_dbl_click() const { return get_prop_("on_dbl_click").str(); }
    void set_on_dbl_click(const std::string& v) const { set_prop_("on_dbl_click", v); }
    std::string on_long_press() const { return get_prop_("on_long_press").str(); }
    void set_on_long_press(const std::string& v) const { set_prop_("on_long_press", v); }
    std::string on_pointer_down() const { return get_prop_("on_pointer_down").str(); }
    void set_on_pointer_down(const std::string& v) const { set_prop_("on_pointer_down", v); }
    std::string on_pointer_up() const { return get_prop_("on_pointer_up").str(); }
    void set_on_pointer_up(const std::string& v) const { set_prop_("on_pointer_up", v); }
    std::string on_pointer_move() const { return get_prop_("on_pointer_move").str(); }
    void set_on_pointer_move(const std::string& v) const { set_prop_("on_pointer_move", v); }
    std::string on_pointer_enter() const { return get_prop_("on_pointer_enter").str(); }
    void set_on_pointer_enter(const std::string& v) const { set_prop_("on_pointer_enter", v); }
    std::string on_pointer_leave() const { return get_prop_("on_pointer_leave").str(); }
    void set_on_pointer_leave(const std::string& v) const { set_prop_("on_pointer_leave", v); }
    std::string on_wheel() const { return get_prop_("on_wheel").str(); }
    void set_on_wheel(const std::string& v) const { set_prop_("on_wheel", v); }
    std::string on_gesture() const { return get_prop_("on_gesture").str(); }
    void set_on_gesture(const std::string& v) const { set_prop_("on_gesture", v); }
    std::string on_swipe() const { return get_prop_("on_swipe").str(); }
    void set_on_swipe(const std::string& v) const { set_prop_("on_swipe", v); }
    std::string on_key_up() const { return get_prop_("on_key_up").str(); }
    void set_on_key_up(const std::string& v) const { set_prop_("on_key_up", v); }
    std::string on_enter() const { return get_prop_("on_enter").str(); }
    void set_on_enter(const std::string& v) const { set_prop_("on_enter", v); }
    std::string on_exit() const { return get_prop_("on_exit").str(); }
    void set_on_exit(const std::string& v) const { set_prop_("on_exit", v); }
    std::string on_resize() const { return get_prop_("on_resize").str(); }
    void set_on_resize(const std::string& v) const { set_prop_("on_resize", v); }
    std::string on_drag_move() const { return get_prop_("on_drag_move").str(); }
    void set_on_drag_move(const std::string& v) const { set_prop_("on_drag_move", v); }
    std::string on_drag_leave() const { return get_prop_("on_drag_leave").str(); }
    void set_on_drag_leave(const std::string& v) const { set_prop_("on_drag_leave", v); }
    std::string on_drag_drop() const { return get_prop_("on_drag_drop").str(); }
    void set_on_drag_drop(const std::string& v) const { set_prop_("on_drag_drop", v); }
    std::string on_drag_end() const { return get_prop_("on_drag_end").str(); }
    void set_on_drag_end(const std::string& v) const { set_prop_("on_drag_end", v); }
    std::string on_files_enter() const { return get_prop_("on_files_enter").str(); }
    void set_on_files_enter(const std::string& v) const { set_prop_("on_files_enter", v); }
    std::string on_files_over() const { return get_prop_("on_files_over").str(); }
    void set_on_files_over(const std::string& v) const { set_prop_("on_files_over", v); }
    std::string on_files_leave() const { return get_prop_("on_files_leave").str(); }
    void set_on_files_leave(const std::string& v) const { set_prop_("on_files_leave", v); }
    void move_to_monitor(long long monitor) const { tell_("invoke", {{"target", aylis::Json(id_)}, {"method", "move_to_monitor"}, {"args", aylis::Json::array({monitor})}}); }
    void request_attention(bool critical) const { tell_("invoke", {{"target", aylis::Json(id_)}, {"method", "request_attention"}, {"args", aylis::Json::array({critical})}}); }
    void flash(bool critical, long long count) const { tell_("invoke", {{"target", aylis::Json(id_)}, {"method", "flash"}, {"args", aylis::Json::array({critical, count})}}); }
    void stop_attention() const { tell_("invoke", {{"target", aylis::Json(id_)}, {"method", "stop_attention"}, {"args", aylis::Json::array({})}}); }
    void bring_to_front() const { tell_("invoke", {{"target", aylis::Json(id_)}, {"method", "bring_to_front"}, {"args", aylis::Json::array({})}}); }
    void set_activation_token(const std::string& token) const { tell_("invoke", {{"target", aylis::Json(id_)}, {"method", "set_activation_token"}, {"args", aylis::Json::array({token})}}); }
    double window_scale() const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "window_scale"}, {"args", aylis::Json::array({})}}).number(); }
    bool pointer_over() const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "pointer_over"}, {"args", aylis::Json::array({})}}).boolean(); }
    void place(long long monitor, long long x, long long y, long long width, long long height, bool activate) const { tell_("invoke", {{"target", aylis::Json(id_)}, {"method", "place"}, {"args", aylis::Json::array({monitor, x, y, width, height, activate})}}); }
    std::string gpu_adapter() const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "gpu_adapter"}, {"args", aylis::Json::array({})}}).str(); }
    std::vector<std::string> gpu_adapters() const { return list_of_(ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "gpu_adapters"}, {"args", aylis::Json::array({})}})); }
    double drop_x() const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "drop_x"}, {"args", aylis::Json::array({})}}).number(); }
    double drop_y() const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "drop_y"}, {"args", aylis::Json::array({})}}).number(); }
    std::string render_rgba(double x, double y, double width, double height, double scale) const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "render_rgba"}, {"args", aylis::Json::array({x, y, width, height, scale})}}).str(); }
    double content_height(double width) const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "content_height"}, {"args", aylis::Json::array({width})}}).number(); }
    void begin_drag_files(const std::vector<std::string>& paths) const { tell_("invoke", {{"target", aylis::Json(id_)}, {"method", "begin_drag_files"}, {"args", aylis::Json::array({join_(paths)})}}); }
    void show() const { tell_("show", {{"target", aylis::Json(id_)}}); }
    bool close() const { return ask_("close", {{"target", aylis::Json(id_)}}).boolean(); }
    std::string focused() const { return ask_("focused", {{"target", aylis::Json(id_)}}).str(); }
    void focus_next() const { tell_("focus_next", {{"target", aylis::Json(id_)}}); }
    void focus_prev() const { tell_("focus_prev", {{"target", aylis::Json(id_)}}); }
};

// Um GridLayout de um form.
struct GridLayout : aylis::Component {
    GridLayout() = default;
    explicit GridLayout(const aylis::Component& c) : aylis::Component(c) {}
    long long columns() const { return static_cast<long long>(get_prop_("columns").number()); }
    void set_columns(long long v) const { set_prop_("columns", v); }
    double min_column_width() const { return get_prop_("min_column_width").number(); }
    void set_min_column_width(double v) const { set_prop_("min_column_width", v); }
    double gap() const { return get_prop_("gap").number(); }
    void set_gap(double v) const { set_prop_("gap", v); }
    double row_height() const { return get_prop_("row_height").number(); }
    void set_row_height(double v) const { set_prop_("row_height", v); }
    bool fill_rows() const { return get_prop_("fill_rows").boolean(); }
    void set_fill_rows(bool v) const { set_prop_("fill_rows", v); }
    double min_row_height() const { return get_prop_("min_row_height").number(); }
    void set_min_row_height(double v) const { set_prop_("min_row_height", v); }
    double left() const { return get_prop_("left").number(); }
    void set_left(double v) const { set_prop_("left", v); }
    double top() const { return get_prop_("top").number(); }
    void set_top(double v) const { set_prop_("top", v); }
    double width() const { return get_prop_("width").number(); }
    void set_width(double v) const { set_prop_("width", v); }
    double height() const { return get_prop_("height").number(); }
    void set_height(double v) const { set_prop_("height", v); }
    Align align() const { return enum_of_<Align>(get_prop_("align"), Align_names); }
    void set_align(Align v) const { set_prop_("align", aylis::Json(Align_names[static_cast<int>(v)])); }
    std::vector<Anchor> anchors() const { return enum_list_<Anchor>(get_prop_("anchors"), Anchor_names); }
    void set_anchors(const std::vector<Anchor>& v) const { set_prop_("anchors", enum_names_(v, Anchor_names)); }
    aylis::Bounds margins() const { return aylis::Bounds::from_json(get_prop_("margins")); }
    void set_margins(const aylis::Bounds& v) const { set_prop_("margins", v.to_json()); }
    aylis::Bounds padding() const { return aylis::Bounds::from_json(get_prop_("padding")); }
    void set_padding(const aylis::Bounds& v) const { set_prop_("padding", v.to_json()); }
    bool visible() const { return get_prop_("visible").boolean(); }
    void set_visible(bool v) const { set_prop_("visible", v); }
    bool enabled() const { return get_prop_("enabled").boolean(); }
    void set_enabled(bool v) const { set_prop_("enabled", v); }
    bool hit_test() const { return get_prop_("hit_test").boolean(); }
    void set_hit_test(bool v) const { set_prop_("hit_test", v); }
    bool clip_children() const { return get_prop_("clip_children").boolean(); }
    void set_clip_children(bool v) const { set_prop_("clip_children", v); }
    bool inherit_state() const { return get_prop_("inherit_state").boolean(); }
    void set_inherit_state(bool v) const { set_prop_("inherit_state", v); }
    bool translate() const { return get_prop_("translate").boolean(); }
    void set_translate(bool v) const { set_prop_("translate", v); }
    bool captures_wheel() const { return get_prop_("captures_wheel").boolean(); }
    void set_captures_wheel(bool v) const { set_prop_("captures_wheel", v); }
    bool captures_gesture() const { return get_prop_("captures_gesture").boolean(); }
    void set_captures_gesture(bool v) const { set_prop_("captures_gesture", v); }
    bool can_focus() const { return get_prop_("can_focus").boolean(); }
    void set_can_focus(bool v) const { set_prop_("can_focus", v); }
    bool draggable() const { return get_prop_("draggable").boolean(); }
    void set_draggable(bool v) const { set_prop_("draggable", v); }
    bool accepts_drops() const { return get_prop_("accepts_drops").boolean(); }
    void set_accepts_drops(bool v) const { set_prop_("accepts_drops", v); }
    bool drop_outline() const { return get_prop_("drop_outline").boolean(); }
    void set_drop_outline(bool v) const { set_prop_("drop_outline", v); }
    bool accepts_files() const { return get_prop_("accepts_files").boolean(); }
    void set_accepts_files(bool v) const { set_prop_("accepts_files", v); }
    bool captures_zoom_wheel() const { return get_prop_("captures_zoom_wheel").boolean(); }
    void set_captures_zoom_wheel(bool v) const { set_prop_("captures_zoom_wheel", v); }
    std::string drag_data() const { return get_prop_("drag_data").str(); }
    void set_drag_data(const std::string& v) const { set_prop_("drag_data", v); }
    std::string drag_label() const { return get_prop_("drag_label").str(); }
    void set_drag_label(const std::string& v) const { set_prop_("drag_label", v); }
    std::optional<aylis::Component> drag_image() const { return get_ref_("drag_image"); }
    void set_drag_image(const std::optional<aylis::Component>& v) const { set_ref_("drag_image", v); }
    std::string drop_types() const { return get_prop_("drop_types").str(); }
    void set_drop_types(const std::string& v) const { set_prop_("drop_types", v); }
    bool tab_stop() const { return get_prop_("tab_stop").boolean(); }
    void set_tab_stop(bool v) const { set_prop_("tab_stop", v); }
    CursorShape cursor() const { return enum_of_<CursorShape>(get_prop_("cursor"), CursorShape_names); }
    void set_cursor(CursorShape v) const { set_prop_("cursor", aylis::Json(CursorShape_names[static_cast<int>(v)])); }
    double opacity() const { return get_prop_("opacity").number(); }
    void set_opacity(double v) const { set_prop_("opacity", v); }
    BlendMode blend_mode() const { return enum_of_<BlendMode>(get_prop_("blend_mode"), BlendMode_names); }
    void set_blend_mode(BlendMode v) const { set_prop_("blend_mode", aylis::Json(BlendMode_names[static_cast<int>(v)])); }
    bool cache_layer() const { return get_prop_("cache_layer").boolean(); }
    void set_cache_layer(bool v) const { set_prop_("cache_layer", v); }
    double rotation() const { return get_prop_("rotation").number(); }
    void set_rotation(double v) const { set_prop_("rotation", v); }
    double scale() const { return get_prop_("scale").number(); }
    void set_scale(double v) const { set_prop_("scale", v); }
    double translate_x() const { return get_prop_("translate_x").number(); }
    void set_translate_x(double v) const { set_prop_("translate_x", v); }
    double translate_y() const { return get_prop_("translate_y").number(); }
    void set_translate_y(double v) const { set_prop_("translate_y", v); }
    double aspect_ratio() const { return get_prop_("aspect_ratio").number(); }
    void set_aspect_ratio(double v) const { set_prop_("aspect_ratio", v); }
    double max_width() const { return get_prop_("max_width").number(); }
    void set_max_width(double v) const { set_prop_("max_width", v); }
    double min_width() const { return get_prop_("min_width").number(); }
    void set_min_width(double v) const { set_prop_("min_width", v); }
    double min_height() const { return get_prop_("min_height").number(); }
    void set_min_height(double v) const { set_prop_("min_height", v); }
    double max_height() const { return get_prop_("max_height").number(); }
    void set_max_height(double v) const { set_prop_("max_height", v); }
    SelfAlign self_align() const { return enum_of_<SelfAlign>(get_prop_("self_align"), SelfAlign_names); }
    void set_self_align(SelfAlign v) const { set_prop_("self_align", aylis::Json(SelfAlign_names[static_cast<int>(v)])); }
    bool auto_size() const { return get_prop_("auto_size").boolean(); }
    void set_auto_size(bool v) const { set_prop_("auto_size", v); }
    bool auto_width() const { return get_prop_("auto_width").boolean(); }
    void set_auto_width(bool v) const { set_prop_("auto_width", v); }
    long long column_span() const { return static_cast<long long>(get_prop_("column_span").number()); }
    void set_column_span(long long v) const { set_prop_("column_span", v); }
    long long grid_row() const { return static_cast<long long>(get_prop_("grid_row").number()); }
    void set_grid_row(long long v) const { set_prop_("grid_row", v); }
    long long grid_column() const { return static_cast<long long>(get_prop_("grid_column").number()); }
    void set_grid_column(long long v) const { set_prop_("grid_column", v); }
    long long row_span() const { return static_cast<long long>(get_prop_("row_span").number()); }
    void set_row_span(long long v) const { set_prop_("row_span", v); }
    double grow() const { return get_prop_("grow").number(); }
    void set_grow(double v) const { set_prop_("grow", v); }
    std::optional<aylis::Shadow> shadow() const { return aylis::Shadow::from_json(get_prop_("shadow")); }
    void set_shadow(const std::optional<aylis::Shadow>& v) const { set_prop_("shadow", (v ? v->to_json() : std::string())); }
    GridLayoutStyle style() const { return enum_of_<GridLayoutStyle>(get_prop_("style"), GridLayoutStyle_names); }
    void set_style(GridLayoutStyle v) const { set_prop_("style", aylis::Json(GridLayoutStyle_names[static_cast<int>(v)])); }
    ThemeName theme() const { return enum_of_<ThemeName>(get_prop_("theme"), ThemeName_names); }
    void set_theme(ThemeName v) const { set_prop_("theme", aylis::Json(ThemeName_names[static_cast<int>(v)])); }
    aylis::Color fill() const { return aylis::Color::from_json(get_prop_("fill")); }
    void set_fill(const aylis::Color& v) const { set_prop_("fill", v.to_json()); }
    aylis::Color border_color() const { return aylis::Color::from_json(get_prop_("border_color")); }
    void set_border_color(const aylis::Color& v) const { set_prop_("border_color", v.to_json()); }
    aylis::Color text_color() const { return aylis::Color::from_json(get_prop_("text_color")); }
    void set_text_color(const aylis::Color& v) const { set_prop_("text_color", v.to_json()); }
    aylis::Color accent_color() const { return aylis::Color::from_json(get_prop_("accent_color")); }
    void set_accent_color(const aylis::Color& v) const { set_prop_("accent_color", v.to_json()); }
    aylis::Color success_color() const { return aylis::Color::from_json(get_prop_("success_color")); }
    void set_success_color(const aylis::Color& v) const { set_prop_("success_color", v.to_json()); }
    aylis::Color warning_color() const { return aylis::Color::from_json(get_prop_("warning_color")); }
    void set_warning_color(const aylis::Color& v) const { set_prop_("warning_color", v.to_json()); }
    aylis::Color danger_color() const { return aylis::Color::from_json(get_prop_("danger_color")); }
    void set_danger_color(const aylis::Color& v) const { set_prop_("danger_color", v.to_json()); }
    std::string font_family() const { return get_prop_("font_family").str(); }
    void set_font_family(const std::string& v) const { set_prop_("font_family", v); }
    double font_size() const { return get_prop_("font_size").number(); }
    void set_font_size(double v) const { set_prop_("font_size", v); }
    FontWeight font_weight() const { return enum_of_<FontWeight>(get_prop_("font_weight"), FontWeight_names); }
    void set_font_weight(FontWeight v) const { set_prop_("font_weight", aylis::Json(FontWeight_names[static_cast<int>(v)])); }
    bool font_italic() const { return get_prop_("font_italic").boolean(); }
    void set_font_italic(bool v) const { set_prop_("font_italic", v); }
    bool font_underline() const { return get_prop_("font_underline").boolean(); }
    void set_font_underline(bool v) const { set_prop_("font_underline", v); }
    bool font_strikeout() const { return get_prop_("font_strikeout").boolean(); }
    void set_font_strikeout(bool v) const { set_prop_("font_strikeout", v); }
    std::string hint() const { return get_prop_("hint").str(); }
    void set_hint(const std::string& v) const { set_prop_("hint", v); }
    long long tag() const { return static_cast<long long>(get_prop_("tag").number()); }
    void set_tag(long long v) const { set_prop_("tag", v); }
    std::string tag_string() const { return get_prop_("tag_string").str(); }
    void set_tag_string(const std::string& v) const { set_prop_("tag_string", v); }
    std::string accessible_name() const { return get_prop_("accessible_name").str(); }
    void set_accessible_name(const std::string& v) const { set_prop_("accessible_name", v); }
    std::optional<aylis::Component> popup_menu() const { return get_ref_("popup_menu"); }
    void set_popup_menu(const std::optional<aylis::Component>& v) const { set_ref_("popup_menu", v); }
    std::optional<aylis::Component> hover_card() const { return get_ref_("hover_card"); }
    void set_hover_card(const std::optional<aylis::Component>& v) const { set_ref_("hover_card", v); }
    double hover_delay() const { return get_prop_("hover_delay").number(); }
    void set_hover_delay(double v) const { set_prop_("hover_delay", v); }
    std::string on_click() const { return get_prop_("on_click").str(); }
    void set_on_click(const std::string& v) const { set_prop_("on_click", v); }
    std::string on_dbl_click() const { return get_prop_("on_dbl_click").str(); }
    void set_on_dbl_click(const std::string& v) const { set_prop_("on_dbl_click", v); }
    std::string on_long_press() const { return get_prop_("on_long_press").str(); }
    void set_on_long_press(const std::string& v) const { set_prop_("on_long_press", v); }
    std::string on_pointer_down() const { return get_prop_("on_pointer_down").str(); }
    void set_on_pointer_down(const std::string& v) const { set_prop_("on_pointer_down", v); }
    std::string on_pointer_up() const { return get_prop_("on_pointer_up").str(); }
    void set_on_pointer_up(const std::string& v) const { set_prop_("on_pointer_up", v); }
    std::string on_pointer_move() const { return get_prop_("on_pointer_move").str(); }
    void set_on_pointer_move(const std::string& v) const { set_prop_("on_pointer_move", v); }
    std::string on_pointer_enter() const { return get_prop_("on_pointer_enter").str(); }
    void set_on_pointer_enter(const std::string& v) const { set_prop_("on_pointer_enter", v); }
    std::string on_pointer_leave() const { return get_prop_("on_pointer_leave").str(); }
    void set_on_pointer_leave(const std::string& v) const { set_prop_("on_pointer_leave", v); }
    std::string on_wheel() const { return get_prop_("on_wheel").str(); }
    void set_on_wheel(const std::string& v) const { set_prop_("on_wheel", v); }
    std::string on_gesture() const { return get_prop_("on_gesture").str(); }
    void set_on_gesture(const std::string& v) const { set_prop_("on_gesture", v); }
    std::string on_swipe() const { return get_prop_("on_swipe").str(); }
    void set_on_swipe(const std::string& v) const { set_prop_("on_swipe", v); }
    std::string on_key_up() const { return get_prop_("on_key_up").str(); }
    void set_on_key_up(const std::string& v) const { set_prop_("on_key_up", v); }
    std::string on_enter() const { return get_prop_("on_enter").str(); }
    void set_on_enter(const std::string& v) const { set_prop_("on_enter", v); }
    std::string on_exit() const { return get_prop_("on_exit").str(); }
    void set_on_exit(const std::string& v) const { set_prop_("on_exit", v); }
    std::string on_resize() const { return get_prop_("on_resize").str(); }
    void set_on_resize(const std::string& v) const { set_prop_("on_resize", v); }
    std::string on_drag_move() const { return get_prop_("on_drag_move").str(); }
    void set_on_drag_move(const std::string& v) const { set_prop_("on_drag_move", v); }
    std::string on_drag_leave() const { return get_prop_("on_drag_leave").str(); }
    void set_on_drag_leave(const std::string& v) const { set_prop_("on_drag_leave", v); }
    std::string on_drag_drop() const { return get_prop_("on_drag_drop").str(); }
    void set_on_drag_drop(const std::string& v) const { set_prop_("on_drag_drop", v); }
    std::string on_drag_end() const { return get_prop_("on_drag_end").str(); }
    void set_on_drag_end(const std::string& v) const { set_prop_("on_drag_end", v); }
    std::string on_files_enter() const { return get_prop_("on_files_enter").str(); }
    void set_on_files_enter(const std::string& v) const { set_prop_("on_files_enter", v); }
    std::string on_files_over() const { return get_prop_("on_files_over").str(); }
    void set_on_files_over(const std::string& v) const { set_prop_("on_files_over", v); }
    std::string on_files_leave() const { return get_prop_("on_files_leave").str(); }
    void set_on_files_leave(const std::string& v) const { set_prop_("on_files_leave", v); }
    std::string on_files_drop() const { return get_prop_("on_files_drop").str(); }
    void set_on_files_drop(const std::string& v) const { set_prop_("on_files_drop", v); }
    double content_height(double width) const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "content_height"}, {"args", aylis::Json::array({width})}}).number(); }
    void begin_drag_files(const std::vector<std::string>& paths) const { tell_("invoke", {{"target", aylis::Json(id_)}, {"method", "begin_drag_files"}, {"args", aylis::Json::array({join_(paths)})}}); }
};

// Um Label de um form.
struct Label : aylis::Component {
    Label() = default;
    explicit Label(const aylis::Component& c) : aylis::Component(c) {}
    std::string text() const { return get_prop_("text").str(); }
    void set_text(const std::string& v) const { set_prop_("text", v); }
    TextAlign h_align() const { return enum_of_<TextAlign>(get_prop_("h_align"), TextAlign_names); }
    void set_h_align(TextAlign v) const { set_prop_("h_align", aylis::Json(TextAlign_names[static_cast<int>(v)])); }
    TextAlign v_align() const { return enum_of_<TextAlign>(get_prop_("v_align"), TextAlign_names); }
    void set_v_align(TextAlign v) const { set_prop_("v_align", aylis::Json(TextAlign_names[static_cast<int>(v)])); }
    bool wrap() const { return get_prop_("wrap").boolean(); }
    void set_wrap(bool v) const { set_prop_("wrap", v); }
    Trimming trimming() const { return enum_of_<Trimming>(get_prop_("trimming"), Trimming_names); }
    void set_trimming(Trimming v) const { set_prop_("trimming", aylis::Json(Trimming_names[static_cast<int>(v)])); }
    bool bold() const { return get_prop_("bold").boolean(); }
    void set_bold(bool v) const { set_prop_("bold", v); }
    aylis::Color color() const { return aylis::Color::from_json(get_prop_("color")); }
    void set_color(const aylis::Color& v) const { set_prop_("color", v.to_json()); }
    std::string highlight() const { return get_prop_("highlight").str(); }
    void set_highlight(const std::string& v) const { set_prop_("highlight", v); }
    HighlightMode highlight_mode() const { return enum_of_<HighlightMode>(get_prop_("highlight_mode"), HighlightMode_names); }
    void set_highlight_mode(HighlightMode v) const { set_prop_("highlight_mode", aylis::Json(HighlightMode_names[static_cast<int>(v)])); }
    double letter_spacing() const { return get_prop_("letter_spacing").number(); }
    void set_letter_spacing(double v) const { set_prop_("letter_spacing", v); }
    TextCase text_case() const { return enum_of_<TextCase>(get_prop_("text_case"), TextCase_names); }
    void set_text_case(TextCase v) const { set_prop_("text_case", aylis::Json(TextCase_names[static_cast<int>(v)])); }
    bool markup() const { return get_prop_("markup").boolean(); }
    void set_markup(bool v) const { set_prop_("markup", v); }
    aylis::Color outline() const { return aylis::Color::from_json(get_prop_("outline")); }
    void set_outline(const aylis::Color& v) const { set_prop_("outline", v.to_json()); }
    double outline_width() const { return get_prop_("outline_width").number(); }
    void set_outline_width(double v) const { set_prop_("outline_width", v); }
    double line_height() const { return get_prop_("line_height").number(); }
    void set_line_height(double v) const { set_prop_("line_height", v); }
    std::optional<aylis::Shadow> text_shadow() const { return aylis::Shadow::from_json(get_prop_("text_shadow")); }
    void set_text_shadow(const std::optional<aylis::Shadow>& v) const { set_prop_("text_shadow", (v ? v->to_json() : std::string())); }
    long long max_lines() const { return static_cast<long long>(get_prop_("max_lines").number()); }
    void set_max_lines(long long v) const { set_prop_("max_lines", v); }
    std::optional<aylis::Component> focus_control() const { return get_ref_("focus_control"); }
    void set_focus_control(const std::optional<aylis::Component>& v) const { set_ref_("focus_control", v); }
    double left() const { return get_prop_("left").number(); }
    void set_left(double v) const { set_prop_("left", v); }
    double top() const { return get_prop_("top").number(); }
    void set_top(double v) const { set_prop_("top", v); }
    double width() const { return get_prop_("width").number(); }
    void set_width(double v) const { set_prop_("width", v); }
    double height() const { return get_prop_("height").number(); }
    void set_height(double v) const { set_prop_("height", v); }
    Align align() const { return enum_of_<Align>(get_prop_("align"), Align_names); }
    void set_align(Align v) const { set_prop_("align", aylis::Json(Align_names[static_cast<int>(v)])); }
    std::vector<Anchor> anchors() const { return enum_list_<Anchor>(get_prop_("anchors"), Anchor_names); }
    void set_anchors(const std::vector<Anchor>& v) const { set_prop_("anchors", enum_names_(v, Anchor_names)); }
    aylis::Bounds margins() const { return aylis::Bounds::from_json(get_prop_("margins")); }
    void set_margins(const aylis::Bounds& v) const { set_prop_("margins", v.to_json()); }
    aylis::Bounds padding() const { return aylis::Bounds::from_json(get_prop_("padding")); }
    void set_padding(const aylis::Bounds& v) const { set_prop_("padding", v.to_json()); }
    bool visible() const { return get_prop_("visible").boolean(); }
    void set_visible(bool v) const { set_prop_("visible", v); }
    bool enabled() const { return get_prop_("enabled").boolean(); }
    void set_enabled(bool v) const { set_prop_("enabled", v); }
    bool hit_test() const { return get_prop_("hit_test").boolean(); }
    void set_hit_test(bool v) const { set_prop_("hit_test", v); }
    bool clip_children() const { return get_prop_("clip_children").boolean(); }
    void set_clip_children(bool v) const { set_prop_("clip_children", v); }
    bool inherit_state() const { return get_prop_("inherit_state").boolean(); }
    void set_inherit_state(bool v) const { set_prop_("inherit_state", v); }
    bool translate() const { return get_prop_("translate").boolean(); }
    void set_translate(bool v) const { set_prop_("translate", v); }
    bool captures_wheel() const { return get_prop_("captures_wheel").boolean(); }
    void set_captures_wheel(bool v) const { set_prop_("captures_wheel", v); }
    bool captures_gesture() const { return get_prop_("captures_gesture").boolean(); }
    void set_captures_gesture(bool v) const { set_prop_("captures_gesture", v); }
    bool can_focus() const { return get_prop_("can_focus").boolean(); }
    void set_can_focus(bool v) const { set_prop_("can_focus", v); }
    bool draggable() const { return get_prop_("draggable").boolean(); }
    void set_draggable(bool v) const { set_prop_("draggable", v); }
    bool accepts_drops() const { return get_prop_("accepts_drops").boolean(); }
    void set_accepts_drops(bool v) const { set_prop_("accepts_drops", v); }
    bool drop_outline() const { return get_prop_("drop_outline").boolean(); }
    void set_drop_outline(bool v) const { set_prop_("drop_outline", v); }
    bool accepts_files() const { return get_prop_("accepts_files").boolean(); }
    void set_accepts_files(bool v) const { set_prop_("accepts_files", v); }
    bool captures_zoom_wheel() const { return get_prop_("captures_zoom_wheel").boolean(); }
    void set_captures_zoom_wheel(bool v) const { set_prop_("captures_zoom_wheel", v); }
    std::string drag_data() const { return get_prop_("drag_data").str(); }
    void set_drag_data(const std::string& v) const { set_prop_("drag_data", v); }
    std::string drag_label() const { return get_prop_("drag_label").str(); }
    void set_drag_label(const std::string& v) const { set_prop_("drag_label", v); }
    std::optional<aylis::Component> drag_image() const { return get_ref_("drag_image"); }
    void set_drag_image(const std::optional<aylis::Component>& v) const { set_ref_("drag_image", v); }
    std::string drop_types() const { return get_prop_("drop_types").str(); }
    void set_drop_types(const std::string& v) const { set_prop_("drop_types", v); }
    bool tab_stop() const { return get_prop_("tab_stop").boolean(); }
    void set_tab_stop(bool v) const { set_prop_("tab_stop", v); }
    CursorShape cursor() const { return enum_of_<CursorShape>(get_prop_("cursor"), CursorShape_names); }
    void set_cursor(CursorShape v) const { set_prop_("cursor", aylis::Json(CursorShape_names[static_cast<int>(v)])); }
    double opacity() const { return get_prop_("opacity").number(); }
    void set_opacity(double v) const { set_prop_("opacity", v); }
    BlendMode blend_mode() const { return enum_of_<BlendMode>(get_prop_("blend_mode"), BlendMode_names); }
    void set_blend_mode(BlendMode v) const { set_prop_("blend_mode", aylis::Json(BlendMode_names[static_cast<int>(v)])); }
    bool cache_layer() const { return get_prop_("cache_layer").boolean(); }
    void set_cache_layer(bool v) const { set_prop_("cache_layer", v); }
    double rotation() const { return get_prop_("rotation").number(); }
    void set_rotation(double v) const { set_prop_("rotation", v); }
    double scale() const { return get_prop_("scale").number(); }
    void set_scale(double v) const { set_prop_("scale", v); }
    double translate_x() const { return get_prop_("translate_x").number(); }
    void set_translate_x(double v) const { set_prop_("translate_x", v); }
    double translate_y() const { return get_prop_("translate_y").number(); }
    void set_translate_y(double v) const { set_prop_("translate_y", v); }
    double aspect_ratio() const { return get_prop_("aspect_ratio").number(); }
    void set_aspect_ratio(double v) const { set_prop_("aspect_ratio", v); }
    double max_width() const { return get_prop_("max_width").number(); }
    void set_max_width(double v) const { set_prop_("max_width", v); }
    double min_width() const { return get_prop_("min_width").number(); }
    void set_min_width(double v) const { set_prop_("min_width", v); }
    double min_height() const { return get_prop_("min_height").number(); }
    void set_min_height(double v) const { set_prop_("min_height", v); }
    double max_height() const { return get_prop_("max_height").number(); }
    void set_max_height(double v) const { set_prop_("max_height", v); }
    SelfAlign self_align() const { return enum_of_<SelfAlign>(get_prop_("self_align"), SelfAlign_names); }
    void set_self_align(SelfAlign v) const { set_prop_("self_align", aylis::Json(SelfAlign_names[static_cast<int>(v)])); }
    bool auto_size() const { return get_prop_("auto_size").boolean(); }
    void set_auto_size(bool v) const { set_prop_("auto_size", v); }
    bool auto_width() const { return get_prop_("auto_width").boolean(); }
    void set_auto_width(bool v) const { set_prop_("auto_width", v); }
    long long column_span() const { return static_cast<long long>(get_prop_("column_span").number()); }
    void set_column_span(long long v) const { set_prop_("column_span", v); }
    long long grid_row() const { return static_cast<long long>(get_prop_("grid_row").number()); }
    void set_grid_row(long long v) const { set_prop_("grid_row", v); }
    long long grid_column() const { return static_cast<long long>(get_prop_("grid_column").number()); }
    void set_grid_column(long long v) const { set_prop_("grid_column", v); }
    long long row_span() const { return static_cast<long long>(get_prop_("row_span").number()); }
    void set_row_span(long long v) const { set_prop_("row_span", v); }
    double grow() const { return get_prop_("grow").number(); }
    void set_grow(double v) const { set_prop_("grow", v); }
    std::optional<aylis::Shadow> shadow() const { return aylis::Shadow::from_json(get_prop_("shadow")); }
    void set_shadow(const std::optional<aylis::Shadow>& v) const { set_prop_("shadow", (v ? v->to_json() : std::string())); }
    LabelStyle style() const { return enum_of_<LabelStyle>(get_prop_("style"), LabelStyle_names); }
    void set_style(LabelStyle v) const { set_prop_("style", aylis::Json(LabelStyle_names[static_cast<int>(v)])); }
    ThemeName theme() const { return enum_of_<ThemeName>(get_prop_("theme"), ThemeName_names); }
    void set_theme(ThemeName v) const { set_prop_("theme", aylis::Json(ThemeName_names[static_cast<int>(v)])); }
    aylis::Color fill() const { return aylis::Color::from_json(get_prop_("fill")); }
    void set_fill(const aylis::Color& v) const { set_prop_("fill", v.to_json()); }
    aylis::Color border_color() const { return aylis::Color::from_json(get_prop_("border_color")); }
    void set_border_color(const aylis::Color& v) const { set_prop_("border_color", v.to_json()); }
    aylis::Color text_color() const { return aylis::Color::from_json(get_prop_("text_color")); }
    void set_text_color(const aylis::Color& v) const { set_prop_("text_color", v.to_json()); }
    aylis::Color accent_color() const { return aylis::Color::from_json(get_prop_("accent_color")); }
    void set_accent_color(const aylis::Color& v) const { set_prop_("accent_color", v.to_json()); }
    aylis::Color success_color() const { return aylis::Color::from_json(get_prop_("success_color")); }
    void set_success_color(const aylis::Color& v) const { set_prop_("success_color", v.to_json()); }
    aylis::Color warning_color() const { return aylis::Color::from_json(get_prop_("warning_color")); }
    void set_warning_color(const aylis::Color& v) const { set_prop_("warning_color", v.to_json()); }
    aylis::Color danger_color() const { return aylis::Color::from_json(get_prop_("danger_color")); }
    void set_danger_color(const aylis::Color& v) const { set_prop_("danger_color", v.to_json()); }
    std::string font_family() const { return get_prop_("font_family").str(); }
    void set_font_family(const std::string& v) const { set_prop_("font_family", v); }
    double font_size() const { return get_prop_("font_size").number(); }
    void set_font_size(double v) const { set_prop_("font_size", v); }
    FontWeight font_weight() const { return enum_of_<FontWeight>(get_prop_("font_weight"), FontWeight_names); }
    void set_font_weight(FontWeight v) const { set_prop_("font_weight", aylis::Json(FontWeight_names[static_cast<int>(v)])); }
    bool font_italic() const { return get_prop_("font_italic").boolean(); }
    void set_font_italic(bool v) const { set_prop_("font_italic", v); }
    bool font_underline() const { return get_prop_("font_underline").boolean(); }
    void set_font_underline(bool v) const { set_prop_("font_underline", v); }
    bool font_strikeout() const { return get_prop_("font_strikeout").boolean(); }
    void set_font_strikeout(bool v) const { set_prop_("font_strikeout", v); }
    std::string hint() const { return get_prop_("hint").str(); }
    void set_hint(const std::string& v) const { set_prop_("hint", v); }
    long long tag() const { return static_cast<long long>(get_prop_("tag").number()); }
    void set_tag(long long v) const { set_prop_("tag", v); }
    std::string tag_string() const { return get_prop_("tag_string").str(); }
    void set_tag_string(const std::string& v) const { set_prop_("tag_string", v); }
    std::string accessible_name() const { return get_prop_("accessible_name").str(); }
    void set_accessible_name(const std::string& v) const { set_prop_("accessible_name", v); }
    std::optional<aylis::Component> popup_menu() const { return get_ref_("popup_menu"); }
    void set_popup_menu(const std::optional<aylis::Component>& v) const { set_ref_("popup_menu", v); }
    std::optional<aylis::Component> hover_card() const { return get_ref_("hover_card"); }
    void set_hover_card(const std::optional<aylis::Component>& v) const { set_ref_("hover_card", v); }
    double hover_delay() const { return get_prop_("hover_delay").number(); }
    void set_hover_delay(double v) const { set_prop_("hover_delay", v); }
    std::string on_click() const { return get_prop_("on_click").str(); }
    void set_on_click(const std::string& v) const { set_prop_("on_click", v); }
    std::string on_dbl_click() const { return get_prop_("on_dbl_click").str(); }
    void set_on_dbl_click(const std::string& v) const { set_prop_("on_dbl_click", v); }
    std::string on_long_press() const { return get_prop_("on_long_press").str(); }
    void set_on_long_press(const std::string& v) const { set_prop_("on_long_press", v); }
    std::string on_pointer_down() const { return get_prop_("on_pointer_down").str(); }
    void set_on_pointer_down(const std::string& v) const { set_prop_("on_pointer_down", v); }
    std::string on_pointer_up() const { return get_prop_("on_pointer_up").str(); }
    void set_on_pointer_up(const std::string& v) const { set_prop_("on_pointer_up", v); }
    std::string on_pointer_move() const { return get_prop_("on_pointer_move").str(); }
    void set_on_pointer_move(const std::string& v) const { set_prop_("on_pointer_move", v); }
    std::string on_pointer_enter() const { return get_prop_("on_pointer_enter").str(); }
    void set_on_pointer_enter(const std::string& v) const { set_prop_("on_pointer_enter", v); }
    std::string on_pointer_leave() const { return get_prop_("on_pointer_leave").str(); }
    void set_on_pointer_leave(const std::string& v) const { set_prop_("on_pointer_leave", v); }
    std::string on_wheel() const { return get_prop_("on_wheel").str(); }
    void set_on_wheel(const std::string& v) const { set_prop_("on_wheel", v); }
    std::string on_gesture() const { return get_prop_("on_gesture").str(); }
    void set_on_gesture(const std::string& v) const { set_prop_("on_gesture", v); }
    std::string on_swipe() const { return get_prop_("on_swipe").str(); }
    void set_on_swipe(const std::string& v) const { set_prop_("on_swipe", v); }
    std::string on_key_up() const { return get_prop_("on_key_up").str(); }
    void set_on_key_up(const std::string& v) const { set_prop_("on_key_up", v); }
    std::string on_enter() const { return get_prop_("on_enter").str(); }
    void set_on_enter(const std::string& v) const { set_prop_("on_enter", v); }
    std::string on_exit() const { return get_prop_("on_exit").str(); }
    void set_on_exit(const std::string& v) const { set_prop_("on_exit", v); }
    std::string on_resize() const { return get_prop_("on_resize").str(); }
    void set_on_resize(const std::string& v) const { set_prop_("on_resize", v); }
    std::string on_drag_move() const { return get_prop_("on_drag_move").str(); }
    void set_on_drag_move(const std::string& v) const { set_prop_("on_drag_move", v); }
    std::string on_drag_leave() const { return get_prop_("on_drag_leave").str(); }
    void set_on_drag_leave(const std::string& v) const { set_prop_("on_drag_leave", v); }
    std::string on_drag_drop() const { return get_prop_("on_drag_drop").str(); }
    void set_on_drag_drop(const std::string& v) const { set_prop_("on_drag_drop", v); }
    std::string on_drag_end() const { return get_prop_("on_drag_end").str(); }
    void set_on_drag_end(const std::string& v) const { set_prop_("on_drag_end", v); }
    std::string on_files_enter() const { return get_prop_("on_files_enter").str(); }
    void set_on_files_enter(const std::string& v) const { set_prop_("on_files_enter", v); }
    std::string on_files_over() const { return get_prop_("on_files_over").str(); }
    void set_on_files_over(const std::string& v) const { set_prop_("on_files_over", v); }
    std::string on_files_leave() const { return get_prop_("on_files_leave").str(); }
    void set_on_files_leave(const std::string& v) const { set_prop_("on_files_leave", v); }
    std::string on_files_drop() const { return get_prop_("on_files_drop").str(); }
    void set_on_files_drop(const std::string& v) const { set_prop_("on_files_drop", v); }
    double min_content_width() const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "min_content_width"}, {"args", aylis::Json::array({})}}).number(); }
    double max_content_width() const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "max_content_width"}, {"args", aylis::Json::array({})}}).number(); }
    double content_height(double width) const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "content_height"}, {"args", aylis::Json::array({width})}}).number(); }
    void begin_drag_files(const std::vector<std::string>& paths) const { tell_("invoke", {{"target", aylis::Json(id_)}, {"method", "begin_drag_files"}, {"args", aylis::Json::array({join_(paths)})}}); }
};

// Um Layout de um form.
struct Layout : aylis::Component {
    Layout() = default;
    explicit Layout(const aylis::Component& c) : aylis::Component(c) {}
    std::string allowed_chars() const { return get_prop_("allowed_chars").str(); }
    void set_allowed_chars(const std::string& v) const { set_prop_("allowed_chars", v); }
    std::string blocked_chars() const { return get_prop_("blocked_chars").str(); }
    void set_blocked_chars(const std::string& v) const { set_prop_("blocked_chars", v); }
    bool only_allowed() const { return get_prop_("only_allowed").boolean(); }
    void set_only_allowed(bool v) const { set_prop_("only_allowed", v); }
    bool chars_override() const { return get_prop_("chars_override").boolean(); }
    void set_chars_override(bool v) const { set_prop_("chars_override", v); }
    std::string char_map() const { return get_prop_("char_map").str(); }
    void set_char_map(const std::string& v) const { set_prop_("char_map", v); }
    double gap() const { return get_prop_("gap").number(); }
    void set_gap(double v) const { set_prop_("gap", v); }
    double left() const { return get_prop_("left").number(); }
    void set_left(double v) const { set_prop_("left", v); }
    double top() const { return get_prop_("top").number(); }
    void set_top(double v) const { set_prop_("top", v); }
    double width() const { return get_prop_("width").number(); }
    void set_width(double v) const { set_prop_("width", v); }
    double height() const { return get_prop_("height").number(); }
    void set_height(double v) const { set_prop_("height", v); }
    Align align() const { return enum_of_<Align>(get_prop_("align"), Align_names); }
    void set_align(Align v) const { set_prop_("align", aylis::Json(Align_names[static_cast<int>(v)])); }
    std::vector<Anchor> anchors() const { return enum_list_<Anchor>(get_prop_("anchors"), Anchor_names); }
    void set_anchors(const std::vector<Anchor>& v) const { set_prop_("anchors", enum_names_(v, Anchor_names)); }
    aylis::Bounds margins() const { return aylis::Bounds::from_json(get_prop_("margins")); }
    void set_margins(const aylis::Bounds& v) const { set_prop_("margins", v.to_json()); }
    aylis::Bounds padding() const { return aylis::Bounds::from_json(get_prop_("padding")); }
    void set_padding(const aylis::Bounds& v) const { set_prop_("padding", v.to_json()); }
    bool visible() const { return get_prop_("visible").boolean(); }
    void set_visible(bool v) const { set_prop_("visible", v); }
    bool enabled() const { return get_prop_("enabled").boolean(); }
    void set_enabled(bool v) const { set_prop_("enabled", v); }
    bool hit_test() const { return get_prop_("hit_test").boolean(); }
    void set_hit_test(bool v) const { set_prop_("hit_test", v); }
    bool clip_children() const { return get_prop_("clip_children").boolean(); }
    void set_clip_children(bool v) const { set_prop_("clip_children", v); }
    bool inherit_state() const { return get_prop_("inherit_state").boolean(); }
    void set_inherit_state(bool v) const { set_prop_("inherit_state", v); }
    bool translate() const { return get_prop_("translate").boolean(); }
    void set_translate(bool v) const { set_prop_("translate", v); }
    bool captures_wheel() const { return get_prop_("captures_wheel").boolean(); }
    void set_captures_wheel(bool v) const { set_prop_("captures_wheel", v); }
    bool captures_gesture() const { return get_prop_("captures_gesture").boolean(); }
    void set_captures_gesture(bool v) const { set_prop_("captures_gesture", v); }
    bool can_focus() const { return get_prop_("can_focus").boolean(); }
    void set_can_focus(bool v) const { set_prop_("can_focus", v); }
    bool draggable() const { return get_prop_("draggable").boolean(); }
    void set_draggable(bool v) const { set_prop_("draggable", v); }
    bool accepts_drops() const { return get_prop_("accepts_drops").boolean(); }
    void set_accepts_drops(bool v) const { set_prop_("accepts_drops", v); }
    bool drop_outline() const { return get_prop_("drop_outline").boolean(); }
    void set_drop_outline(bool v) const { set_prop_("drop_outline", v); }
    bool accepts_files() const { return get_prop_("accepts_files").boolean(); }
    void set_accepts_files(bool v) const { set_prop_("accepts_files", v); }
    bool captures_zoom_wheel() const { return get_prop_("captures_zoom_wheel").boolean(); }
    void set_captures_zoom_wheel(bool v) const { set_prop_("captures_zoom_wheel", v); }
    std::string drag_data() const { return get_prop_("drag_data").str(); }
    void set_drag_data(const std::string& v) const { set_prop_("drag_data", v); }
    std::string drag_label() const { return get_prop_("drag_label").str(); }
    void set_drag_label(const std::string& v) const { set_prop_("drag_label", v); }
    std::optional<aylis::Component> drag_image() const { return get_ref_("drag_image"); }
    void set_drag_image(const std::optional<aylis::Component>& v) const { set_ref_("drag_image", v); }
    std::string drop_types() const { return get_prop_("drop_types").str(); }
    void set_drop_types(const std::string& v) const { set_prop_("drop_types", v); }
    bool tab_stop() const { return get_prop_("tab_stop").boolean(); }
    void set_tab_stop(bool v) const { set_prop_("tab_stop", v); }
    CursorShape cursor() const { return enum_of_<CursorShape>(get_prop_("cursor"), CursorShape_names); }
    void set_cursor(CursorShape v) const { set_prop_("cursor", aylis::Json(CursorShape_names[static_cast<int>(v)])); }
    double opacity() const { return get_prop_("opacity").number(); }
    void set_opacity(double v) const { set_prop_("opacity", v); }
    BlendMode blend_mode() const { return enum_of_<BlendMode>(get_prop_("blend_mode"), BlendMode_names); }
    void set_blend_mode(BlendMode v) const { set_prop_("blend_mode", aylis::Json(BlendMode_names[static_cast<int>(v)])); }
    bool cache_layer() const { return get_prop_("cache_layer").boolean(); }
    void set_cache_layer(bool v) const { set_prop_("cache_layer", v); }
    double rotation() const { return get_prop_("rotation").number(); }
    void set_rotation(double v) const { set_prop_("rotation", v); }
    double scale() const { return get_prop_("scale").number(); }
    void set_scale(double v) const { set_prop_("scale", v); }
    double translate_x() const { return get_prop_("translate_x").number(); }
    void set_translate_x(double v) const { set_prop_("translate_x", v); }
    double translate_y() const { return get_prop_("translate_y").number(); }
    void set_translate_y(double v) const { set_prop_("translate_y", v); }
    double aspect_ratio() const { return get_prop_("aspect_ratio").number(); }
    void set_aspect_ratio(double v) const { set_prop_("aspect_ratio", v); }
    double max_width() const { return get_prop_("max_width").number(); }
    void set_max_width(double v) const { set_prop_("max_width", v); }
    double min_width() const { return get_prop_("min_width").number(); }
    void set_min_width(double v) const { set_prop_("min_width", v); }
    double min_height() const { return get_prop_("min_height").number(); }
    void set_min_height(double v) const { set_prop_("min_height", v); }
    double max_height() const { return get_prop_("max_height").number(); }
    void set_max_height(double v) const { set_prop_("max_height", v); }
    SelfAlign self_align() const { return enum_of_<SelfAlign>(get_prop_("self_align"), SelfAlign_names); }
    void set_self_align(SelfAlign v) const { set_prop_("self_align", aylis::Json(SelfAlign_names[static_cast<int>(v)])); }
    bool auto_size() const { return get_prop_("auto_size").boolean(); }
    void set_auto_size(bool v) const { set_prop_("auto_size", v); }
    bool auto_width() const { return get_prop_("auto_width").boolean(); }
    void set_auto_width(bool v) const { set_prop_("auto_width", v); }
    long long column_span() const { return static_cast<long long>(get_prop_("column_span").number()); }
    void set_column_span(long long v) const { set_prop_("column_span", v); }
    long long grid_row() const { return static_cast<long long>(get_prop_("grid_row").number()); }
    void set_grid_row(long long v) const { set_prop_("grid_row", v); }
    long long grid_column() const { return static_cast<long long>(get_prop_("grid_column").number()); }
    void set_grid_column(long long v) const { set_prop_("grid_column", v); }
    long long row_span() const { return static_cast<long long>(get_prop_("row_span").number()); }
    void set_row_span(long long v) const { set_prop_("row_span", v); }
    double grow() const { return get_prop_("grow").number(); }
    void set_grow(double v) const { set_prop_("grow", v); }
    std::optional<aylis::Shadow> shadow() const { return aylis::Shadow::from_json(get_prop_("shadow")); }
    void set_shadow(const std::optional<aylis::Shadow>& v) const { set_prop_("shadow", (v ? v->to_json() : std::string())); }
    LayoutStyle style() const { return enum_of_<LayoutStyle>(get_prop_("style"), LayoutStyle_names); }
    void set_style(LayoutStyle v) const { set_prop_("style", aylis::Json(LayoutStyle_names[static_cast<int>(v)])); }
    ThemeName theme() const { return enum_of_<ThemeName>(get_prop_("theme"), ThemeName_names); }
    void set_theme(ThemeName v) const { set_prop_("theme", aylis::Json(ThemeName_names[static_cast<int>(v)])); }
    aylis::Color border_color() const { return aylis::Color::from_json(get_prop_("border_color")); }
    void set_border_color(const aylis::Color& v) const { set_prop_("border_color", v.to_json()); }
    aylis::Color text_color() const { return aylis::Color::from_json(get_prop_("text_color")); }
    void set_text_color(const aylis::Color& v) const { set_prop_("text_color", v.to_json()); }
    aylis::Color accent_color() const { return aylis::Color::from_json(get_prop_("accent_color")); }
    void set_accent_color(const aylis::Color& v) const { set_prop_("accent_color", v.to_json()); }
    aylis::Color success_color() const { return aylis::Color::from_json(get_prop_("success_color")); }
    void set_success_color(const aylis::Color& v) const { set_prop_("success_color", v.to_json()); }
    aylis::Color warning_color() const { return aylis::Color::from_json(get_prop_("warning_color")); }
    void set_warning_color(const aylis::Color& v) const { set_prop_("warning_color", v.to_json()); }
    aylis::Color danger_color() const { return aylis::Color::from_json(get_prop_("danger_color")); }
    void set_danger_color(const aylis::Color& v) const { set_prop_("danger_color", v.to_json()); }
    std::string font_family() const { return get_prop_("font_family").str(); }
    void set_font_family(const std::string& v) const { set_prop_("font_family", v); }
    double font_size() const { return get_prop_("font_size").number(); }
    void set_font_size(double v) const { set_prop_("font_size", v); }
    FontWeight font_weight() const { return enum_of_<FontWeight>(get_prop_("font_weight"), FontWeight_names); }
    void set_font_weight(FontWeight v) const { set_prop_("font_weight", aylis::Json(FontWeight_names[static_cast<int>(v)])); }
    bool font_italic() const { return get_prop_("font_italic").boolean(); }
    void set_font_italic(bool v) const { set_prop_("font_italic", v); }
    bool font_underline() const { return get_prop_("font_underline").boolean(); }
    void set_font_underline(bool v) const { set_prop_("font_underline", v); }
    bool font_strikeout() const { return get_prop_("font_strikeout").boolean(); }
    void set_font_strikeout(bool v) const { set_prop_("font_strikeout", v); }
    std::string hint() const { return get_prop_("hint").str(); }
    void set_hint(const std::string& v) const { set_prop_("hint", v); }
    long long tag() const { return static_cast<long long>(get_prop_("tag").number()); }
    void set_tag(long long v) const { set_prop_("tag", v); }
    std::string tag_string() const { return get_prop_("tag_string").str(); }
    void set_tag_string(const std::string& v) const { set_prop_("tag_string", v); }
    std::string accessible_name() const { return get_prop_("accessible_name").str(); }
    void set_accessible_name(const std::string& v) const { set_prop_("accessible_name", v); }
    std::optional<aylis::Component> popup_menu() const { return get_ref_("popup_menu"); }
    void set_popup_menu(const std::optional<aylis::Component>& v) const { set_ref_("popup_menu", v); }
    std::optional<aylis::Component> hover_card() const { return get_ref_("hover_card"); }
    void set_hover_card(const std::optional<aylis::Component>& v) const { set_ref_("hover_card", v); }
    double hover_delay() const { return get_prop_("hover_delay").number(); }
    void set_hover_delay(double v) const { set_prop_("hover_delay", v); }
    std::string on_click() const { return get_prop_("on_click").str(); }
    void set_on_click(const std::string& v) const { set_prop_("on_click", v); }
    std::string on_dbl_click() const { return get_prop_("on_dbl_click").str(); }
    void set_on_dbl_click(const std::string& v) const { set_prop_("on_dbl_click", v); }
    std::string on_long_press() const { return get_prop_("on_long_press").str(); }
    void set_on_long_press(const std::string& v) const { set_prop_("on_long_press", v); }
    std::string on_pointer_down() const { return get_prop_("on_pointer_down").str(); }
    void set_on_pointer_down(const std::string& v) const { set_prop_("on_pointer_down", v); }
    std::string on_pointer_up() const { return get_prop_("on_pointer_up").str(); }
    void set_on_pointer_up(const std::string& v) const { set_prop_("on_pointer_up", v); }
    std::string on_pointer_move() const { return get_prop_("on_pointer_move").str(); }
    void set_on_pointer_move(const std::string& v) const { set_prop_("on_pointer_move", v); }
    std::string on_pointer_enter() const { return get_prop_("on_pointer_enter").str(); }
    void set_on_pointer_enter(const std::string& v) const { set_prop_("on_pointer_enter", v); }
    std::string on_pointer_leave() const { return get_prop_("on_pointer_leave").str(); }
    void set_on_pointer_leave(const std::string& v) const { set_prop_("on_pointer_leave", v); }
    std::string on_wheel() const { return get_prop_("on_wheel").str(); }
    void set_on_wheel(const std::string& v) const { set_prop_("on_wheel", v); }
    std::string on_gesture() const { return get_prop_("on_gesture").str(); }
    void set_on_gesture(const std::string& v) const { set_prop_("on_gesture", v); }
    std::string on_swipe() const { return get_prop_("on_swipe").str(); }
    void set_on_swipe(const std::string& v) const { set_prop_("on_swipe", v); }
    std::string on_key_up() const { return get_prop_("on_key_up").str(); }
    void set_on_key_up(const std::string& v) const { set_prop_("on_key_up", v); }
    std::string on_enter() const { return get_prop_("on_enter").str(); }
    void set_on_enter(const std::string& v) const { set_prop_("on_enter", v); }
    std::string on_exit() const { return get_prop_("on_exit").str(); }
    void set_on_exit(const std::string& v) const { set_prop_("on_exit", v); }
    std::string on_resize() const { return get_prop_("on_resize").str(); }
    void set_on_resize(const std::string& v) const { set_prop_("on_resize", v); }
    std::string on_drag_move() const { return get_prop_("on_drag_move").str(); }
    void set_on_drag_move(const std::string& v) const { set_prop_("on_drag_move", v); }
    std::string on_drag_leave() const { return get_prop_("on_drag_leave").str(); }
    void set_on_drag_leave(const std::string& v) const { set_prop_("on_drag_leave", v); }
    std::string on_drag_drop() const { return get_prop_("on_drag_drop").str(); }
    void set_on_drag_drop(const std::string& v) const { set_prop_("on_drag_drop", v); }
    std::string on_drag_end() const { return get_prop_("on_drag_end").str(); }
    void set_on_drag_end(const std::string& v) const { set_prop_("on_drag_end", v); }
    std::string on_files_enter() const { return get_prop_("on_files_enter").str(); }
    void set_on_files_enter(const std::string& v) const { set_prop_("on_files_enter", v); }
    std::string on_files_over() const { return get_prop_("on_files_over").str(); }
    void set_on_files_over(const std::string& v) const { set_prop_("on_files_over", v); }
    std::string on_files_leave() const { return get_prop_("on_files_leave").str(); }
    void set_on_files_leave(const std::string& v) const { set_prop_("on_files_leave", v); }
    std::string on_files_drop() const { return get_prop_("on_files_drop").str(); }
    void set_on_files_drop(const std::string& v) const { set_prop_("on_files_drop", v); }
    double content_height(double width) const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "content_height"}, {"args", aylis::Json::array({width})}}).number(); }
    void begin_drag_files(const std::vector<std::string>& paths) const { tell_("invoke", {{"target", aylis::Json(id_)}, {"method", "begin_drag_files"}, {"args", aylis::Json::array({join_(paths)})}}); }
};

// Um MainMenu de um form.
struct MainMenu : aylis::Component {
    MainMenu() = default;
    explicit MainMenu(const aylis::Component& c) : aylis::Component(c) {}
    double left() const { return get_prop_("left").number(); }
    void set_left(double v) const { set_prop_("left", v); }
    double top() const { return get_prop_("top").number(); }
    void set_top(double v) const { set_prop_("top", v); }
    double width() const { return get_prop_("width").number(); }
    void set_width(double v) const { set_prop_("width", v); }
    double height() const { return get_prop_("height").number(); }
    void set_height(double v) const { set_prop_("height", v); }
    Align align() const { return enum_of_<Align>(get_prop_("align"), Align_names); }
    void set_align(Align v) const { set_prop_("align", aylis::Json(Align_names[static_cast<int>(v)])); }
    std::vector<Anchor> anchors() const { return enum_list_<Anchor>(get_prop_("anchors"), Anchor_names); }
    void set_anchors(const std::vector<Anchor>& v) const { set_prop_("anchors", enum_names_(v, Anchor_names)); }
    aylis::Bounds margins() const { return aylis::Bounds::from_json(get_prop_("margins")); }
    void set_margins(const aylis::Bounds& v) const { set_prop_("margins", v.to_json()); }
    aylis::Bounds padding() const { return aylis::Bounds::from_json(get_prop_("padding")); }
    void set_padding(const aylis::Bounds& v) const { set_prop_("padding", v.to_json()); }
    bool visible() const { return get_prop_("visible").boolean(); }
    void set_visible(bool v) const { set_prop_("visible", v); }
    bool enabled() const { return get_prop_("enabled").boolean(); }
    void set_enabled(bool v) const { set_prop_("enabled", v); }
    bool hit_test() const { return get_prop_("hit_test").boolean(); }
    void set_hit_test(bool v) const { set_prop_("hit_test", v); }
    bool clip_children() const { return get_prop_("clip_children").boolean(); }
    void set_clip_children(bool v) const { set_prop_("clip_children", v); }
    bool inherit_state() const { return get_prop_("inherit_state").boolean(); }
    void set_inherit_state(bool v) const { set_prop_("inherit_state", v); }
    bool translate() const { return get_prop_("translate").boolean(); }
    void set_translate(bool v) const { set_prop_("translate", v); }
    bool captures_wheel() const { return get_prop_("captures_wheel").boolean(); }
    void set_captures_wheel(bool v) const { set_prop_("captures_wheel", v); }
    bool captures_gesture() const { return get_prop_("captures_gesture").boolean(); }
    void set_captures_gesture(bool v) const { set_prop_("captures_gesture", v); }
    bool can_focus() const { return get_prop_("can_focus").boolean(); }
    void set_can_focus(bool v) const { set_prop_("can_focus", v); }
    bool draggable() const { return get_prop_("draggable").boolean(); }
    void set_draggable(bool v) const { set_prop_("draggable", v); }
    bool accepts_drops() const { return get_prop_("accepts_drops").boolean(); }
    void set_accepts_drops(bool v) const { set_prop_("accepts_drops", v); }
    bool drop_outline() const { return get_prop_("drop_outline").boolean(); }
    void set_drop_outline(bool v) const { set_prop_("drop_outline", v); }
    bool accepts_files() const { return get_prop_("accepts_files").boolean(); }
    void set_accepts_files(bool v) const { set_prop_("accepts_files", v); }
    bool captures_zoom_wheel() const { return get_prop_("captures_zoom_wheel").boolean(); }
    void set_captures_zoom_wheel(bool v) const { set_prop_("captures_zoom_wheel", v); }
    std::string drag_data() const { return get_prop_("drag_data").str(); }
    void set_drag_data(const std::string& v) const { set_prop_("drag_data", v); }
    std::string drag_label() const { return get_prop_("drag_label").str(); }
    void set_drag_label(const std::string& v) const { set_prop_("drag_label", v); }
    std::optional<aylis::Component> drag_image() const { return get_ref_("drag_image"); }
    void set_drag_image(const std::optional<aylis::Component>& v) const { set_ref_("drag_image", v); }
    std::string drop_types() const { return get_prop_("drop_types").str(); }
    void set_drop_types(const std::string& v) const { set_prop_("drop_types", v); }
    bool tab_stop() const { return get_prop_("tab_stop").boolean(); }
    void set_tab_stop(bool v) const { set_prop_("tab_stop", v); }
    CursorShape cursor() const { return enum_of_<CursorShape>(get_prop_("cursor"), CursorShape_names); }
    void set_cursor(CursorShape v) const { set_prop_("cursor", aylis::Json(CursorShape_names[static_cast<int>(v)])); }
    double opacity() const { return get_prop_("opacity").number(); }
    void set_opacity(double v) const { set_prop_("opacity", v); }
    BlendMode blend_mode() const { return enum_of_<BlendMode>(get_prop_("blend_mode"), BlendMode_names); }
    void set_blend_mode(BlendMode v) const { set_prop_("blend_mode", aylis::Json(BlendMode_names[static_cast<int>(v)])); }
    bool cache_layer() const { return get_prop_("cache_layer").boolean(); }
    void set_cache_layer(bool v) const { set_prop_("cache_layer", v); }
    double rotation() const { return get_prop_("rotation").number(); }
    void set_rotation(double v) const { set_prop_("rotation", v); }
    double scale() const { return get_prop_("scale").number(); }
    void set_scale(double v) const { set_prop_("scale", v); }
    double translate_x() const { return get_prop_("translate_x").number(); }
    void set_translate_x(double v) const { set_prop_("translate_x", v); }
    double translate_y() const { return get_prop_("translate_y").number(); }
    void set_translate_y(double v) const { set_prop_("translate_y", v); }
    double aspect_ratio() const { return get_prop_("aspect_ratio").number(); }
    void set_aspect_ratio(double v) const { set_prop_("aspect_ratio", v); }
    double max_width() const { return get_prop_("max_width").number(); }
    void set_max_width(double v) const { set_prop_("max_width", v); }
    double min_width() const { return get_prop_("min_width").number(); }
    void set_min_width(double v) const { set_prop_("min_width", v); }
    double min_height() const { return get_prop_("min_height").number(); }
    void set_min_height(double v) const { set_prop_("min_height", v); }
    double max_height() const { return get_prop_("max_height").number(); }
    void set_max_height(double v) const { set_prop_("max_height", v); }
    SelfAlign self_align() const { return enum_of_<SelfAlign>(get_prop_("self_align"), SelfAlign_names); }
    void set_self_align(SelfAlign v) const { set_prop_("self_align", aylis::Json(SelfAlign_names[static_cast<int>(v)])); }
    bool auto_size() const { return get_prop_("auto_size").boolean(); }
    void set_auto_size(bool v) const { set_prop_("auto_size", v); }
    bool auto_width() const { return get_prop_("auto_width").boolean(); }
    void set_auto_width(bool v) const { set_prop_("auto_width", v); }
    long long column_span() const { return static_cast<long long>(get_prop_("column_span").number()); }
    void set_column_span(long long v) const { set_prop_("column_span", v); }
    long long grid_row() const { return static_cast<long long>(get_prop_("grid_row").number()); }
    void set_grid_row(long long v) const { set_prop_("grid_row", v); }
    long long grid_column() const { return static_cast<long long>(get_prop_("grid_column").number()); }
    void set_grid_column(long long v) const { set_prop_("grid_column", v); }
    long long row_span() const { return static_cast<long long>(get_prop_("row_span").number()); }
    void set_row_span(long long v) const { set_prop_("row_span", v); }
    double grow() const { return get_prop_("grow").number(); }
    void set_grow(double v) const { set_prop_("grow", v); }
    std::optional<aylis::Shadow> shadow() const { return aylis::Shadow::from_json(get_prop_("shadow")); }
    void set_shadow(const std::optional<aylis::Shadow>& v) const { set_prop_("shadow", (v ? v->to_json() : std::string())); }
    MainMenuStyle style() const { return enum_of_<MainMenuStyle>(get_prop_("style"), MainMenuStyle_names); }
    void set_style(MainMenuStyle v) const { set_prop_("style", aylis::Json(MainMenuStyle_names[static_cast<int>(v)])); }
    ThemeName theme() const { return enum_of_<ThemeName>(get_prop_("theme"), ThemeName_names); }
    void set_theme(ThemeName v) const { set_prop_("theme", aylis::Json(ThemeName_names[static_cast<int>(v)])); }
    aylis::Color fill() const { return aylis::Color::from_json(get_prop_("fill")); }
    void set_fill(const aylis::Color& v) const { set_prop_("fill", v.to_json()); }
    aylis::Color border_color() const { return aylis::Color::from_json(get_prop_("border_color")); }
    void set_border_color(const aylis::Color& v) const { set_prop_("border_color", v.to_json()); }
    aylis::Color text_color() const { return aylis::Color::from_json(get_prop_("text_color")); }
    void set_text_color(const aylis::Color& v) const { set_prop_("text_color", v.to_json()); }
    aylis::Color accent_color() const { return aylis::Color::from_json(get_prop_("accent_color")); }
    void set_accent_color(const aylis::Color& v) const { set_prop_("accent_color", v.to_json()); }
    aylis::Color success_color() const { return aylis::Color::from_json(get_prop_("success_color")); }
    void set_success_color(const aylis::Color& v) const { set_prop_("success_color", v.to_json()); }
    aylis::Color warning_color() const { return aylis::Color::from_json(get_prop_("warning_color")); }
    void set_warning_color(const aylis::Color& v) const { set_prop_("warning_color", v.to_json()); }
    aylis::Color danger_color() const { return aylis::Color::from_json(get_prop_("danger_color")); }
    void set_danger_color(const aylis::Color& v) const { set_prop_("danger_color", v.to_json()); }
    std::string font_family() const { return get_prop_("font_family").str(); }
    void set_font_family(const std::string& v) const { set_prop_("font_family", v); }
    double font_size() const { return get_prop_("font_size").number(); }
    void set_font_size(double v) const { set_prop_("font_size", v); }
    FontWeight font_weight() const { return enum_of_<FontWeight>(get_prop_("font_weight"), FontWeight_names); }
    void set_font_weight(FontWeight v) const { set_prop_("font_weight", aylis::Json(FontWeight_names[static_cast<int>(v)])); }
    bool font_italic() const { return get_prop_("font_italic").boolean(); }
    void set_font_italic(bool v) const { set_prop_("font_italic", v); }
    bool font_underline() const { return get_prop_("font_underline").boolean(); }
    void set_font_underline(bool v) const { set_prop_("font_underline", v); }
    bool font_strikeout() const { return get_prop_("font_strikeout").boolean(); }
    void set_font_strikeout(bool v) const { set_prop_("font_strikeout", v); }
    std::string hint() const { return get_prop_("hint").str(); }
    void set_hint(const std::string& v) const { set_prop_("hint", v); }
    long long tag() const { return static_cast<long long>(get_prop_("tag").number()); }
    void set_tag(long long v) const { set_prop_("tag", v); }
    std::string tag_string() const { return get_prop_("tag_string").str(); }
    void set_tag_string(const std::string& v) const { set_prop_("tag_string", v); }
    std::string accessible_name() const { return get_prop_("accessible_name").str(); }
    void set_accessible_name(const std::string& v) const { set_prop_("accessible_name", v); }
    std::optional<aylis::Component> popup_menu() const { return get_ref_("popup_menu"); }
    void set_popup_menu(const std::optional<aylis::Component>& v) const { set_ref_("popup_menu", v); }
    std::optional<aylis::Component> hover_card() const { return get_ref_("hover_card"); }
    void set_hover_card(const std::optional<aylis::Component>& v) const { set_ref_("hover_card", v); }
    double hover_delay() const { return get_prop_("hover_delay").number(); }
    void set_hover_delay(double v) const { set_prop_("hover_delay", v); }
    std::string on_click() const { return get_prop_("on_click").str(); }
    void set_on_click(const std::string& v) const { set_prop_("on_click", v); }
    std::string on_dbl_click() const { return get_prop_("on_dbl_click").str(); }
    void set_on_dbl_click(const std::string& v) const { set_prop_("on_dbl_click", v); }
    std::string on_long_press() const { return get_prop_("on_long_press").str(); }
    void set_on_long_press(const std::string& v) const { set_prop_("on_long_press", v); }
    std::string on_pointer_down() const { return get_prop_("on_pointer_down").str(); }
    void set_on_pointer_down(const std::string& v) const { set_prop_("on_pointer_down", v); }
    std::string on_pointer_up() const { return get_prop_("on_pointer_up").str(); }
    void set_on_pointer_up(const std::string& v) const { set_prop_("on_pointer_up", v); }
    std::string on_pointer_move() const { return get_prop_("on_pointer_move").str(); }
    void set_on_pointer_move(const std::string& v) const { set_prop_("on_pointer_move", v); }
    std::string on_pointer_enter() const { return get_prop_("on_pointer_enter").str(); }
    void set_on_pointer_enter(const std::string& v) const { set_prop_("on_pointer_enter", v); }
    std::string on_pointer_leave() const { return get_prop_("on_pointer_leave").str(); }
    void set_on_pointer_leave(const std::string& v) const { set_prop_("on_pointer_leave", v); }
    std::string on_wheel() const { return get_prop_("on_wheel").str(); }
    void set_on_wheel(const std::string& v) const { set_prop_("on_wheel", v); }
    std::string on_gesture() const { return get_prop_("on_gesture").str(); }
    void set_on_gesture(const std::string& v) const { set_prop_("on_gesture", v); }
    std::string on_swipe() const { return get_prop_("on_swipe").str(); }
    void set_on_swipe(const std::string& v) const { set_prop_("on_swipe", v); }
    std::string on_key_up() const { return get_prop_("on_key_up").str(); }
    void set_on_key_up(const std::string& v) const { set_prop_("on_key_up", v); }
    std::string on_enter() const { return get_prop_("on_enter").str(); }
    void set_on_enter(const std::string& v) const { set_prop_("on_enter", v); }
    std::string on_exit() const { return get_prop_("on_exit").str(); }
    void set_on_exit(const std::string& v) const { set_prop_("on_exit", v); }
    std::string on_resize() const { return get_prop_("on_resize").str(); }
    void set_on_resize(const std::string& v) const { set_prop_("on_resize", v); }
    std::string on_drag_move() const { return get_prop_("on_drag_move").str(); }
    void set_on_drag_move(const std::string& v) const { set_prop_("on_drag_move", v); }
    std::string on_drag_leave() const { return get_prop_("on_drag_leave").str(); }
    void set_on_drag_leave(const std::string& v) const { set_prop_("on_drag_leave", v); }
    std::string on_drag_drop() const { return get_prop_("on_drag_drop").str(); }
    void set_on_drag_drop(const std::string& v) const { set_prop_("on_drag_drop", v); }
    std::string on_drag_end() const { return get_prop_("on_drag_end").str(); }
    void set_on_drag_end(const std::string& v) const { set_prop_("on_drag_end", v); }
    std::string on_files_enter() const { return get_prop_("on_files_enter").str(); }
    void set_on_files_enter(const std::string& v) const { set_prop_("on_files_enter", v); }
    std::string on_files_over() const { return get_prop_("on_files_over").str(); }
    void set_on_files_over(const std::string& v) const { set_prop_("on_files_over", v); }
    std::string on_files_leave() const { return get_prop_("on_files_leave").str(); }
    void set_on_files_leave(const std::string& v) const { set_prop_("on_files_leave", v); }
    std::string on_files_drop() const { return get_prop_("on_files_drop").str(); }
    void set_on_files_drop(const std::string& v) const { set_prop_("on_files_drop", v); }
    void close() const { tell_("invoke", {{"target", aylis::Json(id_)}, {"method", "close"}, {"args", aylis::Json::array({})}}); }
    double content_height(double width) const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "content_height"}, {"args", aylis::Json::array({width})}}).number(); }
    void begin_drag_files(const std::vector<std::string>& paths) const { tell_("invoke", {{"target", aylis::Json(id_)}, {"method", "begin_drag_files"}, {"args", aylis::Json::array({join_(paths)})}}); }
};

// Um MenuItem de um form.
struct MenuItem : aylis::Component {
    MenuItem() = default;
    explicit MenuItem(const aylis::Component& c) : aylis::Component(c) {}
    std::string text() const { return get_prop_("text").str(); }
    void set_text(const std::string& v) const { set_prop_("text", v); }
    std::string shortcut() const { return get_prop_("shortcut").str(); }
    void set_shortcut(const std::string& v) const { set_prop_("shortcut", v); }
    bool enabled() const { return get_prop_("enabled").boolean(); }
    void set_enabled(bool v) const { set_prop_("enabled", v); }
    bool checked() const { return get_prop_("checked").boolean(); }
    void set_checked(bool v) const { set_prop_("checked", v); }
    bool auto_check() const { return get_prop_("auto_check").boolean(); }
    void set_auto_check(bool v) const { set_prop_("auto_check", v); }
    std::string icon() const { return get_prop_("icon").str(); }
    void set_icon(const std::string& v) const { set_prop_("icon", v); }
    bool visible() const { return get_prop_("visible").boolean(); }
    void set_visible(bool v) const { set_prop_("visible", v); }
    bool danger() const { return get_prop_("danger").boolean(); }
    void set_danger(bool v) const { set_prop_("danger", v); }
    bool header() const { return get_prop_("header").boolean(); }
    void set_header(bool v) const { set_prop_("header", v); }
    std::optional<aylis::Component> content() const { return get_ref_("content"); }
    void set_content(const std::optional<aylis::Component>& v) const { set_ref_("content", v); }
    std::string on_click() const { return get_prop_("on_click").str(); }
    void set_on_click(const std::string& v) const { set_prop_("on_click", v); }
};

// Um OpenDialog de um form.
struct OpenDialog : aylis::Component {
    OpenDialog() = default;
    explicit OpenDialog(const aylis::Component& c) : aylis::Component(c) {}
    std::string title() const { return get_prop_("title").str(); }
    void set_title(const std::string& v) const { set_prop_("title", v); }
    std::string filter() const { return get_prop_("filter").str(); }
    void set_filter(const std::string& v) const { set_prop_("filter", v); }
    std::string initial_dir() const { return get_prop_("initial_dir").str(); }
    void set_initial_dir(const std::string& v) const { set_prop_("initial_dir", v); }
    std::string file_name() const { return get_prop_("file_name").str(); }
    void set_file_name(const std::string& v) const { set_prop_("file_name", v); }
    bool multiple() const { return get_prop_("multiple").boolean(); }
    void set_multiple(bool v) const { set_prop_("multiple", v); }
    DialogKind kind() const { return enum_of_<DialogKind>(get_prop_("kind"), DialogKind_names); }
    void set_kind(DialogKind v) const { set_prop_("kind", aylis::Json(DialogKind_names[static_cast<int>(v)])); }
    std::string on_select() const { return get_prop_("on_select").str(); }
    void set_on_select(const std::string& v) const { set_prop_("on_select", v); }
    std::string on_cancel() const { return get_prop_("on_cancel").str(); }
    void set_on_cancel(const std::string& v) const { set_prop_("on_cancel", v); }
    void execute() const { tell_("execute", {{"target", aylis::Json(id_)}}); }
};

// Um PaintCanvas de um form.
struct PaintCanvas : aylis::Component {
    PaintCanvas() = default;
    explicit PaintCanvas(const aylis::Component& c) : aylis::Component(c) {}
    PaintTool tool() const { return enum_of_<PaintTool>(get_prop_("tool"), PaintTool_names); }
    void set_tool(PaintTool v) const { set_prop_("tool", aylis::Json(PaintTool_names[static_cast<int>(v)])); }
    aylis::Color color() const { return aylis::Color::from_json(get_prop_("color")); }
    void set_color(const aylis::Color& v) const { set_prop_("color", v.to_json()); }
    aylis::Color back_color() const { return aylis::Color::from_json(get_prop_("back_color")); }
    void set_back_color(const aylis::Color& v) const { set_prop_("back_color", v.to_json()); }
    long long brush_size() const { return static_cast<long long>(get_prop_("brush_size").number()); }
    void set_brush_size(long long v) const { set_prop_("brush_size", v); }
    bool filled() const { return get_prop_("filled").boolean(); }
    void set_filled(bool v) const { set_prop_("filled", v); }
    double zoom() const { return get_prop_("zoom").number(); }
    void set_zoom(double v) const { set_prop_("zoom", v); }
    std::string on_change() const { return get_prop_("on_change").str(); }
    void set_on_change(const std::string& v) const { set_prop_("on_change", v); }
    std::string on_pick() const { return get_prop_("on_pick").str(); }
    void set_on_pick(const std::string& v) const { set_prop_("on_pick", v); }
    std::string on_cursor() const { return get_prop_("on_cursor").str(); }
    void set_on_cursor(const std::string& v) const { set_prop_("on_cursor", v); }
    double left() const { return get_prop_("left").number(); }
    void set_left(double v) const { set_prop_("left", v); }
    double top() const { return get_prop_("top").number(); }
    void set_top(double v) const { set_prop_("top", v); }
    double width() const { return get_prop_("width").number(); }
    void set_width(double v) const { set_prop_("width", v); }
    double height() const { return get_prop_("height").number(); }
    void set_height(double v) const { set_prop_("height", v); }
    Align align() const { return enum_of_<Align>(get_prop_("align"), Align_names); }
    void set_align(Align v) const { set_prop_("align", aylis::Json(Align_names[static_cast<int>(v)])); }
    std::vector<Anchor> anchors() const { return enum_list_<Anchor>(get_prop_("anchors"), Anchor_names); }
    void set_anchors(const std::vector<Anchor>& v) const { set_prop_("anchors", enum_names_(v, Anchor_names)); }
    aylis::Bounds margins() const { return aylis::Bounds::from_json(get_prop_("margins")); }
    void set_margins(const aylis::Bounds& v) const { set_prop_("margins", v.to_json()); }
    aylis::Bounds padding() const { return aylis::Bounds::from_json(get_prop_("padding")); }
    void set_padding(const aylis::Bounds& v) const { set_prop_("padding", v.to_json()); }
    bool visible() const { return get_prop_("visible").boolean(); }
    void set_visible(bool v) const { set_prop_("visible", v); }
    bool enabled() const { return get_prop_("enabled").boolean(); }
    void set_enabled(bool v) const { set_prop_("enabled", v); }
    bool hit_test() const { return get_prop_("hit_test").boolean(); }
    void set_hit_test(bool v) const { set_prop_("hit_test", v); }
    bool clip_children() const { return get_prop_("clip_children").boolean(); }
    void set_clip_children(bool v) const { set_prop_("clip_children", v); }
    bool inherit_state() const { return get_prop_("inherit_state").boolean(); }
    void set_inherit_state(bool v) const { set_prop_("inherit_state", v); }
    bool translate() const { return get_prop_("translate").boolean(); }
    void set_translate(bool v) const { set_prop_("translate", v); }
    bool captures_wheel() const { return get_prop_("captures_wheel").boolean(); }
    void set_captures_wheel(bool v) const { set_prop_("captures_wheel", v); }
    bool captures_gesture() const { return get_prop_("captures_gesture").boolean(); }
    void set_captures_gesture(bool v) const { set_prop_("captures_gesture", v); }
    bool can_focus() const { return get_prop_("can_focus").boolean(); }
    void set_can_focus(bool v) const { set_prop_("can_focus", v); }
    bool draggable() const { return get_prop_("draggable").boolean(); }
    void set_draggable(bool v) const { set_prop_("draggable", v); }
    bool accepts_drops() const { return get_prop_("accepts_drops").boolean(); }
    void set_accepts_drops(bool v) const { set_prop_("accepts_drops", v); }
    bool drop_outline() const { return get_prop_("drop_outline").boolean(); }
    void set_drop_outline(bool v) const { set_prop_("drop_outline", v); }
    bool accepts_files() const { return get_prop_("accepts_files").boolean(); }
    void set_accepts_files(bool v) const { set_prop_("accepts_files", v); }
    bool captures_zoom_wheel() const { return get_prop_("captures_zoom_wheel").boolean(); }
    void set_captures_zoom_wheel(bool v) const { set_prop_("captures_zoom_wheel", v); }
    std::string drag_data() const { return get_prop_("drag_data").str(); }
    void set_drag_data(const std::string& v) const { set_prop_("drag_data", v); }
    std::string drag_label() const { return get_prop_("drag_label").str(); }
    void set_drag_label(const std::string& v) const { set_prop_("drag_label", v); }
    std::optional<aylis::Component> drag_image() const { return get_ref_("drag_image"); }
    void set_drag_image(const std::optional<aylis::Component>& v) const { set_ref_("drag_image", v); }
    std::string drop_types() const { return get_prop_("drop_types").str(); }
    void set_drop_types(const std::string& v) const { set_prop_("drop_types", v); }
    bool tab_stop() const { return get_prop_("tab_stop").boolean(); }
    void set_tab_stop(bool v) const { set_prop_("tab_stop", v); }
    CursorShape cursor() const { return enum_of_<CursorShape>(get_prop_("cursor"), CursorShape_names); }
    void set_cursor(CursorShape v) const { set_prop_("cursor", aylis::Json(CursorShape_names[static_cast<int>(v)])); }
    double opacity() const { return get_prop_("opacity").number(); }
    void set_opacity(double v) const { set_prop_("opacity", v); }
    BlendMode blend_mode() const { return enum_of_<BlendMode>(get_prop_("blend_mode"), BlendMode_names); }
    void set_blend_mode(BlendMode v) const { set_prop_("blend_mode", aylis::Json(BlendMode_names[static_cast<int>(v)])); }
    bool cache_layer() const { return get_prop_("cache_layer").boolean(); }
    void set_cache_layer(bool v) const { set_prop_("cache_layer", v); }
    double rotation() const { return get_prop_("rotation").number(); }
    void set_rotation(double v) const { set_prop_("rotation", v); }
    double scale() const { return get_prop_("scale").number(); }
    void set_scale(double v) const { set_prop_("scale", v); }
    double translate_x() const { return get_prop_("translate_x").number(); }
    void set_translate_x(double v) const { set_prop_("translate_x", v); }
    double translate_y() const { return get_prop_("translate_y").number(); }
    void set_translate_y(double v) const { set_prop_("translate_y", v); }
    double aspect_ratio() const { return get_prop_("aspect_ratio").number(); }
    void set_aspect_ratio(double v) const { set_prop_("aspect_ratio", v); }
    double max_width() const { return get_prop_("max_width").number(); }
    void set_max_width(double v) const { set_prop_("max_width", v); }
    double min_width() const { return get_prop_("min_width").number(); }
    void set_min_width(double v) const { set_prop_("min_width", v); }
    double min_height() const { return get_prop_("min_height").number(); }
    void set_min_height(double v) const { set_prop_("min_height", v); }
    double max_height() const { return get_prop_("max_height").number(); }
    void set_max_height(double v) const { set_prop_("max_height", v); }
    SelfAlign self_align() const { return enum_of_<SelfAlign>(get_prop_("self_align"), SelfAlign_names); }
    void set_self_align(SelfAlign v) const { set_prop_("self_align", aylis::Json(SelfAlign_names[static_cast<int>(v)])); }
    bool auto_size() const { return get_prop_("auto_size").boolean(); }
    void set_auto_size(bool v) const { set_prop_("auto_size", v); }
    bool auto_width() const { return get_prop_("auto_width").boolean(); }
    void set_auto_width(bool v) const { set_prop_("auto_width", v); }
    long long column_span() const { return static_cast<long long>(get_prop_("column_span").number()); }
    void set_column_span(long long v) const { set_prop_("column_span", v); }
    long long grid_row() const { return static_cast<long long>(get_prop_("grid_row").number()); }
    void set_grid_row(long long v) const { set_prop_("grid_row", v); }
    long long grid_column() const { return static_cast<long long>(get_prop_("grid_column").number()); }
    void set_grid_column(long long v) const { set_prop_("grid_column", v); }
    long long row_span() const { return static_cast<long long>(get_prop_("row_span").number()); }
    void set_row_span(long long v) const { set_prop_("row_span", v); }
    double grow() const { return get_prop_("grow").number(); }
    void set_grow(double v) const { set_prop_("grow", v); }
    std::optional<aylis::Shadow> shadow() const { return aylis::Shadow::from_json(get_prop_("shadow")); }
    void set_shadow(const std::optional<aylis::Shadow>& v) const { set_prop_("shadow", (v ? v->to_json() : std::string())); }
    PaintCanvasStyle style() const { return enum_of_<PaintCanvasStyle>(get_prop_("style"), PaintCanvasStyle_names); }
    void set_style(PaintCanvasStyle v) const { set_prop_("style", aylis::Json(PaintCanvasStyle_names[static_cast<int>(v)])); }
    ThemeName theme() const { return enum_of_<ThemeName>(get_prop_("theme"), ThemeName_names); }
    void set_theme(ThemeName v) const { set_prop_("theme", aylis::Json(ThemeName_names[static_cast<int>(v)])); }
    aylis::Color fill() const { return aylis::Color::from_json(get_prop_("fill")); }
    void set_fill(const aylis::Color& v) const { set_prop_("fill", v.to_json()); }
    aylis::Color border_color() const { return aylis::Color::from_json(get_prop_("border_color")); }
    void set_border_color(const aylis::Color& v) const { set_prop_("border_color", v.to_json()); }
    aylis::Color text_color() const { return aylis::Color::from_json(get_prop_("text_color")); }
    void set_text_color(const aylis::Color& v) const { set_prop_("text_color", v.to_json()); }
    aylis::Color accent_color() const { return aylis::Color::from_json(get_prop_("accent_color")); }
    void set_accent_color(const aylis::Color& v) const { set_prop_("accent_color", v.to_json()); }
    aylis::Color success_color() const { return aylis::Color::from_json(get_prop_("success_color")); }
    void set_success_color(const aylis::Color& v) const { set_prop_("success_color", v.to_json()); }
    aylis::Color warning_color() const { return aylis::Color::from_json(get_prop_("warning_color")); }
    void set_warning_color(const aylis::Color& v) const { set_prop_("warning_color", v.to_json()); }
    aylis::Color danger_color() const { return aylis::Color::from_json(get_prop_("danger_color")); }
    void set_danger_color(const aylis::Color& v) const { set_prop_("danger_color", v.to_json()); }
    std::string font_family() const { return get_prop_("font_family").str(); }
    void set_font_family(const std::string& v) const { set_prop_("font_family", v); }
    double font_size() const { return get_prop_("font_size").number(); }
    void set_font_size(double v) const { set_prop_("font_size", v); }
    FontWeight font_weight() const { return enum_of_<FontWeight>(get_prop_("font_weight"), FontWeight_names); }
    void set_font_weight(FontWeight v) const { set_prop_("font_weight", aylis::Json(FontWeight_names[static_cast<int>(v)])); }
    bool font_italic() const { return get_prop_("font_italic").boolean(); }
    void set_font_italic(bool v) const { set_prop_("font_italic", v); }
    bool font_underline() const { return get_prop_("font_underline").boolean(); }
    void set_font_underline(bool v) const { set_prop_("font_underline", v); }
    bool font_strikeout() const { return get_prop_("font_strikeout").boolean(); }
    void set_font_strikeout(bool v) const { set_prop_("font_strikeout", v); }
    std::string hint() const { return get_prop_("hint").str(); }
    void set_hint(const std::string& v) const { set_prop_("hint", v); }
    long long tag() const { return static_cast<long long>(get_prop_("tag").number()); }
    void set_tag(long long v) const { set_prop_("tag", v); }
    std::string tag_string() const { return get_prop_("tag_string").str(); }
    void set_tag_string(const std::string& v) const { set_prop_("tag_string", v); }
    std::string accessible_name() const { return get_prop_("accessible_name").str(); }
    void set_accessible_name(const std::string& v) const { set_prop_("accessible_name", v); }
    std::optional<aylis::Component> popup_menu() const { return get_ref_("popup_menu"); }
    void set_popup_menu(const std::optional<aylis::Component>& v) const { set_ref_("popup_menu", v); }
    std::optional<aylis::Component> hover_card() const { return get_ref_("hover_card"); }
    void set_hover_card(const std::optional<aylis::Component>& v) const { set_ref_("hover_card", v); }
    double hover_delay() const { return get_prop_("hover_delay").number(); }
    void set_hover_delay(double v) const { set_prop_("hover_delay", v); }
    std::string on_click() const { return get_prop_("on_click").str(); }
    void set_on_click(const std::string& v) const { set_prop_("on_click", v); }
    std::string on_dbl_click() const { return get_prop_("on_dbl_click").str(); }
    void set_on_dbl_click(const std::string& v) const { set_prop_("on_dbl_click", v); }
    std::string on_long_press() const { return get_prop_("on_long_press").str(); }
    void set_on_long_press(const std::string& v) const { set_prop_("on_long_press", v); }
    std::string on_pointer_down() const { return get_prop_("on_pointer_down").str(); }
    void set_on_pointer_down(const std::string& v) const { set_prop_("on_pointer_down", v); }
    std::string on_pointer_up() const { return get_prop_("on_pointer_up").str(); }
    void set_on_pointer_up(const std::string& v) const { set_prop_("on_pointer_up", v); }
    std::string on_pointer_move() const { return get_prop_("on_pointer_move").str(); }
    void set_on_pointer_move(const std::string& v) const { set_prop_("on_pointer_move", v); }
    std::string on_pointer_enter() const { return get_prop_("on_pointer_enter").str(); }
    void set_on_pointer_enter(const std::string& v) const { set_prop_("on_pointer_enter", v); }
    std::string on_pointer_leave() const { return get_prop_("on_pointer_leave").str(); }
    void set_on_pointer_leave(const std::string& v) const { set_prop_("on_pointer_leave", v); }
    std::string on_wheel() const { return get_prop_("on_wheel").str(); }
    void set_on_wheel(const std::string& v) const { set_prop_("on_wheel", v); }
    std::string on_gesture() const { return get_prop_("on_gesture").str(); }
    void set_on_gesture(const std::string& v) const { set_prop_("on_gesture", v); }
    std::string on_swipe() const { return get_prop_("on_swipe").str(); }
    void set_on_swipe(const std::string& v) const { set_prop_("on_swipe", v); }
    std::string on_key_up() const { return get_prop_("on_key_up").str(); }
    void set_on_key_up(const std::string& v) const { set_prop_("on_key_up", v); }
    std::string on_enter() const { return get_prop_("on_enter").str(); }
    void set_on_enter(const std::string& v) const { set_prop_("on_enter", v); }
    std::string on_exit() const { return get_prop_("on_exit").str(); }
    void set_on_exit(const std::string& v) const { set_prop_("on_exit", v); }
    std::string on_resize() const { return get_prop_("on_resize").str(); }
    void set_on_resize(const std::string& v) const { set_prop_("on_resize", v); }
    std::string on_drag_move() const { return get_prop_("on_drag_move").str(); }
    void set_on_drag_move(const std::string& v) const { set_prop_("on_drag_move", v); }
    std::string on_drag_leave() const { return get_prop_("on_drag_leave").str(); }
    void set_on_drag_leave(const std::string& v) const { set_prop_("on_drag_leave", v); }
    std::string on_drag_drop() const { return get_prop_("on_drag_drop").str(); }
    void set_on_drag_drop(const std::string& v) const { set_prop_("on_drag_drop", v); }
    std::string on_drag_end() const { return get_prop_("on_drag_end").str(); }
    void set_on_drag_end(const std::string& v) const { set_prop_("on_drag_end", v); }
    std::string on_files_enter() const { return get_prop_("on_files_enter").str(); }
    void set_on_files_enter(const std::string& v) const { set_prop_("on_files_enter", v); }
    std::string on_files_over() const { return get_prop_("on_files_over").str(); }
    void set_on_files_over(const std::string& v) const { set_prop_("on_files_over", v); }
    std::string on_files_leave() const { return get_prop_("on_files_leave").str(); }
    void set_on_files_leave(const std::string& v) const { set_prop_("on_files_leave", v); }
    std::string on_files_drop() const { return get_prop_("on_files_drop").str(); }
    void set_on_files_drop(const std::string& v) const { set_prop_("on_files_drop", v); }
    bool undo() const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "undo"}, {"args", aylis::Json::array({})}}).boolean(); }
    bool redo() const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "redo"}, {"args", aylis::Json::array({})}}).boolean(); }
    bool can_undo() const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "can_undo"}, {"args", aylis::Json::array({})}}).boolean(); }
    bool can_redo() const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "can_redo"}, {"args", aylis::Json::array({})}}).boolean(); }
    std::optional<ImageSize> size() const { return ImageSize::from_text(ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "size"}, {"args", aylis::Json::array({})}})); }
    std::string checksum() const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "checksum"}, {"args", aylis::Json::array({})}}).str(); }
    bool clear() const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "clear"}, {"args", aylis::Json::array({})}}).boolean(); }
    bool resize(long long width, long long height) const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "resize"}, {"args", aylis::Json::array({width, height})}}).boolean(); }
    bool new_(long long width, long long height) const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "new"}, {"args", aylis::Json::array({width, height})}}).boolean(); }
    bool open(const std::string& path) const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "open"}, {"args", aylis::Json::array({path})}}).boolean(); }
    bool save(const std::string& path) const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "save"}, {"args", aylis::Json::array({path})}}).boolean(); }
    bool select_all() const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "select_all"}, {"args", aylis::Json::array({})}}).boolean(); }
    bool has_selection() const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "has_selection"}, {"args", aylis::Json::array({})}}).boolean(); }
    bool copy() const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "copy"}, {"args", aylis::Json::array({})}}).boolean(); }
    bool cut() const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "cut"}, {"args", aylis::Json::array({})}}).boolean(); }
    bool paste() const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "paste"}, {"args", aylis::Json::array({})}}).boolean(); }
    bool delete_() const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "delete"}, {"args", aylis::Json::array({})}}).boolean(); }
    bool deselect() const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "deselect"}, {"args", aylis::Json::array({})}}).boolean(); }
    bool draw_text(long long x, long long y, const std::string& text) const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "draw_text"}, {"args", aylis::Json::array({x, y, text})}}).boolean(); }
    bool commit_text() const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "commit_text"}, {"args", aylis::Json::array({})}}).boolean(); }
    void set_focus() const { tell_("focus", {{"target", aylis::Json(id_)}}); }
    double content_height(double width) const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "content_height"}, {"args", aylis::Json::array({width})}}).number(); }
    void begin_drag_files(const std::vector<std::string>& paths) const { tell_("invoke", {{"target", aylis::Json(id_)}, {"method", "begin_drag_files"}, {"args", aylis::Json::array({join_(paths)})}}); }
};

// Um Panel de um form.
struct Panel : aylis::Component {
    Panel() = default;
    explicit Panel(const aylis::Component& c) : aylis::Component(c) {}
    std::string allowed_chars() const { return get_prop_("allowed_chars").str(); }
    void set_allowed_chars(const std::string& v) const { set_prop_("allowed_chars", v); }
    std::string blocked_chars() const { return get_prop_("blocked_chars").str(); }
    void set_blocked_chars(const std::string& v) const { set_prop_("blocked_chars", v); }
    bool only_allowed() const { return get_prop_("only_allowed").boolean(); }
    void set_only_allowed(bool v) const { set_prop_("only_allowed", v); }
    bool chars_override() const { return get_prop_("chars_override").boolean(); }
    void set_chars_override(bool v) const { set_prop_("chars_override", v); }
    std::string char_map() const { return get_prop_("char_map").str(); }
    void set_char_map(const std::string& v) const { set_prop_("char_map", v); }
    double gap() const { return get_prop_("gap").number(); }
    void set_gap(double v) const { set_prop_("gap", v); }
    aylis::Color hover_fill() const { return aylis::Color::from_json(get_prop_("hover_fill")); }
    void set_hover_fill(const aylis::Color& v) const { set_prop_("hover_fill", v.to_json()); }
    aylis::Color pressed_fill() const { return aylis::Color::from_json(get_prop_("pressed_fill")); }
    void set_pressed_fill(const aylis::Color& v) const { set_prop_("pressed_fill", v.to_json()); }
    bool interactive() const { return get_prop_("interactive").boolean(); }
    void set_interactive(bool v) const { set_prop_("interactive", v); }
    aylis::Color selected_fill() const { return aylis::Color::from_json(get_prop_("selected_fill")); }
    void set_selected_fill(const aylis::Color& v) const { set_prop_("selected_fill", v.to_json()); }
    aylis::Color fill() const { return aylis::Color::from_json(get_prop_("fill")); }
    void set_fill(const aylis::Color& v) const { set_prop_("fill", v.to_json()); }
    aylis::Color fill2() const { return aylis::Color::from_json(get_prop_("fill2")); }
    void set_fill2(const aylis::Color& v) const { set_prop_("fill2", v.to_json()); }
    aylis::Color fill_mid() const { return aylis::Color::from_json(get_prop_("fill_mid")); }
    void set_fill_mid(const aylis::Color& v) const { set_prop_("fill_mid", v.to_json()); }
    double fill_mid_at() const { return get_prop_("fill_mid_at").number(); }
    void set_fill_mid_at(double v) const { set_prop_("fill_mid_at", v); }
    double gradient_angle() const { return get_prop_("gradient_angle").number(); }
    void set_gradient_angle(double v) const { set_prop_("gradient_angle", v); }
    bool gradient_radial() const { return get_prop_("gradient_radial").boolean(); }
    void set_gradient_radial(bool v) const { set_prop_("gradient_radial", v); }
    aylis::Color stroke() const { return aylis::Color::from_json(get_prop_("stroke")); }
    void set_stroke(const aylis::Color& v) const { set_prop_("stroke", v.to_json()); }
    double stroke_width() const { return get_prop_("stroke_width").number(); }
    void set_stroke_width(double v) const { set_prop_("stroke_width", v); }
    std::vector<double> stroke_dash() const { return numbers_of_(get_prop_("stroke_dash")); }
    void set_stroke_dash(const std::vector<double>& v) const { set_prop_("stroke_dash", numbers_text_(v)); }
    aylis::Bounds radius() const { return aylis::Bounds::from_json(get_prop_("radius")); }
    void set_radius(const aylis::Bounds& v) const { set_prop_("radius", v.to_json()); }
    double left() const { return get_prop_("left").number(); }
    void set_left(double v) const { set_prop_("left", v); }
    double top() const { return get_prop_("top").number(); }
    void set_top(double v) const { set_prop_("top", v); }
    double width() const { return get_prop_("width").number(); }
    void set_width(double v) const { set_prop_("width", v); }
    double height() const { return get_prop_("height").number(); }
    void set_height(double v) const { set_prop_("height", v); }
    Align align() const { return enum_of_<Align>(get_prop_("align"), Align_names); }
    void set_align(Align v) const { set_prop_("align", aylis::Json(Align_names[static_cast<int>(v)])); }
    std::vector<Anchor> anchors() const { return enum_list_<Anchor>(get_prop_("anchors"), Anchor_names); }
    void set_anchors(const std::vector<Anchor>& v) const { set_prop_("anchors", enum_names_(v, Anchor_names)); }
    aylis::Bounds margins() const { return aylis::Bounds::from_json(get_prop_("margins")); }
    void set_margins(const aylis::Bounds& v) const { set_prop_("margins", v.to_json()); }
    aylis::Bounds padding() const { return aylis::Bounds::from_json(get_prop_("padding")); }
    void set_padding(const aylis::Bounds& v) const { set_prop_("padding", v.to_json()); }
    bool visible() const { return get_prop_("visible").boolean(); }
    void set_visible(bool v) const { set_prop_("visible", v); }
    bool enabled() const { return get_prop_("enabled").boolean(); }
    void set_enabled(bool v) const { set_prop_("enabled", v); }
    bool hit_test() const { return get_prop_("hit_test").boolean(); }
    void set_hit_test(bool v) const { set_prop_("hit_test", v); }
    bool clip_children() const { return get_prop_("clip_children").boolean(); }
    void set_clip_children(bool v) const { set_prop_("clip_children", v); }
    bool inherit_state() const { return get_prop_("inherit_state").boolean(); }
    void set_inherit_state(bool v) const { set_prop_("inherit_state", v); }
    bool translate() const { return get_prop_("translate").boolean(); }
    void set_translate(bool v) const { set_prop_("translate", v); }
    bool captures_wheel() const { return get_prop_("captures_wheel").boolean(); }
    void set_captures_wheel(bool v) const { set_prop_("captures_wheel", v); }
    bool captures_gesture() const { return get_prop_("captures_gesture").boolean(); }
    void set_captures_gesture(bool v) const { set_prop_("captures_gesture", v); }
    bool can_focus() const { return get_prop_("can_focus").boolean(); }
    void set_can_focus(bool v) const { set_prop_("can_focus", v); }
    bool draggable() const { return get_prop_("draggable").boolean(); }
    void set_draggable(bool v) const { set_prop_("draggable", v); }
    bool accepts_drops() const { return get_prop_("accepts_drops").boolean(); }
    void set_accepts_drops(bool v) const { set_prop_("accepts_drops", v); }
    bool drop_outline() const { return get_prop_("drop_outline").boolean(); }
    void set_drop_outline(bool v) const { set_prop_("drop_outline", v); }
    bool accepts_files() const { return get_prop_("accepts_files").boolean(); }
    void set_accepts_files(bool v) const { set_prop_("accepts_files", v); }
    bool captures_zoom_wheel() const { return get_prop_("captures_zoom_wheel").boolean(); }
    void set_captures_zoom_wheel(bool v) const { set_prop_("captures_zoom_wheel", v); }
    std::string drag_data() const { return get_prop_("drag_data").str(); }
    void set_drag_data(const std::string& v) const { set_prop_("drag_data", v); }
    std::string drag_label() const { return get_prop_("drag_label").str(); }
    void set_drag_label(const std::string& v) const { set_prop_("drag_label", v); }
    std::optional<aylis::Component> drag_image() const { return get_ref_("drag_image"); }
    void set_drag_image(const std::optional<aylis::Component>& v) const { set_ref_("drag_image", v); }
    std::string drop_types() const { return get_prop_("drop_types").str(); }
    void set_drop_types(const std::string& v) const { set_prop_("drop_types", v); }
    bool tab_stop() const { return get_prop_("tab_stop").boolean(); }
    void set_tab_stop(bool v) const { set_prop_("tab_stop", v); }
    CursorShape cursor() const { return enum_of_<CursorShape>(get_prop_("cursor"), CursorShape_names); }
    void set_cursor(CursorShape v) const { set_prop_("cursor", aylis::Json(CursorShape_names[static_cast<int>(v)])); }
    double opacity() const { return get_prop_("opacity").number(); }
    void set_opacity(double v) const { set_prop_("opacity", v); }
    BlendMode blend_mode() const { return enum_of_<BlendMode>(get_prop_("blend_mode"), BlendMode_names); }
    void set_blend_mode(BlendMode v) const { set_prop_("blend_mode", aylis::Json(BlendMode_names[static_cast<int>(v)])); }
    bool cache_layer() const { return get_prop_("cache_layer").boolean(); }
    void set_cache_layer(bool v) const { set_prop_("cache_layer", v); }
    double rotation() const { return get_prop_("rotation").number(); }
    void set_rotation(double v) const { set_prop_("rotation", v); }
    double scale() const { return get_prop_("scale").number(); }
    void set_scale(double v) const { set_prop_("scale", v); }
    double translate_x() const { return get_prop_("translate_x").number(); }
    void set_translate_x(double v) const { set_prop_("translate_x", v); }
    double translate_y() const { return get_prop_("translate_y").number(); }
    void set_translate_y(double v) const { set_prop_("translate_y", v); }
    double aspect_ratio() const { return get_prop_("aspect_ratio").number(); }
    void set_aspect_ratio(double v) const { set_prop_("aspect_ratio", v); }
    double max_width() const { return get_prop_("max_width").number(); }
    void set_max_width(double v) const { set_prop_("max_width", v); }
    double min_width() const { return get_prop_("min_width").number(); }
    void set_min_width(double v) const { set_prop_("min_width", v); }
    double min_height() const { return get_prop_("min_height").number(); }
    void set_min_height(double v) const { set_prop_("min_height", v); }
    double max_height() const { return get_prop_("max_height").number(); }
    void set_max_height(double v) const { set_prop_("max_height", v); }
    SelfAlign self_align() const { return enum_of_<SelfAlign>(get_prop_("self_align"), SelfAlign_names); }
    void set_self_align(SelfAlign v) const { set_prop_("self_align", aylis::Json(SelfAlign_names[static_cast<int>(v)])); }
    bool auto_size() const { return get_prop_("auto_size").boolean(); }
    void set_auto_size(bool v) const { set_prop_("auto_size", v); }
    bool auto_width() const { return get_prop_("auto_width").boolean(); }
    void set_auto_width(bool v) const { set_prop_("auto_width", v); }
    long long column_span() const { return static_cast<long long>(get_prop_("column_span").number()); }
    void set_column_span(long long v) const { set_prop_("column_span", v); }
    long long grid_row() const { return static_cast<long long>(get_prop_("grid_row").number()); }
    void set_grid_row(long long v) const { set_prop_("grid_row", v); }
    long long grid_column() const { return static_cast<long long>(get_prop_("grid_column").number()); }
    void set_grid_column(long long v) const { set_prop_("grid_column", v); }
    long long row_span() const { return static_cast<long long>(get_prop_("row_span").number()); }
    void set_row_span(long long v) const { set_prop_("row_span", v); }
    double grow() const { return get_prop_("grow").number(); }
    void set_grow(double v) const { set_prop_("grow", v); }
    std::optional<aylis::Shadow> shadow() const { return aylis::Shadow::from_json(get_prop_("shadow")); }
    void set_shadow(const std::optional<aylis::Shadow>& v) const { set_prop_("shadow", (v ? v->to_json() : std::string())); }
    PanelStyle style() const { return enum_of_<PanelStyle>(get_prop_("style"), PanelStyle_names); }
    void set_style(PanelStyle v) const { set_prop_("style", aylis::Json(PanelStyle_names[static_cast<int>(v)])); }
    ThemeName theme() const { return enum_of_<ThemeName>(get_prop_("theme"), ThemeName_names); }
    void set_theme(ThemeName v) const { set_prop_("theme", aylis::Json(ThemeName_names[static_cast<int>(v)])); }
    aylis::Color border_color() const { return aylis::Color::from_json(get_prop_("border_color")); }
    void set_border_color(const aylis::Color& v) const { set_prop_("border_color", v.to_json()); }
    aylis::Color text_color() const { return aylis::Color::from_json(get_prop_("text_color")); }
    void set_text_color(const aylis::Color& v) const { set_prop_("text_color", v.to_json()); }
    aylis::Color accent_color() const { return aylis::Color::from_json(get_prop_("accent_color")); }
    void set_accent_color(const aylis::Color& v) const { set_prop_("accent_color", v.to_json()); }
    aylis::Color success_color() const { return aylis::Color::from_json(get_prop_("success_color")); }
    void set_success_color(const aylis::Color& v) const { set_prop_("success_color", v.to_json()); }
    aylis::Color warning_color() const { return aylis::Color::from_json(get_prop_("warning_color")); }
    void set_warning_color(const aylis::Color& v) const { set_prop_("warning_color", v.to_json()); }
    aylis::Color danger_color() const { return aylis::Color::from_json(get_prop_("danger_color")); }
    void set_danger_color(const aylis::Color& v) const { set_prop_("danger_color", v.to_json()); }
    std::string font_family() const { return get_prop_("font_family").str(); }
    void set_font_family(const std::string& v) const { set_prop_("font_family", v); }
    double font_size() const { return get_prop_("font_size").number(); }
    void set_font_size(double v) const { set_prop_("font_size", v); }
    FontWeight font_weight() const { return enum_of_<FontWeight>(get_prop_("font_weight"), FontWeight_names); }
    void set_font_weight(FontWeight v) const { set_prop_("font_weight", aylis::Json(FontWeight_names[static_cast<int>(v)])); }
    bool font_italic() const { return get_prop_("font_italic").boolean(); }
    void set_font_italic(bool v) const { set_prop_("font_italic", v); }
    bool font_underline() const { return get_prop_("font_underline").boolean(); }
    void set_font_underline(bool v) const { set_prop_("font_underline", v); }
    bool font_strikeout() const { return get_prop_("font_strikeout").boolean(); }
    void set_font_strikeout(bool v) const { set_prop_("font_strikeout", v); }
    std::string hint() const { return get_prop_("hint").str(); }
    void set_hint(const std::string& v) const { set_prop_("hint", v); }
    long long tag() const { return static_cast<long long>(get_prop_("tag").number()); }
    void set_tag(long long v) const { set_prop_("tag", v); }
    std::string tag_string() const { return get_prop_("tag_string").str(); }
    void set_tag_string(const std::string& v) const { set_prop_("tag_string", v); }
    std::string accessible_name() const { return get_prop_("accessible_name").str(); }
    void set_accessible_name(const std::string& v) const { set_prop_("accessible_name", v); }
    std::optional<aylis::Component> popup_menu() const { return get_ref_("popup_menu"); }
    void set_popup_menu(const std::optional<aylis::Component>& v) const { set_ref_("popup_menu", v); }
    std::optional<aylis::Component> hover_card() const { return get_ref_("hover_card"); }
    void set_hover_card(const std::optional<aylis::Component>& v) const { set_ref_("hover_card", v); }
    double hover_delay() const { return get_prop_("hover_delay").number(); }
    void set_hover_delay(double v) const { set_prop_("hover_delay", v); }
    std::string on_click() const { return get_prop_("on_click").str(); }
    void set_on_click(const std::string& v) const { set_prop_("on_click", v); }
    std::string on_dbl_click() const { return get_prop_("on_dbl_click").str(); }
    void set_on_dbl_click(const std::string& v) const { set_prop_("on_dbl_click", v); }
    std::string on_long_press() const { return get_prop_("on_long_press").str(); }
    void set_on_long_press(const std::string& v) const { set_prop_("on_long_press", v); }
    std::string on_pointer_down() const { return get_prop_("on_pointer_down").str(); }
    void set_on_pointer_down(const std::string& v) const { set_prop_("on_pointer_down", v); }
    std::string on_pointer_up() const { return get_prop_("on_pointer_up").str(); }
    void set_on_pointer_up(const std::string& v) const { set_prop_("on_pointer_up", v); }
    std::string on_pointer_move() const { return get_prop_("on_pointer_move").str(); }
    void set_on_pointer_move(const std::string& v) const { set_prop_("on_pointer_move", v); }
    std::string on_pointer_enter() const { return get_prop_("on_pointer_enter").str(); }
    void set_on_pointer_enter(const std::string& v) const { set_prop_("on_pointer_enter", v); }
    std::string on_pointer_leave() const { return get_prop_("on_pointer_leave").str(); }
    void set_on_pointer_leave(const std::string& v) const { set_prop_("on_pointer_leave", v); }
    std::string on_wheel() const { return get_prop_("on_wheel").str(); }
    void set_on_wheel(const std::string& v) const { set_prop_("on_wheel", v); }
    std::string on_gesture() const { return get_prop_("on_gesture").str(); }
    void set_on_gesture(const std::string& v) const { set_prop_("on_gesture", v); }
    std::string on_swipe() const { return get_prop_("on_swipe").str(); }
    void set_on_swipe(const std::string& v) const { set_prop_("on_swipe", v); }
    std::string on_key_up() const { return get_prop_("on_key_up").str(); }
    void set_on_key_up(const std::string& v) const { set_prop_("on_key_up", v); }
    std::string on_enter() const { return get_prop_("on_enter").str(); }
    void set_on_enter(const std::string& v) const { set_prop_("on_enter", v); }
    std::string on_exit() const { return get_prop_("on_exit").str(); }
    void set_on_exit(const std::string& v) const { set_prop_("on_exit", v); }
    std::string on_resize() const { return get_prop_("on_resize").str(); }
    void set_on_resize(const std::string& v) const { set_prop_("on_resize", v); }
    std::string on_drag_move() const { return get_prop_("on_drag_move").str(); }
    void set_on_drag_move(const std::string& v) const { set_prop_("on_drag_move", v); }
    std::string on_drag_leave() const { return get_prop_("on_drag_leave").str(); }
    void set_on_drag_leave(const std::string& v) const { set_prop_("on_drag_leave", v); }
    std::string on_drag_drop() const { return get_prop_("on_drag_drop").str(); }
    void set_on_drag_drop(const std::string& v) const { set_prop_("on_drag_drop", v); }
    std::string on_drag_end() const { return get_prop_("on_drag_end").str(); }
    void set_on_drag_end(const std::string& v) const { set_prop_("on_drag_end", v); }
    std::string on_files_enter() const { return get_prop_("on_files_enter").str(); }
    void set_on_files_enter(const std::string& v) const { set_prop_("on_files_enter", v); }
    std::string on_files_over() const { return get_prop_("on_files_over").str(); }
    void set_on_files_over(const std::string& v) const { set_prop_("on_files_over", v); }
    std::string on_files_leave() const { return get_prop_("on_files_leave").str(); }
    void set_on_files_leave(const std::string& v) const { set_prop_("on_files_leave", v); }
    std::string on_files_drop() const { return get_prop_("on_files_drop").str(); }
    void set_on_files_drop(const std::string& v) const { set_prop_("on_files_drop", v); }
    double content_height(double width) const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "content_height"}, {"args", aylis::Json::array({width})}}).number(); }
    void begin_drag_files(const std::vector<std::string>& paths) const { tell_("invoke", {{"target", aylis::Json(id_)}, {"method", "begin_drag_files"}, {"args", aylis::Json::array({join_(paths)})}}); }
};

// Um SaveDialog de um form.
struct SaveDialog : aylis::Component {
    SaveDialog() = default;
    explicit SaveDialog(const aylis::Component& c) : aylis::Component(c) {}
    std::string title() const { return get_prop_("title").str(); }
    void set_title(const std::string& v) const { set_prop_("title", v); }
    std::string filter() const { return get_prop_("filter").str(); }
    void set_filter(const std::string& v) const { set_prop_("filter", v); }
    std::string initial_dir() const { return get_prop_("initial_dir").str(); }
    void set_initial_dir(const std::string& v) const { set_prop_("initial_dir", v); }
    std::string file_name() const { return get_prop_("file_name").str(); }
    void set_file_name(const std::string& v) const { set_prop_("file_name", v); }
    bool multiple() const { return get_prop_("multiple").boolean(); }
    void set_multiple(bool v) const { set_prop_("multiple", v); }
    DialogKind kind() const { return enum_of_<DialogKind>(get_prop_("kind"), DialogKind_names); }
    void set_kind(DialogKind v) const { set_prop_("kind", aylis::Json(DialogKind_names[static_cast<int>(v)])); }
    std::string on_select() const { return get_prop_("on_select").str(); }
    void set_on_select(const std::string& v) const { set_prop_("on_select", v); }
    std::string on_cancel() const { return get_prop_("on_cancel").str(); }
    void set_on_cancel(const std::string& v) const { set_prop_("on_cancel", v); }
    void execute() const { tell_("execute", {{"target", aylis::Json(id_)}}); }
};

// Um ScrollBox de um form.
struct ScrollBox : aylis::Component {
    ScrollBox() = default;
    explicit ScrollBox(const aylis::Component& c) : aylis::Component(c) {}
    Overscroll overscroll() const { return enum_of_<Overscroll>(get_prop_("overscroll"), Overscroll_names); }
    void set_overscroll(Overscroll v) const { set_prop_("overscroll", aylis::Json(Overscroll_names[static_cast<int>(v)])); }
    bool horizontal() const { return get_prop_("horizontal").boolean(); }
    void set_horizontal(bool v) const { set_prop_("horizontal", v); }
    bool pull_to_refresh() const { return get_prop_("pull_to_refresh").boolean(); }
    void set_pull_to_refresh(bool v) const { set_prop_("pull_to_refresh", v); }
    bool refreshing() const { return get_prop_("refreshing").boolean(); }
    void set_refreshing(bool v) const { set_prop_("refreshing", v); }
    double wheel_step() const { return get_prop_("wheel_step").number(); }
    void set_wheel_step(double v) const { set_prop_("wheel_step", v); }
    SmoothScroll smooth() const { return enum_of_<SmoothScroll>(get_prop_("smooth"), SmoothScroll_names); }
    void set_smooth(SmoothScroll v) const { set_prop_("smooth", aylis::Json(SmoothScroll_names[static_cast<int>(v)])); }
    bool gutter() const { return get_prop_("gutter").boolean(); }
    void set_gutter(bool v) const { set_prop_("gutter", v); }
    std::string allowed_chars() const { return get_prop_("allowed_chars").str(); }
    void set_allowed_chars(const std::string& v) const { set_prop_("allowed_chars", v); }
    std::string blocked_chars() const { return get_prop_("blocked_chars").str(); }
    void set_blocked_chars(const std::string& v) const { set_prop_("blocked_chars", v); }
    bool only_allowed() const { return get_prop_("only_allowed").boolean(); }
    void set_only_allowed(bool v) const { set_prop_("only_allowed", v); }
    bool chars_override() const { return get_prop_("chars_override").boolean(); }
    void set_chars_override(bool v) const { set_prop_("chars_override", v); }
    std::string char_map() const { return get_prop_("char_map").str(); }
    void set_char_map(const std::string& v) const { set_prop_("char_map", v); }
    std::string on_end_reached() const { return get_prop_("on_end_reached").str(); }
    void set_on_end_reached(const std::string& v) const { set_prop_("on_end_reached", v); }
    std::string on_refresh() const { return get_prop_("on_refresh").str(); }
    void set_on_refresh(const std::string& v) const { set_prop_("on_refresh", v); }
    std::string on_scroll() const { return get_prop_("on_scroll").str(); }
    void set_on_scroll(const std::string& v) const { set_prop_("on_scroll", v); }
    double scroll_position() const { return get_prop_("scroll_position").number(); }
    void set_scroll_position(double v) const { set_prop_("scroll_position", v); }
    double left() const { return get_prop_("left").number(); }
    void set_left(double v) const { set_prop_("left", v); }
    double top() const { return get_prop_("top").number(); }
    void set_top(double v) const { set_prop_("top", v); }
    double width() const { return get_prop_("width").number(); }
    void set_width(double v) const { set_prop_("width", v); }
    double height() const { return get_prop_("height").number(); }
    void set_height(double v) const { set_prop_("height", v); }
    Align align() const { return enum_of_<Align>(get_prop_("align"), Align_names); }
    void set_align(Align v) const { set_prop_("align", aylis::Json(Align_names[static_cast<int>(v)])); }
    std::vector<Anchor> anchors() const { return enum_list_<Anchor>(get_prop_("anchors"), Anchor_names); }
    void set_anchors(const std::vector<Anchor>& v) const { set_prop_("anchors", enum_names_(v, Anchor_names)); }
    aylis::Bounds margins() const { return aylis::Bounds::from_json(get_prop_("margins")); }
    void set_margins(const aylis::Bounds& v) const { set_prop_("margins", v.to_json()); }
    aylis::Bounds padding() const { return aylis::Bounds::from_json(get_prop_("padding")); }
    void set_padding(const aylis::Bounds& v) const { set_prop_("padding", v.to_json()); }
    bool visible() const { return get_prop_("visible").boolean(); }
    void set_visible(bool v) const { set_prop_("visible", v); }
    bool enabled() const { return get_prop_("enabled").boolean(); }
    void set_enabled(bool v) const { set_prop_("enabled", v); }
    bool hit_test() const { return get_prop_("hit_test").boolean(); }
    void set_hit_test(bool v) const { set_prop_("hit_test", v); }
    bool clip_children() const { return get_prop_("clip_children").boolean(); }
    void set_clip_children(bool v) const { set_prop_("clip_children", v); }
    bool inherit_state() const { return get_prop_("inherit_state").boolean(); }
    void set_inherit_state(bool v) const { set_prop_("inherit_state", v); }
    bool translate() const { return get_prop_("translate").boolean(); }
    void set_translate(bool v) const { set_prop_("translate", v); }
    bool captures_wheel() const { return get_prop_("captures_wheel").boolean(); }
    void set_captures_wheel(bool v) const { set_prop_("captures_wheel", v); }
    bool captures_gesture() const { return get_prop_("captures_gesture").boolean(); }
    void set_captures_gesture(bool v) const { set_prop_("captures_gesture", v); }
    bool can_focus() const { return get_prop_("can_focus").boolean(); }
    void set_can_focus(bool v) const { set_prop_("can_focus", v); }
    bool draggable() const { return get_prop_("draggable").boolean(); }
    void set_draggable(bool v) const { set_prop_("draggable", v); }
    bool accepts_drops() const { return get_prop_("accepts_drops").boolean(); }
    void set_accepts_drops(bool v) const { set_prop_("accepts_drops", v); }
    bool drop_outline() const { return get_prop_("drop_outline").boolean(); }
    void set_drop_outline(bool v) const { set_prop_("drop_outline", v); }
    bool accepts_files() const { return get_prop_("accepts_files").boolean(); }
    void set_accepts_files(bool v) const { set_prop_("accepts_files", v); }
    bool captures_zoom_wheel() const { return get_prop_("captures_zoom_wheel").boolean(); }
    void set_captures_zoom_wheel(bool v) const { set_prop_("captures_zoom_wheel", v); }
    std::string drag_data() const { return get_prop_("drag_data").str(); }
    void set_drag_data(const std::string& v) const { set_prop_("drag_data", v); }
    std::string drag_label() const { return get_prop_("drag_label").str(); }
    void set_drag_label(const std::string& v) const { set_prop_("drag_label", v); }
    std::optional<aylis::Component> drag_image() const { return get_ref_("drag_image"); }
    void set_drag_image(const std::optional<aylis::Component>& v) const { set_ref_("drag_image", v); }
    std::string drop_types() const { return get_prop_("drop_types").str(); }
    void set_drop_types(const std::string& v) const { set_prop_("drop_types", v); }
    bool tab_stop() const { return get_prop_("tab_stop").boolean(); }
    void set_tab_stop(bool v) const { set_prop_("tab_stop", v); }
    CursorShape cursor() const { return enum_of_<CursorShape>(get_prop_("cursor"), CursorShape_names); }
    void set_cursor(CursorShape v) const { set_prop_("cursor", aylis::Json(CursorShape_names[static_cast<int>(v)])); }
    double opacity() const { return get_prop_("opacity").number(); }
    void set_opacity(double v) const { set_prop_("opacity", v); }
    BlendMode blend_mode() const { return enum_of_<BlendMode>(get_prop_("blend_mode"), BlendMode_names); }
    void set_blend_mode(BlendMode v) const { set_prop_("blend_mode", aylis::Json(BlendMode_names[static_cast<int>(v)])); }
    bool cache_layer() const { return get_prop_("cache_layer").boolean(); }
    void set_cache_layer(bool v) const { set_prop_("cache_layer", v); }
    double rotation() const { return get_prop_("rotation").number(); }
    void set_rotation(double v) const { set_prop_("rotation", v); }
    double scale() const { return get_prop_("scale").number(); }
    void set_scale(double v) const { set_prop_("scale", v); }
    double translate_x() const { return get_prop_("translate_x").number(); }
    void set_translate_x(double v) const { set_prop_("translate_x", v); }
    double translate_y() const { return get_prop_("translate_y").number(); }
    void set_translate_y(double v) const { set_prop_("translate_y", v); }
    double aspect_ratio() const { return get_prop_("aspect_ratio").number(); }
    void set_aspect_ratio(double v) const { set_prop_("aspect_ratio", v); }
    double max_width() const { return get_prop_("max_width").number(); }
    void set_max_width(double v) const { set_prop_("max_width", v); }
    double min_width() const { return get_prop_("min_width").number(); }
    void set_min_width(double v) const { set_prop_("min_width", v); }
    double min_height() const { return get_prop_("min_height").number(); }
    void set_min_height(double v) const { set_prop_("min_height", v); }
    double max_height() const { return get_prop_("max_height").number(); }
    void set_max_height(double v) const { set_prop_("max_height", v); }
    SelfAlign self_align() const { return enum_of_<SelfAlign>(get_prop_("self_align"), SelfAlign_names); }
    void set_self_align(SelfAlign v) const { set_prop_("self_align", aylis::Json(SelfAlign_names[static_cast<int>(v)])); }
    bool auto_size() const { return get_prop_("auto_size").boolean(); }
    void set_auto_size(bool v) const { set_prop_("auto_size", v); }
    bool auto_width() const { return get_prop_("auto_width").boolean(); }
    void set_auto_width(bool v) const { set_prop_("auto_width", v); }
    long long column_span() const { return static_cast<long long>(get_prop_("column_span").number()); }
    void set_column_span(long long v) const { set_prop_("column_span", v); }
    long long grid_row() const { return static_cast<long long>(get_prop_("grid_row").number()); }
    void set_grid_row(long long v) const { set_prop_("grid_row", v); }
    long long grid_column() const { return static_cast<long long>(get_prop_("grid_column").number()); }
    void set_grid_column(long long v) const { set_prop_("grid_column", v); }
    long long row_span() const { return static_cast<long long>(get_prop_("row_span").number()); }
    void set_row_span(long long v) const { set_prop_("row_span", v); }
    double grow() const { return get_prop_("grow").number(); }
    void set_grow(double v) const { set_prop_("grow", v); }
    std::optional<aylis::Shadow> shadow() const { return aylis::Shadow::from_json(get_prop_("shadow")); }
    void set_shadow(const std::optional<aylis::Shadow>& v) const { set_prop_("shadow", (v ? v->to_json() : std::string())); }
    ScrollBoxStyle style() const { return enum_of_<ScrollBoxStyle>(get_prop_("style"), ScrollBoxStyle_names); }
    void set_style(ScrollBoxStyle v) const { set_prop_("style", aylis::Json(ScrollBoxStyle_names[static_cast<int>(v)])); }
    ThemeName theme() const { return enum_of_<ThemeName>(get_prop_("theme"), ThemeName_names); }
    void set_theme(ThemeName v) const { set_prop_("theme", aylis::Json(ThemeName_names[static_cast<int>(v)])); }
    aylis::Color fill() const { return aylis::Color::from_json(get_prop_("fill")); }
    void set_fill(const aylis::Color& v) const { set_prop_("fill", v.to_json()); }
    aylis::Color border_color() const { return aylis::Color::from_json(get_prop_("border_color")); }
    void set_border_color(const aylis::Color& v) const { set_prop_("border_color", v.to_json()); }
    aylis::Color text_color() const { return aylis::Color::from_json(get_prop_("text_color")); }
    void set_text_color(const aylis::Color& v) const { set_prop_("text_color", v.to_json()); }
    aylis::Color accent_color() const { return aylis::Color::from_json(get_prop_("accent_color")); }
    void set_accent_color(const aylis::Color& v) const { set_prop_("accent_color", v.to_json()); }
    aylis::Color success_color() const { return aylis::Color::from_json(get_prop_("success_color")); }
    void set_success_color(const aylis::Color& v) const { set_prop_("success_color", v.to_json()); }
    aylis::Color warning_color() const { return aylis::Color::from_json(get_prop_("warning_color")); }
    void set_warning_color(const aylis::Color& v) const { set_prop_("warning_color", v.to_json()); }
    aylis::Color danger_color() const { return aylis::Color::from_json(get_prop_("danger_color")); }
    void set_danger_color(const aylis::Color& v) const { set_prop_("danger_color", v.to_json()); }
    std::string font_family() const { return get_prop_("font_family").str(); }
    void set_font_family(const std::string& v) const { set_prop_("font_family", v); }
    double font_size() const { return get_prop_("font_size").number(); }
    void set_font_size(double v) const { set_prop_("font_size", v); }
    FontWeight font_weight() const { return enum_of_<FontWeight>(get_prop_("font_weight"), FontWeight_names); }
    void set_font_weight(FontWeight v) const { set_prop_("font_weight", aylis::Json(FontWeight_names[static_cast<int>(v)])); }
    bool font_italic() const { return get_prop_("font_italic").boolean(); }
    void set_font_italic(bool v) const { set_prop_("font_italic", v); }
    bool font_underline() const { return get_prop_("font_underline").boolean(); }
    void set_font_underline(bool v) const { set_prop_("font_underline", v); }
    bool font_strikeout() const { return get_prop_("font_strikeout").boolean(); }
    void set_font_strikeout(bool v) const { set_prop_("font_strikeout", v); }
    std::string hint() const { return get_prop_("hint").str(); }
    void set_hint(const std::string& v) const { set_prop_("hint", v); }
    long long tag() const { return static_cast<long long>(get_prop_("tag").number()); }
    void set_tag(long long v) const { set_prop_("tag", v); }
    std::string tag_string() const { return get_prop_("tag_string").str(); }
    void set_tag_string(const std::string& v) const { set_prop_("tag_string", v); }
    std::string accessible_name() const { return get_prop_("accessible_name").str(); }
    void set_accessible_name(const std::string& v) const { set_prop_("accessible_name", v); }
    std::optional<aylis::Component> popup_menu() const { return get_ref_("popup_menu"); }
    void set_popup_menu(const std::optional<aylis::Component>& v) const { set_ref_("popup_menu", v); }
    std::optional<aylis::Component> hover_card() const { return get_ref_("hover_card"); }
    void set_hover_card(const std::optional<aylis::Component>& v) const { set_ref_("hover_card", v); }
    double hover_delay() const { return get_prop_("hover_delay").number(); }
    void set_hover_delay(double v) const { set_prop_("hover_delay", v); }
    std::string on_click() const { return get_prop_("on_click").str(); }
    void set_on_click(const std::string& v) const { set_prop_("on_click", v); }
    std::string on_dbl_click() const { return get_prop_("on_dbl_click").str(); }
    void set_on_dbl_click(const std::string& v) const { set_prop_("on_dbl_click", v); }
    std::string on_long_press() const { return get_prop_("on_long_press").str(); }
    void set_on_long_press(const std::string& v) const { set_prop_("on_long_press", v); }
    std::string on_pointer_down() const { return get_prop_("on_pointer_down").str(); }
    void set_on_pointer_down(const std::string& v) const { set_prop_("on_pointer_down", v); }
    std::string on_pointer_up() const { return get_prop_("on_pointer_up").str(); }
    void set_on_pointer_up(const std::string& v) const { set_prop_("on_pointer_up", v); }
    std::string on_pointer_move() const { return get_prop_("on_pointer_move").str(); }
    void set_on_pointer_move(const std::string& v) const { set_prop_("on_pointer_move", v); }
    std::string on_pointer_enter() const { return get_prop_("on_pointer_enter").str(); }
    void set_on_pointer_enter(const std::string& v) const { set_prop_("on_pointer_enter", v); }
    std::string on_pointer_leave() const { return get_prop_("on_pointer_leave").str(); }
    void set_on_pointer_leave(const std::string& v) const { set_prop_("on_pointer_leave", v); }
    std::string on_wheel() const { return get_prop_("on_wheel").str(); }
    void set_on_wheel(const std::string& v) const { set_prop_("on_wheel", v); }
    std::string on_gesture() const { return get_prop_("on_gesture").str(); }
    void set_on_gesture(const std::string& v) const { set_prop_("on_gesture", v); }
    std::string on_swipe() const { return get_prop_("on_swipe").str(); }
    void set_on_swipe(const std::string& v) const { set_prop_("on_swipe", v); }
    std::string on_key_up() const { return get_prop_("on_key_up").str(); }
    void set_on_key_up(const std::string& v) const { set_prop_("on_key_up", v); }
    std::string on_enter() const { return get_prop_("on_enter").str(); }
    void set_on_enter(const std::string& v) const { set_prop_("on_enter", v); }
    std::string on_exit() const { return get_prop_("on_exit").str(); }
    void set_on_exit(const std::string& v) const { set_prop_("on_exit", v); }
    std::string on_resize() const { return get_prop_("on_resize").str(); }
    void set_on_resize(const std::string& v) const { set_prop_("on_resize", v); }
    std::string on_drag_move() const { return get_prop_("on_drag_move").str(); }
    void set_on_drag_move(const std::string& v) const { set_prop_("on_drag_move", v); }
    std::string on_drag_leave() const { return get_prop_("on_drag_leave").str(); }
    void set_on_drag_leave(const std::string& v) const { set_prop_("on_drag_leave", v); }
    std::string on_drag_drop() const { return get_prop_("on_drag_drop").str(); }
    void set_on_drag_drop(const std::string& v) const { set_prop_("on_drag_drop", v); }
    std::string on_drag_end() const { return get_prop_("on_drag_end").str(); }
    void set_on_drag_end(const std::string& v) const { set_prop_("on_drag_end", v); }
    std::string on_files_enter() const { return get_prop_("on_files_enter").str(); }
    void set_on_files_enter(const std::string& v) const { set_prop_("on_files_enter", v); }
    std::string on_files_over() const { return get_prop_("on_files_over").str(); }
    void set_on_files_over(const std::string& v) const { set_prop_("on_files_over", v); }
    std::string on_files_leave() const { return get_prop_("on_files_leave").str(); }
    void set_on_files_leave(const std::string& v) const { set_prop_("on_files_leave", v); }
    std::string on_files_drop() const { return get_prop_("on_files_drop").str(); }
    void set_on_files_drop(const std::string& v) const { set_prop_("on_files_drop", v); }
    void scroll_to(const aylis::Component& component) const { tell_("invoke", {{"target", aylis::Json(id_)}, {"method", "scroll_to"}, {"args", aylis::Json::array({component.id()})}}); }
    std::string visible_components(const aylis::Component& list, bool fully) const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "visible_components"}, {"args", aylis::Json::array({list.id(), fully})}}).str(); }
    double content_height(double width) const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "content_height"}, {"args", aylis::Json::array({width})}}).number(); }
    void begin_drag_files(const std::vector<std::string>& paths) const { tell_("invoke", {{"target", aylis::Json(id_)}, {"method", "begin_drag_files"}, {"args", aylis::Json::array({join_(paths)})}}); }
};

// Um StatusBar de um form.
struct StatusBar : aylis::Component {
    StatusBar() = default;
    explicit StatusBar(const aylis::Component& c) : aylis::Component(c) {}
    std::string text() const { return get_prop_("text").str(); }
    void set_text(const std::string& v) const { set_prop_("text", v); }
    double left() const { return get_prop_("left").number(); }
    void set_left(double v) const { set_prop_("left", v); }
    double top() const { return get_prop_("top").number(); }
    void set_top(double v) const { set_prop_("top", v); }
    double width() const { return get_prop_("width").number(); }
    void set_width(double v) const { set_prop_("width", v); }
    double height() const { return get_prop_("height").number(); }
    void set_height(double v) const { set_prop_("height", v); }
    Align align() const { return enum_of_<Align>(get_prop_("align"), Align_names); }
    void set_align(Align v) const { set_prop_("align", aylis::Json(Align_names[static_cast<int>(v)])); }
    std::vector<Anchor> anchors() const { return enum_list_<Anchor>(get_prop_("anchors"), Anchor_names); }
    void set_anchors(const std::vector<Anchor>& v) const { set_prop_("anchors", enum_names_(v, Anchor_names)); }
    aylis::Bounds margins() const { return aylis::Bounds::from_json(get_prop_("margins")); }
    void set_margins(const aylis::Bounds& v) const { set_prop_("margins", v.to_json()); }
    aylis::Bounds padding() const { return aylis::Bounds::from_json(get_prop_("padding")); }
    void set_padding(const aylis::Bounds& v) const { set_prop_("padding", v.to_json()); }
    bool visible() const { return get_prop_("visible").boolean(); }
    void set_visible(bool v) const { set_prop_("visible", v); }
    bool enabled() const { return get_prop_("enabled").boolean(); }
    void set_enabled(bool v) const { set_prop_("enabled", v); }
    bool hit_test() const { return get_prop_("hit_test").boolean(); }
    void set_hit_test(bool v) const { set_prop_("hit_test", v); }
    bool clip_children() const { return get_prop_("clip_children").boolean(); }
    void set_clip_children(bool v) const { set_prop_("clip_children", v); }
    bool inherit_state() const { return get_prop_("inherit_state").boolean(); }
    void set_inherit_state(bool v) const { set_prop_("inherit_state", v); }
    bool translate() const { return get_prop_("translate").boolean(); }
    void set_translate(bool v) const { set_prop_("translate", v); }
    bool captures_wheel() const { return get_prop_("captures_wheel").boolean(); }
    void set_captures_wheel(bool v) const { set_prop_("captures_wheel", v); }
    bool captures_gesture() const { return get_prop_("captures_gesture").boolean(); }
    void set_captures_gesture(bool v) const { set_prop_("captures_gesture", v); }
    bool can_focus() const { return get_prop_("can_focus").boolean(); }
    void set_can_focus(bool v) const { set_prop_("can_focus", v); }
    bool draggable() const { return get_prop_("draggable").boolean(); }
    void set_draggable(bool v) const { set_prop_("draggable", v); }
    bool accepts_drops() const { return get_prop_("accepts_drops").boolean(); }
    void set_accepts_drops(bool v) const { set_prop_("accepts_drops", v); }
    bool drop_outline() const { return get_prop_("drop_outline").boolean(); }
    void set_drop_outline(bool v) const { set_prop_("drop_outline", v); }
    bool accepts_files() const { return get_prop_("accepts_files").boolean(); }
    void set_accepts_files(bool v) const { set_prop_("accepts_files", v); }
    bool captures_zoom_wheel() const { return get_prop_("captures_zoom_wheel").boolean(); }
    void set_captures_zoom_wheel(bool v) const { set_prop_("captures_zoom_wheel", v); }
    std::string drag_data() const { return get_prop_("drag_data").str(); }
    void set_drag_data(const std::string& v) const { set_prop_("drag_data", v); }
    std::string drag_label() const { return get_prop_("drag_label").str(); }
    void set_drag_label(const std::string& v) const { set_prop_("drag_label", v); }
    std::optional<aylis::Component> drag_image() const { return get_ref_("drag_image"); }
    void set_drag_image(const std::optional<aylis::Component>& v) const { set_ref_("drag_image", v); }
    std::string drop_types() const { return get_prop_("drop_types").str(); }
    void set_drop_types(const std::string& v) const { set_prop_("drop_types", v); }
    bool tab_stop() const { return get_prop_("tab_stop").boolean(); }
    void set_tab_stop(bool v) const { set_prop_("tab_stop", v); }
    CursorShape cursor() const { return enum_of_<CursorShape>(get_prop_("cursor"), CursorShape_names); }
    void set_cursor(CursorShape v) const { set_prop_("cursor", aylis::Json(CursorShape_names[static_cast<int>(v)])); }
    double opacity() const { return get_prop_("opacity").number(); }
    void set_opacity(double v) const { set_prop_("opacity", v); }
    BlendMode blend_mode() const { return enum_of_<BlendMode>(get_prop_("blend_mode"), BlendMode_names); }
    void set_blend_mode(BlendMode v) const { set_prop_("blend_mode", aylis::Json(BlendMode_names[static_cast<int>(v)])); }
    bool cache_layer() const { return get_prop_("cache_layer").boolean(); }
    void set_cache_layer(bool v) const { set_prop_("cache_layer", v); }
    double rotation() const { return get_prop_("rotation").number(); }
    void set_rotation(double v) const { set_prop_("rotation", v); }
    double scale() const { return get_prop_("scale").number(); }
    void set_scale(double v) const { set_prop_("scale", v); }
    double translate_x() const { return get_prop_("translate_x").number(); }
    void set_translate_x(double v) const { set_prop_("translate_x", v); }
    double translate_y() const { return get_prop_("translate_y").number(); }
    void set_translate_y(double v) const { set_prop_("translate_y", v); }
    double aspect_ratio() const { return get_prop_("aspect_ratio").number(); }
    void set_aspect_ratio(double v) const { set_prop_("aspect_ratio", v); }
    double max_width() const { return get_prop_("max_width").number(); }
    void set_max_width(double v) const { set_prop_("max_width", v); }
    double min_width() const { return get_prop_("min_width").number(); }
    void set_min_width(double v) const { set_prop_("min_width", v); }
    double min_height() const { return get_prop_("min_height").number(); }
    void set_min_height(double v) const { set_prop_("min_height", v); }
    double max_height() const { return get_prop_("max_height").number(); }
    void set_max_height(double v) const { set_prop_("max_height", v); }
    SelfAlign self_align() const { return enum_of_<SelfAlign>(get_prop_("self_align"), SelfAlign_names); }
    void set_self_align(SelfAlign v) const { set_prop_("self_align", aylis::Json(SelfAlign_names[static_cast<int>(v)])); }
    bool auto_size() const { return get_prop_("auto_size").boolean(); }
    void set_auto_size(bool v) const { set_prop_("auto_size", v); }
    bool auto_width() const { return get_prop_("auto_width").boolean(); }
    void set_auto_width(bool v) const { set_prop_("auto_width", v); }
    long long column_span() const { return static_cast<long long>(get_prop_("column_span").number()); }
    void set_column_span(long long v) const { set_prop_("column_span", v); }
    long long grid_row() const { return static_cast<long long>(get_prop_("grid_row").number()); }
    void set_grid_row(long long v) const { set_prop_("grid_row", v); }
    long long grid_column() const { return static_cast<long long>(get_prop_("grid_column").number()); }
    void set_grid_column(long long v) const { set_prop_("grid_column", v); }
    long long row_span() const { return static_cast<long long>(get_prop_("row_span").number()); }
    void set_row_span(long long v) const { set_prop_("row_span", v); }
    double grow() const { return get_prop_("grow").number(); }
    void set_grow(double v) const { set_prop_("grow", v); }
    std::optional<aylis::Shadow> shadow() const { return aylis::Shadow::from_json(get_prop_("shadow")); }
    void set_shadow(const std::optional<aylis::Shadow>& v) const { set_prop_("shadow", (v ? v->to_json() : std::string())); }
    StatusBarStyle style() const { return enum_of_<StatusBarStyle>(get_prop_("style"), StatusBarStyle_names); }
    void set_style(StatusBarStyle v) const { set_prop_("style", aylis::Json(StatusBarStyle_names[static_cast<int>(v)])); }
    ThemeName theme() const { return enum_of_<ThemeName>(get_prop_("theme"), ThemeName_names); }
    void set_theme(ThemeName v) const { set_prop_("theme", aylis::Json(ThemeName_names[static_cast<int>(v)])); }
    aylis::Color fill() const { return aylis::Color::from_json(get_prop_("fill")); }
    void set_fill(const aylis::Color& v) const { set_prop_("fill", v.to_json()); }
    aylis::Color border_color() const { return aylis::Color::from_json(get_prop_("border_color")); }
    void set_border_color(const aylis::Color& v) const { set_prop_("border_color", v.to_json()); }
    aylis::Color text_color() const { return aylis::Color::from_json(get_prop_("text_color")); }
    void set_text_color(const aylis::Color& v) const { set_prop_("text_color", v.to_json()); }
    aylis::Color accent_color() const { return aylis::Color::from_json(get_prop_("accent_color")); }
    void set_accent_color(const aylis::Color& v) const { set_prop_("accent_color", v.to_json()); }
    aylis::Color success_color() const { return aylis::Color::from_json(get_prop_("success_color")); }
    void set_success_color(const aylis::Color& v) const { set_prop_("success_color", v.to_json()); }
    aylis::Color warning_color() const { return aylis::Color::from_json(get_prop_("warning_color")); }
    void set_warning_color(const aylis::Color& v) const { set_prop_("warning_color", v.to_json()); }
    aylis::Color danger_color() const { return aylis::Color::from_json(get_prop_("danger_color")); }
    void set_danger_color(const aylis::Color& v) const { set_prop_("danger_color", v.to_json()); }
    std::string font_family() const { return get_prop_("font_family").str(); }
    void set_font_family(const std::string& v) const { set_prop_("font_family", v); }
    double font_size() const { return get_prop_("font_size").number(); }
    void set_font_size(double v) const { set_prop_("font_size", v); }
    FontWeight font_weight() const { return enum_of_<FontWeight>(get_prop_("font_weight"), FontWeight_names); }
    void set_font_weight(FontWeight v) const { set_prop_("font_weight", aylis::Json(FontWeight_names[static_cast<int>(v)])); }
    bool font_italic() const { return get_prop_("font_italic").boolean(); }
    void set_font_italic(bool v) const { set_prop_("font_italic", v); }
    bool font_underline() const { return get_prop_("font_underline").boolean(); }
    void set_font_underline(bool v) const { set_prop_("font_underline", v); }
    bool font_strikeout() const { return get_prop_("font_strikeout").boolean(); }
    void set_font_strikeout(bool v) const { set_prop_("font_strikeout", v); }
    std::string hint() const { return get_prop_("hint").str(); }
    void set_hint(const std::string& v) const { set_prop_("hint", v); }
    long long tag() const { return static_cast<long long>(get_prop_("tag").number()); }
    void set_tag(long long v) const { set_prop_("tag", v); }
    std::string tag_string() const { return get_prop_("tag_string").str(); }
    void set_tag_string(const std::string& v) const { set_prop_("tag_string", v); }
    std::string accessible_name() const { return get_prop_("accessible_name").str(); }
    void set_accessible_name(const std::string& v) const { set_prop_("accessible_name", v); }
    std::optional<aylis::Component> popup_menu() const { return get_ref_("popup_menu"); }
    void set_popup_menu(const std::optional<aylis::Component>& v) const { set_ref_("popup_menu", v); }
    std::optional<aylis::Component> hover_card() const { return get_ref_("hover_card"); }
    void set_hover_card(const std::optional<aylis::Component>& v) const { set_ref_("hover_card", v); }
    double hover_delay() const { return get_prop_("hover_delay").number(); }
    void set_hover_delay(double v) const { set_prop_("hover_delay", v); }
    std::string on_click() const { return get_prop_("on_click").str(); }
    void set_on_click(const std::string& v) const { set_prop_("on_click", v); }
    std::string on_dbl_click() const { return get_prop_("on_dbl_click").str(); }
    void set_on_dbl_click(const std::string& v) const { set_prop_("on_dbl_click", v); }
    std::string on_long_press() const { return get_prop_("on_long_press").str(); }
    void set_on_long_press(const std::string& v) const { set_prop_("on_long_press", v); }
    std::string on_pointer_down() const { return get_prop_("on_pointer_down").str(); }
    void set_on_pointer_down(const std::string& v) const { set_prop_("on_pointer_down", v); }
    std::string on_pointer_up() const { return get_prop_("on_pointer_up").str(); }
    void set_on_pointer_up(const std::string& v) const { set_prop_("on_pointer_up", v); }
    std::string on_pointer_move() const { return get_prop_("on_pointer_move").str(); }
    void set_on_pointer_move(const std::string& v) const { set_prop_("on_pointer_move", v); }
    std::string on_pointer_enter() const { return get_prop_("on_pointer_enter").str(); }
    void set_on_pointer_enter(const std::string& v) const { set_prop_("on_pointer_enter", v); }
    std::string on_pointer_leave() const { return get_prop_("on_pointer_leave").str(); }
    void set_on_pointer_leave(const std::string& v) const { set_prop_("on_pointer_leave", v); }
    std::string on_wheel() const { return get_prop_("on_wheel").str(); }
    void set_on_wheel(const std::string& v) const { set_prop_("on_wheel", v); }
    std::string on_gesture() const { return get_prop_("on_gesture").str(); }
    void set_on_gesture(const std::string& v) const { set_prop_("on_gesture", v); }
    std::string on_swipe() const { return get_prop_("on_swipe").str(); }
    void set_on_swipe(const std::string& v) const { set_prop_("on_swipe", v); }
    std::string on_key_up() const { return get_prop_("on_key_up").str(); }
    void set_on_key_up(const std::string& v) const { set_prop_("on_key_up", v); }
    std::string on_enter() const { return get_prop_("on_enter").str(); }
    void set_on_enter(const std::string& v) const { set_prop_("on_enter", v); }
    std::string on_exit() const { return get_prop_("on_exit").str(); }
    void set_on_exit(const std::string& v) const { set_prop_("on_exit", v); }
    std::string on_resize() const { return get_prop_("on_resize").str(); }
    void set_on_resize(const std::string& v) const { set_prop_("on_resize", v); }
    std::string on_drag_move() const { return get_prop_("on_drag_move").str(); }
    void set_on_drag_move(const std::string& v) const { set_prop_("on_drag_move", v); }
    std::string on_drag_leave() const { return get_prop_("on_drag_leave").str(); }
    void set_on_drag_leave(const std::string& v) const { set_prop_("on_drag_leave", v); }
    std::string on_drag_drop() const { return get_prop_("on_drag_drop").str(); }
    void set_on_drag_drop(const std::string& v) const { set_prop_("on_drag_drop", v); }
    std::string on_drag_end() const { return get_prop_("on_drag_end").str(); }
    void set_on_drag_end(const std::string& v) const { set_prop_("on_drag_end", v); }
    std::string on_files_enter() const { return get_prop_("on_files_enter").str(); }
    void set_on_files_enter(const std::string& v) const { set_prop_("on_files_enter", v); }
    std::string on_files_over() const { return get_prop_("on_files_over").str(); }
    void set_on_files_over(const std::string& v) const { set_prop_("on_files_over", v); }
    std::string on_files_leave() const { return get_prop_("on_files_leave").str(); }
    void set_on_files_leave(const std::string& v) const { set_prop_("on_files_leave", v); }
    std::string on_files_drop() const { return get_prop_("on_files_drop").str(); }
    void set_on_files_drop(const std::string& v) const { set_prop_("on_files_drop", v); }
    double content_height(double width) const { return ask_("invoke", {{"target", aylis::Json(id_)}, {"method", "content_height"}, {"args", aylis::Json::array({width})}}).number(); }
    void begin_drag_files(const std::vector<std::string>& paths) const { tell_("invoke", {{"target", aylis::Json(id_)}, {"method", "begin_drag_files"}, {"args", aylis::Json::array({join_(paths)})}}); }
};

// O form frmPaint e os componentes dele (resolvidos ao abrir; cada janela tem a sua instância).
struct FrmPaintComponents : Form {
    Layout lytTopo;
    MainMenu mnuPrincipal;
    MenuItem mnuArquivo;
    MenuItem mnuNovo;
    MenuItem mnuAbrir;
    MenuItem mnuSalvar;
    MenuItem mnuSalvarComo;
    MenuItem mnuSep1;
    MenuItem mnuSair;
    MenuItem mnuEditar;
    MenuItem mnuDesfazer;
    MenuItem mnuRefazer;
    MenuItem mnuSep2;
    MenuItem mnuRecortar;
    MenuItem mnuCopiar;
    MenuItem mnuColar;
    MenuItem mnuExcluir;
    MenuItem mnuSelecionarTudo;
    MenuItem mnuSep3;
    MenuItem mnuLimpar;
    MenuItem mnuExibir;
    MenuItem mnuAmpliar;
    MenuItem mnuReduzir;
    MenuItem mnuTamanhoReal;
    Divider divTopo;
    Button btnSalvar;
    Button btnDesfazer;
    Button btnRefazer;
    Panel pnlFaixa;
    Layout lytSelecao;
    Label lblSelecaoGrupo;
    Button btnSelecionar;
    Divider divSelecao;
    Layout lytFerramentas;
    Label lblFerramentasGrupo;
    GridLayout grdFerramentas;
    Button btnLapis;
    Button btnBalde;
    Button btnBorracha;
    Button btnContaGotas;
    Divider divFerramentas;
    Layout lytPinceis;
    Label lblPinceis;
    Button btnPincel;
    Divider divPinceis;
    Layout lytFormas;
    Label lblFormas;
    CheckBox chkPreencher;
    GridLayout grdFormas;
    Button btnLinha;
    Button btnRetangulo;
    Button btnElipse;
    Divider divFormas;
    Layout lytTamanho;
    Label lblTamanhoGrupo;
    ComboBox cbEspessura;
    Divider divTamanho;
    Layout lytCores;
    Label lblCores;
    Circle btnCor1;
    Circle btnCor2;
    GridLayout grdPaleta;
    Circle btnPaleta01;
    Circle btnPaleta02;
    Circle btnPaleta03;
    Circle btnPaleta04;
    Circle btnPaleta05;
    Circle btnPaleta06;
    Circle btnPaleta07;
    Circle btnPaleta08;
    Circle btnPaleta09;
    Circle btnPaleta10;
    Circle btnPaleta11;
    Circle btnPaleta12;
    Circle btnPaleta13;
    Circle btnPaleta14;
    Circle btnPaleta15;
    Circle btnPaleta16;
    Circle btnPaleta17;
    Circle btnPaleta18;
    Circle btnPaleta19;
    Circle btnPaleta20;
    StatusBar stbStatus;
    Label lblPosicao;
    Label lblTamanho;
    Label lblZoom;
    ScrollBox sbxArea;
    PaintCanvas pcDesenho;
    OpenDialog dlgAbrir;
    SaveDialog dlgSalvar;

    FrmPaintComponents() = default;
    using Form::Form;

    // Monta os componentes da janela (o form que não bate com o código é erro).
    void bind(const aylis::Json& list) override {
        lytTopo = Layout(resolve_(list, "lytTopo", "Layout"));
        mnuPrincipal = MainMenu(resolve_(list, "mnuPrincipal", "MainMenu"));
        mnuArquivo = MenuItem(resolve_(list, "mnuArquivo", "MenuItem"));
        mnuNovo = MenuItem(resolve_(list, "mnuNovo", "MenuItem"));
        mnuAbrir = MenuItem(resolve_(list, "mnuAbrir", "MenuItem"));
        mnuSalvar = MenuItem(resolve_(list, "mnuSalvar", "MenuItem"));
        mnuSalvarComo = MenuItem(resolve_(list, "mnuSalvarComo", "MenuItem"));
        mnuSep1 = MenuItem(resolve_(list, "mnuSep1", "MenuItem"));
        mnuSair = MenuItem(resolve_(list, "mnuSair", "MenuItem"));
        mnuEditar = MenuItem(resolve_(list, "mnuEditar", "MenuItem"));
        mnuDesfazer = MenuItem(resolve_(list, "mnuDesfazer", "MenuItem"));
        mnuRefazer = MenuItem(resolve_(list, "mnuRefazer", "MenuItem"));
        mnuSep2 = MenuItem(resolve_(list, "mnuSep2", "MenuItem"));
        mnuRecortar = MenuItem(resolve_(list, "mnuRecortar", "MenuItem"));
        mnuCopiar = MenuItem(resolve_(list, "mnuCopiar", "MenuItem"));
        mnuColar = MenuItem(resolve_(list, "mnuColar", "MenuItem"));
        mnuExcluir = MenuItem(resolve_(list, "mnuExcluir", "MenuItem"));
        mnuSelecionarTudo = MenuItem(resolve_(list, "mnuSelecionarTudo", "MenuItem"));
        mnuSep3 = MenuItem(resolve_(list, "mnuSep3", "MenuItem"));
        mnuLimpar = MenuItem(resolve_(list, "mnuLimpar", "MenuItem"));
        mnuExibir = MenuItem(resolve_(list, "mnuExibir", "MenuItem"));
        mnuAmpliar = MenuItem(resolve_(list, "mnuAmpliar", "MenuItem"));
        mnuReduzir = MenuItem(resolve_(list, "mnuReduzir", "MenuItem"));
        mnuTamanhoReal = MenuItem(resolve_(list, "mnuTamanhoReal", "MenuItem"));
        divTopo = Divider(resolve_(list, "divTopo", "Divider"));
        btnSalvar = Button(resolve_(list, "btnSalvar", "Button"));
        btnDesfazer = Button(resolve_(list, "btnDesfazer", "Button"));
        btnRefazer = Button(resolve_(list, "btnRefazer", "Button"));
        pnlFaixa = Panel(resolve_(list, "pnlFaixa", "Panel"));
        lytSelecao = Layout(resolve_(list, "lytSelecao", "Layout"));
        lblSelecaoGrupo = Label(resolve_(list, "lblSelecaoGrupo", "Label"));
        btnSelecionar = Button(resolve_(list, "btnSelecionar", "Button"));
        divSelecao = Divider(resolve_(list, "divSelecao", "Divider"));
        lytFerramentas = Layout(resolve_(list, "lytFerramentas", "Layout"));
        lblFerramentasGrupo = Label(resolve_(list, "lblFerramentasGrupo", "Label"));
        grdFerramentas = GridLayout(resolve_(list, "grdFerramentas", "GridLayout"));
        btnLapis = Button(resolve_(list, "btnLapis", "Button"));
        btnBalde = Button(resolve_(list, "btnBalde", "Button"));
        btnBorracha = Button(resolve_(list, "btnBorracha", "Button"));
        btnContaGotas = Button(resolve_(list, "btnContaGotas", "Button"));
        divFerramentas = Divider(resolve_(list, "divFerramentas", "Divider"));
        lytPinceis = Layout(resolve_(list, "lytPinceis", "Layout"));
        lblPinceis = Label(resolve_(list, "lblPinceis", "Label"));
        btnPincel = Button(resolve_(list, "btnPincel", "Button"));
        divPinceis = Divider(resolve_(list, "divPinceis", "Divider"));
        lytFormas = Layout(resolve_(list, "lytFormas", "Layout"));
        lblFormas = Label(resolve_(list, "lblFormas", "Label"));
        chkPreencher = CheckBox(resolve_(list, "chkPreencher", "CheckBox"));
        grdFormas = GridLayout(resolve_(list, "grdFormas", "GridLayout"));
        btnLinha = Button(resolve_(list, "btnLinha", "Button"));
        btnRetangulo = Button(resolve_(list, "btnRetangulo", "Button"));
        btnElipse = Button(resolve_(list, "btnElipse", "Button"));
        divFormas = Divider(resolve_(list, "divFormas", "Divider"));
        lytTamanho = Layout(resolve_(list, "lytTamanho", "Layout"));
        lblTamanhoGrupo = Label(resolve_(list, "lblTamanhoGrupo", "Label"));
        cbEspessura = ComboBox(resolve_(list, "cbEspessura", "ComboBox"));
        divTamanho = Divider(resolve_(list, "divTamanho", "Divider"));
        lytCores = Layout(resolve_(list, "lytCores", "Layout"));
        lblCores = Label(resolve_(list, "lblCores", "Label"));
        btnCor1 = Circle(resolve_(list, "btnCor1", "Circle"));
        btnCor2 = Circle(resolve_(list, "btnCor2", "Circle"));
        grdPaleta = GridLayout(resolve_(list, "grdPaleta", "GridLayout"));
        btnPaleta01 = Circle(resolve_(list, "btnPaleta01", "Circle"));
        btnPaleta02 = Circle(resolve_(list, "btnPaleta02", "Circle"));
        btnPaleta03 = Circle(resolve_(list, "btnPaleta03", "Circle"));
        btnPaleta04 = Circle(resolve_(list, "btnPaleta04", "Circle"));
        btnPaleta05 = Circle(resolve_(list, "btnPaleta05", "Circle"));
        btnPaleta06 = Circle(resolve_(list, "btnPaleta06", "Circle"));
        btnPaleta07 = Circle(resolve_(list, "btnPaleta07", "Circle"));
        btnPaleta08 = Circle(resolve_(list, "btnPaleta08", "Circle"));
        btnPaleta09 = Circle(resolve_(list, "btnPaleta09", "Circle"));
        btnPaleta10 = Circle(resolve_(list, "btnPaleta10", "Circle"));
        btnPaleta11 = Circle(resolve_(list, "btnPaleta11", "Circle"));
        btnPaleta12 = Circle(resolve_(list, "btnPaleta12", "Circle"));
        btnPaleta13 = Circle(resolve_(list, "btnPaleta13", "Circle"));
        btnPaleta14 = Circle(resolve_(list, "btnPaleta14", "Circle"));
        btnPaleta15 = Circle(resolve_(list, "btnPaleta15", "Circle"));
        btnPaleta16 = Circle(resolve_(list, "btnPaleta16", "Circle"));
        btnPaleta17 = Circle(resolve_(list, "btnPaleta17", "Circle"));
        btnPaleta18 = Circle(resolve_(list, "btnPaleta18", "Circle"));
        btnPaleta19 = Circle(resolve_(list, "btnPaleta19", "Circle"));
        btnPaleta20 = Circle(resolve_(list, "btnPaleta20", "Circle"));
        stbStatus = StatusBar(resolve_(list, "stbStatus", "StatusBar"));
        lblPosicao = Label(resolve_(list, "lblPosicao", "Label"));
        lblTamanho = Label(resolve_(list, "lblTamanho", "Label"));
        lblZoom = Label(resolve_(list, "lblZoom", "Label"));
        sbxArea = ScrollBox(resolve_(list, "sbxArea", "ScrollBox"));
        pcDesenho = PaintCanvas(resolve_(list, "pcDesenho", "PaintCanvas"));
        dlgAbrir = OpenDialog(resolve_(list, "dlgAbrir", "OpenDialog"));
        dlgSalvar = SaveDialog(resolve_(list, "dlgSalvar", "SaveDialog"));
    }
    // O Button deste form com o nome (vazio se não há).
    Button find_button(const std::string& name) const {
        if (name == "btnSalvar") return btnSalvar;
        if (name == "btnDesfazer") return btnDesfazer;
        if (name == "btnRefazer") return btnRefazer;
        if (name == "btnSelecionar") return btnSelecionar;
        if (name == "btnLapis") return btnLapis;
        if (name == "btnBalde") return btnBalde;
        if (name == "btnBorracha") return btnBorracha;
        if (name == "btnContaGotas") return btnContaGotas;
        if (name == "btnPincel") return btnPincel;
        if (name == "btnLinha") return btnLinha;
        if (name == "btnRetangulo") return btnRetangulo;
        if (name == "btnElipse") return btnElipse;
        return Button();
    }
    // O Button que disparou o evento.
    Button sender_as_button(const aylis::Event& ev) const { return find_button(ev.sender_name); }
    // O CheckBox deste form com o nome (vazio se não há).
    CheckBox find_check_box(const std::string& name) const {
        if (name == "chkPreencher") return chkPreencher;
        return CheckBox();
    }
    // O CheckBox que disparou o evento.
    CheckBox sender_as_check_box(const aylis::Event& ev) const { return find_check_box(ev.sender_name); }
    // O Circle deste form com o nome (vazio se não há).
    Circle find_circle(const std::string& name) const {
        if (name == "btnCor1") return btnCor1;
        if (name == "btnCor2") return btnCor2;
        if (name == "btnPaleta01") return btnPaleta01;
        if (name == "btnPaleta02") return btnPaleta02;
        if (name == "btnPaleta03") return btnPaleta03;
        if (name == "btnPaleta04") return btnPaleta04;
        if (name == "btnPaleta05") return btnPaleta05;
        if (name == "btnPaleta06") return btnPaleta06;
        if (name == "btnPaleta07") return btnPaleta07;
        if (name == "btnPaleta08") return btnPaleta08;
        if (name == "btnPaleta09") return btnPaleta09;
        if (name == "btnPaleta10") return btnPaleta10;
        if (name == "btnPaleta11") return btnPaleta11;
        if (name == "btnPaleta12") return btnPaleta12;
        if (name == "btnPaleta13") return btnPaleta13;
        if (name == "btnPaleta14") return btnPaleta14;
        if (name == "btnPaleta15") return btnPaleta15;
        if (name == "btnPaleta16") return btnPaleta16;
        if (name == "btnPaleta17") return btnPaleta17;
        if (name == "btnPaleta18") return btnPaleta18;
        if (name == "btnPaleta19") return btnPaleta19;
        if (name == "btnPaleta20") return btnPaleta20;
        return Circle();
    }
    // O Circle que disparou o evento.
    Circle sender_as_circle(const aylis::Event& ev) const { return find_circle(ev.sender_name); }
    // O ComboBox deste form com o nome (vazio se não há).
    ComboBox find_combo_box(const std::string& name) const {
        if (name == "cbEspessura") return cbEspessura;
        return ComboBox();
    }
    // O ComboBox que disparou o evento.
    ComboBox sender_as_combo_box(const aylis::Event& ev) const { return find_combo_box(ev.sender_name); }
    // O Divider deste form com o nome (vazio se não há).
    Divider find_divider(const std::string& name) const {
        if (name == "divTopo") return divTopo;
        if (name == "divSelecao") return divSelecao;
        if (name == "divFerramentas") return divFerramentas;
        if (name == "divPinceis") return divPinceis;
        if (name == "divFormas") return divFormas;
        if (name == "divTamanho") return divTamanho;
        return Divider();
    }
    // O Divider que disparou o evento.
    Divider sender_as_divider(const aylis::Event& ev) const { return find_divider(ev.sender_name); }
    // O GridLayout deste form com o nome (vazio se não há).
    GridLayout find_grid_layout(const std::string& name) const {
        if (name == "grdFerramentas") return grdFerramentas;
        if (name == "grdFormas") return grdFormas;
        if (name == "grdPaleta") return grdPaleta;
        return GridLayout();
    }
    // O GridLayout que disparou o evento.
    GridLayout sender_as_grid_layout(const aylis::Event& ev) const { return find_grid_layout(ev.sender_name); }
    // O Label deste form com o nome (vazio se não há).
    Label find_label(const std::string& name) const {
        if (name == "lblSelecaoGrupo") return lblSelecaoGrupo;
        if (name == "lblFerramentasGrupo") return lblFerramentasGrupo;
        if (name == "lblPinceis") return lblPinceis;
        if (name == "lblFormas") return lblFormas;
        if (name == "lblTamanhoGrupo") return lblTamanhoGrupo;
        if (name == "lblCores") return lblCores;
        if (name == "lblPosicao") return lblPosicao;
        if (name == "lblTamanho") return lblTamanho;
        if (name == "lblZoom") return lblZoom;
        return Label();
    }
    // O Label que disparou o evento.
    Label sender_as_label(const aylis::Event& ev) const { return find_label(ev.sender_name); }
    // O Layout deste form com o nome (vazio se não há).
    Layout find_layout(const std::string& name) const {
        if (name == "lytTopo") return lytTopo;
        if (name == "lytSelecao") return lytSelecao;
        if (name == "lytFerramentas") return lytFerramentas;
        if (name == "lytPinceis") return lytPinceis;
        if (name == "lytFormas") return lytFormas;
        if (name == "lytTamanho") return lytTamanho;
        if (name == "lytCores") return lytCores;
        return Layout();
    }
    // O Layout que disparou o evento.
    Layout sender_as_layout(const aylis::Event& ev) const { return find_layout(ev.sender_name); }
    // O MainMenu deste form com o nome (vazio se não há).
    MainMenu find_main_menu(const std::string& name) const {
        if (name == "mnuPrincipal") return mnuPrincipal;
        return MainMenu();
    }
    // O MainMenu que disparou o evento.
    MainMenu sender_as_main_menu(const aylis::Event& ev) const { return find_main_menu(ev.sender_name); }
    // O MenuItem deste form com o nome (vazio se não há).
    MenuItem find_menu_item(const std::string& name) const {
        if (name == "mnuArquivo") return mnuArquivo;
        if (name == "mnuNovo") return mnuNovo;
        if (name == "mnuAbrir") return mnuAbrir;
        if (name == "mnuSalvar") return mnuSalvar;
        if (name == "mnuSalvarComo") return mnuSalvarComo;
        if (name == "mnuSep1") return mnuSep1;
        if (name == "mnuSair") return mnuSair;
        if (name == "mnuEditar") return mnuEditar;
        if (name == "mnuDesfazer") return mnuDesfazer;
        if (name == "mnuRefazer") return mnuRefazer;
        if (name == "mnuSep2") return mnuSep2;
        if (name == "mnuRecortar") return mnuRecortar;
        if (name == "mnuCopiar") return mnuCopiar;
        if (name == "mnuColar") return mnuColar;
        if (name == "mnuExcluir") return mnuExcluir;
        if (name == "mnuSelecionarTudo") return mnuSelecionarTudo;
        if (name == "mnuSep3") return mnuSep3;
        if (name == "mnuLimpar") return mnuLimpar;
        if (name == "mnuExibir") return mnuExibir;
        if (name == "mnuAmpliar") return mnuAmpliar;
        if (name == "mnuReduzir") return mnuReduzir;
        if (name == "mnuTamanhoReal") return mnuTamanhoReal;
        return MenuItem();
    }
    // O MenuItem que disparou o evento.
    MenuItem sender_as_menu_item(const aylis::Event& ev) const { return find_menu_item(ev.sender_name); }
    // O OpenDialog deste form com o nome (vazio se não há).
    OpenDialog find_open_dialog(const std::string& name) const {
        if (name == "dlgAbrir") return dlgAbrir;
        return OpenDialog();
    }
    // O OpenDialog que disparou o evento.
    OpenDialog sender_as_open_dialog(const aylis::Event& ev) const { return find_open_dialog(ev.sender_name); }
    // O PaintCanvas deste form com o nome (vazio se não há).
    PaintCanvas find_paint_canvas(const std::string& name) const {
        if (name == "pcDesenho") return pcDesenho;
        return PaintCanvas();
    }
    // O PaintCanvas que disparou o evento.
    PaintCanvas sender_as_paint_canvas(const aylis::Event& ev) const { return find_paint_canvas(ev.sender_name); }
    // O Panel deste form com o nome (vazio se não há).
    Panel find_panel(const std::string& name) const {
        if (name == "pnlFaixa") return pnlFaixa;
        return Panel();
    }
    // O Panel que disparou o evento.
    Panel sender_as_panel(const aylis::Event& ev) const { return find_panel(ev.sender_name); }
    // O SaveDialog deste form com o nome (vazio se não há).
    SaveDialog find_save_dialog(const std::string& name) const {
        if (name == "dlgSalvar") return dlgSalvar;
        return SaveDialog();
    }
    // O SaveDialog que disparou o evento.
    SaveDialog sender_as_save_dialog(const aylis::Event& ev) const { return find_save_dialog(ev.sender_name); }
    // O ScrollBox deste form com o nome (vazio se não há).
    ScrollBox find_scroll_box(const std::string& name) const {
        if (name == "sbxArea") return sbxArea;
        return ScrollBox();
    }
    // O ScrollBox que disparou o evento.
    ScrollBox sender_as_scroll_box(const aylis::Event& ev) const { return find_scroll_box(ev.sender_name); }
    // O StatusBar deste form com o nome (vazio se não há).
    StatusBar find_status_bar(const std::string& name) const {
        if (name == "stbStatus") return stbStatus;
        return StatusBar();
    }
    // O StatusBar que disparou o evento.
    StatusBar sender_as_status_bar(const aylis::Event& ev) const { return find_status_bar(ev.sender_name); }
};

}  // namespace aylis_components

// Cada frmX é a janela do form cujo evento está rodando (a primeira, fora dos handlers): a
// instância é copiada para cá antes do handler, então &frmX.componente vale sempre.
inline aylis_components::FrmPaintComponents frmPaint;

namespace aylis_components {

// Registra as classes dos forms (o registro dos forms chama).
inline void register_classes() {
    aylis::Aylis::register_form_class(
        "frmPaint", [](aylis::Aylis* app, long long id, const std::string& name) -> std::unique_ptr<aylis::FormBase> { return std::make_unique<FrmPaintComponents>(app, id, name); },
        [](aylis::FormBase& form) { ::frmPaint = static_cast<FrmPaintComponents&>(form); });
}

}  // namespace aylis_components
