#pragma once
#include "win_util.h"
#include "json_mini.h"
#include <unordered_set>
#include <unordered_map>
#include <mutex>
#include <thread>
#include <regex>

namespace scanner {

struct GameEntry {
    std::string id;             // FNV-1a64 of normalized rootDir
    std::string name;
    std::string source;         // "Steam", "Epic", "GOG", "Xbox", "Custom", "Local"
    std::string rootDir;
    std::string dllDir;         // Directory containing amd_fidelityfx*.dll
    std::string exePath;        // Best game executable for launching
    std::string steamAppId;     // Official Steam AppID if known (or resolved via storesearch)
    std::string layout;         // "modular", "monolithic", "loader", "none"
    bool hasFgDll = false;
    bool hasSrDll = false;
    bool hasMonoDll = false;
    bool hasLoaderDll = false;
    bool hasFgBackup = false;
    bool hasSrBackup = false;
    bool hasMonoBackup = false;
    bool fgInstalled = false;
    bool srInstalled = false;
    bool srIsMonolithic = false;
    bool fgIsMonolithic = false;
    std::string fgProxyDll;      // Zero-Touch proxy DLL name ("version.dll" / "dxgi.dll" / "d3d12.dll") if detected
    std::string fgVersion;
    std::string srVersion;
    std::string stockFgVer;
    std::string stockSrVer;
    int srAbiVersion = -1;       // -1 = none/unknown, 0 = legacy SR exports, 1 = ABI v1 (NoExcuseSR_Menu*)
    bool fgSupportsAbiV1 = false;
    std::string abiStatus = "none"; // "abi_v1", "legacy_sr", "legacy_fg", "legacy_both", "sr_v1_standalone", "fg_v1_ready", "none"
    std::string coverUrl;       // /api/cover/<id> or empty
    std::string heroUrl;        // /api/hero/<id> or empty
    bool hasCustomCover = false;
    bool hasCustomHero = false;
    // Live config snapshot
    jmini::Value fgConfig = jmini::Value::makeObj();
    jmini::Value srConfig = jmini::Value::makeObj();
    // Pre-install Anti-Cheat Guard detection (best-effort filename heuristic)
    bool antiCheatDetected = false;
    std::vector<std::string> antiCheatVendors;
    std::vector<std::string> antiCheatMatches;
};

inline bool isNoisySubdir(const std::wstring& leaf) {
    std::wstring l = wutil::toLowerW(leaf);
    static const wchar_t* kSkip[] = {
        L"movies", L"video", L"videos", L"audio", L"sound", L"sounds", L"music",
        L"localization", L"locales", L"crashreporter", L"crashreport", L"redengineerrorreporter",
        L"shadercache", L"shaders", L"temp", L"tmp", L"logs", L"screenshots", L"save", L"saves",
        L"redist", L"_commonredist", L"directx", L"vcredist", L"dotnet", L"mods", L"archive",
        L"paks", L"data", L"content", L"assets", L"textures", L"meshes", L"r6", L"red4ext",
        L"bonus", L"soundtrack", L"artbook", L"support", L"installers", L"__installer",
        L"backup", L"backups", L"original", L"originals",
        L"noexcuse", L"node_modules", L".git", L"build", L"yedek", L"belgeler"
    };
    for (const wchar_t* s : kSkip) if (l == s) return true;
    if (l.rfind(L"_disabled", 0) == 0 || l.rfind(L"disabled_", 0) == 0 || l.rfind(L"disabled-", 0) == 0 ||
        l.rfind(L"_original", 0) == 0 || l.find(L"_disabled_") != std::wstring::npos) {
        return true;
    }
    return false;
}

inline std::string cleanTitleForSearch(const std::string& raw) {
    std::string s = raw;
    // Replace underscores/dots with spaces for better Steam matching
    for (char& c : s) {
        if (c == '_' || c == '.') c = ' ';
    }
    // Strip common repack / edition suffixes
    static const char* kNoise[] = {
        "Benchmark Tool", "Benchmark", "Definitive Edition", "Game of the Year Edition",
        "Complete Edition", "Enhanced Edition", "Director's Cut", "Deluxe Edition",
        "Remastered", "Digital Deluxe", "GOTY", "x64", "dx12", "bin64"
    };
    std::string sl = wutil::toLower(s);
    for (const char* n : kNoise) {
        std::string nl = wutil::toLower(n);
        size_t pos = sl.find(nl);
        if (pos != std::string::npos) {
            s.erase(pos, nl.size());
            sl = wutil::toLower(s);
        }
    }
    // Insert space between CamelCase words if no spaces exist (e.g. "TheWitcher3" -> "The Witcher 3")
    if (s.find(' ') == std::string::npos && s.size() > 5) {
        std::string spaced;
        for (size_t i = 0; i < s.size(); ++i) {
            if (i > 0 && std::isupper((unsigned char)s[i]) && std::islower((unsigned char)s[i - 1])) spaced.push_back(' ');
            if (i > 0 && std::isdigit((unsigned char)s[i]) && !std::isdigit((unsigned char)s[i - 1])) spaced.push_back(' ');
            spaced.push_back(s[i]);
        }
        s = spaced;
    }
    // Collapse multiple spaces
    std::string out;
    bool prevSp = true;
    for (char c : s) {
        if (c == ' ' || c == '\t') {
            if (!prevSp) { out.push_back(' '); prevSp = true; }
        } else { out.push_back(c); prevSp = false; }
    }
    return wutil::trim(out);
}

inline std::string findBestGameExe(const std::wstring& rootDir, const std::wstring& dllDir) {
    auto isJunkExe = [](const std::wstring& nm, bool allowLauncher) {
        if (nm == L"gamelaunchhelper.exe") return false;
        if (nm.find(L"unins") != std::wstring::npos || nm.find(L"crash") != std::wstring::npos ||
            nm.find(L"report") != std::wstring::npos || nm.find(L"setup") != std::wstring::npos ||
            nm.find(L"helper") != std::wstring::npos || nm.find(L"redist") != std::wstring::npos ||
            nm.find(L"dxweb") != std::wstring::npos || nm.find(L"transpiler") != std::wstring::npos ||
            nm.find(L"unitycrash") != std::wstring::npos || nm.find(L"vcredist") != std::wstring::npos ||
            nm.find(L"updater") != std::wstring::npos || nm.find(L"cefprocess") != std::wstring::npos ||
            nm.find(L"easyanticheat") != std::wstring::npos || nm.find(L"beservice") != std::wstring::npos) {
            return true;
        }
        if (!allowLauncher && nm.find(L"launcher") != std::wstring::npos) return true;
        return false;
    };

    auto pickFromDir = [&](const std::wstring& dir, bool allowLauncher) -> std::wstring {
        if (dir.empty() || wutil::isExcludedPath(dir)) return L"";
        std::error_code ec;
        if (!fs::exists(dir, ec) || !fs::is_directory(dir, ec)) return L"";
        // Prefer GUI launcher for VODKA (vodka.exe is CLI-only and exits without args)
        std::wstring vodkaGui = dir + L"\\vodka-launcher.exe";
        if (GetFileAttributesW(vodkaGui.c_str()) != INVALID_FILE_ATTRIBUTES) return vodkaGui;
        std::wstring best;
        uintmax_t bestScore = 0;
        for (const auto& e : fs::directory_iterator(dir, fs::directory_options::skip_permission_denied, ec)) {
            if (ec || !e.is_regular_file(ec)) continue;
            auto ext = wutil::toLowerW(e.path().extension().wstring());
            if (ext != L".exe") continue;
            auto nm = wutil::toLowerW(e.path().filename().wstring());
            if (isJunkExe(nm, allowLauncher)) continue;
            uintmax_t sz = e.file_size(ec);
            if (ec) continue;
            uintmax_t score = sz;
            if (nm.find(L"shipping") != std::wstring::npos) score += (1ULL << 40);
            if (score > bestScore) { bestScore = score; best = e.path().wstring(); }
        }
        return best;
    };

    // Check rootDir first for special GUI frontends like vodka-launcher.exe
    std::wstring searchRoot = rootDir;
    if (wutil::toLowerW(fs::path(rootDir).filename().wstring()) == L"fsr") {
        std::wstring parent = fs::path(rootDir).parent_path().wstring();
        if (!parent.empty() && parent != rootDir) searchRoot = parent;
    }
    if (!searchRoot.empty() && !wutil::isExcludedPath(searchRoot)) {
        std::wstring vodkaGui = searchRoot + L"\\vodka-launcher.exe";
        if (GetFileAttributesW(vodkaGui.c_str()) != INVALID_FILE_ATTRIBUTES) {
            return wutil::wideToUtf8(vodkaGui);
        }
    }

    std::wstring exe = pickFromDir(dllDir, false);
    if (exe.empty() && dllDir != searchRoot) exe = pickFromDir(searchRoot, false);

    // Recursive BFS fallback under searchRoot (catches UE Binaries\Win64\*-Win64-Shipping.exe, bin\x64, etc.)
    if (exe.empty() && !searchRoot.empty() && !wutil::isExcludedPath(searchRoot)) {
        struct Node { std::wstring path; int depth; };
        std::vector<Node> q = { { searchRoot, 0 } };
        size_t head = 0;
        std::wstring best;
        uintmax_t bestScore = 0;
        std::error_code ec;
        while (head < q.size() && head < 1200) {
            Node cur = q[head++];
            if (wutil::isExcludedPath(cur.path)) continue;
            for (const auto& e : fs::directory_iterator(cur.path, fs::directory_options::skip_permission_denied, ec)) {
                if (ec) { ec.clear(); continue; }
                if (e.is_symlink(ec)) { ec.clear(); continue; }
                if (e.is_directory(ec)) {
                    if (cur.depth < 4 && !isNoisySubdir(e.path().filename().wstring())) {
                        q.push_back({ e.path().wstring(), cur.depth + 1 });
                    }
                } else if (e.is_regular_file(ec)) {
                    auto ext = wutil::toLowerW(e.path().extension().wstring());
                    if (ext != L".exe") continue;
                    auto nm = wutil::toLowerW(e.path().filename().wstring());
                    if (isJunkExe(nm, false)) continue;
                    uintmax_t sz = e.file_size(ec);
                    if (ec) continue;
                    uintmax_t score = sz;
                    if (nm.find(L"shipping") != std::wstring::npos) score += (1ULL << 40);
                    if (score > bestScore) { bestScore = score; best = e.path().wstring(); }
                }
            }
        }
        exe = best;
    }

    // Last-resort fallback: allow *launcher*.exe in root/dllDir if no direct game EXE exists
    if (exe.empty()) exe = pickFromDir(searchRoot, true);
    if (exe.empty() && dllDir != searchRoot) exe = pickFromDir(dllDir, true);
    return wutil::wideToUtf8(exe);
}

inline std::string normalizeSrMode(const std::string& raw) {
    std::string s = wutil::toLower(wutil::trim(raw));
    if (s == "fsr4- lite" || s == "fsr4-lite" || s == "fsr4lite" || s == "lite" || s == "2") {
        return "FSR4- Lite";
    }
    if (s == "fsr4-" || s == "turbo" || s == "1") {
        return "FSR4-";
    }
    return "FSR4+";
}

inline std::string normalizeSrSharpness(const std::string& raw) {
    std::string s = wutil::trim(raw);
    std::string sl = wutil::toLower(s);
    if (s.empty() || sl == "auto" || sl == "-1") return "Auto";
    if (sl == "off" || sl == "disabled" || sl == "0" || sl == "0.0" || sl == "0.00") return "0.00";
    for (char& c : s) if (c == ',') c = '.';
    char* endPtr = nullptr;
    double v = strtod(s.c_str(), &endPtr);
    if (endPtr == s.c_str() || v < 0.0) return "Auto";
    bool hasDot = (s.find('.') != std::string::npos);
    double norm = (hasDot && v <= 1.0) ? v : (v / 100.0);
    if (norm <= 0.0) return "0.00";
    if (norm > 1.0) norm = 1.0;
    char buf[16];
    snprintf(buf, sizeof(buf), "%.2f", norm);
    return buf;
}

inline void loadGameConfigs(GameEntry& g) {
    std::wstring dir = wutil::utf8ToWide(g.dllDir);
    std::wstring fgIni = dir + L"\\rdna3_mlfg.ini";
    std::wstring srIni = dir + L"\\noexcuse_sr.ini";

    std::string rawMode = wutil::trim(wutil::readIniValue(fgIni, "Settings", "FrameGenMode", "DFG"));
    std::string rawModeL = wutil::toLower(rawMode);
    if (rawModeL == "auto" || rawModeL == "dfg" || rawModeL == "0" || rawModeL.empty()) {
        rawMode = "DFG";
    }
    std::string rawVrr = wutil::toLower(wutil::trim(wutil::readIniValue(fgIni, "Settings", "AutoVrrCap", "1")));
    int vrrMode = 1;
    if (rawVrr == "2" || rawVrr == "off" || rawVrr == "uncapped" || rawVrr == "none") vrrMode = 2;
    else if (rawVrr == "0" || rawVrr == "false" || rawVrr == "manual") vrrMode = 0;

    std::string rawHud = wutil::toLower(wutil::trim(wutil::readIniValue(fgIni, "Settings", "DisableHudless", "0")));
    int hudMode = 0;
    if (rawHud == "1" || rawHud == "true" || rawHud == "on" || rawHud == "force") hudMode = 1;
    else if (rawHud == "2" || rawHud == "off" || rawHud == "never" || rawHud == "keep") hudMode = 2;

    std::string rawI8 = wutil::toLower(wutil::trim(wutil::readIniValue(fgIni, "Settings", "RDNA2Int8", "3")));
    int i8Mode = 3;
    if (rawI8 == "3" || rawI8 == "fast" || rawI8 == "scaled") i8Mode = 3;
    else if (rawI8 == "2" || rawI8 == "static" || rawI8 == "hybrid" || rawI8 == "balanced") i8Mode = 2;
    else if (rawI8 == "1" || rawI8 == "true" || rawI8 == "dyn" || rawI8 == "dynamic" || rawI8 == "quality") i8Mode = 1;
    else if (rawI8 == "0" || rawI8 == "false" || rawI8 == "native" || rawI8 == "fp16") i8Mode = 0;

    int neuralScale = atoi(wutil::readIniValue(fgIni, "Settings", "NeuralScale", "0").c_str());
    if (neuralScale != 50 && neuralScale != 75 && neuralScale != 100) neuralScale = 0;

    g.fgConfig = jmini::Value::makeObj();
    g.fgConfig["configVersion"] = jmini::Value::makeInt(atoi(wutil::readIniValue(fgIni, "Settings", "ConfigVersion", "0").c_str()));
    g.fgConfig["mode"]          = jmini::Value::makeStr(rawMode);
    g.fgConfig["multiplier"]    = jmini::Value::makeInt(atoi(wutil::readIniValue(fgIni, "Settings", "FrameGenMultiplier", "4").c_str()));
    g.fgConfig["vrrMode"]       = jmini::Value::makeInt(vrrMode);
    g.fgConfig["manualHz"]      = jmini::Value::makeInt(atoi(wutil::readIniValue(fgIni, "Settings", "ManualVrrHz", "144").c_str()));
    g.fgConfig["dfgAuto"]       = jmini::Value::makeInt(atoi(wutil::readIniValue(fgIni, "Settings", "DfgAuto", "1").c_str()));
    g.fgConfig["dfgTarget"]     = jmini::Value::makeInt(atoi(wutil::readIniValue(fgIni, "Settings", "DfgTargetFps", "180").c_str()));
    g.fgConfig["depthAware"]          = jmini::Value::makeInt(atoi(wutil::readIniValue(fgIni, "Settings", "DepthAwareMfg", "0").c_str()) ? 1 : 0);
    g.fgConfig["fgGuard"]             = jmini::Value::makeInt(atoi(wutil::readIniValue(fgIni, "Settings", "FgGuardMfg", "0").c_str()) ? 1 : 0);
    g.fgConfig["antiGhostMfg"]        = jmini::Value::makeInt(atoi(wutil::readIniValue(fgIni, "Settings", "AntiGhostMfg", "0").c_str()) ? 1 : 0);
    g.fgConfig["highPrioPresentQueue"]= jmini::Value::makeInt(atoi(wutil::readIniValue(fgIni, "Settings", "HighPriorityPresentQueue", "1").c_str()) ? 1 : 0);
    g.fgConfig["tearFree"]            = jmini::Value::makeInt(atoi(wutil::readIniValue(fgIni, "Settings", "TearFree", "0").c_str()) ? 1 : 0);
    g.fgConfig["theme"]               = jmini::Value::makeStr(wutil::readIniValue(fgIni, "Settings", "OverlayTheme", "vice"));
    g.fgConfig["rdna2Int8"]           = jmini::Value::makeInt(i8Mode);
    g.fgConfig["neuralScale"]         = jmini::Value::makeInt(neuralScale);
    g.fgConfig["telemetry"]           = jmini::Value::makeInt(atoi(wutil::readIniValue(fgIni, "Settings", "Telemetry", "1").c_str()) ? 1 : 0);
    g.fgConfig["blockInput"]          = jmini::Value::makeInt(atoi(wutil::readIniValue(fgIni, "Settings", "BlockInputInMenu", "1").c_str()) ? 1 : 0);
    g.fgConfig["disableHudless"]      = jmini::Value::makeInt(hudMode);
    g.fgConfig["menuKey"]             = jmini::Value::makeStr(wutil::readIniValue(fgIni, "Settings", "MenuKey", "Home"));
    g.fgConfig["fpsCounter"]          = jmini::Value::makeInt(atoi(wutil::readIniValue(fgIni, "Settings", "FpsCounter", "0").c_str()) ? 1 : 0);
    g.fgConfig["fpsCounterKey"]       = jmini::Value::makeStr(wutil::readIniValue(fgIni, "Settings", "FpsCounterKey", "PageUp"));

    g.srConfig = jmini::Value::makeObj();
    g.srConfig["mode"]      = jmini::Value::makeStr(normalizeSrMode(wutil::readIniValue(srIni, "NoExcuseSR", "Mode", "FSR4+")));
    g.srConfig["sharpness"] = jmini::Value::makeStr(normalizeSrSharpness(wutil::readIniValue(srIni, "NoExcuseSR", "Sharpness", "Auto")));
}

inline void scanAntiCheatArtifacts(GameEntry& g) {
    g.antiCheatDetected = false;
    g.antiCheatVendors.clear();
    g.antiCheatMatches.clear();

    auto startsWith = [](const std::wstring& s, const std::wstring& p) {
        return s.size() >= p.size() && s.compare(0, p.size(), p) == 0;
    };
    auto endsWith = [](const std::wstring& s, const std::wstring& suf) {
        return s.size() >= suf.size() && s.compare(s.size() - suf.size(), suf.size(), suf) == 0;
    };

    std::unordered_set<std::string> vendorSeen;
    std::unordered_set<std::string> matchSeen;
    std::wstring rootW = wutil::utf8ToWide(g.rootDir);
    std::wstring rootNorm = wutil::toLowerW(wutil::utf8ToWide(wutil::normalizeSlashes(g.rootDir)));

    auto addMatch = [&](const std::string& vendor, const std::wstring& fullPath) {
        if (vendorSeen.insert(vendor).second) {
            g.antiCheatVendors.push_back(vendor);
        }
        if (g.antiCheatMatches.size() >= 10) return;
        std::string relUtf8;
        std::error_code ec;
        if (!rootW.empty()) {
            fs::path rel = fs::relative(fs::path(fullPath), fs::path(rootW), ec);
            if (!ec && !rel.empty()) {
                std::string rs = rel.u8string();
                if (rs.rfind("..", 0) != 0) relUtf8 = wutil::normalizeSlashes(rs);
            }
        }
        if (relUtf8.empty()) {
            relUtf8 = wutil::normalizeSlashes(wutil::wideToUtf8(fullPath));
        }
        std::string key = wutil::toLower(relUtf8);
        if (matchSeen.insert(key).second) {
            g.antiCheatMatches.push_back(std::move(relUtf8));
        }
    };

    auto scanBfs = [&](const std::wstring& baseDir, int maxDepth) {
        if (baseDir.empty() || wutil::isExcludedPath(baseDir)) return;
        std::error_code ec;
        if (!fs::exists(baseDir, ec) || !fs::is_directory(baseDir, ec)) return;

        struct Node { std::wstring path; int depth; };
        std::vector<Node> queue = { { baseDir, 0 } };
        std::unordered_set<std::wstring> visited;
        visited.insert(wutil::toLowerW(wutil::utf8ToWide(wutil::normalizeSlashes(wutil::wideToUtf8(baseDir)))));
        size_t head = 0;

        while (head < queue.size() && head < 2500) {
            Node cur = queue[head++];
            if (wutil::isExcludedPath(cur.path)) continue;
            for (const auto& e : fs::directory_iterator(cur.path, fs::directory_options::skip_permission_denied, ec)) {
                if (ec) { ec.clear(); continue; }
                std::wstring nm = wutil::toLowerW(e.path().filename().wstring());
                std::wstring full = e.path().wstring();
                if (e.is_symlink(ec)) { ec.clear(); continue; }

                if (e.is_directory(ec)) {
                    if (nm == L"easyanticheat" || nm == L"easyanticheat_eos") {
                        addMatch("Easy Anti-Cheat", full);
                    } else if (nm == L"battleye") {
                        addMatch("BattlEye", full);
                    } else if (nm == L"gameguard") {
                        addMatch("GameGuard", full);
                    }
                    if (cur.depth < maxDepth && !isNoisySubdir(nm)) {
                        std::wstring k = wutil::toLowerW(wutil::utf8ToWide(wutil::normalizeSlashes(wutil::wideToUtf8(full))));
                        if (visited.insert(k).second) {
                            queue.push_back({ full, cur.depth + 1 });
                        }
                    }
                } else if (e.is_regular_file(ec)) {
                    if (nm == L"start_protected_game.exe" ||
                        (startsWith(nm, L"easyanticheat") && (endsWith(nm, L".exe") || endsWith(nm, L".dll") || endsWith(nm, L".sys")))) {
                        addMatch("Easy Anti-Cheat", full);
                    } else if ((startsWith(nm, L"beservice") && endsWith(nm, L".exe")) ||
                               (startsWith(nm, L"beclient") && endsWith(nm, L".dll")) ||
                               nm == L"bedaisy.sys") {
                        addMatch("BattlEye", full);
                    } else if (startsWith(nm, L"vgk") || nm == L"vgc.exe" || nm == L"vgtray.exe") {
                        addMatch("Riot Vanguard", full);
                    } else if (startsWith(nm, L"eaanticheat") && (endsWith(nm, L".exe") || endsWith(nm, L".dll"))) {
                        addMatch("EA Anticheat", full);
                    } else if (nm == L"randgrid.sys" || startsWith(nm, L"atvi-randgrid")) {
                        addMatch("RICOCHET", full);
                    } else if (startsWith(nm, L"gamemon") && endsWith(nm, L".des")) {
                        addMatch("GameGuard", full);
                    } else if (nm == L"x3.xem") {
                        addMatch("XIGNCODE3", full);
                    } else if (startsWith(nm, L"denuvo-anti-cheat")) {
                        addMatch("Denuvo Anti-Cheat", full);
                    } else if (nm == L"ace-base.sys" ||
                               (startsWith(nm, L"sguard") && (endsWith(nm, L".exe") || endsWith(nm, L".dll") || endsWith(nm, L".sys")))) {
                        addMatch("ACE", full);
                    }
                }
            }
        }
    };

    if (!rootW.empty()) scanBfs(rootW, 4);
    if (!g.dllDir.empty()) {
        std::wstring dllNorm = wutil::toLowerW(wutil::utf8ToWide(wutil::normalizeSlashes(g.dllDir)));
        bool insideRoot = (!rootNorm.empty() &&
                           (dllNorm == rootNorm ||
                            (dllNorm.size() > rootNorm.size() &&
                             dllNorm.compare(0, rootNorm.size(), rootNorm) == 0 &&
                             (rootNorm.back() == L'\\' || dllNorm[rootNorm.size()] == L'\\'))));
        if (!insideRoot) {
            scanBfs(wutil::utf8ToWide(g.dllDir), 1);
        }
    }

    g.antiCheatDetected = !g.antiCheatMatches.empty();
}

inline void inspectFfxInDir(GameEntry& g, const std::wstring& dllDir) {
    g.dllDir = wutil::wideToUtf8(dllDir);
    std::wstring pFg     = dllDir + L"\\amd_fidelityfx_framegeneration_dx12.dll";
    std::wstring pFgOld  = dllDir + L"\\amd_fidelityfx_framegeneration_dx12.dll.old";
    std::wstring pFgOrig = dllDir + L"\\amd_fidelityfx_framegeneration_dx12_orig.dll";
    std::wstring pSr     = dllDir + L"\\amd_fidelityfx_upscaler_dx12.dll";
    std::wstring pSrOld  = dllDir + L"\\amd_fidelityfx_upscaler_dx12.dll.old";
    std::wstring pSrOrig = dllDir + L"\\amd_fidelityfx_upscaler_dx12_orig.dll";
    std::wstring pMo     = dllDir + L"\\amd_fidelityfx_dx12.dll";
    std::wstring pMoOld  = dllDir + L"\\amd_fidelityfx_dx12.dll.old";
    std::wstring pLd     = dllDir + L"\\amd_fidelityfx_loader_dx12.dll";

    auto exists = [](const std::wstring& p) { return !wutil::isExcludedPath(p) && GetFileAttributesW(p.c_str()) != INVALID_FILE_ATTRIBUTES; };

    g.hasFgDll     = exists(pFg);
    g.hasSrDll     = exists(pSr);
    g.hasMonoDll   = exists(pMo);
    g.hasLoaderDll = exists(pLd);
    g.hasFgBackup  = exists(pFgOld) || exists(pFgOrig);
    g.hasSrBackup  = exists(pSrOld) || exists(pSrOrig);
    g.hasMonoBackup = exists(pMoOld);

    g.fgProxyDll.clear();
    g.srAbiVersion = -1;
    g.fgSupportsAbiV1 = false;
    g.abiStatus = "none";

    if (g.hasFgDll || g.hasSrDll) g.layout = "modular";
    else if (g.hasMonoDll) g.layout = "monolithic";
    else if (g.hasLoaderDll) g.layout = "loader";
    else g.layout = "none";

    auto isNoExcuseFg = [](const wutil::PeVersionInfo& vi) {
        std::string pn = wutil::toLower(vi.productName);
        std::string fd = wutil::toLower(vi.fileDescription);
        return pn.find("noexcuse-fg") != std::string::npos ||
               (pn.find("noexcuse") != std::string::npos && pn.find("noexcuse-sr") == std::string::npos) ||
               fd.find("ml frame generation") != std::string::npos;
    };
    auto isNoExcuseSr = [](const wutil::PeVersionInfo& vi) {
        std::string pn = wutil::toLower(vi.productName);
        std::string fd = wutil::toLower(vi.fileDescription);
        return pn.find("noexcuse-sr") != std::string::npos || fd.find("noexcuse-sr") != std::string::npos;
    };

    if (g.hasFgDll) {
        auto vi = wutil::readPeVersion(pFg);
        if (isNoExcuseFg(vi)) {
            g.fgInstalled = true;
            g.fgVersion = vi.productVersion;
        } else {
            g.stockFgVer = !vi.fileVersion.empty() ? vi.fileVersion : vi.productVersion;
        }
    }
    if (g.hasSrDll) {
        auto vi = wutil::readPeVersion(pSr);
        if (isNoExcuseSr(vi)) {
            g.srInstalled = true;
            g.srVersion = vi.productVersion;
        } else {
            g.stockSrVer = !vi.fileVersion.empty() ? vi.fileVersion : vi.productVersion;
        }
    }
    if (g.hasMonoDll) {
        auto vi = wutil::readPeVersion(pMo);
        if (isNoExcuseSr(vi)) {
            g.srInstalled = true;
            g.srIsMonolithic = true;
            g.srVersion = vi.productVersion;
        } else if (isNoExcuseFg(vi)) {
            g.fgInstalled = true;
            g.fgIsMonolithic = true;
            g.fgVersion = vi.productVersion;
        }
    }
    // Zero-Touch FG proxy detection (version.dll / dxgi.dll / d3d12.dll)
    if (!g.fgInstalled) {
        const wchar_t* ztNames[] = { L"version.dll", L"dxgi.dll", L"d3d12.dll" };
        for (const wchar_t* zn : ztNames) {
            std::wstring zp = dllDir + L"\\" + zn;
            if (exists(zp)) {
                auto vi = wutil::readPeVersion(zp);
                if (isNoExcuseFg(vi)) {
                    g.fgInstalled = true;
                    g.fgIsMonolithic = true;
                    g.fgProxyDll = wutil::wideToUtf8(zn);
                    g.fgVersion = vi.productVersion;
                    break;
                }
            }
        }
    }

    if (g.hasFgBackup && g.stockFgVer.empty()) {
        std::wstring bp = exists(pFgOld) ? pFgOld : pFgOrig;
        auto vi = wutil::readPeVersion(bp);
        g.stockFgVer = !vi.fileVersion.empty() ? vi.fileVersion : vi.productVersion;
    }
    if (g.hasSrBackup && g.stockSrVer.empty()) {
        std::wstring bp = exists(pSrOld) ? pSrOld : pSrOrig;
        auto vi = wutil::readPeVersion(bp);
        g.stockSrVer = !vi.fileVersion.empty() ? vi.fileVersion : vi.productVersion;
    }

    // Read-only PE export check for NoExcuse-SR Menu C ABI v1 & FG compatibility
    if (g.srInstalled) {
        std::wstring srDllPath = g.srIsMonolithic ? pMo : pSr;
        if (wutil::peContainsExports(srDllPath, { "NoExcuseSR_MenuGetCount", "NoExcuseSR_MenuGetRow", "NoExcuseSR_MenuAction" })) {
            g.srAbiVersion = 1;
        } else if (wutil::peHasAnyExport(srDllPath, { "NoExcuseSR_GetMode", "NoExcuseSR_GetSharpness" })) {
            g.srAbiVersion = 0;
        }
    }
    if (g.fgInstalled) {
        g.fgSupportsAbiV1 = (!g.fgVersion.empty() && wutil::compareSemVer(g.fgVersion, "1.5.7.7") >= 0);
    }
    if (g.fgInstalled && g.srInstalled) {
        if (g.fgSupportsAbiV1 && g.srAbiVersion >= 1) g.abiStatus = "abi_v1";
        else if (g.fgSupportsAbiV1 && g.srAbiVersion < 1) g.abiStatus = "legacy_sr";
        else if (!g.fgSupportsAbiV1 && g.srAbiVersion >= 1) g.abiStatus = "legacy_fg";
        else g.abiStatus = "legacy_both";
    } else if (g.srInstalled && g.srAbiVersion >= 1) {
        g.abiStatus = "sr_v1_standalone";
    } else if (g.fgInstalled && g.fgSupportsAbiV1) {
        g.abiStatus = "fg_v1_ready";
    } else {
        g.abiStatus = "none";
    }

    g.exePath = findBestGameExe(wutil::utf8ToWide(g.rootDir), dllDir);
    scanAntiCheatArtifacts(g);
    loadGameConfigs(g);
}

inline std::wstring findFfxDllDirRecursive(const std::wstring& root, int maxDepth = 5) {
    if (wutil::isExcludedPath(root)) return L"";
    std::error_code ec;
    if (!fs::exists(root, ec) || !fs::is_directory(root, ec)) return L"";

    struct Node { std::wstring path; int depth; };
    std::vector<Node> queue = { {root, 0} };
    std::wstring bestLoader;
    std::wstring bestMono;
    size_t head = 0;

    while (head < queue.size() && head < 2500) {
        Node cur = queue[head++];
        if (wutil::isExcludedPath(cur.path)) continue;
        bool hasFg = false, hasSr = false, hasMono = false, hasLoader = false;
        for (const auto& e : fs::directory_iterator(cur.path, fs::directory_options::skip_permission_denied, ec)) {
            if (ec) { ec.clear(); continue; }
            if (e.is_regular_file(ec)) {
                std::wstring nm = wutil::toLowerW(e.path().filename().wstring());
                if (nm == L"amd_fidelityfx_framegeneration_dx12.dll") hasFg = true;
                else if (nm == L"amd_fidelityfx_upscaler_dx12.dll") hasSr = true;
                else if (nm == L"amd_fidelityfx_dx12.dll") hasMono = true;
                else if (nm == L"amd_fidelityfx_loader_dx12.dll") hasLoader = true;
            } else if (e.is_directory(ec) && cur.depth < maxDepth) {
                if (!e.is_symlink(ec) && !isNoisySubdir(e.path().filename().wstring())) {
                    queue.push_back({ e.path().wstring(), cur.depth + 1 });
                }
            }
        }
        if (hasFg || hasSr) return cur.path; // Highest priority: Modular FG/SR dir
        if (hasMono && bestMono.empty()) bestMono = cur.path;
        if (hasLoader && bestLoader.empty()) bestLoader = cur.path;
    }
    if (!bestMono.empty()) return bestMono;
    return bestLoader;
}

inline std::vector<std::wstring> getSteamLibraries() {
    std::vector<std::wstring> libs;
    std::unordered_set<std::wstring> seen;
    auto isDir = [](const std::wstring& p) {
        if (p.empty() || wutil::isExcludedPath(p)) return false;
        DWORD a = GetFileAttributesW(p.c_str());
        return (a != INVALID_FILE_ATTRIBUTES) && ((a & FILE_ATTRIBUTE_DIRECTORY) != 0);
    };
    auto normPath = [](const std::wstring& p) -> std::wstring {
        return wutil::utf8ToWide(wutil::normalizeSlashes(wutil::wideToUtf8(p)));
    };
    auto addLib = [&](std::wstring p) {
        p = normPath(p);
        if (p.empty() || wutil::isExcludedPath(p)) return;
        if (!isDir(p + L"\\steamapps")) return;
        std::wstring lp = wutil::toLowerW(p);
        if (seen.insert(lp).second) {
            libs.push_back(p);
        }
    };

    // Collect all candidate Steam roots without early-breaking on a single registry key
    // (third-party installers/repacks sometimes overwrite WOW6432Node\Valve\Steam\InstallPath).
    std::vector<std::wstring> steamCandidates;
    std::unordered_set<std::wstring> candSeen;
    auto addCandidate = [&](const std::wstring& raw) {
        if (raw.empty()) return;
        std::wstring p = normPath(raw);
        if (p.empty() || wutil::isExcludedPath(p)) return;
        std::wstring lp = wutil::toLowerW(p);
        if (candSeen.insert(lp).second) {
            steamCandidates.push_back(p);
        }
    };

    const wchar_t* regKeys[] = {
        L"SOFTWARE\\WOW6432Node\\Valve\\Steam",
        L"SOFTWARE\\Valve\\Steam"
    };
    for (const wchar_t* rk : regKeys) {
        HKEY hKey = nullptr;
        if (RegOpenKeyExW(HKEY_LOCAL_MACHINE, rk, 0, KEY_READ, &hKey) == ERROR_SUCCESS) {
            wchar_t buf[MAX_PATH] = {};
            DWORD sz = sizeof(buf), ty = 0;
            if (RegQueryValueExW(hKey, L"InstallPath", nullptr, &ty, (LPBYTE)buf, &sz) == ERROR_SUCCESS && buf[0]) {
                addCandidate(buf);
            }
            RegCloseKey(hKey);
        }
    }
    {
        HKEY hKey = nullptr;
        if (RegOpenKeyExW(HKEY_CURRENT_USER, L"SOFTWARE\\Valve\\Steam", 0, KEY_READ, &hKey) == ERROR_SUCCESS) {
            wchar_t buf[MAX_PATH] = {};
            DWORD sz = sizeof(buf), ty = 0;
            if (RegQueryValueExW(hKey, L"SteamPath", nullptr, &ty, (LPBYTE)buf, &sz) == ERROR_SUCCESS && buf[0]) {
                addCandidate(buf);
            }
            RegCloseKey(hKey);
        }
    }

    // Standard fallback Steam / SteamLibrary paths across all fixed drives
    wchar_t driveBuf[512] = {};
    DWORD dLen = GetLogicalDriveStringsW(511, driveBuf);
    for (DWORD off = 0; off < dLen && driveBuf[off] != L'\0'; ) {
        std::wstring root = driveBuf + off;
        off += (DWORD)root.size() + 1;
        if (GetDriveTypeW(root.c_str()) != DRIVE_FIXED) continue;
        if (root.back() != L'\\') root.push_back(L'\\');
        addCandidate(root + L"Program Files (x86)\\Steam");
        addCandidate(root + L"Program Files\\Steam");
        addCandidate(root + L"Steam");
        addCandidate(root + L"SteamLibrary");
    }

    auto parseLibraryVdf = [&](const std::wstring& vdfPath) {
        std::string vdf = wutil::readTextFile(vdfPath);
        if (vdf.empty()) return;
        std::regex re("\"path\"\\s+\"([^\"]+)\"");
        auto it = std::sregex_iterator(vdf.begin(), vdf.end(), re);
        auto end = std::sregex_iterator();
        for (; it != end; ++it) {
            std::string raw = (*it)[1].str();
            std::string unesc;
            for (size_t i = 0; i < raw.size(); ++i) {
                if (raw[i] == '\\' && i + 1 < raw.size() && raw[i + 1] == '\\') { unesc.push_back('\\'); ++i; }
                else unesc.push_back(raw[i]);
            }
            addLib(wutil::utf8ToWide(unesc));
        }
    };

    for (const auto& cand : steamCandidates) {
        addLib(cand);
        parseLibraryVdf(cand + L"\\steamapps\\libraryfolders.vdf");
        parseLibraryVdf(cand + L"\\config\\libraryfolders.vdf");
    }
    return libs;
}

inline std::vector<GameEntry> scanAllGames(const std::vector<std::string>& customFolders) {
    std::vector<GameEntry> out;
    std::unordered_set<std::string> seenRoots;
    std::unordered_set<std::string> seenDllDirs;

    auto tryAddGame = [&](const std::string& name, const std::string& source,
                          const std::wstring& rootW, const std::string& steamAppId, bool requireFfx = true) {
        if (wutil::isExcludedPath(rootW)) return;
        std::error_code ec;
        if (!fs::exists(rootW, ec) || !fs::is_directory(rootW, ec)) return;

        std::string rootNorm = wutil::normalizeSlashes(wutil::wideToUtf8(rootW));
        std::string rootKey = wutil::toLower(rootNorm);
        if (seenRoots.count(rootKey)) return;

        std::wstring dllDirW = findFfxDllDirRecursive(rootW, 5);
        if (requireFfx && dllDirW.empty()) return;
        if (dllDirW.empty()) dllDirW = rootW;

        std::string dllKey = wutil::toLower(wutil::normalizeSlashes(wutil::wideToUtf8(dllDirW)));
        if (seenDllDirs.count(dllKey)) return;

        seenRoots.insert(rootKey);
        seenDllDirs.insert(dllKey);

        GameEntry g;
        g.id = wutil::fnv1a64Hex(rootKey);
        g.name = name;
        g.source = source;
        g.rootDir = rootNorm;
        g.steamAppId = steamAppId;
        inspectFfxInDir(g, dllDirW);
        out.push_back(std::move(g));
    };

    // 1. Steam games (libraryfolders.vdf + appmanifest_*.acf)
    std::vector<std::wstring> steamLibs = getSteamLibraries();
    for (const auto& lib : steamLibs) {
        std::wstring steamApps = lib + L"\\steamapps";
        std::error_code ec;
        if (!fs::exists(steamApps, ec)) continue;
        for (const auto& e : fs::directory_iterator(steamApps, fs::directory_options::skip_permission_denied, ec)) {
            if (ec || !e.is_regular_file(ec)) continue;
            std::wstring fn = wutil::toLowerW(e.path().filename().wstring());
            if (fn.rfind(L"appmanifest_", 0) != 0 || e.path().extension() != L".acf") continue;
            std::string acf = wutil::readTextFile(e.path().wstring());
            auto extractVal = [&](const std::string& key) -> std::string {
                std::regex re("\"" + key + "\"\\s+\"([^\"]+)\"");
                std::smatch m;
                return std::regex_search(acf, m, re) ? m[1].str() : "";
            };
            std::string appId = extractVal("appid");
            std::string gName = extractVal("name");
            std::string iDir  = extractVal("installdir");
            if (appId.empty() || iDir.empty() || gName.empty()) continue;
            // Skip Steamworks Shared / Proton / Tools
            std::string gl = wutil::toLower(gName);
            if (gl.find("steamworks") != std::string::npos || gl.find("proton") != std::string::npos ||
                gl.find("redistributable") != std::string::npos) continue;
            std::wstring root = steamApps + L"\\common\\" + wutil::utf8ToWide(iDir);
            tryAddGame(gName, "Steam", root, appId, true);
        }
    }

    // 2. Epic Games manifests
    {
        std::wstring epicDir = L"C:\\ProgramData\\Epic\\EpicGamesLauncher\\Data\\Manifests";
        std::error_code ec;
        if (fs::exists(epicDir, ec)) {
            for (const auto& e : fs::directory_iterator(epicDir, fs::directory_options::skip_permission_denied, ec)) {
                if (ec || !e.is_regular_file(ec)) continue;
                if (wutil::toLowerW(e.path().extension().wstring()) != L".item") continue;
                jmini::Value j;
                if (!jmini::parse(wutil::readTextFile(e.path().wstring()), j)) continue;
                std::string dName = j.getStr("DisplayName");
                std::string iLoc  = j.getStr("InstallLocation");
                if (!dName.empty() && !iLoc.empty()) {
                    tryAddGame(dName, "Epic", wutil::utf8ToWide(iLoc), "", true);
                }
            }
        }
    }

    // 3. GOG Registry
    const wchar_t* gogRoots[] = { L"SOFTWARE\\WOW6432Node\\GOG.com\\Games", L"SOFTWARE\\GOG.com\\Games" };
    for (const wchar_t* gr : gogRoots) {
        HKEY hGog = nullptr;
        if (RegOpenKeyExW(HKEY_LOCAL_MACHINE, gr, 0, KEY_READ, &hGog) == ERROR_SUCCESS) {
            DWORD idx = 0;
            wchar_t sub[256];
            while (RegEnumKeyW(hGog, idx++, sub, 256) == ERROR_SUCCESS) {
                HKEY hSub = nullptr;
                if (RegOpenKeyExW(hGog, sub, 0, KEY_READ, &hSub) == ERROR_SUCCESS) {
                    wchar_t nm[256] = {}, pth[MAX_PATH] = {};
                    DWORD szN = sizeof(nm), szP = sizeof(pth);
                    RegQueryValueExW(hSub, L"gameName", nullptr, nullptr, (LPBYTE)nm, &szN);
                    RegQueryValueExW(hSub, L"path", nullptr, nullptr, (LPBYTE)pth, &szP);
                    RegCloseKey(hSub);
                    if (nm[0] && pth[0]) tryAddGame(wutil::wideToUtf8(nm), "GOG", pth, "", true);
                }
            }
            RegCloseKey(hGog);
        }
    }

    // 4. Common game roots across ALL fixed drives (plus Steam common folders for non-manifested games)
    std::vector<std::pair<std::wstring, std::string>> scanRoots;
    for (const auto& lib : steamLibs) {
        scanRoots.push_back({ lib + L"\\steamapps\\common", "Steam" });
    }
    wchar_t upBuf[MAX_PATH] = {};
    if (GetEnvironmentVariableW(L"USERPROFILE", upBuf, MAX_PATH) > 0) {
        scanRoots.push_back({ std::wstring(upBuf) + L"\\Epic Games", "Epic" });
    }
    // 3b. Known standalone compatibility-layer / runtime installs in %LOCALAPPDATA% (e.g. VODKA\fsr)
    std::wstring localApp = wutil::getLocalAppData();
    if (!localApp.empty()) {
        tryAddGame("VODKA", "Local", localApp + L"\\VODKA", "", true);
        tryAddGame("LARP",  "Local", localApp + L"\\LARP",  "", true);
    }

    wchar_t sysWinDir[MAX_PATH] = {};
    wchar_t sysDriveLetter = L'C';
    if (GetWindowsDirectoryW(sysWinDir, MAX_PATH) > 0 && sysWinDir[0]) {
        sysDriveLetter = (wchar_t)towupper(sysWinDir[0]);
    }
    wchar_t driveBuf[512] = {};
    DWORD dLen = GetLogicalDriveStringsW(511, driveBuf);
    for (DWORD off = 0; off < dLen && driveBuf[off] != L'\0'; ) {
        std::wstring root = driveBuf + off;
        off += (DWORD)root.size() + 1;
        if (GetDriveTypeW(root.c_str()) != DRIVE_FIXED) continue;
        if (root.back() != L'\\') root.push_back(L'\\');
        scanRoots.push_back({ root + L"Games", "Local" });
        scanRoots.push_back({ root + L"XboxGames", "Xbox" });
        scanRoots.push_back({ root + L"Epic Games", "Epic" });
        scanRoots.push_back({ root + L"GOG Games", "GOG" });
        scanRoots.push_back({ root + L"Program Files\\EA Games", "EA" });
        scanRoots.push_back({ root + L"Program Files (x86)\\Ubisoft\\Ubisoft Game Launcher\\games", "Ubisoft" });
        scanRoots.push_back({ root + L"Program Files (x86)\\DODI-Repacks", "Local" });
        // Non-system fixed drives: inspect immediate top-level folders ONLY (isExcludedPath enforces exclusions)
        if ((wchar_t)towupper(root[0]) != sysDriveLetter) {
            scanRoots.push_back({ root, "Local" });
        } else {
            tryAddGame("VODKA", "Local", root + L"VODKA", "", true);
        }
    }

    auto isDriveRoot = [](const std::wstring& p) {
        return p.size() == 3 && p[1] == L':' && p[2] == L'\\';
    };

    for (const auto& sr : scanRoots) {
        if (wutil::isExcludedPath(sr.first)) continue;
        std::error_code ec;
        if (!fs::exists(sr.first, ec) || !fs::is_directory(sr.first, ec)) continue;
        const bool isRootScan = isDriveRoot(sr.first);
        for (const auto& e : fs::directory_iterator(sr.first, fs::directory_options::skip_permission_denied, ec)) {
            if (ec) { ec.clear(); continue; }
            if (!e.is_directory(ec) || e.is_symlink(ec)) continue;
            std::wstring p = e.path().wstring();
            if (wutil::isExcludedPath(p)) continue;
            std::wstring leaf = e.path().filename().wstring();
            std::wstring ll = wutil::toLowerW(leaf);
            // Skip Windows/system/store/dev tool folders on non-system drive roots
            if (isRootScan) {
                if (ll == L"yedek" || ll == L"belgeler" || ll == L"$recycle.bin" || ll == L"system volume information" ||
                    ll == L"steamlibrary" || ll == L"program files" || ll == L"program files (x86)" || ll == L"programdata" ||
                    ll == L"windows" || ll == L"users" || ll == L"recovery" || ll == L"perflogs" || ll == L"msocache" ||
                    ll == L"games" || ll == L"xboxgames" || ll == L"epic games" || ll == L"gog games" ||
                    ll == L"downloads" || ll == L"desktop" || ll == L"videos" || ll == L"music" || ll == L"pictures" ||
                    ll == L"documents" || ll == L"onedrive" || ll == L"temp" || ll == L"tmp" ||
                    ll.rfind(L"optiscaler", 0) == 0 || ll.rfind(L"dlss", 0) == 0 ||
                    ll.rfind(L"fsr", 0) == 0 || ll.rfind(L"noexcuse", 0) == 0 || ll.rfind(L"backup", 0) == 0) {
                    continue;
                }
            }
            if (isNoisySubdir(leaf)) continue;
            std::string prettyName = cleanTitleForSearch(wutil::wideToUtf8(leaf));
            if (prettyName.empty()) prettyName = wutil::wideToUtf8(leaf);
            tryAddGame(prettyName, sr.second, p, "", true);
        }
    }

    // 5. User-added custom folders (may be exact game root OR parent library folder)
    for (const auto& cf : customFolders) {
        std::wstring cfw = wutil::utf8ToWide(cf);
        if (wutil::isExcludedPath(cfw)) continue;
        std::error_code ec;
        if (!fs::exists(cfw, ec) || !fs::is_directory(cfw, ec)) continue;
        // Try as a single game folder first
        std::wstring leaf = fs::path(cfw).filename().wstring();
        std::wstring directDll = findFfxDllDirRecursive(cfw, 4);
        if (!directDll.empty()) {
            tryAddGame(wutil::wideToUtf8(leaf), "Custom", cfw, "", true);
        } else {
            // Scan child folders as a library
            for (const auto& e : fs::directory_iterator(cfw, fs::directory_options::skip_permission_denied, ec)) {
                if (ec || !e.is_directory(ec) || e.is_symlink(ec)) continue;
                std::wstring p = e.path().wstring();
                if (wutil::isExcludedPath(p) || isNoisySubdir(e.path().filename().wstring())) continue;
                tryAddGame(wutil::wideToUtf8(e.path().filename().wstring()), "Custom", p, "", true);
            }
        }
    }

    std::sort(out.begin(), out.end(), [](const GameEntry& a, const GameEntry& b) {
        bool aMod = a.fgInstalled || a.srInstalled;
        bool bMod = b.fgInstalled || b.srInstalled;
        if (aMod != bMod) return aMod > bMod;
        return wutil::toLower(a.name) < wutil::toLower(b.name);
    });
    return out;
}

inline std::wstring findLocalCoverPath(const std::wstring& coversDir, const std::string& id, bool isHero) {
    const wchar_t* exts[] = { L".jpg", L".png", L".webp", L".jpeg" };
    std::wstring wid = wutil::utf8ToWide(id);
    std::wstring customPrefix = coversDir + L"\\" + (isHero ? L"custom_hero_" : L"custom_") + wid;
    for (const wchar_t* ext : exts) {
        std::wstring p = customPrefix + ext;
        if (GetFileAttributesW(p.c_str()) != INVALID_FILE_ATTRIBUTES) return p;
    }
    std::wstring prefix = coversDir + L"\\" + (isHero ? L"hero_" : L"cover_") + wid;
    for (const wchar_t* ext : exts) {
        std::wstring p = prefix + ext;
        if (GetFileAttributesW(p.c_str()) != INVALID_FILE_ATTRIBUTES) return p;
    }
    return L"";
}

inline bool hasCustomArtFile(const std::wstring& coversDir, const std::string& id, bool isHero) {
    const wchar_t* exts[] = { L".png", L".jpg", L".jpeg", L".webp" };
    std::wstring prefix = coversDir + L"\\" + (isHero ? L"custom_hero_" : L"custom_") + wutil::utf8ToWide(id);
    for (const wchar_t* ext : exts) {
        if (GetFileAttributesW((prefix + ext).c_str()) != INVALID_FILE_ATTRIBUTES) return true;
    }
    return false;
}

inline bool tryResolveCoverArt(GameEntry& g, const std::wstring& coversDir,
                               const std::vector<std::wstring>& steamLibs, bool allowOnline) {
    g.hasCustomCover = hasCustomArtFile(coversDir, g.id, false);
    g.hasCustomHero  = hasCustomArtFile(coversDir, g.id, true);
    // Check already-cached cover first
    if (!findLocalCoverPath(coversDir, g.id, false).empty()) {
        g.coverUrl = "/api/cover/" + g.id;
        if (!findLocalCoverPath(coversDir, g.id, true).empty()) g.heroUrl = "/api/hero/" + g.id;
        return true;
    }
    // Also reuse cached hero immediately if a previous run fetched hero but poster failed
    if (!findLocalCoverPath(coversDir, g.id, true).empty()) {
        g.heroUrl = "/api/hero/" + g.id;
        if (!allowOnline) {
            g.coverUrl = "/api/hero/" + g.id;
            return true;
        }
    }

    // Check Steam local librarycache (instant offline high-res!)
    if (!g.steamAppId.empty()) {
        std::wstring aid = wutil::utf8ToWide(g.steamAppId);
        for (const auto& lib : steamLibs) {
            std::wstring lc = lib + L"\\appcache\\librarycache";
            const std::wstring cands[] = {
                lc + L"\\" + aid + L"_library_600x900.jpg",
                lc + L"\\" + aid + L"\\library_600x900.jpg",
                lc + L"\\" + aid + L"\\library_600x900_2x.jpg",
                lc + L"\\" + aid + L"_header.jpg",
                lc + L"\\" + aid + L"\\header.jpg"
            };
            for (const auto& c : cands) {
                if (GetFileAttributesW(c.c_str()) != INVALID_FILE_ATTRIBUTES) {
                    std::error_code ec;
                    fs::create_directories(coversDir, ec);
                    fs::copy_file(c, coversDir + L"\\cover_" + wutil::utf8ToWide(g.id) + L".jpg",
                                  fs::copy_options::overwrite_existing, ec);
                    g.coverUrl = "/api/cover/" + g.id;
                    break;
                }
            }
            const std::wstring heroCands[] = {
                lc + L"\\" + aid + L"_library_hero.jpg",
                lc + L"\\" + aid + L"\\library_hero.jpg",
                lc + L"\\" + aid + L"_header.jpg"
            };
            for (const auto& hc : heroCands) {
                if (GetFileAttributesW(hc.c_str()) != INVALID_FILE_ATTRIBUTES) {
                    std::error_code ec;
                    fs::create_directories(coversDir, ec);
                    fs::copy_file(hc, coversDir + L"\\hero_" + wutil::utf8ToWide(g.id) + L".jpg",
                                  fs::copy_options::overwrite_existing, ec);
                    g.heroUrl = "/api/hero/" + g.id;
                    break;
                }
            }
            if (!g.coverUrl.empty()) return true;
        }
    }

    if (!allowOnline) return false;

    // For non-Steam games, resolve official Steam AppID via public storesearch API
    std::string appId = g.steamAppId;
    if (appId.empty()) {
        std::string term = cleanTitleForSearch(g.name);
        if (!term.empty()) {
            std::string url = "https://store.steampowered.com/api/storesearch/?term=" + wutil::urlEncode(term) + "&l=english&cc=US";
            std::vector<uint8_t> body;
            int st = 0;
            if (wutil::httpGet(url, body, &st, L"", 8000) && st == 200) {
                jmini::Value j;
                if (jmini::parse(std::string(body.begin(), body.end()), j)) {
                    auto* items = j.get("items");
                    if (items && items->isArr() && !items->arr.empty()) {
                        int idNum = items->arr[0].getInt("id", 0);
                        if (idNum > 0) {
                            appId = std::to_string(idNum);
                            g.steamAppId = appId;
                        }
                    }
                }
            }
        }
    }
    if (appId.empty()) return false;

    std::error_code ec;
    fs::create_directories(coversDir, ec);
    const std::string coverUrls[] = {
        "https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/" + appId + "/library_600x900_2x.jpg",
        "https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/" + appId + "/library_600x900.jpg",
        "https://cdn.cloudflare.steamstatic.com/steam/apps/" + appId + "/library_600x900_2x.jpg",
        "https://cdn.cloudflare.steamstatic.com/steam/apps/" + appId + "/library_600x900.jpg",
        "https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/" + appId + "/header.jpg",
        "https://cdn.cloudflare.steamstatic.com/steam/apps/" + appId + "/header.jpg"
    };
    std::wstring dstCover = coversDir + L"\\cover_" + wutil::utf8ToWide(g.id) + L".jpg";
    for (const auto& u : coverUrls) {
        std::vector<uint8_t> tmp;
        int st = 0;
        if (wutil::httpGet(u, tmp, &st, dstCover, 8000) && st == 200 && GetFileAttributesW(dstCover.c_str()) != INVALID_FILE_ATTRIBUTES) {
            std::error_code ec2;
            if (fs::file_size(dstCover, ec2) > 4096) {
                g.coverUrl = "/api/cover/" + g.id;
                break;
            }
            fs::remove(dstCover, ec2);
        }
    }
    std::wstring dstHero = coversDir + L"\\hero_" + wutil::utf8ToWide(g.id) + L".jpg";
    const std::string heroUrls[] = {
        "https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/" + appId + "/library_hero.jpg",
        "https://cdn.cloudflare.steamstatic.com/steam/apps/" + appId + "/library_hero.jpg",
        "https://cdn.cloudflare.steamstatic.com/steam/apps/" + appId + "/header.jpg"
    };
    for (const auto& u : heroUrls) {
        std::vector<uint8_t> tmp;
        int st = 0;
        if (wutil::httpGet(u, tmp, &st, dstHero, 8000) && st == 200 && GetFileAttributesW(dstHero.c_str()) != INVALID_FILE_ATTRIBUTES) {
            std::error_code ec2;
            if (fs::file_size(dstHero, ec2) > 4096) {
                g.heroUrl = "/api/hero/" + g.id;
                break;
            }
            fs::remove(dstHero, ec2);
        }
    }
    // Last-resort fallback: if hero exists but poster 404'd, reuse hero as cover!
    if (g.coverUrl.empty() && !g.heroUrl.empty()) {
        std::error_code ec2;
        fs::copy_file(dstHero, dstCover, fs::copy_options::overwrite_existing, ec2);
        if (!ec2) g.coverUrl = "/api/cover/" + g.id;
    }
    return !g.coverUrl.empty();
}

} // namespace scanner
