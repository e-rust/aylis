// Cliente do protocolo do aylis para backends em C++17, via aylis-host. Um cabeçalho só,
// sem dependências (traz um JSON mínimo).
//
// O aylis-host inicia este processo e conversa por stdin/stdout: uma mensagem JSON por linha.
//
//     aylis::Aylis app;
//     app.send("load", {{"layout", aylis::Json::parse(texto)}});
//     auto name = app.call("get", {{"target", "edtName"}, {"prop", "text"}}).str();
//     app.on("btn_salvar_click", [&](const aylis::Event& ev) { ... });
//     app.run("frmClientes");
//
// Os handlers rodam na thread do run/loop.

#pragma once

#include <cerrno>
#include <cstdio>
#include <algorithm>
#include <array>
#include <cmath>
#include <charconv>
#include <cstdlib>
#include <condition_variable>
#include <deque>
#include <functional>
#include <iostream>
#include <map>
#include <memory>
#include <mutex>
#include <optional>
#include <set>
#include <sstream>
#include <stdexcept>
#include <string>
#include <thread>
#include <type_traits>
#include <utility>
#include <vector>

#ifdef _WIN32
#include <fcntl.h>
#include <io.h>
#endif

namespace aylis {

/// Uma linha do stdin. A leitura interrompida por um sinal (`EINTR`: o depurador que se anexa
/// no macOS para o processo com SIGSTOP) é repetida, em vez de valer como a tela fechada.
inline bool read_line(std::string& line) {
    for (;;) {
        errno = 0;
        if (std::getline(std::cin, line)) return true;
        // O std::cin marca fim de arquivo nos dois casos; o FILE do stdin distingue.
        if (std::feof(stdin) || errno != EINTR) return false;
        std::cin.clear();
        std::clearerr(stdin);
    }
}

/// Um valor JSON.
class Json {
public:
    enum class Kind { Null, Bool, Number, String, Array, Object };
    using Object = std::vector<std::pair<std::string, Json>>;

    Json() = default;
    Json(std::nullptr_t) {}
    Json(bool b) : kind_(Kind::Bool), bool_(b) {}
    Json(int n) : Json(static_cast<long long>(n)) {}
    Json(long long n) : kind_(Kind::Number), number_(static_cast<double>(n)), integer_(n), exact_(true) {}
    Json(double n) : kind_(Kind::Number), number_(n) {}
    Json(const char* s) : kind_(Kind::String), string_(s) {}
    Json(std::string s) : kind_(Kind::String), string_(std::move(s)) {}
    Json(std::initializer_list<std::pair<const std::string, Json>> o) : kind_(Kind::Object) {
        for (auto& [k, v] : o) object_.emplace_back(k, v);
    }
    static Json array(std::vector<Json> items) {
        Json j;
        j.kind_ = Kind::Array;
        j.array_ = std::move(items);
        return j;
    }
    static Json object(Object items = {}) {
        Json j;
        j.kind_ = Kind::Object;
        j.object_ = std::move(items);
        return j;
    }

    Kind kind() const { return kind_; }
    bool is_null() const { return kind_ == Kind::Null; }
    double number() const { return number_; }
    /// O número inteiro, exato também acima do que o `double` guarda.
    long long integer() const { return exact_ ? integer_ : static_cast<long long>(number_); }
    bool boolean() const { return bool_; }
    /// O texto (ou a representação JSON, se não for texto).
    std::string str() const { return kind_ == Kind::String ? string_ : (is_null() ? std::string() : dump()); }
    const std::vector<Json>& items() const { return array_; }

    const Json& operator[](const std::string& key) const {
        static const Json null;
        for (auto& [k, v] : object_)
            if (k == key) return v;
        return null;
    }
    void set(const std::string& key, Json value) {
        if (kind_ != Kind::Object) *this = object();
        for (auto& [k, v] : object_)
            if (k == key) {
                v = std::move(value);
                return;
            }
        object_.emplace_back(key, std::move(value));
    }
    const Object& members() const { return object_; }

    std::string dump() const {
        std::ostringstream out;
        write(out);
        return out.str();
    }

    static Json parse(const std::string& text) {
        size_t i = 0;
        Json v = parse_value(text, i);
        return v;
    }

private:
    Kind kind_ = Kind::Null;
    bool bool_ = false;
    double number_ = 0;
    long long integer_ = 0;
    bool exact_ = false;
    std::string string_;
    std::vector<Json> array_;
    Object object_;

    static void write_string(std::ostream& out, const std::string& s) {
        out << '"';
        for (unsigned char c : s) {
            switch (c) {
                case '"': out << "\\\""; break;
                case '\\': out << "\\\\"; break;
                case '\n': out << "\\n"; break;
                case '\r': out << "\\r"; break;
                case '\t': out << "\\t"; break;
                default:
                    if (c < 0x20) {
                        char buf[8];
                        std::snprintf(buf, sizeof buf, "\\u%04x", c);
                        out << buf;
                    } else {
                        out << c;  // UTF-8 passa como está
                    }
            }
        }
        out << '"';
    }

    void write(std::ostream& out) const {
        switch (kind_) {
            case Kind::Null: out << "null"; break;
            case Kind::Bool: out << (bool_ ? "true" : "false"); break;
            case Kind::Number:
                if (exact_) out << integer_;
                else if (number_ == static_cast<double>(static_cast<long long>(number_))) out << static_cast<long long>(number_);
                else {
                    // O menor texto que volta ao mesmo double (o << padrão corta em 6 dígitos).
                    char buf[32];
                    auto r = std::to_chars(buf, buf + sizeof buf, number_);
                    out.write(buf, r.ptr - buf);
                }
                break;
            case Kind::String: write_string(out, string_); break;
            case Kind::Array:
                out << '[';
                for (size_t k = 0; k < array_.size(); ++k) {
                    if (k) out << ',';
                    array_[k].write(out);
                }
                out << ']';
                break;
            case Kind::Object:
                out << '{';
                for (size_t k = 0; k < object_.size(); ++k) {
                    if (k) out << ',';
                    write_string(out, object_[k].first);
                    out << ':';
                    object_[k].second.write(out);
                }
                out << '}';
                break;
        }
    }

    static void space(const std::string& s, size_t& i) {
        while (i < s.size() && (s[i] == ' ' || s[i] == '\n' || s[i] == '\r' || s[i] == '\t')) ++i;
    }

    static void utf8(std::string& out, unsigned cp) {
        if (cp < 0x80) out += static_cast<char>(cp);
        else if (cp < 0x800) {
            out += static_cast<char>(0xC0 | (cp >> 6));
            out += static_cast<char>(0x80 | (cp & 0x3F));
        } else if (cp < 0x10000) {
            out += static_cast<char>(0xE0 | (cp >> 12));
            out += static_cast<char>(0x80 | ((cp >> 6) & 0x3F));
            out += static_cast<char>(0x80 | (cp & 0x3F));
        } else {
            out += static_cast<char>(0xF0 | (cp >> 18));
            out += static_cast<char>(0x80 | ((cp >> 12) & 0x3F));
            out += static_cast<char>(0x80 | ((cp >> 6) & 0x3F));
            out += static_cast<char>(0x80 | (cp & 0x3F));
        }
    }

    static std::string parse_string(const std::string& s, size_t& i) {
        std::string out;
        ++i;  // '"'
        while (i < s.size() && s[i] != '"') {
            char c = s[i++];
            if (c != '\\') {
                out += c;
                continue;
            }
            char e = s[i++];
            switch (e) {
                case 'n': out += '\n'; break;
                case 'r': out += '\r'; break;
                case 't': out += '\t'; break;
                case 'b': out += '\b'; break;
                case 'f': out += '\f'; break;
                case 'u': {
                    unsigned cp = std::stoul(s.substr(i, 4), nullptr, 16);
                    i += 4;
                    // Par substituto (emoji): 😀.
                    if (cp >= 0xD800 && cp < 0xDC00 && s.compare(i, 2, "\\u") == 0) {
                        unsigned lo = std::stoul(s.substr(i + 2, 4), nullptr, 16);
                        cp = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00);
                        i += 6;
                    }
                    utf8(out, cp);
                    break;
                }
                default: out += e;
            }
        }
        ++i;  // '"'
        return out;
    }

    static Json parse_value(const std::string& s, size_t& i) {
        space(s, i);
        if (i >= s.size()) return Json();
        char c = s[i];
        if (c == '{') {
            ++i;
            Json o = object();
            space(s, i);
            if (s[i] == '}') {
                ++i;
                return o;
            }
            for (;;) {
                space(s, i);
                std::string key = parse_string(s, i);
                space(s, i);
                ++i;  // ':'
                o.object_.emplace_back(key, parse_value(s, i));
                space(s, i);
                if (s[i++] == '}') return o;
            }
        }
        if (c == '[') {
            ++i;
            std::vector<Json> items;
            space(s, i);
            if (s[i] == ']') {
                ++i;
                return array(items);
            }
            for (;;) {
                items.push_back(parse_value(s, i));
                space(s, i);
                if (s[i++] == ']') return array(items);
            }
        }
        if (c == '"') return Json(parse_string(s, i));
        if (s.compare(i, 4, "true") == 0) {
            i += 4;
            return Json(true);
        }
        if (s.compare(i, 5, "false") == 0) {
            i += 5;
            return Json(false);
        }
        if (s.compare(i, 4, "null") == 0) {
            i += 4;
            return Json();
        }
        size_t start = i;
        while (i < s.size() && std::string("+-0123456789.eE").find(s[i]) != std::string::npos) ++i;
        const std::string text = s.substr(start, i - start);
        if (text.find_first_of(".eE") == std::string::npos) {
            errno = 0;
            long long n = std::strtoll(text.c_str(), nullptr, 10);
            if (errno == 0) return Json(n);
        }
        return Json(std::stod(text));
    }
};

/// O ponteiro de um `on_click` (o campo `pointer` do evento): `x`/`y` no componente,
/// `form_x`/`form_y` no form, `button` (`primary`, `secondary`, `middle`...), as teclas
/// apertadas (`ctrl`, `shift`, `alt`, `meta`) e `kind` (`mouse`, `touch`, `pen`).
struct Pointer {
    double x = 0, y = 0, form_x = 0, form_y = 0;
    std::string button, kind;
    std::vector<std::string> modifiers;
    int clicks = 0;

    bool has(const std::string& modifier) const {
        return std::find(modifiers.begin(), modifiers.end(), modifier) != modifiers.end();
    }
    bool ctrl() const { return has("ctrl"); }
    bool shift() const { return has("shift"); }
    bool alt() const { return has("alt"); }
    bool meta() const { return has("meta"); }

    static Pointer from(const Json& p) {
        Pointer out;
        out.x = p["x"].number();
        out.y = p["y"].number();
        out.form_x = p["form_x"].number();
        out.form_y = p["form_y"].number();
        out.button = p["button"].str();
        out.kind = p["kind"].str();
        for (const Json& m : p["modifiers"].items()) out.modifiers.push_back(m.str());
        out.clicks = static_cast<int>(p["clicks"].number());
        return out;
    }
};

/// Um evento da tela.
struct Event {
    std::string event, handler, form, sender_name, sender_class;
    Json args;
    /// Dados extras de alguns eventos (a URL de quem mandou, no on_message do WebView).
    Json info;
    /// Num evento que pergunta (`on_close_query`, `before_post`, `on_key_down`...), o número da
    /// pergunta (-1 nos outros): a tela espera a resposta, que o cliente manda quando o handler
    /// termina.
    long long ask = -1;
    /// A resposta, gravável pelo handler: `ev.reply.set("can_close", false)` (fechar),
    /// `ev.reply.set("key", "")` (engolir a tecla) ou outro caractere (trocar), `data`/`label` (o
    /// arrasto), `accept` (soltar aqui). Recusar com mensagem (`before_post`):
    /// `throw std::runtime_error("Informe o CPF")`.
    mutable Json reply = Json::object();
    /// No `on_click` do mouse, do toque ou da caneta, onde, com que botão e com que teclas
    /// (`if (ev.has_pointer && ev.pointer.ctrl()) ...`); sem ele (`has_pointer` falso) no
    /// clique do teclado ou do código.
    bool has_pointer = false;
    Pointer pointer;
    /// O id de quem disparou (o do componente no form).
    long long sender_id = 0;
};

class Error : public std::runtime_error {
public:
    using std::runtime_error::runtime_error;
};

/// Por que um pedido a uma API não deu certo. O `what()` já serve para o usuário.
class ApiFault : public Error {
public:
    explicit ApiFault(const Json& fault) : Error(fault["message"].str()), status(static_cast<int>(fault["status"].integer())), body(fault["body"].str()) {
        for (const Json& f : fault["fields"].items()) fields.emplace_back(f["field"].str(), f["message"].str());
    }
    /// O status da resposta; 0: a API não respondeu (a rede, o endereço, o prazo).
    int status;
    /// O corpo da resposta, como veio.
    std::string body;
    /// Os campos recusados: (campo, motivo).
    std::vector<std::pair<std::string, std::string>> fields;

    /// Falta entrar, ou o token venceu.
    bool is_unauthorized() const { return status == 401; }
    /// A API não respondeu.
    bool is_offline() const { return status == 0; }
};

/// Escreve no console do aylis-host (o stdout é do protocolo).
inline void log(const std::string& text) {
    std::cerr << "[backend] " << text << std::endl;
}

class Aylis;
class ApiCalls;
class ApiContext;
class ApiValues;
class ApiResponse;
class ApiSocket;
struct ApiMessage;
struct ApiCredentials;
struct ApiUser;
struct ApiChange;

/// Um componente de um form aberto: o id dele na tela (as classes geradas no components.hpp
/// têm as propriedades). Um vazio (sem `app_`) é o que o find_x devolve para um nome que não há.
/// Uma cor do acesso tipado: RGBA (0 a 255) ou um nome do tema (`Color::of_token("primary")`),
/// que acompanha a troca de tema.
struct Color {
    unsigned char r = 0, g = 0, b = 0, a = 255;
    std::string token;

    static Color rgb(unsigned char r, unsigned char g, unsigned char b, unsigned char a = 255) { return Color{r, g, b, a, {}}; }
    static Color of_token(const std::string& name) { return Color{0, 0, 0, 255, name}; }
    /// `#RRGGBB`, `#RRGGBBAA` ou `#RGB` (inválida: preta).
    static Color hex(std::string h) {
        if (!h.empty() && h[0] == '#') h.erase(0, 1);
        if (h.size() == 3) h = std::string{h[0], h[0], h[1], h[1], h[2], h[2]};
        auto n = [&](size_t i) { return static_cast<unsigned char>(std::stoi(h.substr(i, 2), nullptr, 16)); };
        if (h.size() != 6 && h.size() != 8) return Color{};
        try {
            return Color{n(0), n(2), n(4), h.size() == 8 ? n(6) : static_cast<unsigned char>(255), {}};
        } catch (...) {
            return Color{};
        }
    }
    /// O valor da tela (`#RRGGBB[AA]` ou um nome).
    static Color from_json(const Json& v) {
        std::string s = v.kind() == Json::Kind::String ? v.str() : std::string();
        if (s.empty()) return Color{};
        return s[0] == '#' ? hex(s) : of_token(s);
    }
    std::string to_json() const {
        if (!token.empty()) return token;
        char out[10];
        if (a == 255)
            std::snprintf(out, sizeof out, "#%02X%02X%02X", r, g, b);
        else
            std::snprintf(out, sizeof out, "#%02X%02X%02X%02X", r, g, b, a);
        return out;
    }
    bool operator==(const Color& o) const { return to_json() == o.to_json(); }
};

/// Margens (`margins`, `padding`): esquerda, cima, direita e baixo.
struct Bounds {
    double left = 0, top = 0, right = 0, bottom = 0;

    static Bounds all(double v) { return Bounds{v, v, v, v}; }
    static Bounds symmetric(double h, double v) { return Bounds{h, v, h, v}; }
    /// O valor da tela: um número, `[h, v]`, `[l, t, r, b]` ou um objeto.
    static Bounds from_json(const Json& v) {
        if (v.kind() == Json::Kind::Number) return all(v.number());
        if (v.kind() == Json::Kind::Array && v.items().size() == 2) return symmetric(v.items()[0].number(), v.items()[1].number());
        if (v.kind() == Json::Kind::Array && v.items().size() == 4) return Bounds{v.items()[0].number(), v.items()[1].number(), v.items()[2].number(), v.items()[3].number()};
        if (v.kind() == Json::Kind::Object) return Bounds{v["left"].number(), v["top"].number(), v["right"].number(), v["bottom"].number()};
        return Bounds{};
    }
    Json to_json() const { return Json::array({Json(left), Json(top), Json(right), Json(bottom)}); }
    bool operator==(const Bounds& o) const { return left == o.left && top == o.top && right == o.right && bottom == o.bottom; }
};

inline std::string num_(double v) {
    char out[32];
    std::snprintf(out, sizeof out, "%g", std::round(v * 1000) / 1000);
    return out;
}

/// Uma sombra: o deslocamento (`dx`, `dy`), o desfoque, o espalhamento e a cor (sem cor, preto a
/// 25%). Vazia (`std::nullopt`) no acesso tipado é sem sombra.
struct Shadow {
    double dx = 0, dy = 0, blur = 0, spread = 0;
    Color color = Color::rgb(0, 0, 0, 64);

    /// `"dx dy desfoque [espalhamento] [#cor]"` (vazio ou inválido: nullopt).
    static std::optional<Shadow> from_json(const Json& v) {
        std::string text = v.kind() == Json::Kind::String ? v.str() : std::string();
        for (auto& c : text)
            if (c == ',') c = ' ';
        std::istringstream in(text);
        std::vector<double> numbers;
        Shadow s;
        bool has_color = false;
        std::string token;
        while (in >> token) {
            if (token.size() > 2 && token.compare(token.size() - 2, 2, "px") == 0) token.resize(token.size() - 2);
            char* end = nullptr;
            double d = std::strtod(token.c_str(), &end);
            if (end && *end == '\0' && end != token.c_str())
                numbers.push_back(d);
            else if (!has_color && token[0] == '#') {
                s.color = Color::hex(token);
                has_color = true;
            } else
                return std::nullopt;
        }
        if (numbers.size() < 2 || numbers.size() > 4) return std::nullopt;
        s.dx = numbers[0];
        s.dy = numbers[1];
        if (numbers.size() > 2) s.blur = numbers[2];
        if (numbers.size() > 3) s.spread = numbers[3];
        return s;
    }
    std::string to_json() const {
        std::string out = num_(dx) + " " + num_(dy) + " " + num_(blur);
        if (spread != 0) out += " " + num_(spread);
        return out + " " + color.to_json();
    }
};

/// Uma curva de suavização: uma das prontas (`Easing::named("out_quad")`) ou a Bézier cúbica
/// (`Easing::cubic_bezier(0.2, 0, 0, 1)`), como o `cubic-bezier()` do CSS.
struct Easing {
    std::string name = "linear";
    std::optional<std::array<double, 4>> bezier;

    static Easing named(const std::string& n) { return Easing{n, std::nullopt}; }
    static Easing cubic_bezier(double x1, double y1, double x2, double y2) { return Easing{"", std::array<double, 4>{x1, y1, x2, y2}}; }
    static Easing from_json(const Json& v) {
        std::string text = v.kind() == Json::Kind::String ? v.str() : std::string();
        double b[4];
        if (text.rfind("cubic-bezier(", 0) == 0 && std::sscanf(text.c_str() + 13, "%lf , %lf , %lf , %lf", &b[0], &b[1], &b[2], &b[3]) == 4)
            return cubic_bezier(b[0], b[1], b[2], b[3]);
        if (text == "ease") return cubic_bezier(0.25, 0.1, 0.25, 1);
        if (text == "ease-in") return cubic_bezier(0.42, 0, 1, 1);
        if (text == "ease-out") return cubic_bezier(0, 0, 0.58, 1);
        if (text == "ease-in-out") return cubic_bezier(0.42, 0, 0.58, 1);
        for (auto& c : text)
            if (c == '-') c = '_';
        for (const char* n : {"linear", "in_quad", "out_quad", "in_out_quad", "out_cubic", "in_out_cubic", "out_back"})
            if (text == n) return named(n);
        return named("linear");
    }
    std::string to_json() const {
        if (!bezier) return name;
        auto& b = *bezier;
        return "cubic-bezier(" + num_(b[0]) + ", " + num_(b[1]) + ", " + num_(b[2]) + ", " + num_(b[3]) + ")";
    }
};

/// Um ponto (`x`, `y`).
struct Point {
    double x = 0, y = 0;

    /// `"0.5,0 1,1 0,1"` (os que não são pontos ficam de fora).
    static std::vector<Point> list_from_json(const Json& v) {
        std::vector<Point> out;
        std::istringstream in(v.kind() == Json::Kind::String ? v.str() : std::string());
        std::string pair;
        while (in >> pair) {
            Point p;
            if (std::sscanf(pair.c_str(), "%lf,%lf", &p.x, &p.y) == 2) out.push_back(p);
        }
        return out;
    }
    static std::string list_to_json(const std::vector<Point>& points) {
        std::string out;
        for (size_t i = 0; i < points.size(); ++i) out += (i ? " " : "") + num_(points[i].x) + "," + num_(points[i].y);
        return out;
    }
};

struct Component {
    Aylis* app_ = nullptr;
    long long id_ = 0;
    std::string name_;

    Component() = default;
    Component(Aylis* app, long long id, std::string name) : app_(app), id_(id), name_(std::move(name)) {}
    explicit operator bool() const { return app_ != nullptr; }
    /// O id do componente na tela (o alvo dos comandos).
    long long id() const { return id_; }
    /// O nome do componente no form.
    const std::string& name() const { return name_; }

    Json get_prop_(const std::string& prop) const;
    void set_prop_(const std::string& prop, Json value) const;
    Json ask_(const std::string& cmd, Json fields) const;
    void tell_(const std::string& cmd, Json fields) const;
    /// A referência a outro componente (`popup_menu`, `data_source`); vazia se não há.
    std::optional<Component> get_ref_(const std::string& prop) const;
    void set_ref_(const std::string& prop, const std::optional<Component>& component) const;
    /// O componente que a tela devolveu com `"ref": true` (o id e o nome); vazio se não há.
    std::optional<Component> component_of_(const Json& info) const {
        if (info.kind() != Json::Kind::Object) return std::nullopt;
        return Component(app_, static_cast<long long>(info["id"].number()), info["name"].str());
    }
};

/// A base dos forms: cada form aberto na tela tem a sua instância
/// (duas janelas do mesmo form, duas instâncias), com os componentes resolvidos ao abrir. A
/// classe gerada de cada form monta os componentes em `bind`.
struct FormBase : Component {
    using Component::Component;
    FormBase() = default;
    virtual ~FormBase() = default;

    /// Monta os componentes a partir da lista da tela (a classe gerada sobrescreve).
    virtual void bind(const Json& list) { (void)list; }

protected:
    /// O componente do form; o que falta ou mudou de classe: o form não bate com o código.
    Component resolve_(const Json& list, const std::string& name, const std::string& cls) const {
        const Json* item = find_(list, name);
        if (!item) throw std::runtime_error("o form " + name_ + " não bate com o código: falta o componente " + name + " (" + cls + ")");
        if ((*item)["class"].str() != cls) throw std::runtime_error("o form " + name_ + " não bate com o código: " + name + " é " + (*item)["class"].str() + " no form e " + cls + " no código");
        return Component(app_, static_cast<long long>((*item)["id"].number()), name);
    }

    /// Um componente que só existe em algumas plataformas (vazio se não está aqui).
    Component resolve_optional_(const Json& list, const std::string& name) const {
        const Json* item = find_(list, name);
        return item ? Component(app_, static_cast<long long>((*item)["id"].number()), name) : Component();
    }

private:
    static const Json* find_(const Json& list, const std::string& name) {
        for (const Json& c : list.items())
            if (c["name"].str() == name) return &c;
        return nullptr;
    }
};

/// A conexão com a tela.
class Aylis {
public:
    /// Como criar a instância de um form e como torná-la a atual (o frmX gerado passa a ser a
    /// janela do evento).
    using FormMaker = std::function<std::unique_ptr<FormBase>(Aylis*, long long, const std::string&)>;
    using FormActivator = std::function<void(FormBase&)>;

    /// Registra a classe de um form (o components.hpp gerado registra): cada form com esse
    /// nome aberto na tela vira uma instância dela.
    static void register_form_class(const std::string& name, FormMaker make, FormActivator activate) {
        form_classes()[name] = {std::move(make), std::move(activate)};
    }

    /// A instância da janela `id` do form (criada e ligada na primeira vez) e torna-a a atual.
    FormBase* form_instance(const std::string& form, long long id) {
        auto entry = form_classes().find(form);
        if (entry == form_classes().end()) return nullptr;
        auto it = forms_.find(id);
        if (it == forms_.end()) {
            auto instance = entry->second.first(this, id, form);
            instance->bind(call("components", {{"target", Json(id)}}));
            it = forms_.emplace(id, std::move(instance)).first;
        }
        entry->second.second(*it->second);
        return it->second.get();
    }

    /// Cria o form na tela e devolve a instância dele; `another`: mais uma janela do mesmo form.
    FormBase* create_form(const std::string& form, bool another = false) {
        Json created = call("create_form", {{"name", form}, {"new", another}});
        return form_instance(form, static_cast<long long>(created["id"].number()));
    }

    ~Aylis();
    Aylis() {
#ifdef _WIN32
        // Bytes como estão (UTF-8), sem a tradução de fim de linha.
        _setmode(_fileno(stdin), _O_BINARY);
        _setmode(_fileno(stdout), _O_BINARY);
#endif
    }

    /// Dentro de um evento que pergunta: grava um campo da resposta, como o `ev.reply.set` do
    /// handler que recebe o evento inteiro (o tipado não o recebe). `reply("key", "")` no
    /// `on_key_down` engole a tecla; uma exceção recusa. Fora de um evento que pergunta, não faz
    /// nada.
    void reply(const std::string& name, Json value) {
        if (!replies_.empty() && replies_.back()) replies_.back()->set(name, std::move(value));
    }

    /// Envia um comando sem esperar resposta (erros chegam como evento "error").
    void send(const std::string& cmd, Json fields = Json::object()) { write(message(cmd, std::move(fields))); }

    /// Um trecho marcado no profiler: termina quando sai do escopo.
    class Mark {
    public:
        explicit Mark(Aylis* app) : app_(app) {}
        Mark(Mark&& other) noexcept : app_(other.app_) { other.app_ = nullptr; }
        Mark(const Mark&) = delete;
        Mark& operator=(const Mark&) = delete;
        ~Mark() {
            if (app_) app_->send("profile_end");
        }

    private:
        Aylis* app_;
    };

    /// Marca um trecho no profiler da IDE (a faixa "Marcas"): `auto p = app.profile("consulta");`.
    Mark profile(const std::string& name) {
        Json fields = Json::object();
        fields.set("name", name);
        send("profile_begin", std::move(fields));
        return Mark(this);
    }

    /// O maior corpo que o código recebe de uma API: a tela pode estar no navegador de qualquer um,
    /// e não enche a memória do servidor.
    static constexpr std::size_t api_reply_max = 256u * 1024 * 1024;

    /// Chama uma rota pelo HttpClient `http` e espera a resposta, com os eventos rodando (o cliente
    /// gerado de uma API usa: veja `ApiBase`). Uma recusa lança `ApiFault`.
    Json api_call(const Component& http, const std::string& method, const std::string& path, Json parts) {
        parts.set("target", Json(http.id()));
        parts.set("method", method);
        parts.set("path", path);
        Json reply = wait_for_value("api_call", std::move(parts));
        if (!reply["fault"].is_null()) throw ApiFault(reply["fault"]);
        // Uma resposta grande vem em pedaços: a ponte não aceita uma mensagem enorme da tela.
        Json more = reply["more"];
        if (more.is_null()) return reply;
        std::string body = reply["body"].str();
        while (!more.is_null()) {
            Json fields = Json::object();
            fields.set("more", more);
            const Json part = call("api_part", std::move(fields));
            const std::string text = part["body"].str();
            body += text;
            more = part["more"];
            if (text.empty() || body.size() > api_reply_max) throw Error("a resposta da API é grande demais para o código: grave-a em disco (a função _to)");
        }
        reply.set("body", body);
        return reply;
    }

    /// Envia um comando e espera o resultado (só na thread do loop).
    Json call(const std::string& cmd, Json fields = Json::object()) {
        // A resposta chega pela leitura da thread do loop: de outra thread, as duas leriam a
        // mesma entrada (use post).
        if (owner_ == std::thread::id()) owner_ = std::this_thread::get_id();
        else if (owner_ != std::this_thread::get_id()) throw Error("call(\"" + cmd + "\") de outra thread: leia na thread do loop (post) ou antes de iniciar a thread");
        long long id = ++next_id_;
        Json m = message(cmd, std::move(fields));
        m.set("id", Json(id));
        write(m);
        for (;;) {
            Json reply;
            auto early = answers_.find(id);
            if (early != answers_.end()) {
                reply = std::move(early->second);
                answers_.erase(early);
            } else if (!read(reply)) {
                throw Error("a tela foi fechada");
            }
            const Json& got = reply["id"];
            if (got.kind() == Json::Kind::Number && static_cast<long long>(got.number()) == id) {
                if (!reply["error"].is_null()) throw Error(reply["error"].str());
                return reply["result"];
            }
            if (got.kind() == Json::Kind::Number) {
                answers_[got.integer()] = reply;
                continue;
            }
            // Esperando um diálogo, os eventos (os do modal) rodam já; um evento que pergunta
            // também (o post do próprio backend dispara o before_post).
            const std::string kind = reply["event"].str();
            if (kind == "__post" && waiting_ > 0) {
                run_posted();
                continue;
            }
            if (kind == "ping" && waiting_ > 0) {
                send("pong");  // a sincronia dos roteiros: o que veio antes já rodou
                continue;
            }
            if (!kind.empty() && kind != "closed" && kind != "ping" && kind != "__post" && (waiting_ > 0 || (!reply["ask"].is_null() && running_ < 8))) {
                handle_event(reply);
                continue;
            }
            queued_.push_back(reply);
        }
    }

    /// O valor de um campo decimal (Currency, BCD) como o texto exato (`"1234.50"`): o C++ não tem
    /// decimal, e o `double` perderia centavos; use uma biblioteca de decimal com ele. Vazio se o
    /// campo é nulo.
    std::string field_decimal(const std::string& data_set, const std::string& field) {
        return call("data", {{"target", data_set}, {"op", "value"}, {"field", field}}).str();
    }

    /// O texto no idioma do aplicativo (locales/<idioma>.json do projeto); `{0}`, `{1}`... no
    /// texto traduzido recebem os `values`: `app.tr("Olá, {0}", nome)`.
    template <class... Values>
    std::string tr(const std::string& text, const Values&... values) {
        Json fields{{"text", text}};
        if constexpr (sizeof...(values) > 0) fields.set("values", Json::array({tr_value(values)...}));
        return call("tr", std::move(fields)).str();
    }

    /// A quantidade no idioma do aplicativo: `app.tr_plural(n, "{0} arquivo", "{0} arquivos")`;
    /// `{0}` é a quantidade, e os `values` vão para `{1}`, `{2}`...
    template <class... Values>
    std::string tr_plural(double count, const std::string& one, const std::string& other, const Values&... values) {
        Json fields{{"count", count}, {"one", one}, {"other", other}};
        if constexpr (sizeof...(values) > 0) fields.set("values", Json::array({tr_value(values)...}));
        return call("tr_plural", std::move(fields)).str();
    }

    /// Troca o idioma com o app aberto (formatos e textos da tela).
    void set_language(const std::string& language) { send("set_language", {{"language", language}}); }

    /// Guarda um arquivo na memória da tela com o caminho `path` (`anexos/1.png`): o `image` de
    /// um `Image` ou a imagem de um `Markdown` com esse caminho mostram estes bytes. Tire com
    /// `remove_resource` quando não precisar mais (o Aylis não limpa sozinho).
    void put_resource(const std::string& path, const std::string& bytes);

    /// Tira da memória um arquivo de `put_resource`.
    void remove_resource(const std::string& path) { send("remove_resource", {{"path", path}}); }

    /// Caixa de mensagem que espera: devolve o botão (`"yes"`,
    /// `"no"`, `"ok"`...). Enquanto espera, os eventos continuam rodando. `icon` (nome de ícone) e
    /// `icon_color` (token do tema, como `"danger"`, ou `"#rrggbb"`) trocam o ícone do tipo.
    std::string message_dlg(const std::string& text, const std::string& kind = "information", std::vector<std::string> buttons = {"ok"},
                            const std::string& icon = "", const std::string& icon_color = "") {
        std::vector<Json> list(buttons.begin(), buttons.end());
        Json fields{{"text", text}, {"kind", kind}, {"buttons", Json::array(list)}};
        dialog_icon(fields, icon, icon_color);
        return wait_for("message_dlg", std::move(fields));
    }

    /// A pergunta com um campo de texto (OK e Cancelar), que espera: devolve o texto digitado, ou
    /// vazio (`std::nullopt`) no Cancelar. `required` não deixa confirmar vazio. Enquanto espera,
    /// os eventos continuam rodando.
    std::optional<std::string> prompt(const std::string& title, const std::string& label, const std::string& value = "", bool required = false,
                                      const std::string& icon = "", const std::string& icon_color = "") {
        Json fields{{"title", title}, {"label", label}, {"value", value}};
        if (required) fields.set("required", true);
        dialog_icon(fields, icon, icon_color);
        Json result = wait_for_value("prompt", std::move(fields));
        if (result.is_null()) return std::nullopt;
        return result.str();
    }

    /// Abre o form como modal e espera ele fechar: devolve o
    /// resultado (`"ok"`, `"cancel"`...). Com `container` (um componente de outro form, como a
    /// página de uma aba), o modal fica só nele e o resto da tela continua respondendo.
    std::string show_modal(const Component& form, const Component* container = nullptr) {
        Json fields{{"target", Json(form.id_)}};
        if (container) fields.set("container", Json(container->id_));
        return wait_for("show_modal", std::move(fields));
    }

    /// Handler pelo nome usado no layout ("frmClientes.nome": só daquele form).
    void on(const std::string& name, std::function<void(const Event&)> handler) { handlers_[name] = std::move(handler); }

    /// Abre o form e trata os eventos até a tela fechar ("": o principal do projeto).
    void run(const std::string& form = "") {
        call("run", {{"form", form.empty() ? Json() : Json(form)}});
        // A instância do form principal antes do primeiro evento (o código pode usar frmX).
        if (!form.empty()) {
            Json found = call("find", {{"name", form}});
            if (found.kind() == Json::Kind::Number) form_instance(form, static_cast<long long>(found.number()));
        }
        loop();
    }

    /// Trata os eventos até a tela fechar.
    void loop() {
        for (;;) {
            Json m;
            if (!queued_.empty()) {
                m = queued_.front();
                queued_.pop_front();
            } else if (!read(m)) {
                return;
            }
            const std::string kind = m["event"].str();
            if (kind.empty()) continue;
            if (kind == "closed") return;
            if (kind == "__post") {
                run_posted();
                continue;
            }
            // Sincronia (roteiros de teste): responde depois de tratar tudo que veio antes.
            if (kind == "ping") {
                send("pong");
                continue;
            }
            if (kind == "error") {
                log("erro na tela: " + m["message"].str());
                continue;
            }
            handle_event(m);
        }
    }

    /// Roda os `post` pendentes.
    void run_posted() {
        Inbox* box = inbox_ ? inbox_.get() : desktop_.get();
        for (;;) {
            std::function<void()> job;
            {
                std::lock_guard<std::mutex> lock(box->mutex);
                if (box->posted.empty()) break;
                job = std::move(box->posted.front());
                box->posted.pop_front();
            }
            try {
                job();
            } catch (const std::exception& e) {
                log(std::string("erro no post: ") + e.what());
            }
        }
    }

    /// Roda o handler do evento. Um evento que pergunta (com `ask`) recebe a resposta quando o
    /// handler termina: o `ev.reply` ou, com exceção, a recusa com a mensagem (a tela mostra).
    void handle_event(const Json& m) {
        // Forms liberados na tela: as instâncias saem e os `post_to` deles não rodam.
        if (m["event"].str() == "__freed") {
            for (const Json& id : m["forms"].items()) {
                const long long n = static_cast<long long>(id.number());
                freed_.insert(n);
                forms_.erase(n);
            }
            return;
        }
        Event ev{m["event"].str(), m["handler"].str(), m["form"].str(), m["sender"]["name"].str(), m["sender"]["class"].str(), m["args"], m["info"]};
        if (m["ask"].kind() == Json::Kind::Number) ev.ask = static_cast<long long>(m["ask"].number());
        if (m["sender"]["id"].kind() == Json::Kind::Number) ev.sender_id = static_cast<long long>(m["sender"]["id"].number());
        if (m["pointer"].kind() == Json::Kind::Object) {
            ev.has_pointer = true;
            ev.pointer = Pointer::from(m["pointer"]);
        }
        auto it = handlers_.find(ev.form + "." + ev.handler);
        if (it == handlers_.end()) it = handlers_.find(ev.handler);
        ++running_;
        replies_.push_back(ev.ask >= 0 ? &ev.reply : nullptr);
        try {
            if (it == handlers_.end()) {
                log("evento sem handler: " + ev.handler);
            } else {
                const Json& form_id = m["form_id"];
                if (form_id.kind() == Json::Kind::Number) form_instance(ev.form, static_cast<long long>(form_id.number()));
                it->second(ev);
            }
            if (ev.ask >= 0) send("answer", {{"ask", Json(ev.ask)}, {"values", ev.reply}});
        } catch (const std::exception& e) {
            if (ev.ask >= 0) {
                send("answer", {{"ask", Json(ev.ask)}, {"error", std::string(e.what())}});
            } else {
                log("erro no handler " + ev.handler + ": " + e.what());
                send("exception", {{"message", std::string(e.what())}, {"path", ev.form}, {"handler", ev.handler}});
            }
        }
        --running_;
        replies_.pop_back();
        // O handler terminou: a tela deixa de mostrar o backend ocupado.
        if (m["seq"].kind() == Json::Kind::Number) send("done", {{"seq", Json(static_cast<long long>(m["seq"].number()))}});
    }

    /// Registra a função de uma rota da API pelo nome do cadastro (`dmClientes.obter`). Roda em várias
    /// threads ao mesmo tempo. O código gerado chama.
    void on_api_route(const std::string& name, std::function<ApiResponse(const ApiValues&, ApiContext&)> handler);
    /// Quem abre ou fecha uma rota WebSocket ou de eventos.
    void on_api_socket(const std::string& name, std::function<void(const ApiValues&, ApiSocket&, ApiContext&)> handler);
    /// Quem recebe as mensagens de uma rota WebSocket.
    void on_api_message(const std::string& name, std::function<void(const ApiValues&, const ApiMessage&, ApiSocket&, ApiContext&)> handler);
    /// Quem confere as credenciais (o `auth_handler`).
    void on_api_auth(const std::string& name, std::function<ApiUser(const ApiCredentials&, ApiContext&)> handler);
    /// Uma tarefa agendada (`ApiTask`).
    void on_api_task(const std::string& name, std::function<void(ApiContext&)> handler);
    /// Quem confere cada registro de um `ApiTable` antes de gravar.
    void on_api_table(const std::string& name, std::function<void(ApiChange&, ApiContext&)> handler);
    /// De um evento: manda a quem está ligado num grupo da API (nas rotas, o `ctx.sockets`).
    void api_send(const std::string& group, const ApiMessage& message);
    /// Como o `api_send`, a todas as conexões de um usuário.
    void api_send_user(const std::string& user, const ApiMessage& message);
    /// De um evento: limpa as respostas guardadas com este nome (nas rotas, o `ctx.clear_cache`).
    void api_clear_cache(const std::string& name) { send("api_clear_cache", {{"name", name}}); }

    /// Como o `post`, ligado a um form: se ele foi liberado até lá (a janela fechou e saiu),
    /// `job` não roda.
    void post_to(const FormBase& owner, std::function<void()> job) {
        const long long id = owner.id_;
        post([this, id, job = std::move(job)] {
            if (!freed_.count(id)) job();
        });
    }

    /// Roda `job` na thread do loop desta tela (numa sessão; de qualquer thread).
    void post(std::function<void()> job) {
        // No desktop, a tela devolve um eco (wake) que acorda o loop.
        if (!inbox_) {
            {
                std::lock_guard<std::mutex> lock(desktop_->mutex);
                desktop_->posted.push_back(std::move(job));
            }
            send("wake");
            return;
        }
        {
            std::lock_guard<std::mutex> lock(inbox_->mutex);
            inbox_->posted.push_back(std::move(job));
            inbox_->messages.push_back(Json::object({{"event", Json("__post")}}));
        }
        inbox_->wake.notify_one();
    }

protected:
    /// Numa sessão: as mensagens chegam por aqui (o servidor entrega) e saem por `sink_`. Com as rotas
    /// de uma API, elas também chegam por aqui.
    struct Inbox {
        std::mutex mutex;
        std::condition_variable wake;
        std::deque<Json> messages;
        std::deque<std::function<void()>> posted;
        /// Com as rotas de uma API: a entrada acabou.
        bool ended = false;
    };
    std::shared_ptr<Inbox> inbox_;
    std::function<void(Json)> sink_;

    /// Entrega uma mensagem a esta tela (o servidor chama).
    void deliver(Json message) {
        {
            std::lock_guard<std::mutex> lock(inbox_->mutex);
            inbox_->messages.push_back(std::move(message));
        }
        inbox_->wake.notify_one();
    }

private:
    void on_api(const std::string& name, std::function<Json(ApiContext&, const Json&)> handler);
    /// As rotas de uma API (o `on_api_...`).
    std::shared_ptr<ApiCalls> api_;

    static std::map<std::string, std::pair<FormMaker, FormActivator>>& form_classes() {
        static std::map<std::string, std::pair<FormMaker, FormActivator>> classes;
        return classes;
    }
    /// As instâncias dos forms, pelo id do form na tela.
    std::map<long long, std::unique_ptr<FormBase>> forms_;
    /// Os forms liberados na tela (o aviso `__freed`).
    std::set<long long> freed_;
    std::map<std::string, std::function<void(const Event&)>> handlers_;
    /// Esperando um diálogo (os eventos rodam já) e os handlers rodando (um evento que pergunta
    /// roda mesmo durante um call).
    int waiting_ = 0;
    int running_ = 0;
    /// As respostas dos eventos que perguntam em andamento (a última é a do handler que roda),
    /// para o `reply` do handler tipado, que não recebe o evento.
    std::vector<Json*> replies_;
    /// A thread que lê (a do loop).
    std::thread::id owner_;
    /// Os `post` do desktop (sem sessão).
    std::shared_ptr<Inbox> desktop_ = std::make_shared<Inbox>();

    /// Os campos opcionais `icon` e `icon_color` do `message_dlg` e do `prompt`.
    static void dialog_icon(Json& fields, const std::string& icon, const std::string& icon_color) {
        if (!icon.empty()) fields.set("icon", icon);
        if (!icon_color.empty()) fields.set("icon_color", icon_color);
    }
    /// Um valor do `{n}` do `tr` e do `tr_plural`: qualquer inteiro ou real vira número (sem a
    /// ambiguidade do `size_t` entre os construtores do `Json`); o resto vai como `Json`.
    template <class V>
    static Json tr_value(const V& value) {
        if constexpr (std::is_same_v<V, bool>) return Json(value);
        else if constexpr (std::is_integral_v<V>) return Json(static_cast<long long>(value));
        else if constexpr (std::is_floating_point_v<V>) return Json(static_cast<double>(value));
        else return Json(value);
    }
    std::string wait_for(const std::string& cmd, Json fields) { return wait_for_value(cmd, std::move(fields)).str(); }
    Json wait_for_value(const std::string& cmd, Json fields) {
        fields.set("wait", true);
        ++waiting_;
        // O que chegou antes (enquanto outro call esperava) roda já.
        for (size_t n = queued_.size(); n > 0; --n) {
            Json m = queued_.front();
            queued_.pop_front();
            const std::string kind = m["event"].str();
            if (kind == "__post") run_posted();
            else if (kind == "ping") send("pong");
            else if (!kind.empty() && kind != "closed" && kind != "error") handle_event(m);
            else queued_.push_back(m);
        }
        try {
            Json result = call(cmd, std::move(fields));
            --waiting_;
            return result;
        } catch (...) {
            --waiting_;
            throw;
        }
    }
    std::deque<Json> queued_;
    /// As respostas de um call de fora que chegaram durante um de dentro.
    std::map<long long, Json> answers_;
    std::mutex write_lock_;
    /// A versão do protocolo do aylis que este cliente fala (o hello) e se já foi mandado.
    static constexpr int kProtocol = 1;
    bool greeted_ = false;
    long long next_id_ = 0;

    static Json message(const std::string& cmd, Json fields) {
        Json m = Json::object({{"cmd", Json(cmd)}});
        for (auto& [k, v] : fields.members()) m.set(k, v);
        return m;
    }

    void write(const Json& m) {
        // A primeira mensagem para a tela: a versão do protocolo (a tela recusa tudo antes).
        if (!greeted_) {
            greeted_ = true;
            write(Json::object({{"cmd", Json("hello")}, {"protocol", Json(kProtocol)}, {"client", Json("cpp")}, {"features", Json::array({Json("done")})}}));
        }
        if (sink_) {
            sink_(m);
            return;
        }
        std::lock_guard<std::mutex> lock(write_lock_);
        std::string text = m.dump();
        text += '\n';
        std::fwrite(text.data(), 1, text.size(), stdout);
        std::fflush(stdout);
    }

    bool read(Json& out) {
        if (inbox_) {
            std::unique_lock<std::mutex> lock(inbox_->mutex);
            inbox_->wake.wait(lock, [&] { return !inbox_->messages.empty() || inbox_->ended; });
            if (inbox_->messages.empty()) return false;
            out = std::move(inbox_->messages.front());
            inbox_->messages.pop_front();
            return true;
        }
        std::string line;
        while (read_line(line)) {
            if (!line.empty() && line.back() == '\r') line.pop_back();
            if (line.empty()) continue;
            out = Json::parse(line);
            return true;
        }
        return false;
    }

    friend class Server;
};

class Server;
class User;

/// Uma tela da ponte com `--sessions` (`aylis-host --bridge ... --sessions`): um processo atende
/// todas as telas e cada uma roda numa thread própria (um handler demorado não trava as outras;
/// uma exceção fica nela). Guarde o estado da tela em variáveis do `started` passado ao
/// `Server::serve` (nunca em globais, que são de todas). A API é a do `Aylis`.
class Session : public Aylis {
public:
    Session(Server* server, int number);
    /// O número da tela na ponte.
    int number() const { return number_; }
    /// O usuário logado (o mesmo nas telas dele); nulo antes do `login`.
    std::shared_ptr<User> user() const { return user_; }
    /// Liga esta tela ao usuário `id`: as telas do mesmo usuário dividem o mesmo `User`.
    void login(const std::string& id);
    /// Solta o usuário desta tela (sozinho, ao fechar).
    void logout();

private:
    friend class Server;
    Server* server_;
    int number_;
    std::shared_ptr<User> user_;
};

/// O usuário logado, dividido pelas telas dele. `data` guarda o que vale para todas (o
/// carrinho, as preferências); use `std::lock_guard g(user->mutex)` quando duas telas podem
/// mexer ao mesmo tempo.
class User {
public:
    explicit User(std::string id) : id(std::move(id)) {}
    const std::string id;
    std::map<std::string, Json> data;
    std::mutex mutex;

    /// Roda `job(tela)` na thread de cada tela do usuário (atualizar todas).
    void broadcast(const std::function<void(Session&)>& job) {
        std::vector<Session*> list;
        {
            std::lock_guard<std::mutex> lock(mutex);
            list = sessions;
        }
        for (Session* s : list) s->post([s, job] { job(*s); });
    }

private:
    friend class Session;
    friend class Server;
    std::vector<Session*> sessions;
};

/// O processo das sessões: lê o stdin e entrega cada mensagem à tela dela.
class Server {
public:
    /// Atende as telas da ponte com `--sessions`: `started` roda numa thread para cada tela que
    /// conecta (monte o estado e chame `run`); `ended` (pode ser vazio) quando ela sai.
    static void serve(std::function<void(Session&)> started, std::function<void(Session&)> ended = {}) {
#ifdef _WIN32
        _setmode(_fileno(stdin), _O_BINARY);
        _setmode(_fileno(stdout), _O_BINARY);
#endif
        Server server;
        std::string line;
        while (read_line(line)) {
            if (!line.empty() && line.back() == '\r') line.pop_back();
            if (line.empty()) continue;
            Json parsed = Json::parse(line);
            if (parsed["session"].kind() != Json::Kind::Number) continue;
            int number = static_cast<int>(parsed["session"].number());
            Json message = Json::object();
            for (auto& [k, v] : parsed.members())
                if (k != "session") message.set(k, v);
            const std::string kind = message["event"].str();
            if (kind == "session_open") {
                auto session = std::make_shared<Session>(&server, number);
                {
                    std::lock_guard<std::mutex> lock(server.mutex_);
                    server.sessions_[number] = session;
                }
                std::thread([&server, session, number, started, ended] {
                    try {
                        started(*session);
                    } catch (const std::exception& e) {
                        log("erro na sessão " + std::to_string(number) + ": " + e.what());
                    }
                    try {
                        if (ended) ended(*session);
                    } catch (const std::exception& e) {
                        log("erro em ended da sessão " + std::to_string(number) + ": " + e.what());
                    }
                    session->logout();
                    std::lock_guard<std::mutex> lock(server.mutex_);
                    server.sessions_.erase(number);
                }).detach();
                continue;
            }
            std::shared_ptr<Session> target;
            {
                std::lock_guard<std::mutex> lock(server.mutex_);
                auto it = server.sessions_.find(number);
                if (it != server.sessions_.end()) target = it->second;
            }
            if (target) target->deliver(kind == "session_close" ? Json::object({{"event", Json("closed")}}) : message);
        }
    }

    void write(const Json& m) {
        std::lock_guard<std::mutex> lock(write_mutex_);
        std::string text = m.dump();
        text += '\n';
        std::fwrite(text.data(), 1, text.size(), stdout);
        std::fflush(stdout);
    }

    std::shared_ptr<User> user_of(const std::string& id) {
        std::lock_guard<std::mutex> lock(mutex_);
        auto& u = users_[id];
        if (!u) u = std::make_shared<User>(id);
        return u;
    }

    void leave(const std::shared_ptr<User>& user, Session* session) {
        bool empty;
        {
            std::lock_guard<std::mutex> lock(user->mutex);
            auto& list = user->sessions;
            list.erase(std::remove(list.begin(), list.end(), session), list.end());
            empty = list.empty();
        }
        if (empty) {
            std::lock_guard<std::mutex> lock(mutex_);
            users_.erase(user->id);
        }
    }

private:
    std::mutex mutex_;
    std::mutex write_mutex_;
    std::map<int, std::shared_ptr<Session>> sessions_;
    std::map<std::string, std::shared_ptr<User>> users_;
};

inline Json Component::get_prop_(const std::string& prop) const { return app_->call("get", {{"target", Json(id_)}, {"prop", prop}}); }
inline void Component::set_prop_(const std::string& prop, Json value) const { app_->send("set", {{"target", Json(id_)}, {"props", {{prop, std::move(value)}}}}); }
inline Json Component::ask_(const std::string& cmd, Json fields) const { return app_->call(cmd, std::move(fields)); }
inline void Component::tell_(const std::string& cmd, Json fields) const { app_->send(cmd, std::move(fields)); }
inline std::optional<Component> Component::get_ref_(const std::string& prop) const {
    return component_of_(app_->call("get", {{"target", Json(id_)}, {"prop", prop}, {"ref", true}}));
}
inline void Component::set_ref_(const std::string& prop, const std::optional<Component>& component) const {
    set_prop_(prop, component ? Json(component->id()) : Json());
}

inline Session::Session(Server* server, int number) : server_(server), number_(number) {
    inbox_ = std::make_shared<Inbox>();
    sink_ = [this](Json m) {
        m.set("session", Json(number_));
        server_->write(m);
    };
}

inline void Session::login(const std::string& id) {
    logout();
    user_ = server_->user_of(id);
    std::lock_guard<std::mutex> lock(user_->mutex);
    user_->sessions.push_back(this);
}

inline void Session::logout() {
    if (user_) server_->leave(user_, this);
    user_.reset();
}

/// As alterações de um `apply_updates`, para o backend gravar do jeito dele, na ordem de gravar
/// (o mestre incluído antes dos itens; as exclusões do mestre por último). Cada alteração é um
/// objeto: `ref`, `op` ("insert", "update", "delete"), `data_set`, `key`, `old`, `new` e, no
/// item incluído sob um mestre também incluído, `master`. Ao aceitar o mestre com a chave
/// gerada, os itens dele já recebem a chave antes de serem gravados:
///
///     aylis::Delta delta(ev.args);
///     for (size_t i = 0; i < delta.size(); i++) {
///         const auto& c = delta.change(i);
///         if (c["op"].str() == "insert" && c["data_set"].str() == "cdsPedidos")
///             delta.accept(c, {{"id", inserir_pedido(c)}});
///     }
///     ev.reply.set("results", delta.results_json());
class Delta {
public:
    explicit Delta(Json source) {
        if (source.kind() == Json::Kind::String) source = Json::parse(source.str());
        const Json* list = &source;
        if (source.kind() == Json::Kind::Object) {
            data_set_ = source["data_set"].str();
            list = &source["changes"];
        }
        for (const auto& c : list->items()) changes_.push_back(c);
    }
    explicit Delta(const std::string& json) : Delta(Json::parse(json)) {}

    const std::string& data_set() const { return data_set_; }
    size_t size() const { return changes_.size(); }
    /// A alteração `i` (com as chaves de mestre já trocadas pelos `accept` anteriores).
    const Json& change(size_t i) const { return changes_[i]; }
    const std::vector<Json>& changes() const { return changes_; }
    const std::vector<Json>& results() const { return results_; }
    Json results_json() const { return Json::array(results_); }

    std::vector<Json> inserted(const std::string& data_set = "") const { return of("insert", data_set); }
    std::vector<Json> updated(const std::string& data_set = "") const { return of("update", data_set); }
    std::vector<Json> deleted(const std::string& data_set = "") const { return of("delete", data_set); }
    std::vector<Json> of_data_set(const std::string& data_set) const {
        std::vector<Json> out;
        for (const auto& c : changes_)
            if (c["data_set"].str() == data_set) out.push_back(c);
        return out;
    }

    /// Gravou; `values` são os que o banco definiu (a chave gerada).
    void accept(const Json& change, const Json& values = Json::object()) {
        long long ref = static_cast<long long>(change["ref"].number());
        for (auto& other : changes_) {
            const Json& link = other["master"];
            if (link.is_null() || static_cast<long long>(link["ref"].number()) != ref) continue;
            for (const auto& [detail, master] : link["fields"].members()) {
                const Json& value = values[master.str()];
                bool has = false;
                for (const auto& [k, v] : values.members()) has = has || k == master.str();
                if (!has) continue;
                for (const char* part : {"new", "key"}) {
                    Json map = other[part];
                    bool present = false;
                    for (const auto& [k, v] : map.members()) present = present || k == detail;
                    if (!present) continue;
                    map.set(detail, value);
                    other.set(part, map);
                }
            }
        }
        Json result = Json::object();
        result.set("ref", ref);
        if (!values.members().empty()) result.set("values", values);
        results_.push_back(result);
    }

    /// Não gravou: a mensagem vai para a tela e o registro continua pendente.
    void reject(const Json& change, const std::string& message) {
        Json result = Json::object();
        result.set("ref", static_cast<long long>(change["ref"].number()));
        result.set("error", message);
        results_.push_back(result);
    }

    /// O delta de exemplo dos selftests dos clientes (o mesmo em todas as linguagens).
    static constexpr const char* sample =
        "{\"data_set\":\"cdsPedidos\",\"changes\":["
        "{\"ref\":1,\"op\":\"insert\",\"data_set\":\"cdsPedidos\",\"key\":{\"id\":-1},\"new\":{\"id\":-1,\"cliente\":\"Joao\"}},"
        "{\"ref\":2,\"op\":\"insert\",\"data_set\":\"cdsItens\",\"key\":{\"id\":-2},\"new\":{\"id\":-2,\"pedido_id\":-1},"
        "\"master\":{\"data_set\":\"cdsPedidos\",\"ref\":1,\"fields\":{\"pedido_id\":\"id\"}}},"
        "{\"ref\":3,\"op\":\"update\",\"data_set\":\"cdsItens\",\"key\":{\"id\":10},\"old\":{\"produto\":\"A\"},\"new\":{\"produto\":\"B\"}},"
        "{\"ref\":4,\"op\":\"delete\",\"data_set\":\"cdsPedidos\",\"key\":{\"id\":7},\"old\":{\"id\":7}}]}";

    /// O texto que todos os clientes escrevem ao conferir o Delta com o `sample`.
    static std::string selftest() {
        Delta delta{std::string(sample)};
        delta.accept(delta.inserted("cdsPedidos")[0], {{"id", 501}});
        long long pedido = static_cast<long long>(delta.inserted("cdsItens")[0]["new"]["pedido_id"].number());
        return "delta " + std::to_string(delta.inserted().size()) + " " + std::to_string(delta.updated().size()) + " " +
               std::to_string(delta.deleted().size()) + " " + std::to_string(pedido) + " " + std::to_string(delta.results().size());
    }

private:
    std::vector<Json> of(const std::string& op, const std::string& data_set) const {
        std::vector<Json> out;
        for (const auto& c : changes_)
            if (c["op"].str() == op && (data_set.empty() || c["data_set"].str() == data_set)) out.push_back(c);
        return out;
    }

    std::string data_set_;
    std::vector<Json> changes_;
    std::vector<Json> results_;
};

/// A resposta de uma rota como veio: o status, os cabeçalhos (em minúsculas) e os bytes.
struct ApiReply {
    int status = 0;
    std::map<std::string, std::string> headers;
    std::string body;
};

template <class T>
struct is_api_list : std::false_type {};
template <class T>
struct is_api_list<std::vector<T>> : std::true_type {};
template <class T>
struct is_api_optional : std::false_type {};
template <class T>
struct is_api_optional<std::optional<T>> : std::true_type {};

/// Lê um valor da resposta de uma API: um campo que veio `null` fica com o valor vazio.
template <class T>
T api_read(const Json& v) {
    if constexpr (std::is_same_v<T, Json>) return v;
    else if constexpr (std::is_same_v<T, std::string>) return v.str();
    else if constexpr (std::is_same_v<T, long long>) return v.integer();
    else if constexpr (std::is_same_v<T, double>) return v.number();
    else if constexpr (std::is_same_v<T, bool>) return v.boolean();
    else if constexpr (is_api_optional<T>::value) {
        if (v.is_null()) return std::nullopt;
        return api_read<typename T::value_type>(v);
    } else if constexpr (is_api_list<T>::value) {
        T out;
        for (const Json& one : v.items()) out.push_back(api_read<typename T::value_type>(one));
        return out;
    } else return T::read_(v);
}

/// Escreve um valor do pedido (um opcional vazio vira `null`, que não vai).
template <class T>
Json api_write(const T& v) {
    if constexpr (std::is_same_v<T, Json> || std::is_same_v<T, std::string> || std::is_same_v<T, long long> || std::is_same_v<T, double> || std::is_same_v<T, bool>) return Json(v);
    else if constexpr (is_api_optional<T>::value) return v ? api_write(*v) : Json();
    else if constexpr (is_api_list<T>::value) {
        std::vector<Json> out;
        for (const auto& one : v) out.push_back(api_write<typename T::value_type>(one));
        return Json::array(std::move(out));
    } else return v.write_();
}

/// Um corpo em bytes, em base64 (o protocolo é texto).
inline std::string api_base64(const std::string& bytes) {
    static const char* abc = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    std::string out;
    out.reserve((bytes.size() + 2) / 3 * 4);
    for (size_t i = 0; i < bytes.size(); i += 3) {
        unsigned n = 0;
        for (size_t k = 0; k < 3; ++k) n = n << 8 | (i + k < bytes.size() ? static_cast<unsigned char>(bytes[i + k]) : 0u);
        for (size_t k = 0; k < 4; ++k) out += i + k <= bytes.size() ? abc[n >> (18 - 6 * k) & 63] : '=';
    }
    return out;
}

inline void Aylis::put_resource(const std::string& path, const std::string& bytes) {
    send("put_resource", {{"path", path}, {"base64", api_base64(bytes)}});
}

/// Um arquivo para o campo de um formulário de uma API: os bytes, ou um do disco (`from_file`).
struct ApiUpload {
    /// O nome que a API recebe.
    std::string name;
    std::string body;
    /// O Content-Type; vazio: o da extensão do nome.
    std::string type;
    /// Um arquivo do computador da tela, lido por ela.
    std::string path;

    /// Manda um arquivo do computador da tela, lido por ela. É o que serve para um arquivo grande: os
    /// bytes não passam pela ligação entre a tela e o código.
    static ApiUpload from_file(std::string path) {
        ApiUpload out;
        out.path = std::move(path);
        return out;
    }
    Json write_() const {
        Json out = Json::object();
        if (!type.empty()) out.set("type", type);
        if (!path.empty()) out.set("path", path);
        else {
            out.set("name", name);
            out.set("body", api_base64(body));
        }
        return out;
    }
};

inline std::string api_from_base64(const std::string& text) {
    std::string out;
    unsigned bits = 0, count = 0;
    for (char c : text) {
        unsigned v;
        if (c >= 'A' && c <= 'Z') v = c - 'A';
        else if (c >= 'a' && c <= 'z') v = c - 'a' + 26;
        else if (c >= '0' && c <= '9') v = c - '0' + 52;
        else if (c == '+') v = 62;
        else if (c == '/') v = 63;
        else break;
        bits = bits << 6 | v;
        count += 6;
        if (count >= 8) {
            count -= 8;
            out += static_cast<char>(bits >> count & 0xFF);
        }
    }
    return out;
}

/// A base do cliente gerado de uma API (`src/clients`). Os pedidos vão pelo HttpClient do form, com o
/// `base_url`, os limites e a credencial dele.
class ApiBase {
public:
    explicit ApiBase(Component http, std::string key_header = "") : http_(std::move(http)), key_header_(std::move(key_header)) {}

    /// Manda o token em todos os pedidos deste HttpClient.
    void sign_in(const std::string& token) const { credential({{"header", "Authorization"}, {"value", "Bearer " + token}}); }
    /// Esquece a credencial.
    void sign_out() const {
        credential({{"header", "Authorization"}});
        if (!key_header_.empty()) credential({{"header", key_header_}});
    }

    // O resto é do código gerado.
    void credential(Json fields) const {
        fields.set("target", Json(http_.id()));
        http_.app_->call("api_credential", std::move(fields));
    }
    template <class T>
    T call_json(const std::string& method, const std::string& path, Json parts) const {
        return api_read<T>(Json::parse(http_.app_->api_call(http_, method, path, std::move(parts))["body"].str()));
    }
    void call_done(const std::string& method, const std::string& path, Json parts) const { http_.app_->api_call(http_, method, path, std::move(parts)); }
    ApiReply call_raw(const std::string& method, const std::string& path, Json parts) const {
        parts.set("bytes", true);
        const Json reply = http_.app_->api_call(http_, method, path, std::move(parts));
        ApiReply out;
        out.status = static_cast<int>(reply["status"].integer());
        for (const auto& [name, value] : reply["headers"].members()) out.headers[name] = value.str();
        out.body = api_from_base64(reply["body"].str());
        return out;
    }
    std::string call_save(const std::string& method, const std::string& path, const std::string& file, Json parts) const {
        parts.set("save_to", file);
        return http_.app_->api_call(http_, method, path, std::move(parts))["file"].str();
    }
    void open_socket(const Component& socket, const std::string& path, Json parts) const {
        parts.set("socket", Json(socket.id()));
        parts.set("key_header", key_header_);
        http_.app_->api_call(http_, "GET", path, std::move(parts));
    }
    void open_events(const Component& events, const std::string& path, Json parts) const {
        parts.set("events", Json(events.id()));
        http_.app_->api_call(http_, "GET", path, std::move(parts));
    }

private:
    Component http_;
    std::string key_header_;
};

// ---------------------------------------------------------------------------
// As rotas de uma API (ApiServer): o servidor roda na tela, e o código, aqui.

/// A recusa de uma rota: o status e a mensagem vão para quem chamou. Qualquer outra exceção é um 500,
/// e o texto dela fica só no log.
class ApiError : public Error {
public:
    ApiError(int status, const std::string& message, const std::string& detail = "") : Error(message.empty() ? detail : message), status(status), message(message), detail(detail) {}

    int status;
    std::string message;
    /// O que está errado em cada parâmetro: o nome e o motivo.
    std::vector<std::pair<std::string, std::string>> fields;
    /// Só para o log.
    std::string detail;
    /// Em quantos segundos vale tentar de novo.
    std::optional<long long> retry_after;

    static ApiError bad_request(const std::string& message) { return ApiError(400, message); }
    /// Um parâmetro errado.
    static ApiError invalid(const std::string& field, const std::string& message) {
        ApiError error(400, message);
        error.fields.emplace_back(field, message);
        return error;
    }
    static ApiError unauthorized() { return ApiError(401, "Não autorizado"); }
    static ApiError forbidden() { return ApiError(403, "Sem permissão"); }
    static ApiError not_found(const std::string& what = "Registro") { return ApiError(404, what + " não encontrado"); }
    static ApiError conflict(const std::string& message) { return ApiError(409, message); }
    static ApiError not_implemented() { return ApiError(501, "Rota ainda não implementada"); }

    Json to_json() const {
        std::vector<Json> pairs;
        for (auto& [field, why] : fields) pairs.push_back(Json::array({Json(field), Json(why)}));
        Json out = Json::object({{"status", Json(status)}, {"message", Json(message)}, {"fields", Json::array(pairs)}, {"detail", Json(detail)}});
        out.set("retry_after", retry_after ? Json(*retry_after) : Json());
        return out;
    }
    static ApiError from(const Json& value) {
        ApiError error(static_cast<int>(value["status"].integer()), value["message"].str(), value["detail"].str());
        for (const Json& pair : value["fields"].items())
            if (pair.items().size() == 2) error.fields.emplace_back(pair.items()[0].str(), pair.items()[1].str());
        if (!value["retry_after"].is_null()) error.retry_after = value["retry_after"].integer();
        return error;
    }
};

/// A resposta de uma rota.
class ApiResponse {
public:
    /// 200 com o valor em JSON.
    static ApiResponse json(Json value) { return ApiResponse(Json::object({{"json", std::move(value)}})); }
    /// O 201 de um cadastro novo.
    static ApiResponse created(Json value) { return json(std::move(value)).with_status(201); }
    static ApiResponse text(const std::string& text) { return ApiResponse(Json::object({{"text", Json(text)}})); }
    static ApiResponse bytes(const std::string& content_type, const std::string& body) {
        return ApiResponse(Json::object({{"base64", Json(api_base64(body))}, {"content_type", Json(content_type)}}));
    }
    /// Um arquivo do disco: o servidor o manda aos poucos, e o download pode continuar de onde parou.
    static ApiResponse file(const std::string& path, const std::string& content_type = "") {
        return ApiResponse(Json::object({{"file", Json(path)}, {"content_type", Json(content_type)}}));
    }
    static ApiResponse no_content() { return ApiResponse(Json::object()); }

    ApiResponse with_status(int status) const { return with("status", Json(status)); }
    ApiResponse with_header(const std::string& name, const std::string& value) const {
        ApiResponse out = *this;
        out.headers_.set(name, value);
        return out;
    }
    /// O navegador grava com este nome, em vez de abrir.
    ApiResponse with_download(const std::string& name) const { return with("download", Json(name)); }

    Json to_json() const {
        Json out = body_;
        out.set("headers", headers_);
        return out;
    }

private:
    explicit ApiResponse(Json body) : body_(std::move(body)) {}
    ApiResponse with(const std::string& name, Json value) const {
        ApiResponse out = *this;
        out.body_.set(name, std::move(value));
        return out;
    }
    Json body_;
    Json headers_ = Json::object();
};

/// Quem chamou.
struct ApiUser {
    std::string id;
    std::vector<std::string> permissions;
    /// O que mais vai no token (a empresa, o nome).
    Json claims;

    explicit ApiUser(std::string id, std::vector<std::string> permissions = {}, Json claims = Json::object())
        : id(std::move(id)), permissions(std::move(permissions)), claims(std::move(claims)) {}

    bool can(const std::string& permission) const { return std::find(permissions.begin(), permissions.end(), permission) != permissions.end(); }

    Json to_json() const {
        return Json::object({{"id", Json(id)}, {"permissions", Json::array(std::vector<Json>(permissions.begin(), permissions.end()))}, {"claims", claims.is_null() ? Json::object() : claims}});
    }
    static std::optional<ApiUser> from(const Json& value) {
        if (value.is_null()) return std::nullopt;
        ApiUser user(value["id"].str());
        for (const Json& p : value["permissions"].items()) user.permissions.push_back(p.str());
        if (!value["claims"].is_null()) user.claims = value["claims"];
        return user;
    }
};

/// O que o pedido trouxe para se identificar. `kind`: `token` e `openid` (com o `user` já conferido),
/// `api_key` (a `key`), `basic` (`name` e `password`) ou `custom`.
struct ApiCredentials {
    std::string kind;
    std::optional<ApiUser> user;
    std::string provider, key, name, password;
};

/// Uma mensagem de uma rota que fica aberta: um texto ou, com `binary`, bytes.
struct ApiMessage {
    std::string data;
    bool binary = false;
    std::string event, id;

    ApiMessage(std::string text, std::string event = "", std::string id = "") : data(std::move(text)), event(std::move(event)), id(std::move(id)) {}
    ApiMessage(const char* text) : data(text) {}
    static ApiMessage bytes(std::string data) {
        ApiMessage out(std::move(data));
        out.binary = true;
        return out;
    }
    static ApiMessage json(const Json& value, std::string event = "", std::string id = "") { return ApiMessage(value.dump(), std::move(event), std::move(id)); }

    /// O JSON que chegou; o que não for um objeto ou uma lista é um 400.
    Json read() const {
        Json value;
        try {
            const size_t at = data.find_first_not_of(" \t\r\n");
            if (at != std::string::npos && (data[at] == '{' || data[at] == '[')) value = Json::parse(data);
        } catch (const std::exception&) {
        }
        if (value.is_null()) throw ApiError::bad_request("A mensagem não está no formato esperado");
        return value;
    }

    Json to_json() const {
        return Json::object({{binary ? "base64" : "text", Json(binary ? api_base64(data) : data)}, {"event", Json(event)}, {"id", Json(id)}});
    }
};

class ApiContext;

/// Quem está ligado num grupo, ou as conexões de um usuário.
class ApiSockets {
public:
    ApiSockets(ApiContext& ctx, std::string by, std::string who) : ctx_(&ctx), by_(std::move(by)), who_(std::move(who)) {}
    /// Manda a todos e diz a quantos.
    int send(const ApiMessage& message) const { return static_cast<int>(ask({{"message", message.to_json()}}).integer()); }
    int count() const { return static_cast<int>(ask(Json::object()).integer()); }
    void close() const { ask({{"close", true}}); }

private:
    Json ask(Json fields) const;
    ApiContext* ctx_;
    std::string by_, who_;
};

/// A conexão de uma rota WebSocket ou de eventos. Vale dentro da função; para falar com ela depois,
/// ponha-a num grupo (`join`) e use o `ctx.sockets`.
class ApiSocket {
public:
    ApiSocket(ApiContext& ctx, const Json& value) : id(value["id"].str()), ctx_(&ctx) {
        for (const Json& g : value["groups"].items()) groups.push_back(g.str());
    }
    std::string id;
    /// Os grupos em que está.
    std::vector<std::string> groups;

    void send(const ApiMessage& message) const { tell("send", {{"message", message.to_json()}}); }
    /// Entra num grupo. Confira antes se quem chama pode ver o assunto.
    void join(const std::string& group) const { tell("join", {{"group", group}}); }
    void leave(const std::string& group) const { tell("leave", {{"group", group}}); }
    void close() const { tell("close", Json::object()); }

private:
    void tell(const std::string& op, Json fields) const;
    ApiContext* ctx_;
};

/// Um arquivo enviado. O nome é o que quem enviou disse: nunca o use para montar um caminho.
class ApiFile {
public:
    ApiFile(ApiContext& ctx, std::string field, long long index, const Json& value)
        : name(value["name"].str()), content_type(value["content_type"].str()), size(value["size"].integer()), ctx_(&ctx), field_(std::move(field)), index_(index) {}
    std::string name, content_type;
    long long size;

    std::string bytes() const;
    /// Grava no disco, sem passar pela memória deste programa.
    void save(const std::string& path) const;

private:
    ApiContext* ctx_;
    std::string field_;
    long long index_;
};

/// O banco da API (o `Database` do projeto), com o pool e o usuário nas triggers.
class ApiDb {
public:
    ApiDb(ApiContext& ctx, std::string name) : ctx_(&ctx), name_(std::move(name)) {}

    /// As linhas, cada uma um objeto com as colunas:
    /// `db.query("select * from x where id = :id", {{"id", 3}})`.
    std::vector<Json> query(const std::string& sql, Json params = Json::object()) const {
        const Json found = ask("query", sql, std::move(params));
        const std::vector<Json>& columns = found["columns"].items();
        std::vector<Json> rows;
        for (const Json& row : found["rows"].items()) {
            Json::Object one;
            for (size_t i = 0; i < columns.size(); ++i) one.emplace_back(columns[i].str(), row.items()[i]);
            rows.push_back(Json::object(std::move(one)));
        }
        return rows;
    }
    /// A primeira linha (nula: nenhuma).
    Json first(const std::string& sql, Json params = Json::object()) const {
        std::vector<Json> rows = query(sql, std::move(params));
        return rows.empty() ? Json() : rows[0];
    }
    /// A primeira coluna da primeira linha (nula: nenhuma).
    Json value(const std::string& sql, Json params = Json::object()) const {
        const Json found = ask("query", sql, std::move(params));
        return found["rows"].items().empty() ? Json() : found["rows"].items()[0].items()[0];
    }
    /// Roda um comando e devolve quantas linhas mudou.
    long long execute(const std::string& sql, Json params = Json::object()) const { return ask("execute", sql, std::move(params)).integer(); }

    /// Tudo ou nada: confirma quando `job(db)` termina; uma exceção desfaz.
    template <class F>
    auto transaction(F job) const -> decltype(job(std::declval<const ApiDb&>())) {
        tell_("begin");
        Undo undo{this};
        if constexpr (std::is_void_v<decltype(job(*this))>) {
            job(*this);
            undo.db = nullptr;
            tell_("commit");
        } else {
            auto result = job(*this);
            undo.db = nullptr;
            tell_("commit");
            return result;
        }
    }

private:
    struct Undo {
        const ApiDb* db;
        ~Undo() {
            if (!db) return;
            try {
                db->tell_("rollback");
            } catch (const std::exception& e) {
                log(std::string("não consegui desfazer a transação: ") + e.what());
            }
        }
    };
    Json ask(const std::string& op, const std::string& sql, Json params) const;
    void tell_(const std::string& op) const;
    ApiContext* ctx_;
    std::string name_;
};

/// O pedido em volta dos parâmetros. Vale só dentro da função da rota.
class ApiContext {
public:
    ApiContext(std::function<void(const Json&)> write, long long number, const Json& value)
        : method(value["method"].str()), path(value["path"].str()), route(value["route"].str()), query(value["query"].str()), remote(value["remote"].str()),
          request_id(value["request_id"].str()), user(ApiUser::from(value["user"])), write_(std::move(write)), number_(number) {
        for (auto& [k, v] : value["headers"].members()) headers[k] = v.str();
    }
    ApiContext(const ApiContext&) = delete;
    ApiContext& operator=(const ApiContext&) = delete;

    std::string method, path;
    /// O método e o caminho como no cadastro.
    std::string route;
    std::string query, remote, request_id;
    /// Os cabeçalhos, com o nome em minúsculas.
    std::map<std::string, std::string> headers;
    /// Quem chamou (vazio numa rota pública).
    std::optional<ApiUser> user;

    /// O cabeçalho (vazio: não veio).
    std::string header(std::string name) const {
        for (char& c : name)
            if (c >= 'A' && c <= 'Z') c = static_cast<char>(c - 'A' + 'a');
        auto it = headers.find(name);
        return it == headers.end() ? "" : it->second;
    }

    /// Um pedido ao servidor da API, pelo nome (docs/api.md tem a lista).
    Json ask(const std::string& op, Json fields = Json::object()) {
        std::lock_guard<std::recursive_mutex> one(asking_);
        send("api_ask", op, fields);
        std::unique_lock<std::mutex> lock(mutex_);
        wake_.wait(lock, [&] { return !answers_.empty(); });
        Json answer = std::move(answers_.front());
        answers_.pop_front();
        if (!answer["error"].is_null()) throw ApiError::from(answer["error"]);
        return answer["result"];
    }
    void tell(const std::string& op, const Json& fields) { send("api_tell", op, fields); }
    void answer(Json message) {
        {
            std::lock_guard<std::mutex> lock(mutex_);
            answers_.push_back(std::move(message));
        }
        wake_.notify_one();
    }
    std::string pieces(const std::string& op, Json fields) {
        std::string body;
        for (;;) {
            fields.set("offset", Json(static_cast<long long>(body.size())));
            const Json piece = ask(op, fields);
            body += api_from_base64(piece["base64"].str());
            if (!piece["more"].boolean()) return body;
        }
    }

    /// O corpo como veio.
    std::string body() { return pieces("body", Json::object()); }
    /// O próximo pedaço do corpo de uma rota com `stream_body` (vazio: acabou).
    std::string read() { return api_from_base64(ask("read")["base64"].str()); }
    /// Grava o corpo de uma rota com `stream_body` num arquivo e devolve o tamanho.
    long long save_body(const std::string& file) { return ask("save_body", {{"path", file}}).integer(); }

    /// O banco da API, ou outro `Database` pelo nome.
    ApiDb db(const std::string& name = "") { return ApiDb(*this, name); }
    /// Uma transação do banco da API: `ctx.transaction([&](const aylis::ApiDb& db) { ... })`.
    template <class F>
    auto transaction(F job) {
        return db().transaction(std::move(job));
    }

    /// O JWT do usuário, para a resposta do login.
    std::string issue_token(const ApiUser& who) { return ask("issue_token", {{"user", who.to_json()}}).str(); }
    /// Abre uma sessão: os tokens de acesso e de renovação, prontos para devolver.
    Json open_session(const ApiUser& who) { return ask("open_session", {{"user", who.to_json()}}); }
    /// Troca o token de renovação. `check` recebe quem entrou e devolve o usuário como está agora, ou
    /// recusa com um `ApiError` (e a sessão fecha).
    Json renew_session(const std::string& token, const std::function<ApiUser(const ApiUser&)>& check) {
        const std::optional<ApiUser> found = ApiUser::from(ask("renew_session", {{"token", token}})["check"]);
        Json answer = Json::object();
        try {
            answer.set("user", check(found.value()).to_json());
        } catch (const ApiError& e) {
            answer.set("error", e.to_json());
        }
        return ask("checked", answer);
    }
    void close_session() { ask("close_session"); }
    /// Um pedido por vez com este nome, até o fim da função; ocupado, é um 409.
    void lock(const std::string& name) { ask("lock", {{"name", name}}); }
    /// Limpa as respostas guardadas com este nome (o `cache_names` das rotas).
    void clear_cache(const std::string& name) { ask("clear_cache", {{"name", name}}); }
    /// Quem está ligado e entrou no grupo.
    ApiSockets sockets(const std::string& group) { return ApiSockets(*this, "group", group); }
    ApiSockets user_sockets(const std::string& id) { return ApiSockets(*this, "user", id); }
    /// O que se guarda no lugar da senha.
    std::string hash_password(const std::string& password) { return ask("hash_password", {{"password", password}}).str(); }
    /// Confere a senha com o que foi guardado (vazio: não há usuário, e leva o mesmo tempo).
    bool verify_password(const std::string& password, const std::string& stored) {
        return ask("verify_password", {{"password", password}, {"hash", stored.empty() ? Json() : Json(stored)}}).boolean();
    }

private:
    void send(const std::string& cmd, const std::string& op, const Json& fields) {
        Json m = Json::object({{"cmd", Json(cmd)}, {"api", Json(number_)}, {"op", Json(op)}});
        for (auto& [k, v] : fields.members()) m.set(k, v);
        write_(m);
    }
    std::function<void(const Json&)> write_;
    long long number_;
    std::recursive_mutex asking_;
    std::mutex mutex_;
    std::condition_variable wake_;
    std::deque<Json> answers_;
};

inline Json ApiSockets::ask(Json fields) const {
    fields.set(by_, who_);
    return ctx_->ask("sockets", std::move(fields));
}
inline void ApiSocket::tell(const std::string& op, Json fields) const { ctx_->tell(op, fields); }
inline std::string ApiFile::bytes() const { return ctx_->pieces("file", {{"name", field_}, {"index", Json(index_)}}); }
inline void ApiFile::save(const std::string& path) const { ctx_->ask("save_file", {{"name", field_}, {"index", Json(index_)}, {"path", path}}); }
inline Json ApiDb::ask(const std::string& op, const std::string& sql, Json params) const { return ctx_->ask(op, {{"db", name_}, {"sql", sql}, {"params", std::move(params)}}); }
inline void ApiDb::tell_(const std::string& op) const { ctx_->ask(op, {{"db", name_}}); }

/// Um registro de um `ApiTable` prestes a ser gravado.
struct ApiChange {
    std::string table;
    /// `insert`, `update` ou `delete`.
    std::string kind;
    Json key;
    /// O registro como está no banco (vazio numa inclusão).
    Json before;
    /// O que vai ser gravado: a função muda (`after.set`) e acrescenta à vontade.
    Json after;

    explicit ApiChange(const Json& value) : table(value["table"].str()), kind(value["kind"].str()), key(value["key"]), before(value["old"]), after(value["new"]) {
        if (after.is_null()) after = Json::object();
    }
    /// O valor da coluna depois de gravar.
    const Json& value(const std::string& column) const {
        for (auto& [k, v] : after.members())
            if (k == column) return v;
        return before[column];
    }
};

/// Os parâmetros de um pedido, já conferidos: o pedido tipado gerado lê daqui.
class ApiValues {
public:
    ApiValues(ApiContext& ctx, const Json& values) : values(values), ctx_(&ctx) {}
    const Json& values;

    bool has(const std::string& name) const { return !values[name].is_null(); }
    std::string text(const std::string& name) const { return values[name].str(); }
    long long integer(const std::string& name) const { return values[name].integer(); }
    double number(const std::string& name) const { return values[name].number(); }
    bool boolean(const std::string& name) const { return values[name].boolean(); }
    /// Um dia, como `2026-02-28`.
    std::string date(const std::string& name) const { return values[name].str().substr(0, 10); }
    Json list(const std::string& name) const { return values[name]; }
    Json object(const std::string& name) const { return values[name]; }
    std::vector<ApiFile> files(const std::string& name) const {
        std::vector<ApiFile> out;
        for (const Json& f : values[name].items()) out.emplace_back(*ctx_, name, static_cast<long long>(out.size()), f);
        return out;
    }
    ApiFile file(const std::string& name) const { return files(name).at(0); }
    /// Os campos de um objeto, para o tipo gerado dele (vazio: não veio).
    ApiValues fields(const std::string& name) const { return ApiValues(*ctx_, values[name]); }
    /// Os campos de cada objeto de uma lista (vazia: não veio).
    std::vector<ApiValues> fields_list(const std::string& name) const {
        std::vector<ApiValues> out;
        for (const Json& item : values[name].items()) out.emplace_back(*ctx_, item);
        return out;
    }

    template <class T>
    std::optional<T> optional(const std::string& name, T (ApiValues::*read)(const std::string&) const) const {
        if (!has(name)) return std::nullopt;
        return (this->*read)(name);
    }

private:
    ApiContext* ctx_;
};

/// Os pedidos da API: cada um numa thread, sem passar pela fila dos eventos.
class ApiCalls : public std::enable_shared_from_this<ApiCalls> {
public:
    using Handler = std::function<Json(ApiContext&, const Json&)>;
    explicit ApiCalls(std::function<void(const Json&)> write) : write_(std::move(write)) {}

    void on(const std::string& name, Handler handler) {
        std::lock_guard<std::mutex> lock(mutex_);
        handlers_[name] = std::move(handler);
    }

    /// `true`: a mensagem era da API.
    bool receive(const Json& message) {
        const std::string kind = message["event"].str();
        if (kind != "api" && kind != "api_answer") return false;
        const long long api = message["api"].integer();
        if (kind == "api_answer") {
            std::shared_ptr<ApiContext> waiting;
            {
                std::lock_guard<std::mutex> lock(mutex_);
                auto it = calls_.find(api);
                if (it != calls_.end()) waiting = it->second;
            }
            if (waiting) waiting->answer(message);
            return true;
        }
        auto self = shared_from_this();
        auto ctx = std::make_shared<ApiContext>([self](const Json& m) { self->write(m); }, api, message["context"]);
        Handler handler;
        {
            std::lock_guard<std::mutex> lock(mutex_);
            calls_[api] = ctx;
            auto it = handlers_.find(message["handler"].str());
            if (it != handlers_.end()) handler = it->second;
        }
        std::thread([self, ctx, handler = std::move(handler), message, api] { self->run(*ctx, handler, message, api); }).detach();
        return true;
    }

    /// A tela saiu: quem espera uma resposta desiste, e nada mais é escrito.
    void close() {
        {
            std::lock_guard<std::mutex> lock(writing_);
            closed_ = true;
        }
        std::lock_guard<std::mutex> lock(mutex_);
        for (auto& [_, ctx] : calls_) ctx->answer(Json::object({{"error", ApiError(503, "", "o servidor fechou").to_json()}}));
    }

private:
    void write(const Json& m) {
        std::lock_guard<std::mutex> lock(writing_);
        if (!closed_) write_(m);
    }

    void run(ApiContext& ctx, const Handler& handler, const Json& message, long long api) {
        Json reply;
        const std::string name = message["handler"].str();
        auto failed = [&](const std::string& what) { return Json::object({{"error", ApiError(500, "", name + ": " + what).to_json()}}); };
        try {
            if (!handler) throw ApiError(501, "Rota ainda não implementada", "a função " + name + " não existe no código");
            reply = handler(ctx, message);
        } catch (const ApiError& e) {
            reply = Json::object({{"error", e.to_json()}});
        } catch (const std::exception& e) {
            reply = failed(e.what());
        } catch (...) {
            reply = failed("uma exceção que não é std::exception");
        }
        {
            std::lock_guard<std::mutex> lock(mutex_);
            calls_.erase(api);
        }
        reply.set("cmd", "api_reply");
        reply.set("api", Json(api));
        write(reply);
    }

    std::function<void(const Json&)> write_;
    std::mutex mutex_, writing_;
    bool closed_ = false;
    std::map<std::string, Handler> handlers_;
    std::map<long long, std::shared_ptr<ApiContext>> calls_;
};

inline Aylis::~Aylis() {
    if (api_) api_->close();
}

inline void Aylis::on_api(const std::string& name, std::function<Json(ApiContext&, const Json&)> handler) {
    if (!api_) {
        api_ = std::make_shared<ApiCalls>([this](const Json& m) { write(m); });
        inbox_ = std::make_shared<Inbox>();
        // Uma thread lê a entrada, entrega os pedidos e deixa o resto na caixa do loop: um evento
        // demorado não segura a API.
        std::thread([api = api_, inbox = inbox_] {
            std::string line;
            while (read_line(line)) {
                if (!line.empty() && line.back() == '\r') line.pop_back();
                if (line.empty()) continue;
                Json message = Json::parse(line);
                if (api->receive(message)) continue;
                {
                    std::lock_guard<std::mutex> lock(inbox->mutex);
                    inbox->messages.push_back(std::move(message));
                }
                inbox->wake.notify_one();
            }
            api->close();
            {
                std::lock_guard<std::mutex> lock(inbox->mutex);
                inbox->ended = true;
            }
            inbox->wake.notify_one();
        }).detach();
    }
    api_->on(name, std::move(handler));
}

inline void Aylis::on_api_route(const std::string& name, std::function<ApiResponse(const ApiValues&, ApiContext&)> handler) {
    on_api(name, [handler = std::move(handler)](ApiContext& ctx, const Json& m) { return handler(ApiValues(ctx, m["request"]), ctx).to_json(); });
}

inline void Aylis::on_api_socket(const std::string& name, std::function<void(const ApiValues&, ApiSocket&, ApiContext&)> handler) {
    on_api(name, [handler = std::move(handler)](ApiContext& ctx, const Json& m) {
        ApiSocket socket(ctx, m["socket"]);
        handler(ApiValues(ctx, m["request"]), socket, ctx);
        return Json::object();
    });
}

inline void Aylis::on_api_message(const std::string& name, std::function<void(const ApiValues&, const ApiMessage&, ApiSocket&, ApiContext&)> handler) {
    on_api(name, [handler = std::move(handler)](ApiContext& ctx, const Json& m) {
        const Json& body = m["message"];
        ApiSocket socket(ctx, m["socket"]);
        handler(ApiValues(ctx, m["request"]), body["text"].is_null() ? ApiMessage::bytes(api_from_base64(body["base64"].str())) : ApiMessage(body["text"].str()), socket, ctx);
        return Json::object();
    });
}

inline void Aylis::on_api_auth(const std::string& name, std::function<ApiUser(const ApiCredentials&, ApiContext&)> handler) {
    on_api(name, [handler = std::move(handler)](ApiContext& ctx, const Json& m) {
        const Json& c = m["credentials"];
        const ApiCredentials credentials{c["kind"].str(), ApiUser::from(c["user"]), c["provider"].str(), c["key"].str(), c["name"].str(), c["password"].str()};
        return Json::object({{"user", handler(credentials, ctx).to_json()}});
    });
}

inline void Aylis::on_api_task(const std::string& name, std::function<void(ApiContext&)> handler) {
    on_api(name, [handler = std::move(handler)](ApiContext& ctx, const Json&) {
        handler(ctx);
        return Json::object();
    });
}

inline void Aylis::on_api_table(const std::string& name, std::function<void(ApiChange&, ApiContext&)> handler) {
    on_api(name, [handler = std::move(handler)](ApiContext& ctx, const Json& m) {
        ApiChange change(m["change"]);
        handler(change, ctx);
        return Json::object({{"new", change.after}});
    });
}

inline void Aylis::api_send(const std::string& group, const ApiMessage& message) { send("api_send", {{"group", group}, {"message", message.to_json()}}); }
inline void Aylis::api_send_user(const std::string& user, const ApiMessage& message) { send("api_send", {{"user", user}, {"message", message.to_json()}}); }

}  // namespace aylis
