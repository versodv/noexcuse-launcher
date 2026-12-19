#pragma once
// Minimal RFC 8259 JSON parser & serializer for NoExcuse Launcher (zero external dependencies)
#include <string>
#include <vector>
#include <map>
#include <cstdint>
#include <cstdlib>
#include <cmath>
#include <cstdio>

namespace jmini {

enum class Type { Null, Bool, Number, String, Array, Object };

struct Value {
    Type type = Type::Null;
    bool b = false;
    double num = 0.0;
    std::string str;
    std::vector<Value> arr;
    std::map<std::string, Value> obj;

    static Value makeNull() { return Value{}; }
    static Value makeBool(bool v) { Value x; x.type = Type::Bool; x.b = v; return x; }
    static Value makeNum(double v) { Value x; x.type = Type::Number; x.num = v; return x; }
    static Value makeInt(int64_t v) { Value x; x.type = Type::Number; x.num = (double)v; return x; }
    static Value makeStr(std::string v) { Value x; x.type = Type::String; x.str = std::move(v); return x; }
    static Value makeArr() { Value x; x.type = Type::Array; return x; }
    static Value makeObj() { Value x; x.type = Type::Object; return x; }

    bool isNull() const { return type == Type::Null; }
    bool isBool() const { return type == Type::Bool; }
    bool isNum()  const { return type == Type::Number; }
    bool isStr()  const { return type == Type::String; }
    bool isArr()  const { return type == Type::Array; }
    bool isObj()  const { return type == Type::Object; }

    const Value* get(const std::string& k) const {
        if (type != Type::Object) return nullptr;
        auto it = obj.find(k);
        return (it != obj.end()) ? &it->second : nullptr;
    }
    std::string getStr(const std::string& k, const std::string& def = "") const {
        auto* p = get(k);
        return (p && p->isStr()) ? p->str : def;
    }
    bool getBool(const std::string& k, bool def = false) const {
        auto* p = get(k);
        return (p && p->isBool()) ? p->b : def;
    }
    double getNum(const std::string& k, double def = 0.0) const {
        auto* p = get(k);
        return (p && p->isNum()) ? p->num : def;
    }
    int getInt(const std::string& k, int def = 0) const {
        auto* p = get(k);
        return (p && p->isNum()) ? (int)llround(p->num) : def;
    }
    Value& operator[](const std::string& k) {
        if (type != Type::Object) { type = Type::Object; }
        return obj[k];
    }
    void push(Value v) {
        if (type != Type::Array) { type = Type::Array; }
        arr.push_back(std::move(v));
    }
};

inline std::string escape(const std::string& s) {
    std::string out;
    out.reserve(s.size() + 8);
    for (unsigned char c : s) {
        switch (c) {
            case '"':  out += "\\\""; break;
            case '\\': out += "\\\\"; break;
            case '\b': out += "\\b";  break;
            case '\f': out += "\\f";  break;
            case '\n': out += "\\n";  break;
            case '\r': out += "\\r";  break;
            case '\t': out += "\\t";  break;
            default:
                if (c < 0x20) {
                    char buf[8];
                    snprintf(buf, sizeof(buf), "\\u%04x", (unsigned)c);
                    out += buf;
                } else {
                    out.push_back((char)c);
                }
        }
    }
    return out;
}

inline void dumpImpl(const Value& v, std::string& out, bool pretty, int indent) {
    auto nl = [&](int lvl) {
        if (!pretty) return;
        out.push_back('\n');
        for (int i = 0; i < lvl * 2; ++i) out.push_back(' ');
    };
    switch (v.type) {
        case Type::Null: out += "null"; break;
        case Type::Bool: out += v.b ? "true" : "false"; break;
        case Type::Number: {
            if (!std::isfinite(v.num)) { out += "0"; break; }
            double iv;
            if (modf(v.num, &iv) == 0.0 && fabs(v.num) < 9e15) {
                char buf[32]; snprintf(buf, sizeof(buf), "%lld", (long long)iv);
                out += buf;
            } else {
                char buf[48]; snprintf(buf, sizeof(buf), "%.6g", v.num);
                out += buf;
            }
            break;
        }
        case Type::String:
            out.push_back('"'); out += escape(v.str); out.push_back('"');
            break;
        case Type::Array:
            if (v.arr.empty()) { out += "[]"; break; }
            out.push_back('[');
            for (size_t i = 0; i < v.arr.size(); ++i) {
                if (i > 0) out.push_back(',');
                nl(indent + 1);
                dumpImpl(v.arr[i], out, pretty, indent + 1);
            }
            nl(indent);
            out.push_back(']');
            break;
        case Type::Object:
            if (v.obj.empty()) { out += "{}"; break; }
            out.push_back('{');
            size_t i = 0;
            for (const auto& kv : v.obj) {
                if (i++ > 0) out.push_back(',');
                nl(indent + 1);
                out.push_back('"'); out += escape(kv.first); out += pretty ? "\": " : "\":";
                dumpImpl(kv.second, out, pretty, indent + 1);
            }
            nl(indent);
            out.push_back('}');
            break;
    }
}

inline std::string dump(const Value& v, bool pretty = false) {
    std::string out;
    out.reserve(256);
    dumpImpl(v, out, pretty, 0);
    return out;
}

class Parser {
public:
    explicit Parser(const std::string& s) : m_s(s), m_p(0) {}
    bool parse(Value& out) {
        skipWs();
        if (!parseVal(out, 0)) return false;
        skipWs();
        return true;
    }
private:
    const std::string& m_s;
    size_t m_p;
    void skipWs() {
        while (m_p < m_s.size()) {
            char c = m_s[m_p];
            if (c == ' ' || c == '\t' || c == '\r' || c == '\n') ++m_p;
            else break;
        }
    }
    static void appendUtf8(std::string& out, uint32_t cp) {
        if (cp <= 0x7F) out.push_back((char)cp);
        else if (cp <= 0x7FF) {
            out.push_back((char)(0xC0 | (cp >> 6)));
            out.push_back((char)(0x80 | (cp & 0x3F)));
        } else if (cp <= 0xFFFF) {
            out.push_back((char)(0xE0 | (cp >> 12)));
            out.push_back((char)(0x80 | ((cp >> 6) & 0x3F)));
            out.push_back((char)(0x80 | (cp & 0x3F)));
        } else if (cp <= 0x10FFFF) {
            out.push_back((char)(0xF0 | (cp >> 18)));
            out.push_back((char)(0x80 | ((cp >> 12) & 0x3F)));
            out.push_back((char)(0x80 | ((cp >> 6) & 0x3F)));
            out.push_back((char)(0x80 | (cp & 0x3F)));
        }
    }
    bool parseHex4(uint32_t& out) {
        if (m_p + 4 > m_s.size()) return false;
        out = 0;
        for (int i = 0; i < 4; ++i) {
            char c = m_s[m_p++];
            out <<= 4;
            if (c >= '0' && c <= '9') out |= (uint32_t)(c - '0');
            else if (c >= 'a' && c <= 'f') out |= (uint32_t)(c - 'a' + 10);
            else if (c >= 'A' && c <= 'F') out |= (uint32_t)(c - 'A' + 10);
            else return false;
        }
        return true;
    }
    bool parseStr(std::string& out) {
        if (m_p >= m_s.size() || m_s[m_p] != '"') return false;
        ++m_p;
        out.clear();
        while (m_p < m_s.size()) {
            char c = m_s[m_p++];
            if (c == '"') return true;
            if (c == '\\') {
                if (m_p >= m_s.size()) return false;
                char e = m_s[m_p++];
                switch (e) {
                    case '"':  out.push_back('"'); break;
                    case '\\': out.push_back('\\'); break;
                    case '/':  out.push_back('/'); break;
                    case 'b':  out.push_back('\b'); break;
                    case 'f':  out.push_back('\f'); break;
                    case 'n':  out.push_back('\n'); break;
                    case 'r':  out.push_back('\r'); break;
                    case 't':  out.push_back('\t'); break;
                    case 'u': {
                        uint32_t cp = 0;
                        if (!parseHex4(cp)) return false;
                        if (cp >= 0xD800 && cp <= 0xDBFF && m_p + 6 <= m_s.size() && m_s[m_p] == '\\' && m_s[m_p + 1] == 'u') {
                            size_t save = m_p;
                            m_p += 2;
                            uint32_t lo = 0;
                            if (parseHex4(lo) && lo >= 0xDC00 && lo <= 0xDFFF) {
                                cp = 0x10000 + (((cp - 0xD800) << 10) | (lo - 0xDC00));
                            } else {
                                m_p = save;
                            }
                        }
                        appendUtf8(out, cp);
                        break;
                    }
                    default: out.push_back(e); break;
                }
            } else {
                out.push_back(c);
            }
        }
        return false;
    }
    bool parseVal(Value& out, int depth) {
        if (depth > 64) return false;
        skipWs();
        if (m_p >= m_s.size()) return false;
        char c = m_s[m_p];
        if (c == '{') {
            ++m_p;
            out = Value::makeObj();
            skipWs();
            if (m_p < m_s.size() && m_s[m_p] == '}') { ++m_p; return true; }
            for (;;) {
                skipWs();
                std::string k;
                if (!parseStr(k)) return false;
                skipWs();
                if (m_p >= m_s.size() || m_s[m_p++] != ':') return false;
                Value v;
                if (!parseVal(v, depth + 1)) return false;
                out.obj[std::move(k)] = std::move(v);
                skipWs();
                if (m_p >= m_s.size()) return false;
                if (m_s[m_p] == ',') { ++m_p; continue; }
                if (m_s[m_p] == '}') { ++m_p; return true; }
                return false;
            }
        }
        if (c == '[') {
            ++m_p;
            out = Value::makeArr();
            skipWs();
            if (m_p < m_s.size() && m_s[m_p] == ']') { ++m_p; return true; }
            for (;;) {
                Value v;
                if (!parseVal(v, depth + 1)) return false;
                out.arr.push_back(std::move(v));
                skipWs();
                if (m_p >= m_s.size()) return false;
                if (m_s[m_p] == ',') { ++m_p; continue; }
                if (m_s[m_p] == ']') { ++m_p; return true; }
                return false;
            }
        }
        if (c == '"') {
            out = Value::makeStr("");
            return parseStr(out.str);
        }
        if (m_s.compare(m_p, 4, "true") == 0)  { m_p += 4; out = Value::makeBool(true); return true; }
        if (m_s.compare(m_p, 5, "false") == 0) { m_p += 5; out = Value::makeBool(false); return true; }
        if (m_s.compare(m_p, 4, "null") == 0)  { m_p += 4; out = Value::makeNull(); return true; }
        if (c == '-' || (c >= '0' && c <= '9')) {
            const char* st = m_s.c_str() + m_p;
            char* endp = nullptr;
            double v = strtod(st, &endp);
            if (endp == st) return false;
            m_p += (size_t)(endp - st);
            out = Value::makeNum(v);
            return true;
        }
        return false;
    }
};

inline bool parse(const std::string& s, Value& out) {
    Parser p(s);
    return p.parse(out);
}

} // namespace jmini
