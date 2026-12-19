#pragma once
#ifndef _WIN32_WINNT
#define _WIN32_WINNT 0x0A00
#endif
#include <windows.h>
#include <winhttp.h>
#include <bcrypt.h>
#include <shellapi.h>
#include <shlobj.h>
#include <commdlg.h>
#include <string>
#include <vector>
#include <algorithm>
#include <functional>
#include <fstream>
#include <sstream>
#include <cctype>
#include <cstring>
#include <cstdio>
#include <filesystem>
#include <mutex>

namespace fs = std::filesystem;

namespace wutil {

inline std::wstring utf8ToWide(const std::string& s) {
    if (s.empty()) return L"";
    int n = MultiByteToWideChar(CP_UTF8, 0, s.data(), (int)s.size(), nullptr, 0);
    if (n <= 0) return L"";
    std::wstring out((size_t)n, L'\0');
    MultiByteToWideChar(CP_UTF8, 0, s.data(), (int)s.size(), out.data(), n);
    return out;
}

inline std::string wideToUtf8(const std::wstring& w) {
    if (w.empty()) return "";
    int n = WideCharToMultiByte(CP_UTF8, 0, w.data(), (int)w.size(), nullptr, 0, nullptr, nullptr);
    if (n <= 0) return "";
    std::string out((size_t)n, '\0');
    WideCharToMultiByte(CP_UTF8, 0, w.data(), (int)w.size(), out.data(), n, nullptr, nullptr);
    return out;
}

inline std::string toLower(std::string s) {
    std::transform(s.begin(), s.end(), s.begin(), [](unsigned char c) { return (char)std::tolower(c); });
    return s;
}

inline std::wstring toLowerW(std::wstring s) {
    std::transform(s.begin(), s.end(), s.begin(), [](wchar_t c) { return (wchar_t)towlower(c); });
    return s;
}

inline std::string trim(const std::string& s) {
    size_t a = 0, b = s.size();
    while (a < b && (unsigned char)s[a] <= ' ') ++a;
    while (b > a && (unsigned char)s[b - 1] <= ' ') --b;
    return s.substr(a, b - a);
}

inline std::string urlEncode(const std::string& s) {
    static const char* hex = "0123456789ABCDEF";
    std::string out;
    out.reserve(s.size() * 2);
    for (unsigned char c : s) {
        if ((c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') ||
            c == '-' || c == '_' || c == '.' || c == '~') {
            out.push_back((char)c);
        } else if (c == ' ') {
            out += "%20";
        } else {
            out.push_back('%');
            out.push_back(hex[c >> 4]);
            out.push_back(hex[c & 15]);
        }
    }
    return out;
}

inline std::wstring psSingleQuote(const std::wstring& s) {
    std::wstring out;
    out.reserve(s.size() + 8);
    out.push_back(L'\'');
    for (wchar_t c : s) {
        if (c == L'\'') out += L"''";
        else out.push_back(c);
    }
    out.push_back(L'\'');
    return out;
}

inline bool runElevatedPowerShellCommand(const std::wstring& psCommand, DWORD timeoutMs = 600000, DWORD* outExitCode = nullptr) {
    if (outExitCode) *outExitCode = 1;
    std::wstring escapedCmd;
    escapedCmd.reserve(psCommand.size() + 16);
    for (wchar_t c : psCommand) {
        if (c == L'"') escapedCmd += L"\\\"";
        else escapedCmd.push_back(c);
    }
    std::wstring args = L"-NoProfile -ExecutionPolicy Bypass -Command \"" + escapedCmd + L"\"";
    SHELLEXECUTEINFOW sei{};
    sei.cbSize = sizeof(sei);
    sei.fMask = SEE_MASK_NOCLOSEPROCESS;
    sei.lpVerb = L"runas";
    sei.lpFile = L"powershell.exe";
    sei.lpParameters = args.c_str();
    sei.nShow = SW_SHOW;
    if (!ShellExecuteExW(&sei) || !sei.hProcess) {
        return false;
    }
    DWORD waitRc = WaitForSingleObject(sei.hProcess, timeoutMs);
    if (waitRc != WAIT_OBJECT_0) {
        CloseHandle(sei.hProcess);
        return false;
    }
    DWORD ec = 1;
    GetExitCodeProcess(sei.hProcess, &ec);
    CloseHandle(sei.hProcess);
    if (outExitCode) *outExitCode = ec;
    return true;
}

inline std::string normalizeSlashes(std::string p) {
    for (char& c : p) if (c == '/') c = '\\';
    while (p.size() > 3 && p.back() == '\\') p.pop_back();
    return p;
}

// Strict user-mandated exclusion rule: NEVER access D:\yedek or D:\belgeler (case-insensitive)
inline bool isExcludedPath(const std::wstring& path) {
    std::wstring lp = toLowerW(path);
    for (auto& c : lp) if (c == L'/') c = L'\\';
    auto checkRoot = [&](const std::wstring& prefix) {
        if (lp.size() >= prefix.size() && lp.compare(0, prefix.size(), prefix) == 0) {
            if (lp.size() == prefix.size() || lp[prefix.size()] == L'\\') return true;
        }
        return false;
    };
    return checkRoot(L"d:\\yedek") || checkRoot(L"d:\\belgeler") ||
           checkRoot(L"\\\\?\\d:\\yedek") || checkRoot(L"\\\\?\\d:\\belgeler");
}

inline bool isExcludedPathUtf8(const std::string& path) {
    return isExcludedPath(utf8ToWide(path));
}

inline std::wstring getLocalAppData() {
    wchar_t buf[MAX_PATH] = {};
    DWORD n = GetEnvironmentVariableW(L"LOCALAPPDATA", buf, MAX_PATH);
    return (n > 0) ? std::wstring(buf) : L"";
}

inline std::string readTextFile(const std::wstring& path) {
    if (isExcludedPath(path)) return "";
    std::ifstream f(fs::path(path), std::ios::binary);
    if (!f) return "";
    std::ostringstream ss;
    ss << f.rdbuf();
    return ss.str();
}

inline bool writeTextFile(const std::wstring& path, const std::string& content) {
    if (isExcludedPath(path)) return false;
    std::error_code ec;
    fs::create_directories(fs::path(path).parent_path(), ec);
    std::ofstream f(fs::path(path), std::ios::binary | std::ios::trunc);
    if (!f) return false;
    f.write(content.data(), (std::streamsize)content.size());
    return f.good();
}

inline bool readBinaryFile(const std::wstring& path, std::vector<uint8_t>& out) {
    if (isExcludedPath(path)) return false;
    std::ifstream f(fs::path(path), std::ios::binary | std::ios::ate);
    if (!f) return false;
    auto sz = f.tellg();
    if (sz < 0) return false;
    out.resize((size_t)sz);
    f.seekg(0, std::ios::beg);
    if (sz > 0) f.read((char*)out.data(), sz);
    return f.good() || f.eof();
}

inline bool writeBinaryFile(const std::wstring& path, const std::vector<uint8_t>& data) {
    if (isExcludedPath(path)) return false;
    std::error_code ec;
    fs::create_directories(fs::path(path).parent_path(), ec);
    std::ofstream f(fs::path(path), std::ios::binary | std::ios::trunc);
    if (!f) return false;
    if (!data.empty()) f.write((const char*)data.data(), (std::streamsize)data.size());
    return f.good();
}

inline std::string sha256HexFile(const std::wstring& path) {
    if (isExcludedPath(path)) return "";
    HANDLE hFile = CreateFileW(path.c_str(), GENERIC_READ, FILE_SHARE_READ, nullptr, OPEN_EXISTING, FILE_FLAG_SEQUENTIAL_SCAN, nullptr);
    if (hFile == INVALID_HANDLE_VALUE) return "";

    BCRYPT_ALG_HANDLE hAlg = nullptr;
    BCRYPT_HASH_HANDLE hHash = nullptr;
    std::string hex;
    if (BCryptOpenAlgorithmProvider(&hAlg, BCRYPT_SHA256_ALGORITHM, nullptr, 0) == 0) {
        if (BCryptCreateHash(hAlg, &hHash, nullptr, 0, nullptr, 0, 0) == 0) {
            std::vector<uint8_t> buf(1 << 16);
            DWORD br = 0;
            bool ok = true;
            while (ReadFile(hFile, buf.data(), (DWORD)buf.size(), &br, nullptr) && br > 0) {
                if (BCryptHashData(hHash, buf.data(), br, 0) != 0) { ok = false; break; }
            }
            if (ok) {
                uint8_t digest[32] = {};
                if (BCryptFinishHash(hHash, digest, 32, 0) == 0) {
                    static const char* hd = "0123456789abcdef";
                    hex.resize(64);
                    for (int i = 0; i < 32; ++i) {
                        hex[i * 2]     = hd[digest[i] >> 4];
                        hex[i * 2 + 1] = hd[digest[i] & 15];
                    }
                }
            }
            BCryptDestroyHash(hHash);
        }
        BCryptCloseAlgorithmProvider(hAlg, 0);
    }
    CloseHandle(hFile);
    return hex;
}

inline std::string fnv1a64Hex(const std::string& s) {
    uint64_t h = 14695981039346656037ULL;
    for (unsigned char c : s) { h ^= c; h *= 1099511628211ULL; }
    char buf[20];
    snprintf(buf, sizeof(buf), "%016llx", (unsigned long long)h);
    return buf;
}

inline std::vector<int> parseSemVer(const std::string& s) {
    std::vector<int> parts;
    size_t i = 0;
    while (i < s.size() && !std::isdigit((unsigned char)s[i])) ++i;
    while (i < s.size()) {
        int val = 0;
        bool hasDigit = false;
        while (i < s.size() && std::isdigit((unsigned char)s[i])) {
            val = val * 10 + (s[i] - '0');
            hasDigit = true;
            ++i;
        }
        if (hasDigit) parts.push_back(val);
        if (i < s.size() && s[i] == '.') ++i;
        else break;
    }
    return parts;
}

inline int compareSemVer(const std::string& a, const std::string& b) {
    auto pa = parseSemVer(a), pb = parseSemVer(b);
    size_t n = std::max(pa.size(), pb.size());
    for (size_t i = 0; i < n; ++i) {
        int va = (i < pa.size()) ? pa[i] : 0;
        int vb = (i < pb.size()) ? pb[i] : 0;
        if (va < vb) return -1;
        if (va > vb) return 1;
    }
    return 0;
}

struct PeVersionInfo {
    std::string productName;
    std::string productVersion;
    std::string fileVersion;
    std::string fileDescription;
};

inline PeVersionInfo readPeVersion(const std::wstring& path) {
    PeVersionInfo vi;
    if (isExcludedPath(path)) return vi;
    DWORD dummy = 0;
    DWORD sz = GetFileVersionInfoSizeW(path.c_str(), &dummy);
    if (sz == 0) return vi;
    std::vector<uint8_t> buf(sz);
    if (!GetFileVersionInfoW(path.c_str(), 0, sz, buf.data())) return vi;

    auto queryStr = [&](const wchar_t* sub, const wchar_t* key) -> std::string {
        std::wstring q = std::wstring(L"\\StringFileInfo\\") + sub + L"\\" + key;
        wchar_t* val = nullptr;
        UINT len = 0;
        if (VerQueryValueW(buf.data(), q.c_str(), (LPVOID*)&val, &len) && val && len > 0) {
            return trim(wideToUtf8(std::wstring(val)));
        }
        return "";
    };

    const wchar_t* langs[] = { L"040904b0", L"040904e4", L"000004b0" };
    struct LangCp { WORD lang; WORD cp; };
    LangCp* trans = nullptr;
    UINT transLen = 0;
    std::wstring dynLang;
    if (VerQueryValueW(buf.data(), L"\\VarFileInfo\\Translation", (LPVOID*)&trans, &transLen) && trans && transLen >= 4) {
        wchar_t lb[16];
        swprintf(lb, 16, L"%04x%04x", trans[0].lang, trans[0].cp);
        dynLang = lb;
    }
    auto tryAll = [&](const wchar_t* key) -> std::string {
        if (!dynLang.empty()) {
            std::string r = queryStr(dynLang.c_str(), key);
            if (!r.empty()) return r;
        }
        for (const wchar_t* l : langs) {
            std::string r = queryStr(l, key);
            if (!r.empty()) return r;
        }
        return "";
    };
    vi.productName     = tryAll(L"ProductName");
    vi.productVersion  = tryAll(L"ProductVersion");
    vi.fileVersion     = tryAll(L"FileVersion");
    vi.fileDescription = tryAll(L"FileDescription");
    return vi;
}

inline bool peCheckExports(const std::wstring& path, const std::vector<std::string>& names, bool matchAll) {
    if (names.empty() || isExcludedPath(path)) return false;
    HANDLE hFile = CreateFileW(path.c_str(), GENERIC_READ, FILE_SHARE_READ, nullptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr);
    if (hFile == INVALID_HANDLE_VALUE) return false;

    LARGE_INTEGER liSize{};
    if (!GetFileSizeEx(hFile, &liSize) || liSize.QuadPart < (LONGLONG)sizeof(IMAGE_DOS_HEADER)) {
        CloseHandle(hFile);
        return false;
    }
    const uint64_t fileSize = (uint64_t)liSize.QuadPart;
    HANDLE hMap = CreateFileMappingW(hFile, nullptr, PAGE_READONLY, 0, 0, nullptr);
    if (!hMap) {
        CloseHandle(hFile);
        return false;
    }
    const uint8_t* base = static_cast<const uint8_t*>(MapViewOfFile(hMap, FILE_MAP_READ, 0, 0, 0));
    if (!base) {
        CloseHandle(hMap);
        CloseHandle(hFile);
        return false;
    }

    auto cleanup = [&]() {
        UnmapViewOfFile(base);
        CloseHandle(hMap);
        CloseHandle(hFile);
    };

    auto inBounds = [&](uint64_t off, uint64_t len) -> bool {
        return off <= fileSize && len <= fileSize - off;
    };

    const auto* dos = reinterpret_cast<const IMAGE_DOS_HEADER*>(base);
    if (dos->e_magic != IMAGE_DOS_SIGNATURE || dos->e_lfanew < 0) {
        cleanup();
        return false;
    }
    const uint64_t ntOff = (uint64_t)dos->e_lfanew;
    if (!inBounds(ntOff, sizeof(DWORD) + sizeof(IMAGE_FILE_HEADER) + sizeof(WORD))) {
        cleanup();
        return false;
    }
    DWORD ntSig = 0;
    memcpy(&ntSig, base + ntOff, sizeof(DWORD));
    if (ntSig != IMAGE_NT_SIGNATURE) {
        cleanup();
        return false;
    }

    const auto* fh = reinterpret_cast<const IMAGE_FILE_HEADER*>(base + ntOff + sizeof(DWORD));
    const uint64_t optOff = ntOff + sizeof(DWORD) + sizeof(IMAGE_FILE_HEADER);
    WORD optMagic = 0;
    memcpy(&optMagic, base + optOff, sizeof(WORD));

    DWORD expRva = 0, expSize = 0;
    if (optMagic == IMAGE_NT_OPTIONAL_HDR64_MAGIC) {
        if (!inBounds(optOff, sizeof(IMAGE_OPTIONAL_HEADER64))) { cleanup(); return false; }
        const auto* oh64 = reinterpret_cast<const IMAGE_OPTIONAL_HEADER64*>(base + optOff);
        if (oh64->NumberOfRvaAndSizes <= IMAGE_DIRECTORY_ENTRY_EXPORT) { cleanup(); return false; }
        expRva = oh64->DataDirectory[IMAGE_DIRECTORY_ENTRY_EXPORT].VirtualAddress;
        expSize = oh64->DataDirectory[IMAGE_DIRECTORY_ENTRY_EXPORT].Size;
    } else if (optMagic == IMAGE_NT_OPTIONAL_HDR32_MAGIC) {
        if (!inBounds(optOff, sizeof(IMAGE_OPTIONAL_HEADER32))) { cleanup(); return false; }
        const auto* oh32 = reinterpret_cast<const IMAGE_OPTIONAL_HEADER32*>(base + optOff);
        if (oh32->NumberOfRvaAndSizes <= IMAGE_DIRECTORY_ENTRY_EXPORT) { cleanup(); return false; }
        expRva = oh32->DataDirectory[IMAGE_DIRECTORY_ENTRY_EXPORT].VirtualAddress;
        expSize = oh32->DataDirectory[IMAGE_DIRECTORY_ENTRY_EXPORT].Size;
    } else {
        cleanup();
        return false;
    }

    if (expRva == 0 || expSize < sizeof(IMAGE_EXPORT_DIRECTORY)) {
        cleanup();
        return false;
    }

    const uint64_t secOff = optOff + fh->SizeOfOptionalHeader;
    const uint32_t numSec = fh->NumberOfSections;
    if (!inBounds(secOff, (uint64_t)numSec * sizeof(IMAGE_SECTION_HEADER))) {
        cleanup();
        return false;
    }
    const auto* secs = reinterpret_cast<const IMAGE_SECTION_HEADER*>(base + secOff);

    auto rvaToOffset = [&](uint32_t rva, uint64_t& outOff) -> bool {
        for (uint32_t i = 0; i < numSec; ++i) {
            uint32_t va = secs[i].VirtualAddress;
            uint32_t span = std::max(secs[i].Misc.VirtualSize, secs[i].SizeOfRawData);
            if (rva >= va && (uint64_t)(rva - va) < (uint64_t)span) {
                uint64_t delta = (uint64_t)(rva - va);
                if (delta >= secs[i].SizeOfRawData) return false;
                uint64_t off = (uint64_t)secs[i].PointerToRawData + delta;
                if (off >= fileSize) return false;
                outOff = off;
                return true;
            }
        }
        return false;
    };

    uint64_t expOff = 0;
    if (!rvaToOffset(expRva, expOff) || !inBounds(expOff, sizeof(IMAGE_EXPORT_DIRECTORY))) {
        cleanup();
        return false;
    }
    const auto* expDir = reinterpret_cast<const IMAGE_EXPORT_DIRECTORY*>(base + expOff);
    const uint32_t numNames = std::min<uint32_t>(expDir->NumberOfNames, 65536u);
    if (numNames == 0 || expDir->AddressOfNames == 0) {
        cleanup();
        return false;
    }

    uint64_t namesOff = 0;
    if (!rvaToOffset(expDir->AddressOfNames, namesOff) || !inBounds(namesOff, (uint64_t)numNames * sizeof(DWORD))) {
        cleanup();
        return false;
    }
    const auto* nameRvas = reinterpret_cast<const DWORD*>(base + namesOff);

    std::vector<bool> found(names.size(), false);
    size_t foundCount = 0;
    for (uint32_t i = 0; i < numNames; ++i) {
        uint64_t strOff = 0;
        if (!rvaToOffset(nameRvas[i], strOff)) continue;
        const char* p = reinterpret_cast<const char*>(base + strOff);
        uint64_t maxLen = std::min<uint64_t>(fileSize - strOff, 256u);
        size_t len = 0;
        while (len < maxLen && p[len] != '\0') ++len;
        if (len == 0 || len == maxLen) continue;
        for (size_t k = 0; k < names.size(); ++k) {
            if (!found[k] && names[k].size() == len && memcmp(p, names[k].data(), len) == 0) {
                found[k] = true;
                ++foundCount;
                if (!matchAll) { cleanup(); return true; }
                if (foundCount == names.size()) { cleanup(); return true; }
            }
        }
    }

    cleanup();
    return matchAll ? (foundCount == names.size()) : (foundCount > 0);
}

inline bool peContainsExports(const std::wstring& path, const std::vector<std::string>& names) {
    return peCheckExports(path, names, true);
}

inline bool peHasAnyExport(const std::wstring& path, const std::vector<std::string>& names) {
    return peCheckExports(path, names, false);
}

inline bool httpGet(const std::string& urlUtf8, std::vector<uint8_t>& outBody, int* outStatus = nullptr,
                    const std::wstring& outFilePath = L"", int timeoutMs = 20000,
                    const std::function<void(uint64_t, uint64_t)>& onProgress = nullptr) {
    outBody.clear();
    if (outStatus) *outStatus = 0;
    std::wstring wurl = utf8ToWide(urlUtf8);

    URL_COMPONENTS uc{};
    uc.dwStructSize = sizeof(uc);
    wchar_t host[256] = {}, path[2048] = {};
    uc.lpszHostName = host; uc.dwHostNameLength = 256;
    uc.lpszUrlPath  = path; uc.dwUrlPathLength  = 2048;
    if (!WinHttpCrackUrl(wurl.c_str(), (DWORD)wurl.size(), 0, &uc)) return false;

    HINTERNET hSess = WinHttpOpen(L"NoExcuseLauncher/1.0 (+https://github.com/versodv)",
                                  WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_NO_PROXY_NAME, WINHTTP_NO_PROXY_BYPASS, 0);
    if (!hSess) return false;
    WinHttpSetTimeouts(hSess, timeoutMs, timeoutMs, timeoutMs, timeoutMs);

    HINTERNET hConn = WinHttpConnect(hSess, host, uc.nPort, 0);
    if (!hConn) { WinHttpCloseHandle(hSess); return false; }

    DWORD reqFlags = (uc.nScheme == INTERNET_SCHEME_HTTPS) ? WINHTTP_FLAG_SECURE : 0;
    HINTERNET hReq = WinHttpOpenRequest(hConn, L"GET", path, nullptr, WINHTTP_NO_REFERER,
                                        WINHTTP_DEFAULT_ACCEPT_TYPES, reqFlags);
    if (!hReq) { WinHttpCloseHandle(hConn); WinHttpCloseHandle(hSess); return false; }

    DWORD redirPolicy = WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS;
    WinHttpSetOption(hReq, WINHTTP_OPTION_REDIRECT_POLICY, &redirPolicy, sizeof(redirPolicy));

    bool ok = false;
    if (WinHttpSendRequest(hReq, L"Accept: application/vnd.github+json, */*\r\n", (DWORD)-1,
                           WINHTTP_NO_REQUEST_DATA, 0, 0, 0) &&
        WinHttpReceiveResponse(hReq, nullptr)) {
        DWORD status = 0, stSz = sizeof(status);
        WinHttpQueryHeaders(hReq, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                            WINHTTP_HEADER_NAME_BY_INDEX, &status, &stSz, WINHTTP_NO_HEADER_INDEX);
        if (outStatus) *outStatus = (int)status;

        wchar_t clBuf[64] = {};
        DWORD clSz = sizeof(clBuf);
        uint64_t totalLen = 0;
        if (WinHttpQueryHeaders(hReq, WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_HEADER_NAME_BY_INDEX,
                                clBuf, &clSz, WINHTTP_NO_HEADER_INDEX)) {
            totalLen = _wcstoui64(clBuf, nullptr, 10);
        }

        if (status >= 200 && status < 300) {
            HANDLE hFile = INVALID_HANDLE_VALUE;
            if (!outFilePath.empty()) {
                if (isExcludedPath(outFilePath)) { ok = false; }
                else {
                    std::error_code ec;
                    fs::create_directories(fs::path(outFilePath).parent_path(), ec);
                    hFile = CreateFileW(outFilePath.c_str(), GENERIC_WRITE, 0, nullptr, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, nullptr);
                }
            }
            if (outFilePath.empty() || hFile != INVALID_HANDLE_VALUE) {
                uint8_t buf[32768];
                DWORD avail = 0, read = 0;
                uint64_t got = 0;
                ok = true;
                while (WinHttpQueryDataAvailable(hReq, &avail) && avail > 0) {
                    DWORD toRead = std::min<DWORD>(avail, (DWORD)sizeof(buf));
                    if (!WinHttpReadData(hReq, buf, toRead, &read) || read == 0) break;
                    if (hFile != INVALID_HANDLE_VALUE) {
                        DWORD wr = 0;
                        if (!WriteFile(hFile, buf, read, &wr, nullptr) || wr != read) { ok = false; break; }
                    } else {
                        outBody.insert(outBody.end(), buf, buf + read);
                    }
                    got += read;
                    if (onProgress) onProgress(got, totalLen);
                    if (hFile == INVALID_HANDLE_VALUE && outBody.size() > 32u * 1024u * 1024u) { ok = false; break; }
                }
                if (hFile != INVALID_HANDLE_VALUE) CloseHandle(hFile);
            }
        }
    }

    WinHttpCloseHandle(hReq);
    WinHttpCloseHandle(hConn);
    WinHttpCloseHandle(hSess);
    return ok;
}

inline std::string readIniValue(const std::wstring& path, const std::string& section, const std::string& key, const std::string& def = "") {
    std::string content = readTextFile(path);
    if (content.empty()) return def;
    std::string wantSec = toLower(trim(section));
    std::string wantKey = toLower(trim(key));
    std::string curSec;
    std::istringstream iss(content);
    std::string line;
    while (std::getline(iss, line)) {
        if (!line.empty() && line.back() == '\r') line.pop_back();
        std::string t = trim(line);
        if (t.empty() || t[0] == ';' || t[0] == '#') continue;
        if (t.front() == '[' && t.back() == ']') {
            curSec = toLower(trim(t.substr(1, t.size() - 2)));
            continue;
        }
        if (curSec == wantSec) {
            size_t eq = t.find('=');
            if (eq != std::string::npos) {
                std::string k = toLower(trim(t.substr(0, eq)));
                if (k == wantKey) return trim(t.substr(eq + 1));
            }
        }
    }
    return def;
}

inline bool writeIniValue(const std::wstring& path, const std::string& section, const std::string& key, const std::string& value) {
    if (isExcludedPath(path)) return false;
    std::string content = readTextFile(path);
    std::vector<std::string> lines;
    {
        std::istringstream iss(content);
        std::string line;
        while (std::getline(iss, line)) {
            if (!line.empty() && line.back() == '\r') line.pop_back();
            lines.push_back(line);
        }
    }
    std::string wantSec = toLower(trim(section));
    std::string wantKey = toLower(trim(key));
    int secStart = -1, secEnd = (int)lines.size();
    for (int i = 0; i < (int)lines.size(); ++i) {
        std::string t = trim(lines[i]);
        if (t.size() >= 2 && t.front() == '[' && t.back() == ']') {
            std::string sc = toLower(trim(t.substr(1, t.size() - 2)));
            if (secStart >= 0) { secEnd = i; break; }
            if (sc == wantSec) secStart = i;
        }
    }
    if (secStart >= 0) {
        for (int i = secStart + 1; i < secEnd; ++i) {
            std::string t = trim(lines[i]);
            if (t.empty() || t[0] == ';' || t[0] == '#') continue;
            size_t eq = t.find('=');
            if (eq != std::string::npos && toLower(trim(t.substr(0, eq))) == wantKey) {
                lines[i] = key + "=" + value;
                std::ostringstream oss;
                for (size_t k = 0; k < lines.size(); ++k) oss << lines[k] << "\r\n";
                return writeTextFile(path, oss.str());
            }
        }
        lines.insert(lines.begin() + secEnd, key + "=" + value);
    } else {
        if (!lines.empty() && !trim(lines.back()).empty()) lines.push_back("");
        lines.push_back("[" + section + "]");
        lines.push_back(key + "=" + value);
    }
    std::ostringstream oss;
    for (size_t k = 0; k < lines.size(); ++k) oss << lines[k] << "\r\n";
    return writeTextFile(path, oss.str());
}

inline int runProcessStreaming(const std::wstring& cmdLine, const std::wstring& workDir,
                               const std::function<void(const std::string&)>& onLine,
                               DWORD timeoutMs = 600000) {
    SECURITY_ATTRIBUTES sa{};
    sa.nLength = sizeof(sa);
    sa.bInheritHandle = TRUE;
    HANDLE hRead = nullptr, hWrite = nullptr;
    if (!CreatePipe(&hRead, &hWrite, &sa, 0)) return -1;
    SetHandleInformation(hRead, HANDLE_FLAG_INHERIT, 0);

    STARTUPINFOW si{};
    si.cb = sizeof(si);
    si.dwFlags = STARTF_USESTDHANDLES | STARTF_USESHOWWINDOW;
    si.wShowWindow = SW_HIDE;
    si.hStdOutput = hWrite;
    si.hStdError  = hWrite;
    si.hStdInput  = GetStdHandle(STD_INPUT_HANDLE);

    PROCESS_INFORMATION pi{};
    std::wstring cmdBuf = cmdLine;
    BOOL ok = CreateProcessW(nullptr, cmdBuf.data(), nullptr, nullptr, TRUE, CREATE_NO_WINDOW,
                             nullptr, workDir.empty() ? nullptr : workDir.c_str(), &si, &pi);
    CloseHandle(hWrite);
    if (!ok) {
        CloseHandle(hRead);
        return -1;
    }

    std::string pending;
    char buf[2048];
    const uint64_t startTick = GetTickCount64();
    bool timedOut = false;

    auto flushLines = [&](bool finalFlush) {
        size_t pos;
        while ((pos = pending.find('\n')) != std::string::npos) {
            std::string line = pending.substr(0, pos);
            if (!line.empty() && line.back() == '\r') line.pop_back();
            if (onLine && !line.empty()) onLine(line);
            pending.erase(0, pos + 1);
        }
        if (finalFlush && !pending.empty() && onLine) {
            if (pending.back() == '\r') pending.pop_back();
            if (!pending.empty()) onLine(pending);
            pending.clear();
        }
    };

    auto drainPipe = [&]() -> bool {
        DWORD avail = 0;
        while (PeekNamedPipe(hRead, nullptr, 0, nullptr, &avail, nullptr) && avail > 0) {
            DWORD toRead = std::min<DWORD>(avail, (DWORD)sizeof(buf));
            DWORD br = 0;
            if (!ReadFile(hRead, buf, toRead, &br, nullptr) || br == 0) return false;
            pending.append(buf, br);
            flushLines(false);
            avail = 0;
        }
        return true;
    };

    for (;;) {
        DWORD avail = 0;
        BOOL peekOk = PeekNamedPipe(hRead, nullptr, 0, nullptr, &avail, nullptr);
        if (peekOk && avail > 0) {
            DWORD toRead = std::min<DWORD>(avail, (DWORD)sizeof(buf));
            DWORD br = 0;
            if (!ReadFile(hRead, buf, toRead, &br, nullptr) || br == 0) break;
            pending.append(buf, br);
            flushLines(false);
            continue;
        }
        if (!peekOk) {
            break;
        }

        DWORD waitChunk = 25;
        if (timeoutMs != INFINITE) {
            uint64_t elapsed = GetTickCount64() - startTick;
            if (elapsed >= (uint64_t)timeoutMs) {
                timedOut = true;
                TerminateProcess(pi.hProcess, 124);
                if (onLine) onLine("[ERROR] Process timed out and was terminated.");
                break;
            }
            uint64_t remain = (uint64_t)timeoutMs - elapsed;
            if (remain < waitChunk) waitChunk = (DWORD)remain;
        }

        DWORD wr = WaitForSingleObject(pi.hProcess, waitChunk);
        if (wr == WAIT_OBJECT_0) {
            drainPipe();
            break;
        }
    }

    flushLines(true);

    DWORD code = 1;
    if (timedOut) {
        WaitForSingleObject(pi.hProcess, 2000);
        code = 124;
    } else {
        WaitForSingleObject(pi.hProcess, 2000);
        GetExitCodeProcess(pi.hProcess, &code);
    }
    CloseHandle(pi.hThread);
    CloseHandle(pi.hProcess);
    CloseHandle(hRead);
    return (int)code;
}

inline std::wstring pickFolderDialog(const std::wstring& title) {
    std::wstring result;
    HRESULT hrCo = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
    IFileOpenDialog* pfd = nullptr;
    if (SUCCEEDED(CoCreateInstance(CLSID_FileOpenDialog, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&pfd))) && pfd) {
        DWORD opts = 0;
        pfd->GetOptions(&opts);
        pfd->SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST);
        pfd->SetTitle(title.c_str());
        if (SUCCEEDED(pfd->Show(nullptr))) {
            IShellItem* psi = nullptr;
            if (SUCCEEDED(pfd->GetResult(&psi)) && psi) {
                PWSTR psz = nullptr;
                if (SUCCEEDED(psi->GetDisplayName(SIGDN_FILESYSPATH, &psz)) && psz) {
                    result = psz;
                    CoTaskMemFree(psz);
                }
                psi->Release();
            }
        }
        pfd->Release();
    }
    if (SUCCEEDED(hrCo)) CoUninitialize();
    return result;
}

inline std::wstring pickImageFileDialog() {
    wchar_t buf[MAX_PATH] = {};
    OPENFILENAMEW ofn{};
    ofn.lStructSize = sizeof(ofn);
    ofn.lpstrFilter = L"Image Files (*.jpg;*.jpeg;*.png;*.webp)\0*.jpg;*.jpeg;*.png;*.webp\0All Files (*.*)\0*.*\0";
    ofn.lpstrFile = buf;
    ofn.nMaxFile = MAX_PATH;
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
    if (GetOpenFileNameW(&ofn)) return std::wstring(buf);
    return L"";
}

inline std::wstring pickExeFileDialog(const std::wstring& initialDir = L"") {
    wchar_t buf[MAX_PATH] = {};
    OPENFILENAMEW ofn{};
    ofn.lStructSize = sizeof(ofn);
    ofn.lpstrFilter = L"Executable Files (*.exe)\0*.exe\0All Files (*.*)\0*.*\0";
    ofn.lpstrFile = buf;
    ofn.nMaxFile = MAX_PATH;
    if (!initialDir.empty()) ofn.lpstrInitialDir = initialDir.c_str();
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
    if (GetOpenFileNameW(&ofn)) return std::wstring(buf);
    return L"";
}

inline std::wstring pickSaveJsonFileDialog(const std::wstring& defaultName = L"noexcuse_profile.json") {
    wchar_t buf[MAX_PATH] = {};
    wcsncpy(buf, defaultName.c_str(), MAX_PATH - 1);
    OPENFILENAMEW ofn{};
    ofn.lStructSize = sizeof(ofn);
    ofn.lpstrFilter = L"JSON Files (*.json)\0*.json\0All Files (*.*)\0*.*\0";
    ofn.lpstrFile = buf;
    ofn.nMaxFile = MAX_PATH;
    ofn.lpstrDefExt = L"json";
    ofn.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
    if (GetSaveFileNameW(&ofn)) return std::wstring(buf);
    return L"";
}

inline std::wstring pickOpenJsonFileDialog() {
    wchar_t buf[MAX_PATH] = {};
    OPENFILENAMEW ofn{};
    ofn.lStructSize = sizeof(ofn);
    ofn.lpstrFilter = L"JSON Files (*.json)\0*.json\0All Files (*.*)\0*.*\0";
    ofn.lpstrFile = buf;
    ofn.nMaxFile = MAX_PATH;
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
    if (GetOpenFileNameW(&ofn)) return std::wstring(buf);
    return L"";
}

inline void appendLauncherLog(const std::wstring& logPath, const std::string& msg) {
    if (logPath.empty() || isExcludedPath(logPath)) return;
    static std::mutex s_logMtx;
    std::lock_guard<std::mutex> lk(s_logMtx);
    std::error_code ec;
    fs::create_directories(fs::path(logPath).parent_path(), ec);
    auto sz = fs::exists(logPath, ec) ? fs::file_size(logPath, ec) : 0;
    if (!ec && sz > 512u * 1024u) {
        std::wstring oldPath = logPath + L".old";
        MoveFileExW(logPath.c_str(), oldPath.c_str(), MOVEFILE_REPLACE_EXISTING);
    }
    SYSTEMTIME st{};
    GetLocalTime(&st);
    char ts[32];
    snprintf(ts, sizeof(ts), "[%04d-%02d-%02d %02d:%02d:%02d] ",
             st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond);
    std::ofstream f(fs::path(logPath), std::ios::binary | std::ios::app);
    if (!f) return;
    f << ts << msg << "\r\n";
}

struct DirStats {
    uint64_t bytes = 0;
    uint64_t files = 0;
    bool exists = false;
};

inline DirStats computeDirStats(const std::wstring& dir) {
    DirStats ds;
    if (dir.empty() || isExcludedPath(dir)) return ds;
    std::error_code ec;
    if (!fs::exists(dir, ec)) return ds;
    ds.exists = true;
    if (fs::is_regular_file(dir, ec)) {
        ds.bytes = fs::file_size(dir, ec);
        ds.files = 1;
        return ds;
    }
    if (!fs::is_directory(dir, ec)) return ds;
    for (const auto& e : fs::recursive_directory_iterator(dir, fs::directory_options::skip_permission_denied, ec)) {
        if (ec) { ec.clear(); continue; }
        if (e.is_regular_file(ec) && !ec) {
            uint64_t fsz = e.file_size(ec);
            if (!ec) { ds.bytes += fsz; ++ds.files; }
            else ec.clear();
        }
    }
    return ds;
}

inline bool setRunAtStartup(bool enable) {
    HKEY hKey = nullptr;
    if (RegOpenKeyExW(HKEY_CURRENT_USER, L"SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run", 0, KEY_SET_VALUE, &hKey) != ERROR_SUCCESS) {
        return false;
    }
    bool ok = false;
    if (enable) {
        wchar_t exeBuf[MAX_PATH * 2] = {};
        DWORD n = GetModuleFileNameW(nullptr, exeBuf, MAX_PATH * 2);
        if (n > 0) {
            std::wstring val = L"\"" + std::wstring(exeBuf, n) + L"\"";
            ok = (RegSetValueExW(hKey, L"NoExcuseLauncher", 0, REG_SZ,
                                 reinterpret_cast<const BYTE*>(val.c_str()),
                                 (DWORD)((val.size() + 1) * sizeof(wchar_t))) == ERROR_SUCCESS);
        }
    } else {
        LONG rc = RegDeleteValueW(hKey, L"NoExcuseLauncher");
        ok = (rc == ERROR_SUCCESS || rc == ERROR_FILE_NOT_FOUND);
    }
    RegCloseKey(hKey);
    return ok;
}

inline bool getRunAtStartup() {
    HKEY hKey = nullptr;
    if (RegOpenKeyExW(HKEY_CURRENT_USER, L"SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run", 0, KEY_READ, &hKey) != ERROR_SUCCESS) {
        return false;
    }
    DWORD type = 0, sz = 0;
    LONG rc = RegQueryValueExW(hKey, L"NoExcuseLauncher", nullptr, &type, nullptr, &sz);
    RegCloseKey(hKey);
    return (rc == ERROR_SUCCESS && sz > 0);
}

inline std::string getWindowsVersionString() {
    HKEY hKey = nullptr;
    if (RegOpenKeyExW(HKEY_LOCAL_MACHINE, L"SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion", 0, KEY_READ, &hKey) != ERROR_SUCCESS) {
        return "Windows";
    }
    auto qStr = [&](const wchar_t* name) -> std::string {
        wchar_t buf[256] = {};
        DWORD sz = sizeof(buf), ty = 0;
        if (RegQueryValueExW(hKey, name, nullptr, &ty, (LPBYTE)buf, &sz) == ERROR_SUCCESS &&
            (ty == REG_SZ || ty == REG_EXPAND_SZ)) {
            return trim(wideToUtf8(buf));
        }
        return "";
    };
    std::string prod = qStr(L"ProductName");
    std::string disp = qStr(L"DisplayVersion");
    std::string bld  = qStr(L"CurrentBuildNumber");
    RegCloseKey(hKey);
    int buildNum = atoi(bld.c_str());
    if (buildNum >= 22000) {
        size_t pos = prod.find("Windows 10");
        if (pos != std::string::npos) prod.replace(pos, 10, "Windows 11");
    }
    std::string out = prod.empty() ? "Windows" : prod;
    if (!disp.empty()) out += " " + disp;
    if (!bld.empty())  out += " (Build " + bld + ")";
    return out;
}

inline std::string readTailLines(const std::wstring& path, int maxLines = 120) {
    if (isExcludedPath(path)) return "";
    std::string content = readTextFile(path);
    if (content.empty()) return "";
    std::vector<std::string> lines;
    std::istringstream iss(content);
    std::string line;
    while (std::getline(iss, line)) {
        if (!line.empty() && line.back() == '\r') line.pop_back();
        lines.push_back(std::move(line));
    }
    int start = std::max(0, (int)lines.size() - maxLines);
    std::ostringstream oss;
    for (int i = start; i < (int)lines.size(); ++i) oss << lines[i] << "\n";
    return oss.str();
}

inline std::string findMsEdgeExe() {
    const wchar_t* cands[] = {
        L"C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
        L"C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe",
        L"C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
        L"C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe"
    };
    for (const wchar_t* c : cands) {
        if (GetFileAttributesW(c) != INVALID_FILE_ATTRIBUTES) return wideToUtf8(c);
    }
    return "";
}

} // namespace wutil
