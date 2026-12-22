#ifndef _WIN32_WINNT
#define _WIN32_WINNT 0x0A00
#endif
#include <winsock2.h>
#include <ws2tcpip.h>
#include <windows.h>
#include <dxgi1_4.h>
#include "json_mini.h"
#include "win_util.h"
#include "game_scanner.h"
#include "updater.h"
#include "webview2_host.h"
#include "version.h"

#include <atomic>
#include <mutex>
#include <thread>
#include <map>
#include <deque>
#include <unordered_map>
#include <unordered_set>
#include <memory>
#include <chrono>
#include <random>
#include <sstream>
#include <cstdio>
#include <cstring>
#include <ctime>

static constexpr const char* LAUNCHER_VERSION = NE_LAUNCHER_VER_STR;
static constexpr const char* FG_REPO          = "versodv/noexcuse-fg";
static constexpr const char* SR_REPO          = "versodv/noexcuse-sr";
static constexpr const char* LAUNCHER_REPO    = "versodv/noexcuse-launcher";

struct AppState {
    std::wstring dataDir;
    std::wstring coversDir;
    std::wstring packagesDir;
    std::wstring settingsPath;
    std::wstring themeSyncPath;
    std::wstring logPath;
    uint64_t     themeSyncLastWrite = 0;
    int          themeSyncLastSeq   = 0;
    std::string  authToken;
    std::string  gpuName;
    UINT         gpuVendorId = 0;
    UINT         gpuDeviceId = 0;
    bool         isRdna4Gpu  = false;
    std::string  windowsVersion;

    std::mutex mtx;
    std::mutex pkgMtxFg;
    std::mutex pkgMtxSr;
    jmini::Value settings = jmini::Value::makeObj();
    std::vector<scanner::GameEntry> games;
    updater::ReleaseInfo relFg;
    updater::ReleaseInfo relSr;
    updater::ReleaseInfo relLauncher;
    std::map<std::string, std::shared_ptr<updater::JobState>> jobs;
    std::deque<std::string> jobOrder;
    std::unordered_set<std::string> activeGameOps;
    std::unordered_map<std::string, uint64_t> lastLaunchTickByGame;
    std::atomic<int> nextJobId{1};
    std::atomic<bool> updateAllBusy{false};

    std::atomic<uint64_t> lastPingTick{0};
    std::atomic<bool>     sawClientPing{false};
    std::atomic<bool>     quitFlag{false};
    std::atomic<bool>     headlessMode{false};
    std::atomic<bool>     coversBusy{false};
    std::atomic<bool>     coversPendingRescan{false};
    std::atomic<bool>     minimizeToTray{false};
};

static AppState g_app;

static void appLog(const std::string& msg) {
    wutil::appendLauncherLog(g_app.logPath, msg);
}

static std::string loadEmbeddedResource(int resId) {
    HRSRC hr = FindResourceW(nullptr, MAKEINTRESOURCEW(resId), RT_RCDATA);
    if (!hr) return "";
    HGLOBAL hg = LoadResource(nullptr, hr);
    if (!hg) return "";
    DWORD sz = SizeofResource(nullptr, hr);
    const char* p = (const char*)LockResource(hg);
    return (p && sz > 0) ? std::string(p, sz) : "";
}

static std::string genRandomToken() {
    std::random_device rd;
    std::mt19937_64 gen(rd());
    uint64_t a = gen(), b = gen();
    char buf[36];
    snprintf(buf, sizeof(buf), "%016llx%016llx", (unsigned long long)a, (unsigned long long)b);
    return buf;
}

struct GpuInfo {
    std::string name = "Unknown GPU";
    UINT vendorId = 0;
    UINT deviceId = 0;
    bool isRdna4  = false;
};

static bool isRdna4Adapter(UINT vendorId, UINT deviceId, const std::string& name) {
    if (vendorId != 0x1002u) return false;
    if ((deviceId & 0xFF00u) == 0x7500u) return true; // Navi 48 / Navi 44 (RX 9000 series)
    std::string lo = wutil::toLower(name);
    if (lo.find("rx 90") != std::string::npos || lo.find("rx90") != std::string::npos) return true;
    return false;
}

static GpuInfo detectGpuInfo() {
    GpuInfo info;
    IDXGIFactory4* fac = nullptr;
    if (FAILED(CreateDXGIFactory1(IID_PPV_ARGS(&fac))) || !fac) return info;
    IDXGIAdapter1* adp = nullptr;
    SIZE_T bestVram = 0;
    for (UINT i = 0; fac->EnumAdapters1(i, &adp) != DXGI_ERROR_NOT_FOUND; ++i) {
        DXGI_ADAPTER_DESC1 d{};
        adp->GetDesc1(&d);
        if (!(d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE) && d.DedicatedVideoMemory > bestVram) {
            bestVram = d.DedicatedVideoMemory;
            info.name     = wutil::wideToUtf8(d.Description);
            info.vendorId = d.VendorId;
            info.deviceId = d.DeviceId;
            info.isRdna4  = isRdna4Adapter(d.VendorId, d.DeviceId, info.name);
        }
        adp->Release();
    }
    fac->Release();
    return info;
}

static void saveSettingsLocked();
static bool isRunningUnderElevatedToken();
static bool dirNeedsAdmin(const std::wstring& dir);
static bool writeIniBatchSafe(const std::wstring& iniPath, const std::string& section,
                              const std::vector<std::pair<std::string, std::string>>& kvs,
                              std::string& outErr);

static std::string normalizeThemeName(const std::string& raw) {
    std::string s = wutil::toLower(wutil::trim(raw));
    if (s == "oled") return "minimal";
    if (s == "vice" || s == "fluent" || s == "tactical" || s == "minimal" ||
        s == "compact" || s == "classic" || s == "crimson" || s == "light") {
        return s;
    }
    return "vice";
}

static uint64_t getFileWriteTime64(const std::wstring& path) {
    WIN32_FILE_ATTRIBUTE_DATA fad{};
    if (!GetFileAttributesExW(path.c_str(), GetFileExInfoStandard, &fad)) return 0;
    return (uint64_t(fad.ftLastWriteTime.dwHighDateTime) << 32) | uint64_t(fad.ftLastWriteTime.dwLowDateTime);
}

static void writeThemeSyncIniLocked(bool syncEnabled, const std::string& theme, bool updateThemeValue) {
    if (g_app.themeSyncPath.empty()) return;
    int curSeq = (int)GetPrivateProfileIntW(L"ThemeSync", L"Seq", 0, g_app.themeSyncPath.c_str());
    int nextSeq = std::max(curSeq, g_app.themeSyncLastSeq) + 1;
    WritePrivateProfileStringW(L"ThemeSync", L"SyncEnabled", syncEnabled ? L"1" : L"0", g_app.themeSyncPath.c_str());
    if (updateThemeValue) {
        std::wstring wTh = wutil::utf8ToWide(normalizeThemeName(theme));
        WritePrivateProfileStringW(L"ThemeSync", L"Theme", wTh.c_str(), g_app.themeSyncPath.c_str());
        WritePrivateProfileStringW(L"ThemeSync", L"UpdatedBy", L"launcher", g_app.themeSyncPath.c_str());
    }
    std::wstring wSeq = std::to_wstring(nextSeq);
    WritePrivateProfileStringW(L"ThemeSync", L"Seq", wSeq.c_str(), g_app.themeSyncPath.c_str());
    g_app.themeSyncLastSeq = nextSeq;
    g_app.themeSyncLastWrite = getFileWriteTime64(g_app.themeSyncPath);
}

static void propagateThemeToGamesAsync(const std::string& theme) {
    std::string norm = normalizeThemeName(theme);
    std::vector<std::pair<std::string, std::wstring>> targets;
    {
        std::lock_guard<std::mutex> lk(g_app.mtx);
        for (const auto& g : g_app.games) {
            if (g.fgInstalled && !g.dllDir.empty()) {
                targets.push_back({g.id, wutil::utf8ToWide(g.dllDir)});
            }
        }
    }
    if (targets.empty()) return;
    std::thread([targets = std::move(targets), norm]() {
        for (const auto& item : targets) {
            const std::string& gid = item.first;
            const std::wstring& d  = item.second;
            std::wstring p = d + L"\\rdna3_mlfg.ini";
            if (GetFileAttributesW(p.c_str()) == INVALID_FILE_ATTRIBUTES) continue;
            std::string curIniTheme = normalizeThemeName(wutil::readIniValue(p, "Settings", "OverlayTheme", "vice"));
            if (curIniTheme == norm) {
                std::lock_guard<std::mutex> lk(g_app.mtx);
                for (auto& g : g_app.games) {
                    if (g.id == gid) { g.fgConfig["theme"] = jmini::Value::makeStr(norm); break; }
                }
                continue;
            }
            if (g_app.headlessMode.load() && dirNeedsAdmin(d) && !isRunningUnderElevatedToken()) {
                continue;
            }
            std::string err;
            if (writeIniBatchSafe(p, "Settings", {{"OverlayTheme", norm}}, err)) {
                std::lock_guard<std::mutex> lk(g_app.mtx);
                for (auto& g : g_app.games) {
                    if (g.id == gid) { g.fgConfig["theme"] = jmini::Value::makeStr(norm); break; }
                }
            }
        }
    }).detach();
}

static bool pollThemeSyncFromDisk(bool* outPropagated = nullptr) {
    if (outPropagated) *outPropagated = false;
    if (g_app.themeSyncPath.empty()) return false;
    uint64_t wt = getFileWriteTime64(g_app.themeSyncPath);
    if (wt == 0 || wt == g_app.themeSyncLastWrite) return false;

    int seq = (int)GetPrivateProfileIntW(L"ThemeSync", L"Seq", 0, g_app.themeSyncPath.c_str());
    bool syncEnabled = GetPrivateProfileIntW(L"ThemeSync", L"SyncEnabled", 1, g_app.themeSyncPath.c_str()) != 0;
    wchar_t thBuf[64] = {}, byBuf[64] = {};
    GetPrivateProfileStringW(L"ThemeSync", L"Theme", L"", thBuf, 64, g_app.themeSyncPath.c_str());
    GetPrivateProfileStringW(L"ThemeSync", L"UpdatedBy", L"", byBuf, 64, g_app.themeSyncPath.c_str());
    std::string th = wutil::wideToUtf8(thBuf);
    std::string by = wutil::toLower(wutil::wideToUtf8(byBuf));

    bool changed = false;
    std::string propagateTh;
    {
        std::lock_guard<std::mutex> lk(g_app.mtx);
        g_app.themeSyncLastWrite = wt;
        if (seq > g_app.themeSyncLastSeq) {
            g_app.themeSyncLastSeq = seq;
            bool curSync = g_app.settings.getBool("syncThemeWithOverlay", true);
            if (curSync != syncEnabled) {
                g_app.settings["syncThemeWithOverlay"] = jmini::Value::makeBool(syncEnabled);
                changed = true;
            }
            if (syncEnabled && !th.empty() && by == "overlay") {
                std::string norm = normalizeThemeName(th);
                if (normalizeThemeName(g_app.settings.getStr("theme", "vice")) != norm) {
                    g_app.settings["theme"] = jmini::Value::makeStr(norm);
                    g_app.settings["accentColor"] = jmini::Value::makeStr("");
                    if (auto* dfg = g_app.settings.get("defaultFgConfig"); dfg && dfg->isObj()) {
                        g_app.settings["defaultFgConfig"]["theme"] = jmini::Value::makeStr(norm);
                    }
                    changed = true;
                    propagateTh = norm;
                }
            }
            if (changed) saveSettingsLocked();
        }
    }
    if (!propagateTh.empty()) {
        if (outPropagated) *outPropagated = true;
        propagateThemeToGamesAsync(propagateTh);
    }
    return changed;
}

static void reconcileThemeSyncOnStartup() {
    bool alreadyPropagated = false;
    if (GetFileAttributesW(g_app.themeSyncPath.c_str()) != INVALID_FILE_ATTRIBUTES) {
        pollThemeSyncFromDisk(&alreadyPropagated);
    } else {
        std::lock_guard<std::mutex> lk(g_app.mtx);
        writeThemeSyncIniLocked(g_app.settings.getBool("syncThemeWithOverlay", true),
                                g_app.settings.getStr("theme", "vice"), true);
    }
    if (!alreadyPropagated) {
        std::string curTheme;
        bool syncOn = false;
        bool anyMismatch = false;
        {
            std::lock_guard<std::mutex> lk(g_app.mtx);
            syncOn = g_app.settings.getBool("syncThemeWithOverlay", true);
            curTheme = normalizeThemeName(g_app.settings.getStr("theme", "vice"));
            if (syncOn) {
                for (const auto& g : g_app.games) {
                    if (g.fgInstalled && !g.dllDir.empty()) {
                        if (normalizeThemeName(g.fgConfig.getStr("theme", "vice")) != curTheme) {
                            anyMismatch = true;
                            break;
                        }
                    }
                }
            }
        }
        if (syncOn && anyMismatch) {
            propagateThemeToGamesAsync(curTheme);
        }
    }
}

static std::vector<std::pair<std::string, std::string>> buildFgIniKvs(const jmini::Value& fg) {
    std::vector<std::pair<std::string, std::string>> kvs;
    kvs.push_back({"ConfigVersion", "158"});
    if (fg.get("mode")) {
        std::string m = wutil::trim(fg.getStr("mode"));
        std::string ml = wutil::toLower(m);
        if (ml == "auto" || ml == "dfg" || ml == "0" || ml.empty()) {
            m = "DFG";
        } else {
            int mv = std::clamp(atoi(m.c_str()), 2, 6);
            m = std::to_string(mv);
            if (!fg.get("multiplier")) {
                kvs.push_back({"FrameGenMultiplier", m});
            }
        }
        kvs.push_back({"FrameGenMode", m});
    }
    if (fg.get("multiplier"))           kvs.push_back({"FrameGenMultiplier", std::to_string(std::clamp(fg.getInt("multiplier", 4), 2, 6))});
    if (fg.get("vrrMode"))              kvs.push_back({"AutoVrrCap", std::to_string(std::clamp(fg.getInt("vrrMode", 1), 0, 2))});
    if (fg.get("manualHz"))             kvs.push_back({"ManualVrrHz", std::to_string(std::clamp(fg.getInt("manualHz", 144), 30, 600))});
    if (fg.get("dfgAuto"))              kvs.push_back({"DfgAuto", fg.getInt("dfgAuto", 1) ? "1" : "0"});
    if (fg.get("dfgTarget"))            kvs.push_back({"DfgTargetFps", std::to_string(std::clamp(fg.getInt("dfgTarget", 180), 40, 600))});
    if (fg.get("depthAware"))           kvs.push_back({"DepthAwareMfg", fg.getInt("depthAware", 0) ? "1" : "0"});
    if (fg.get("fgGuard"))              kvs.push_back({"FgGuardMfg", fg.getInt("fgGuard", 0) ? "1" : "0"});
    if (fg.get("antiGhostMfg"))         kvs.push_back({"AntiGhostMfg", fg.getInt("antiGhostMfg", 0) ? "1" : "0"});
    else if (fg.get("antiGhost"))       kvs.push_back({"AntiGhostMfg", fg.getInt("antiGhost", 0) ? "1" : "0"});
    if (fg.get("highPrioPresentQueue")) kvs.push_back({"HighPriorityPresentQueue", fg.getInt("highPrioPresentQueue", 1) ? "1" : "0"});
    if (fg.get("tearFree"))             kvs.push_back({"TearFree", fg.getInt("tearFree", 0) ? "1" : "0"});
    if (fg.get("theme"))                kvs.push_back({"OverlayTheme", normalizeThemeName(fg.getStr("theme", "vice"))});
    if (fg.get("rdna2Int8"))            kvs.push_back({"RDNA2Int8", std::to_string(std::clamp(fg.getInt("rdna2Int8", 3), 0, 3))});
    if (fg.get("neuralScale")) {
        int ns = fg.getInt("neuralScale", 0);
        if (ns != 50 && ns != 75 && ns != 100) ns = 0;
        kvs.push_back({"NeuralScale", std::to_string(ns)});
    }
    if (fg.get("telemetry"))            kvs.push_back({"Telemetry", fg.getInt("telemetry", 1) ? "1" : "0"});
    if (fg.get("blockInput"))           kvs.push_back({"BlockInputInMenu", fg.getInt("blockInput", 1) ? "1" : "0"});
    if (fg.get("disableHudless"))       kvs.push_back({"DisableHudless", std::to_string(std::clamp(fg.getInt("disableHudless", 0), 0, 2))});
    if (fg.get("menuKey"))              kvs.push_back({"MenuKey", fg.getStr("menuKey", "Home")});
    if (fg.get("fpsCounter"))           kvs.push_back({"FpsCounter", fg.getInt("fpsCounter", 0) ? "1" : "0"});
    if (fg.get("fpsCounterKey"))        kvs.push_back({"FpsCounterKey", fg.getStr("fpsCounterKey", "PageUp")});
    return kvs;
}

static std::vector<std::pair<std::string, std::string>> buildSrIniKvs(const jmini::Value& sr) {
    std::vector<std::pair<std::string, std::string>> kvs;
    if (sr.get("mode"))      kvs.push_back({"Mode", scanner::normalizeSrMode(sr.getStr("mode", "FSR4+"))});
    if (sr.get("sharpness")) kvs.push_back({"Sharpness", scanner::normalizeSrSharpness(sr.getStr("sharpness", "Auto"))});
    return kvs;
}

static jmini::Value defaultSettings() {
    jmini::Value s = jmini::Value::makeObj();
    s["theme"]                = jmini::Value::makeStr("vice");
    s["syncThemeWithOverlay"] = jmini::Value::makeBool(true);
    s["accentColor"]         = jmini::Value::makeStr("");
    s["cardSize"]            = jmini::Value::makeStr("normal");   // compact, normal, large
    s["coverStyle"]          = jmini::Value::makeStr("portrait"); // portrait, landscape
    s["blurPx"]              = jmini::Value::makeInt(18);
    s["surfaceOpacity"]      = jmini::Value::makeInt(76);
    s["language"]            = jmini::Value::makeStr("en");       // en, tr
    s["autoCheckUpdates"]    = jmini::Value::makeBool(true);
    s["autoDownloadUpdates"] = jmini::Value::makeBool(false);
    s["showHero"]            = jmini::Value::makeBool(true);
    s["reduceMotion"]        = jmini::Value::makeBool(false);
    s["minimizeToTray"]      = jmini::Value::makeBool(false);
    s["startWithWindows"]    = jmini::Value::makeBool(wutil::getRunAtStartup());
    s["customFolders"]       = jmini::Value::makeArr();
    s["gameOverrides"]       = jmini::Value::makeObj();
    s["windowBounds"]        = jmini::Value::makeObj();
    s["defaultFgConfig"]     = jmini::Value::makeObj();
    s["defaultSrConfig"]     = jmini::Value::makeObj();
    return s;
}

static void loadSettings() {
    jmini::Value def = defaultSettings();
    jmini::Value loaded;
    std::string txt = wutil::readTextFile(g_app.settingsPath);
    if (!txt.empty() && jmini::parse(txt, loaded) && loaded.isObj()) {
        for (const auto& kv : loaded.obj) def[kv.first] = kv.second;
    }
    def["theme"] = jmini::Value::makeStr(normalizeThemeName(def.getStr("theme", "vice")));
    def["startWithWindows"] = jmini::Value::makeBool(wutil::getRunAtStartup());
    g_app.minimizeToTray.store(def.getBool("minimizeToTray", false));
    {
        std::lock_guard<std::mutex> lk(g_app.mtx);
        g_app.settings = std::move(def);
    }
}

static void saveSettingsLocked() {
    wutil::writeTextFile(g_app.settingsPath, jmini::dump(g_app.settings, true));
}

static std::vector<std::string> getCustomFolders() {
    std::lock_guard<std::mutex> lk(g_app.mtx);
    std::vector<std::string> v;
    auto* arr = g_app.settings.get("customFolders");
    if (arr && arr->isArr()) {
        for (const auto& x : arr->arr) if (x.isStr() && !x.str.empty()) v.push_back(x.str);
    }
    return v;
}

static void startCoverFetchAsync() {
    if (g_app.coversBusy.exchange(true)) {
        g_app.coversPendingRescan.store(true);
        return;
    }
    std::thread([]() {
        auto steamLibs = scanner::getSteamLibraries();
        do {
            g_app.coversPendingRescan.store(false);
            std::vector<scanner::GameEntry> snap;
            {
                std::lock_guard<std::mutex> lk(g_app.mtx);
                snap = g_app.games;
            }
            for (auto& g : snap) {
                if (g_app.quitFlag.load()) break;
                bool hadCover = !g.coverUrl.empty();
                if (hadCover && !g.heroUrl.empty()) continue;
                if (scanner::tryResolveCoverArt(g, g_app.coversDir, steamLibs, true)) {
                    std::lock_guard<std::mutex> lk(g_app.mtx);
                    for (auto& dst : g_app.games) {
                        if (dst.id == g.id) {
                            if (dst.coverUrl.empty()) dst.coverUrl = g.coverUrl;
                            if (dst.heroUrl.empty())  dst.heroUrl  = g.heroUrl;
                            if (dst.steamAppId.empty()) dst.steamAppId = g.steamAppId;
                            break;
                        }
                    }
                }
            }
        } while (g_app.coversPendingRescan.load() && !g_app.quitFlag.load());
        g_app.coversBusy.store(false);
    }).detach();
}

static void rescanGames() {
    auto custom = getCustomFolders();
    auto list = scanner::scanAllGames(custom);
    auto steamLibs = scanner::getSteamLibraries();
    for (auto& g : list) {
        // Resolve local/cached covers immediately (offline, zero delay)
        scanner::tryResolveCoverArt(g, g_app.coversDir, steamLibs, false);
    }
    {
        std::lock_guard<std::mutex> lk(g_app.mtx);
        g_app.games = std::move(list);
    }
    startCoverFetchAsync();
}

static void refreshSingleGame(const std::string& gameId) {
    std::string dllDir;
    {
        std::lock_guard<std::mutex> lk(g_app.mtx);
        for (const auto& g : g_app.games) if (g.id == gameId) { dllDir = g.dllDir; break; }
    }
    if (dllDir.empty()) return;
    scanner::GameEntry tmp;
    {
        std::lock_guard<std::mutex> lk(g_app.mtx);
        for (const auto& g : g_app.games) if (g.id == gameId) { tmp = g; break; }
    }
    tmp.fgInstalled = false; tmp.srInstalled = false;
    tmp.fgVersion.clear(); tmp.srVersion.clear();
    tmp.stockFgVer.clear(); tmp.stockSrVer.clear();
    tmp.fgIsMonolithic = false; tmp.srIsMonolithic = false;
    tmp.srAbiVersion = -1; tmp.fgSupportsAbiV1 = false; tmp.abiStatus = "none";
    scanner::inspectFfxInDir(tmp, wutil::utf8ToWide(dllDir));
    std::lock_guard<std::mutex> lk(g_app.mtx);
    for (auto& g : g_app.games) if (g.id == gameId) { g = tmp; break; }
}

static void checkUpdatesSync() {
    auto fg = updater::fetchLatestRelease("fg", FG_REPO, g_app.packagesDir);
    auto sr = updater::fetchLatestRelease("sr", SR_REPO, g_app.packagesDir);
    auto ln = updater::fetchLatestRelease("launcher", LAUNCHER_REPO, g_app.packagesDir);
    std::lock_guard<std::mutex> lk(g_app.mtx);
    g_app.relFg = std::move(fg);
    g_app.relSr = std::move(sr);
    g_app.relLauncher = std::move(ln);
}

static jmini::Value gameToJson(const scanner::GameEntry& g, const std::string& latestFg, const std::string& latestSr) {
    jmini::Value o = jmini::Value::makeObj();
    o["id"]             = jmini::Value::makeStr(g.id);
    o["name"]           = jmini::Value::makeStr(g.name);
    o["source"]         = jmini::Value::makeStr(g.source);
    o["rootDir"]        = jmini::Value::makeStr(g.rootDir);
    o["dllDir"]         = jmini::Value::makeStr(g.dllDir);
    o["exePath"]        = jmini::Value::makeStr(g.exePath);
    o["steamAppId"]     = jmini::Value::makeStr(g.steamAppId);
    o["layout"]         = jmini::Value::makeStr(g.layout);
    o["hasFgDll"]       = jmini::Value::makeBool(g.hasFgDll);
    o["hasSrDll"]       = jmini::Value::makeBool(g.hasSrDll);
    o["hasMonoDll"]     = jmini::Value::makeBool(g.hasMonoDll);
    o["hasLoaderDll"]   = jmini::Value::makeBool(g.hasLoaderDll);
    o["hasFgBackup"]    = jmini::Value::makeBool(g.hasFgBackup);
    o["hasSrBackup"]    = jmini::Value::makeBool(g.hasSrBackup);
    o["hasMonoBackup"]  = jmini::Value::makeBool(g.hasMonoBackup);
    o["fgInstalled"]    = jmini::Value::makeBool(g.fgInstalled);
    o["srInstalled"]    = jmini::Value::makeBool(g.srInstalled);
    o["fgIsMonolithic"] = jmini::Value::makeBool(g.fgIsMonolithic);
    o["srIsMonolithic"] = jmini::Value::makeBool(g.srIsMonolithic);
    o["fgProxyDll"]     = jmini::Value::makeStr(g.fgProxyDll);
    o["fgVersion"]      = jmini::Value::makeStr(g.fgVersion);
    o["srVersion"]      = jmini::Value::makeStr(g.srVersion);
    o["stockFgVer"]     = jmini::Value::makeStr(g.stockFgVer);
    o["stockSrVer"]     = jmini::Value::makeStr(g.stockSrVer);
    o["srAbiVersion"]   = jmini::Value::makeInt(g.srAbiVersion);
    o["fgSupportsAbiV1"]= jmini::Value::makeBool(g.fgSupportsAbiV1);
    o["abiStatus"]      = jmini::Value::makeStr(g.abiStatus);
    o["coverUrl"]       = jmini::Value::makeStr(g.coverUrl);
    o["heroUrl"]        = jmini::Value::makeStr(g.heroUrl);
    o["hasCustomCover"] = jmini::Value::makeBool(g.hasCustomCover);
    o["hasCustomHero"]  = jmini::Value::makeBool(g.hasCustomHero);
    bool fgUpd = g.fgInstalled && !latestFg.empty() && wutil::compareSemVer(g.fgVersion, latestFg) < 0;
    bool srUpd = g.srInstalled && !latestSr.empty() && wutil::compareSemVer(g.srVersion, latestSr) < 0;
    o["fgUpdateAvail"]  = jmini::Value::makeBool(fgUpd);
    o["srUpdateAvail"]  = jmini::Value::makeBool(srUpd);
    o["fgConfig"]       = g.fgConfig;
    o["srConfig"]       = g.srConfig;
    o["antiCheatDetected"] = jmini::Value::makeBool(g.antiCheatDetected);
    jmini::Value acV = jmini::Value::makeArr();
    for (const auto& v : g.antiCheatVendors) acV.push(jmini::Value::makeStr(v));
    o["antiCheatVendors"] = std::move(acV);
    jmini::Value acM = jmini::Value::makeArr();
    for (const auto& m : g.antiCheatMatches) acM.push(jmini::Value::makeStr(m));
    o["antiCheatMatches"] = std::move(acM);
    jmini::Value ovOut = jmini::Value::makeObj();
    if (auto* ovs = g_app.settings.get("gameOverrides"); ovs && ovs->isObj()) {
        if (auto* go = ovs->get(g.id); go && go->isObj()) ovOut = *go;
    }
    o["override"] = std::move(ovOut);
    return o;
}

static jmini::Value buildStateJson() {
    std::lock_guard<std::mutex> lk(g_app.mtx);
    jmini::Value root = jmini::Value::makeObj();
    root["launcherVersion"] = jmini::Value::makeStr(LAUNCHER_VERSION);
    root["gpuName"]         = jmini::Value::makeStr(g_app.gpuName);
    root["isRdna4Gpu"]      = jmini::Value::makeBool(g_app.isRdna4Gpu);
    root["windowsVersion"]  = jmini::Value::makeStr(g_app.windowsVersion);
    root["dataDir"]         = jmini::Value::makeStr(wutil::wideToUtf8(g_app.dataDir));
    root["coversBusy"]      = jmini::Value::makeBool(g_app.coversBusy.load());
    root["settings"]        = g_app.settings;

    jmini::Value rels = jmini::Value::makeObj();
    rels["fg"]       = updater::releaseToJson(g_app.relFg);
    rels["sr"]       = updater::releaseToJson(g_app.relSr);
    rels["launcher"] = updater::releaseToJson(g_app.relLauncher);
    root["releases"] = std::move(rels);

    jmini::Value ga = jmini::Value::makeArr();
    int updCount = 0;
    for (const auto& g : g_app.games) {
        jmini::Value gj = gameToJson(g, g_app.relFg.latestTag, g_app.relSr.latestTag);
        if (gj.getBool("fgUpdateAvail") || gj.getBool("srUpdateAvail")) ++updCount;
        ga.push(std::move(gj));
    }
    root["games"] = std::move(ga);
    root["updateCount"] = jmini::Value::makeInt(updCount);
    return root;
}

static std::shared_ptr<updater::JobState> createJob(const std::string& title) {
    auto j = std::make_shared<updater::JobState>();
    j->id = "job_" + std::to_string(g_app.nextJobId.fetch_add(1));
    j->title = title;
    j->status = "running";
    j->progress = 2;
    std::lock_guard<std::mutex> lk(g_app.mtx);
    g_app.jobs[j->id] = j;
    g_app.jobOrder.push_back(j->id);
    // Prune oldest finished jobs to prevent unbounded memory growth
    size_t checked = 0;
    while (g_app.jobs.size() > 64 && checked < g_app.jobOrder.size()) {
        std::string frontId = g_app.jobOrder.front();
        g_app.jobOrder.pop_front();
        auto it = g_app.jobs.find(frontId);
        if (it == g_app.jobs.end()) continue;
        bool isRunning = false;
        {
            std::lock_guard<std::mutex> jlk(it->second->mtx);
            isRunning = (it->second->status == "running");
        }
        if (isRunning) {
            g_app.jobOrder.push_back(frontId);
            ++checked;
        } else {
            g_app.jobs.erase(it);
        }
    }
    return j;
}

struct ScopeGuard {
    std::function<void()> fn;
    explicit ScopeGuard(std::function<void()> f) : fn(std::move(f)) {}
    ~ScopeGuard() { if (fn) fn(); }
};

static bool ensurePackageReady(const std::string& comp, std::shared_ptr<updater::JobState> job, std::wstring& outPkgDir) {
    std::mutex& pMtx = (comp == "fg") ? g_app.pkgMtxFg : g_app.pkgMtxSr;
    std::lock_guard<std::mutex> plk(pMtx);
    updater::ReleaseInfo ri;
    {
        std::lock_guard<std::mutex> lk(g_app.mtx);
        ri = (comp == "fg") ? g_app.relFg : g_app.relSr;
    }
    if (!ri.isCached || ri.cachedPath.empty()) {
        std::string repo = (comp == "fg") ? FG_REPO : SR_REPO;
        job->log("Checking latest GitHub release for " + repo + "...");
        ri = updater::fetchLatestRelease(comp, repo, g_app.packagesDir);
        if (!ri.isCached) {
            if (!updater::downloadAndVerifyPackage(ri, g_app.packagesDir, job.get())) {
                return false;
            }
        }
        std::lock_guard<std::mutex> lk(g_app.mtx);
        if (comp == "fg") g_app.relFg = ri;
        else g_app.relSr = ri;
    }
    std::wstring resolved = updater::resolvePackageScriptDir(wutil::utf8ToWide(ri.cachedPath));
    if (resolved.empty()) return false;
    outPkgDir = resolved;
    return true;
}

static bool isRunningUnderElevatedToken();
static bool dirNeedsAdmin(const std::wstring& dir);

static bool runInstallScriptForGame(const std::wstring& pkgDir, const std::wstring& targetDir,
                                    bool uninstall, std::shared_ptr<updater::JobState> job) {
    std::wstring script = pkgDir + L"\\install_game.ps1";
    std::string scriptText = wutil::readTextFile(script);
    bool supportsExactDir = (scriptText.find("$ExactDir") != std::string::npos);
    std::wstring psInner = L"& " + wutil::psSingleQuote(script) +
                           L" -GameDir " + wutil::psSingleQuote(targetDir) +
                           (supportsExactDir ? L" -ExactDir" : L"") +
                           L" -NoGui" + (uninstall ? L" -Uninstall" : L"") +
                           L"; exit $LASTEXITCODE";

    if (dirNeedsAdmin(targetDir) && !isRunningUnderElevatedToken()) {
        job->log("[INFO] Target folder requires Administrator permission.");
        job->log("[INFO] Launching elevated PowerShell window — please accept the UAC prompt!");
        DWORD ec = 1;
        bool launched = wutil::runElevatedPowerShellCommand(psInner, 600000, &ec);
        if (launched && ec == 0) {
            job->log(uninstall ? "[OK] Elevated uninstall finished." : "[OK] Elevated install finished.");
            return true;
        }
        job->log("[ERROR] Elevated script failed or UAC cancelled (code=" + std::to_string(ec) + ").");
        return false;
    }

    std::wstring cmd = L"powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command \"" + psInner + L"\"";
    job->log("> " + wutil::wideToUtf8(cmd));
    int rc = wutil::runProcessStreaming(cmd, pkgDir, [&](const std::string& line) {
        job->log(line);
    }, 600000);
    if (rc != 0) {
        job->log("[WARN] Script exited with code " + std::to_string(rc));
        return false;
    }
    return true;
}

static bool writeIniBatchSafe(const std::wstring& iniPath, const std::string& section,
                              const std::vector<std::pair<std::string, std::string>>& kvs,
                              std::string& errOut) {
    if (kvs.empty()) return true;
    if (wutil::isExcludedPath(iniPath)) {
        errOut = "Access to this path is restricted.";
        return false;
    }
    std::wstring parentDir = fs::path(iniPath).parent_path().wstring();
    if (dirNeedsAdmin(parentDir) && !isRunningUnderElevatedToken()) {
        wchar_t tmpDirBuf[MAX_PATH] = {};
        GetTempPathW(MAX_PATH, tmpDirBuf);
        std::wstring tmpPath = std::wstring(tmpDirBuf) + L"noexcuse_ini_" +
                               std::to_wstring(GetCurrentProcessId()) + L"_" +
                               std::to_wstring(GetTickCount64()) + L".tmp";
        std::error_code ec;
        if (GetFileAttributesW(iniPath.c_str()) != INVALID_FILE_ATTRIBUTES) {
            fs::copy_file(iniPath, tmpPath, fs::copy_options::overwrite_existing, ec);
        }
        for (const auto& kv : kvs) {
            if (!wutil::writeIniValue(tmpPath, section, kv.first, kv.second)) {
                fs::remove(tmpPath, ec);
                errOut = "Failed to stage INI changes in temp folder.";
                return false;
            }
        }
        std::wstring psCmd = L"Copy-Item -LiteralPath " + wutil::psSingleQuote(tmpPath) +
                             L" -Destination " + wutil::psSingleQuote(iniPath) +
                             L" -Force; if ($?) { exit 0 } else { exit 1 }";
        DWORD exitCode = 1;
        bool ok = wutil::runElevatedPowerShellCommand(psCmd, 60000, &exitCode);
        fs::remove(tmpPath, ec);
        if (!ok || exitCode != 0) {
            errOut = "Administrator permission required (UAC cancelled or failed).";
            return false;
        }
        return true;
    }

    for (const auto& kv : kvs) {
        if (!wutil::writeIniValue(iniPath, section, kv.first, kv.second)) {
            errOut = "Failed to write " + wutil::wideToUtf8(fs::path(iniPath).filename().wstring()) +
                     " (check folder permissions or read-only attribute).";
            return false;
        }
    }
    return true;
}

static bool isRunningUnderElevatedToken() {
    BOOL elevated = FALSE;
    HANDLE tok = nullptr;
    if (OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &tok)) {
        TOKEN_ELEVATION te{};
        DWORD sz = sizeof(te);
        if (GetTokenInformation(tok, TokenElevation, &te, sz, &sz)) elevated = te.TokenIsElevated;
        CloseHandle(tok);
    }
    return elevated != FALSE;
}

static bool dirNeedsAdmin(const std::wstring& dir) {
    std::wstring testFile = dir + L"\\.noexcuse_write_test";
    HANDLE h = CreateFileW(testFile.c_str(), GENERIC_WRITE, 0, nullptr, CREATE_ALWAYS,
                           FILE_ATTRIBUTE_TEMPORARY | FILE_FLAG_DELETE_ON_CLOSE, nullptr);
    if (h != INVALID_HANDLE_VALUE) { CloseHandle(h); return false; }
    return GetLastError() == ERROR_ACCESS_DENIED;
}

static std::string mimeFromExt(const std::wstring& ext) {
    std::wstring e = wutil::toLowerW(ext);
    if (e == L".jpg" || e == L".jpeg") return "image/jpeg";
    if (e == L".png")  return "image/png";
    if (e == L".webp") return "image/webp";
    if (e == L".ico")  return "image/x-icon";
    return "application/octet-stream";
}

// ============================================================================
// Minimal Robust Loopback HTTP/1.1 Server (127.0.0.1 only)
// ============================================================================
static bool sendAll(SOCKET sock, const char* data, size_t len) {
    size_t sent = 0;
    while (sent < len) {
        int chunk = (int)std::min<size_t>(len - sent, 65536);
        int n = send(sock, data + sent, chunk, 0);
        if (n <= 0) return false;
        sent += (size_t)n;
    }
    return true;
}

static void sendHttpResp(SOCKET sock, int status, const char* statusText,
                         const std::string& contentType, const std::string& body,
                         const char* extraHeaders = "") {
    std::ostringstream hdr;
    hdr << "HTTP/1.1 " << status << " " << statusText << "\r\n"
        << "Content-Type: " << contentType << "\r\n"
        << "Content-Length: " << body.size() << "\r\n"
        << "Cache-Control: no-store\r\n"
        << "Connection: close\r\n"
        << extraHeaders
        << "\r\n";
    std::string h = hdr.str();
    if (!sendAll(sock, h.data(), h.size())) return;
    if (!body.empty()) sendAll(sock, body.data(), body.size());
}

static void sendJson(SOCKET sock, int status, const jmini::Value& v) {
    sendHttpResp(sock, status, status == 200 ? "OK" : "Error",
                 "application/json; charset=utf-8", jmini::dump(v));
}

static bool hasValidToken(const std::map<std::string, std::string>& headers) {
    auto it = headers.find("x-noexcuse-token");
    return (it != headers.end() && it->second == g_app.authToken);
}

static void handleClient(SOCKET sock) {
    DWORD rcvTimeout = 10000;
    setsockopt(sock, SOL_SOCKET, SO_RCVTIMEO, (const char*)&rcvTimeout, sizeof(rcvTimeout));

    std::string req;
    req.reserve(4096);
    char buf[4096];
    size_t hdrEnd = std::string::npos;
    size_t contentLen = 0;

    for (;;) {
        int n = recv(sock, buf, sizeof(buf), 0);
        if (n <= 0) break;
        req.append(buf, n);
        if (hdrEnd == std::string::npos) {
            hdrEnd = req.find("\r\n\r\n");
            if (hdrEnd != std::string::npos) {
                std::string hdrPart = req.substr(0, hdrEnd);
                std::istringstream iss(hdrPart);
                std::string ln;
                while (std::getline(iss, ln)) {
                    size_t col = ln.find(':');
                    if (col != std::string::npos) {
                        std::string k = wutil::toLower(wutil::trim(ln.substr(0, col)));
                        if (k == "content-length") {
                            contentLen = (size_t)strtoul(wutil::trim(ln.substr(col + 1)).c_str(), nullptr, 10);
                        }
                    }
                }
            }
        }
        if (hdrEnd != std::string::npos && req.size() >= hdrEnd + 4 + contentLen) break;
        if (req.size() > 8u * 1024u * 1024u) break;
    }

    if (hdrEnd == std::string::npos) { closesocket(sock); return; }

    std::string hdrPart = req.substr(0, hdrEnd);
    std::string body = req.substr(hdrEnd + 4, std::min(contentLen, req.size() - (hdrEnd + 4)));

    std::istringstream iss(hdrPart);
    std::string reqLine;
    if (!std::getline(iss, reqLine)) { closesocket(sock); return; }
    if (!reqLine.empty() && reqLine.back() == '\r') reqLine.pop_back();
    size_t sp1 = reqLine.find(' '), sp2 = reqLine.rfind(' ');
    if (sp1 == std::string::npos || sp2 == sp1) { closesocket(sock); return; }
    std::string method = reqLine.substr(0, sp1);
    std::string fullPath = reqLine.substr(sp1 + 1, sp2 - sp1 - 1);
    size_t qm = fullPath.find('?');
    std::string path = (qm == std::string::npos) ? fullPath : fullPath.substr(0, qm);

    std::map<std::string, std::string> headers;
    std::string ln;
    while (std::getline(iss, ln)) {
        if (!ln.empty() && ln.back() == '\r') ln.pop_back();
        size_t col = ln.find(':');
        if (col != std::string::npos) {
            headers[wutil::toLower(wutil::trim(ln.substr(0, col)))] = wutil::trim(ln.substr(col + 1));
        }
    }

    // ---- Static embedded UI ----
    if (method == "GET" && (path == "/" || path == "/index.html")) {
        std::string html = loadEmbeddedResource(101);
        size_t p = html.find("__NE_TOKEN__");
        if (p != std::string::npos) html.replace(p, 12, g_app.authToken);
        sendHttpResp(sock, 200, "OK", "text/html; charset=utf-8", html);
        closesocket(sock); return;
    }
    if (method == "GET" && path == "/styles.css") {
        sendHttpResp(sock, 200, "OK", "text/css; charset=utf-8", loadEmbeddedResource(102));
        closesocket(sock); return;
    }
    if (method == "GET" && path == "/app.js") {
        sendHttpResp(sock, 200, "OK", "application/javascript; charset=utf-8", loadEmbeddedResource(103));
        closesocket(sock); return;
    }
    if (method == "GET" && path == "/favicon.ico") {
        sendHttpResp(sock, 200, "OK", "image/x-icon", loadEmbeddedResource(104));
        closesocket(sock); return;
    }

    // ---- Cover / Hero Art ----
    if (method == "GET" && (path.rfind("/api/cover/", 0) == 0 || path.rfind("/api/hero/", 0) == 0)) {
        bool isHero = (path.rfind("/api/hero/", 0) == 0);
        std::string id = path.substr(isHero ? 10 : 11);
        if (id.empty() || id.find('/') != std::string::npos || id.find('\\') != std::string::npos ||
            id.find("..") != std::string::npos || id.find(':') != std::string::npos) {
            sendHttpResp(sock, 400, "Bad Request", "text/plain", "invalid");
            closesocket(sock); return;
        }
        std::wstring fp = scanner::findLocalCoverPath(g_app.coversDir, id, isHero);
        if (fp.empty() && isHero) fp = scanner::findLocalCoverPath(g_app.coversDir, id, false);
        std::vector<uint8_t> img;
        if (!fp.empty() && wutil::readBinaryFile(fp, img)) {
            std::string imgStr((const char*)img.data(), img.size());
            sendHttpResp(sock, 200, "OK", mimeFromExt(fs::path(fp).extension().wstring()), imgStr,
                         "Cache-Control: max-age=3600\r\n");
        } else {
            sendHttpResp(sock, 404, "Not Found", "text/plain", "");
        }
        closesocket(sock); return;
    }

    // ---- Authenticated API ----
    if (!hasValidToken(headers)) {
        jmini::Value err = jmini::Value::makeObj();
        err["error"] = jmini::Value::makeStr("Unauthorized");
        sendJson(sock, 401, err);
        closesocket(sock); return;
    }

    // Any authenticated request proves the UI window is still alive.
    g_app.lastPingTick.store(GetTickCount64());
    g_app.sawClientPing.store(true);

    if (method == "POST" && path == "/api/ping") {
        bool synced = pollThemeSyncFromDisk();
        jmini::Value ok = jmini::Value::makeObj();
        ok["ok"] = jmini::Value::makeBool(true);
        {
            std::lock_guard<std::mutex> lk(g_app.mtx);
            ok["theme"] = jmini::Value::makeStr(normalizeThemeName(g_app.settings.getStr("theme", "vice")));
            ok["syncThemeWithOverlay"] = jmini::Value::makeBool(g_app.settings.getBool("syncThemeWithOverlay", true));
        }
        if (synced) ok["themeChanged"] = jmini::Value::makeBool(true);
        sendJson(sock, 200, ok);
        closesocket(sock); return;
    }

    if (method == "POST" && path == "/api/bye") {
        uint64_t byeTick = GetTickCount64();
        jmini::Value ok = jmini::Value::makeObj(); ok["ok"] = jmini::Value::makeBool(true);
        sendJson(sock, 200, ok);
        closesocket(sock);
        std::thread([byeTick]() {
            Sleep(2500);
            if (g_app.lastPingTick.load() <= byeTick) {
                g_app.quitFlag.store(true);
            }
        }).detach();
        return;
    }

    if (method == "GET" && path == "/api/state") {
        pollThemeSyncFromDisk();
        sendJson(sock, 200, buildStateJson());
        closesocket(sock); return;
    }

    if (method == "POST" && path == "/api/scan") {
        rescanGames();
        sendJson(sock, 200, buildStateJson());
        closesocket(sock); return;
    }

    if (method == "POST" && path == "/api/updates/check") {
        checkUpdatesSync();
        sendJson(sock, 200, buildStateJson());
        closesocket(sock); return;
    }

    if (method == "POST" && path == "/api/updates/download") {
        jmini::Value reqJ;
        jmini::parse(body, reqJ);
        std::string comp = reqJ.getStr("component", "fg");
        if (comp != "fg" && comp != "sr") comp = "fg";
        auto job = createJob(std::string("Download ") + (comp == "fg" ? "NoExcuse-FG" : "NoExcuse-SR"));
        std::thread([job, comp]() {
            std::mutex& pMtx = (comp == "fg") ? g_app.pkgMtxFg : g_app.pkgMtxSr;
            std::lock_guard<std::mutex> plk(pMtx);
            updater::ReleaseInfo ri;
            std::string repo = (comp == "fg") ? FG_REPO : SR_REPO;
            job->log("Fetching latest release metadata from " + repo + "...");
            ri = updater::fetchLatestRelease(comp, repo, g_app.packagesDir);
            bool ok = updater::downloadAndVerifyPackage(ri, g_app.packagesDir, job.get());
            if (ok) {
                std::lock_guard<std::mutex> lk(g_app.mtx);
                if (comp == "fg") g_app.relFg = ri;
                else g_app.relSr = ri;
            }
            job->finish(ok, ok ? 0 : 1);
        }).detach();
        sendJson(sock, 200, job->toJson());
        closesocket(sock); return;
    }

    if (method == "POST" && path == "/api/install") {
        jmini::Value reqJ;
        jmini::parse(body, reqJ);
        std::string gid = reqJ.getStr("gameId");
        bool wantFg = reqJ.getBool("installFg", false);
        bool wantSr = reqJ.getBool("installSr", false);
        bool ackAc  = reqJ.getBool("acknowledgeAntiCheatRisk", false);
        bool skippedSrRdna4 = false;
        if (g_app.isRdna4Gpu && wantSr) {
            wantSr = false;
            skippedSrRdna4 = true;
            appLog("[RDNA4] RDNA 4 detected — native FSR 4 active, skipping NoExcuse-SR for gameId=" + gid);
        }
        if (!wantFg && !wantSr) {
            jmini::Value e = jmini::Value::makeObj();
            e["error"] = jmini::Value::makeStr(skippedSrRdna4
                ? "RDNA 4 detected — native FSR 4 active, skipping NoExcuse-SR."
                : "Select at least one component (FG or SR).");
            sendJson(sock, 400, e); closesocket(sock); return;
        }
        scanner::GameEntry g;
        bool found = false;
        bool busy = false;
        bool needsAcConfirm = false;
        {
            std::lock_guard<std::mutex> lk(g_app.mtx);
            for (const auto& x : g_app.games) if (x.id == gid) { g = x; found = true; break; }
            if (found) {
                if (g.antiCheatDetected && !ackAc) {
                    needsAcConfirm = true;
                } else if (g_app.activeGameOps.count(gid)) {
                    busy = true;
                } else {
                    g_app.activeGameOps.insert(gid);
                }
            }
        }
        if (!found) {
            jmini::Value e = jmini::Value::makeObj(); e["error"] = jmini::Value::makeStr("Game not found");
            sendJson(sock, 404, e); closesocket(sock); return;
        }
        auto joinVendors = [](const std::vector<std::string>& vs) {
            std::string s;
            for (size_t i = 0; i < vs.size(); ++i) {
                if (i) s += ", ";
                s += vs[i];
            }
            return s;
        };
        if (needsAcConfirm) {
            std::string vstr = joinVendors(g.antiCheatVendors);
            appLog("[ANTI-CHEAT] Blocked unconfirmed install for " + g.name + " (vendors=" + vstr + ")");
            jmini::Value e = jmini::Value::makeObj();
            e["error"] = jmini::Value::makeStr("Anti-Cheat detected — explicit user confirmation is required before installing.");
            e["code"]  = jmini::Value::makeStr("ANTI_CHEAT_CONFIRM_REQUIRED");
            jmini::Value acV = jmini::Value::makeArr();
            for (const auto& v : g.antiCheatVendors) acV.push(jmini::Value::makeStr(v));
            e["antiCheatVendors"] = std::move(acV);
            jmini::Value acM = jmini::Value::makeArr();
            for (const auto& m : g.antiCheatMatches) acM.push(jmini::Value::makeStr(m));
            e["antiCheatMatches"] = std::move(acM);
            sendJson(sock, 403, e); closesocket(sock); return;
        }
        if (busy) {
            jmini::Value e = jmini::Value::makeObj(); e["error"] = jmini::Value::makeStr("Another operation is already running for this game.");
            sendJson(sock, 409, e); closesocket(sock); return;
        }
        if (g.antiCheatDetected && ackAc) {
            appLog("[ANTI-CHEAT] User confirmed risk and proceeded with install for " + g.name + " (vendors=" + joinVendors(g.antiCheatVendors) + ")");
        }
        std::string title = "Install: " + g.name;
        if (wantFg && wantSr) title += " (FG + SR)";
        else if (wantFg) title += " (FG)";
        else if (wantSr) title += " (SR)";
        auto job = createJob(title);
        std::thread([job, g, wantFg, wantSr, skippedSrRdna4]() {
            ScopeGuard opGuard([&]() {
                std::lock_guard<std::mutex> lk(g_app.mtx);
                g_app.activeGameOps.erase(g.id);
            });
            bool allOk = true;
            std::wstring targetDir = wutil::utf8ToWide(g.dllDir);
            if (skippedSrRdna4) {
                job->log("[INFO] RDNA 4 detected — native FSR 4 active, skipping NoExcuse-SR.");
            }
            if (wantSr && allOk) {
                job->log("=== Step: Installing NoExcuse-SR ===");
                job->setProgress(15);
                std::wstring pkgDir;
                if (ensurePackageReady("sr", job, pkgDir)) {
                    job->setProgress(35);
                    allOk = runInstallScriptForGame(pkgDir, targetDir, false, job);
                } else allOk = false;
            }
            if (wantFg && allOk) {
                job->log("=== Step: Installing NoExcuse-FG ===");
                job->setProgress(60);
                std::wstring pkgDir;
                if (ensurePackageReady("fg", job, pkgDir)) {
                    job->setProgress(75);
                    allOk = runInstallScriptForGame(pkgDir, targetDir, false, job);
                } else allOk = false;
            }
            refreshSingleGame(g.id);
            if (wantFg && allOk) {
                std::string syncTheme;
                bool syncOn = false;
                {
                    std::lock_guard<std::mutex> lk(g_app.mtx);
                    syncOn = g_app.settings.getBool("syncThemeWithOverlay", true);
                    syncTheme = normalizeThemeName(g_app.settings.getStr("theme", "vice"));
                }
                if (syncOn) {
                    std::wstring iniP = targetDir + L"\\rdna3_mlfg.ini";
                    if (GetFileAttributesW(iniP.c_str()) != INVALID_FILE_ATTRIBUTES &&
                        normalizeThemeName(wutil::readIniValue(iniP, "Settings", "OverlayTheme", "vice")) != syncTheme) {
                        std::string terr;
                        if (writeIniBatchSafe(iniP, "Settings", {{"OverlayTheme", syncTheme}}, terr)) {
                            refreshSingleGame(g.id);
                        }
                    }
                }
            }
            job->log(allOk ? "[DONE] Completed cleanly!" : "[FAILED] Check log details above.");
            job->finish(allOk, allOk ? 0 : 1);
        }).detach();
        sendJson(sock, 200, job->toJson());
        closesocket(sock); return;
    }

    if (method == "POST" && path == "/api/uninstall") {
        jmini::Value reqJ;
        jmini::parse(body, reqJ);
        std::string gid = reqJ.getStr("gameId");
        bool rmFg = reqJ.getBool("removeFg", true);
        bool rmSr = reqJ.getBool("removeSr", true);
        scanner::GameEntry g;
        bool found = false;
        bool busy = false;
        {
            std::lock_guard<std::mutex> lk(g_app.mtx);
            for (const auto& x : g_app.games) if (x.id == gid) { g = x; found = true; break; }
            if (found) {
                if (g_app.activeGameOps.count(gid)) busy = true;
                else g_app.activeGameOps.insert(gid);
            }
        }
        if (!found) {
            jmini::Value e = jmini::Value::makeObj(); e["error"] = jmini::Value::makeStr("Game not found");
            sendJson(sock, 404, e); closesocket(sock); return;
        }
        if (busy) {
            jmini::Value e = jmini::Value::makeObj(); e["error"] = jmini::Value::makeStr("Another operation is already running for this game.");
            sendJson(sock, 409, e); closesocket(sock); return;
        }
        auto job = createJob("Uninstall: " + g.name);
        std::thread([job, g, rmFg, rmSr]() {
            ScopeGuard opGuard([&]() {
                std::lock_guard<std::mutex> lk(g_app.mtx);
                g_app.activeGameOps.erase(g.id);
            });
            bool allOk = true;
            std::wstring targetDir = wutil::utf8ToWide(g.dllDir);
            if (rmFg && g.fgInstalled) {
                std::wstring pkgDir;
                if (ensurePackageReady("fg", job, pkgDir)) {
                    job->log("=== Removing NoExcuse-FG ===");
                    allOk = runInstallScriptForGame(pkgDir, targetDir, true, job) && allOk;
                } else {
                    job->log("[ERROR] NoExcuse-FG package not available for uninstall.");
                    allOk = false;
                }
            }
            if (rmSr && g.srInstalled) {
                std::wstring pkgDir;
                if (ensurePackageReady("sr", job, pkgDir)) {
                    job->log("=== Removing NoExcuse-SR ===");
                    allOk = runInstallScriptForGame(pkgDir, targetDir, true, job) && allOk;
                } else {
                    job->log("[ERROR] NoExcuse-SR package not available for uninstall.");
                    allOk = false;
                }
            }
            refreshSingleGame(g.id);
            job->finish(allOk, allOk ? 0 : 1);
        }).detach();
        sendJson(sock, 200, job->toJson());
        closesocket(sock); return;
    }

    if (method == "POST" && path == "/api/update-all") {
        jmini::Value reqJ;
        if (!body.empty()) jmini::parse(body, reqJ);
        bool ackAc = reqJ.getBool("acknowledgeAntiCheatRisk", false);
        if (g_app.updateAllBusy.exchange(true)) {
            jmini::Value e = jmini::Value::makeObj(); e["error"] = jmini::Value::makeStr("Update All is already running.");
            sendJson(sock, 409, e); closesocket(sock); return;
        }
        auto job = createJob("Update All Installed Games");
        std::thread([job, ackAc]() {
            ScopeGuard busyGuard([]() { g_app.updateAllBusy.store(false); });
            std::string lFg, lSr;
            std::vector<scanner::GameEntry> snap;
            {
                std::lock_guard<std::mutex> lk(g_app.mtx);
                lFg = g_app.relFg.latestTag;
                lSr = g_app.relSr.latestTag;
                snap = g_app.games;
            }
            std::vector<std::pair<scanner::GameEntry, int>> todo;
            for (const auto& g : snap) {
                int mask = 0;
                if (!g_app.isRdna4Gpu && g.srInstalled && !lSr.empty() && wutil::compareSemVer(g.srVersion, lSr) < 0) mask |= 2;
                if (g.fgInstalled && !lFg.empty() && wutil::compareSemVer(g.fgVersion, lFg) < 0) mask |= 1;
                if (mask) todo.push_back({g, mask});
            }
            if (todo.empty()) {
                job->log("[OK] All games are already up to date!");
                job->finish(true, 0);
                return;
            }
            bool allOk = true;
            for (size_t i = 0; i < todo.size(); ++i) {
                auto& g = todo[i].first;
                int mask = todo[i].second;
                if (g.antiCheatDetected && !ackAc) {
                    job->log("[SKIP] " + g.name + " — Anti-Cheat detected; open game drawer to confirm risk and update individually.");
                    appLog("[ANTI-CHEAT] Skipped " + g.name + " in Update All (confirmation required)");
                    continue;
                }
                bool locked = false;
                {
                    std::lock_guard<std::mutex> lk(g_app.mtx);
                    if (!g_app.activeGameOps.count(g.id)) {
                        g_app.activeGameOps.insert(g.id);
                        locked = true;
                    }
                }
                if (!locked) {
                    job->log("[SKIP] " + g.name + " is busy with another operation.");
                    continue;
                }
                ScopeGuard opGuard([&]() {
                    std::lock_guard<std::mutex> lk(g_app.mtx);
                    g_app.activeGameOps.erase(g.id);
                });
                job->log("=== Updating " + g.name + " ===");
                job->setProgress((int)((i * 100) / todo.size()));
                std::wstring td = wutil::utf8ToWide(g.dllDir);
                if (mask & 2) {
                    std::wstring pkg;
                    if (ensurePackageReady("sr", job, pkg)) allOk = runInstallScriptForGame(pkg, td, false, job) && allOk;
                    else allOk = false;
                }
                if (mask & 1) {
                    std::wstring pkg;
                    if (ensurePackageReady("fg", job, pkg)) allOk = runInstallScriptForGame(pkg, td, false, job) && allOk;
                    else allOk = false;
                }
                refreshSingleGame(g.id);
            }
            job->finish(allOk, allOk ? 0 : 1);
        }).detach();
        sendJson(sock, 200, job->toJson());
        closesocket(sock); return;
    }

    if (method == "GET" && path.rfind("/api/jobs/", 0) == 0) {
        std::string jid = path.substr(10);
        std::shared_ptr<updater::JobState> j;
        {
            std::lock_guard<std::mutex> lk(g_app.mtx);
            auto it = g_app.jobs.find(jid);
            if (it != g_app.jobs.end()) j = it->second;
        }
        if (j) sendJson(sock, 200, j->toJson());
        else { jmini::Value e = jmini::Value::makeObj(); e["error"] = jmini::Value::makeStr("Not found"); sendJson(sock, 404, e); }
        closesocket(sock); return;
    }

    if (method == "POST" && path == "/api/game/config") {
        jmini::Value reqJ;
        jmini::parse(body, reqJ);
        std::string gid = reqJ.getStr("gameId");
        std::wstring dllDir;
        {
            std::lock_guard<std::mutex> lk(g_app.mtx);
            for (const auto& g : g_app.games) if (g.id == gid) { dllDir = wutil::utf8ToWide(g.dllDir); break; }
        }
        if (dllDir.empty()) {
            jmini::Value e = jmini::Value::makeObj(); e["error"] = jmini::Value::makeStr("Game not found");
            sendJson(sock, 404, e); closesocket(sock); return;
        }
        std::string saveErr;
        if (auto* fg = reqJ.get("fg"); fg && fg->isObj()) {
            std::wstring p = dllDir + L"\\rdna3_mlfg.ini";
            auto kvs = buildFgIniKvs(*fg);
            if (!writeIniBatchSafe(p, "Settings", kvs, saveErr)) {
                jmini::Value e = jmini::Value::makeObj();
                e["error"] = jmini::Value::makeStr(saveErr);
                sendJson(sock, 403, e);
                closesocket(sock);
                return;
            }
        }
        if (auto* sr = reqJ.get("sr"); sr && sr->isObj()) {
            std::wstring p = dllDir + L"\\noexcuse_sr.ini";
            auto kvs = buildSrIniKvs(*sr);
            if (!writeIniBatchSafe(p, "NoExcuseSR", kvs, saveErr)) {
                jmini::Value e = jmini::Value::makeObj();
                e["error"] = jmini::Value::makeStr(saveErr);
                sendJson(sock, 403, e);
                closesocket(sock);
                return;
            }
        }
        refreshSingleGame(gid);
        sendJson(sock, 200, buildStateJson());
        closesocket(sock); return;
    }

    if (method == "POST" && path == "/api/game/launch") {
        static constexpr uint64_t kLaunchCooldownMs = 3500ULL;
        jmini::Value reqJ; jmini::parse(body, reqJ);
        std::string gid = reqJ.getStr("gameId");
        scanner::GameEntry g; bool found = false;
        bool deduplicated = false;
        uint64_t remainingMs = 0;
        std::string customExe, launchArgs;
        {
            std::lock_guard<std::mutex> lk(g_app.mtx);
            for (const auto& x : g_app.games) if (x.id == gid) { g = x; found = true; break; }
            if (found) {
                uint64_t nowTick = GetTickCount64();
                auto it = g_app.lastLaunchTickByGame.find(gid);
                if (it != g_app.lastLaunchTickByGame.end() && (nowTick - it->second) < kLaunchCooldownMs) {
                    deduplicated = true;
                    remainingMs = kLaunchCooldownMs - (nowTick - it->second);
                } else {
                    g_app.lastLaunchTickByGame[gid] = nowTick;
                    if (!g_app.settings.get("gameOverrides") || !g_app.settings["gameOverrides"].isObj()) {
                        g_app.settings["gameOverrides"] = jmini::Value::makeObj();
                    }
                    auto& ov = g_app.settings["gameOverrides"][gid];
                    if (!ov.isObj()) ov = jmini::Value::makeObj();
                    customExe  = ov.getStr("customExe");
                    launchArgs = ov.getStr("launchArgs");
                    ov["lastPlayed"] = jmini::Value::makeNum((double)time(nullptr));
                    saveSettingsLocked();
                }
            }
        }
        if (!found) {
            jmini::Value e = jmini::Value::makeObj(); e["error"] = jmini::Value::makeStr("Game not found");
            sendJson(sock, 404, e); closesocket(sock); return;
        }
        if (deduplicated) {
            appLog("[DEBOUNCE] Ignored duplicate launch for " + g.name + " (cooldown " + std::to_string(remainingMs) + "ms remaining)");
            jmini::Value ok = jmini::Value::makeObj();
            ok["ok"] = jmini::Value::makeBool(true);
            ok["deduplicated"] = jmini::Value::makeBool(true);
            ok["cooldownRemainingMs"] = jmini::Value::makeInt((int)remainingMs);
            sendJson(sock, 200, ok);
            closesocket(sock); return;
        }
        auto clearLaunchCooldown = [&]() {
            std::lock_guard<std::mutex> lk(g_app.mtx);
            g_app.lastLaunchTickByGame.erase(gid);
        };
        std::wstring argsW = wutil::utf8ToWide(launchArgs);
        HINSTANCE shRes = nullptr;
        std::string launchedDesc;
        if (!customExe.empty() && !wutil::isExcludedPathUtf8(customExe)) {
            std::wstring exe = wutil::utf8ToWide(customExe);
            std::wstring wd  = fs::path(exe).parent_path().wstring();
            shRes = ShellExecuteW(nullptr, L"open", exe.c_str(), argsW.empty() ? nullptr : argsW.c_str(), wd.c_str(), SW_SHOWNORMAL);
            launchedDesc = "custom EXE (" + customExe + ")";
        } else if (g.source == "Steam" && !g.steamAppId.empty() && argsW.empty()) {
            std::wstring uri = L"steam://rungameid/" + wutil::utf8ToWide(g.steamAppId);
            shRes = ShellExecuteW(nullptr, L"open", uri.c_str(), nullptr, nullptr, SW_SHOWNORMAL);
            launchedDesc = "Steam URI (appid=" + g.steamAppId + ")";
        } else if (!g.exePath.empty()) {
            std::wstring exe = wutil::utf8ToWide(g.exePath);
            std::wstring wd  = fs::path(exe).parent_path().wstring();
            shRes = ShellExecuteW(nullptr, L"open", exe.c_str(), argsW.empty() ? nullptr : argsW.c_str(), wd.c_str(), SW_SHOWNORMAL);
            launchedDesc = "EXE (" + g.exePath + ")";
        } else {
            clearLaunchCooldown();
            appLog("[WARN] Launch skipped (no EXE found) for " + g.name + " | root=" + g.rootDir);
            jmini::Value e = jmini::Value::makeObj();
            e["error"] = jmini::Value::makeStr("No executable found for " + g.name + ". Set a Custom EXE in game settings.");
            sendJson(sock, 400, e); closesocket(sock); return;
        }
        INT_PTR rc = (INT_PTR)shRes;
        if (rc <= 32) {
            clearLaunchCooldown();
            appLog("[ERROR] Launch failed (ShellExecute=" + std::to_string((int)rc) + ") for " + g.name + " via " + launchedDesc);
            jmini::Value e = jmini::Value::makeObj();
            e["error"] = jmini::Value::makeStr("Failed to launch " + g.name + " (Windows error " + std::to_string((int)rc) + ").");
            sendJson(sock, 500, e); closesocket(sock); return;
        }
        appLog("Launched " + g.name + " via " + launchedDesc);
        jmini::Value ok = jmini::Value::makeObj(); ok["ok"] = jmini::Value::makeBool(true);
        sendJson(sock, 200, ok);
        closesocket(sock); return;
    }

    if (method == "POST" && path == "/api/game/open-folder") {
        jmini::Value reqJ; jmini::parse(body, reqJ);
        std::string gid = reqJ.getStr("gameId");
        std::wstring dllDir;
        {
            std::lock_guard<std::mutex> lk(g_app.mtx);
            for (const auto& g : g_app.games) if (g.id == gid) { dllDir = wutil::utf8ToWide(g.dllDir); break; }
        }
        if (!dllDir.empty()) ShellExecuteW(nullptr, L"open", dllDir.c_str(), nullptr, nullptr, SW_SHOWNORMAL);
        jmini::Value ok = jmini::Value::makeObj(); ok["ok"] = jmini::Value::makeBool(!dllDir.empty());
        sendJson(sock, 200, ok);
        closesocket(sock); return;
    }

    if (method == "GET" && path.rfind("/api/game/logs/", 0) == 0) {
        std::string gid = path.substr(15);
        std::wstring dllDir;
        {
            std::lock_guard<std::mutex> lk(g_app.mtx);
            for (const auto& g : g_app.games) if (g.id == gid) { dllDir = wutil::utf8ToWide(g.dllDir); break; }
        }
        std::string fgLog, fgSrc = "rdna_mlfg.log";
        if (!dllDir.empty()) {
            fgLog = wutil::readTailLines(dllDir + L"\\rdna_mlfg.log", 120);
        }
        if (fgLog.empty()) {
            std::string fb = wutil::readTailLines(wutil::getLocalAppData() + L"\\RDNA3-MLFG\\last_run.log", 120);
            if (!fb.empty()) { fgLog = std::move(fb); fgSrc = "%LOCALAPPDATA%\\RDNA3-MLFG\\last_run.log"; }
        }
        std::string srLog, srSrc = "fsr412_rdna3_opt.log (game dir)";
        if (!dllDir.empty()) {
            srLog = wutil::readTailLines(dllDir + L"\\fsr412_rdna3_opt.log", 120);
        }
        if (srLog.empty()) {
            std::string fb = wutil::readTailLines(wutil::getLocalAppData() + L"\\FSR412_RDNA3_Opt\\fsr412_rdna3_opt.log", 120);
            if (!fb.empty()) { srLog = std::move(fb); srSrc = "%LOCALAPPDATA%\\FSR412_RDNA3_Opt\\fsr412_rdna3_opt.log"; }
        }
        jmini::Value o = jmini::Value::makeObj();
        o["fgLog"]       = jmini::Value::makeStr(fgLog);
        o["fgLogSource"] = jmini::Value::makeStr(fgSrc);
        o["srLog"]       = jmini::Value::makeStr(srLog);
        o["srLogSource"] = jmini::Value::makeStr(srSrc);
        sendJson(sock, 200, o);
        closesocket(sock); return;
    }

    if (method == "POST" && path == "/api/game/custom-cover") {
        jmini::Value reqJ; jmini::parse(body, reqJ);
        std::string gid = reqJ.getStr("gameId");
        bool isHero = (reqJ.getStr("kind", "cover") == "hero");
        if (!gid.empty() && gid.find('/') == std::string::npos && gid.find('\\') == std::string::npos && gid.find("..") == std::string::npos) {
            std::wstring picked = wutil::pickImageFileDialog();
            if (!picked.empty() && !wutil::isExcludedPath(picked)) {
                std::error_code ec;
                fs::create_directories(g_app.coversDir, ec);
                std::wstring ext = wutil::toLowerW(fs::path(picked).extension().wstring());
                if (ext != L".jpg" && ext != L".jpeg" && ext != L".png" && ext != L".webp") ext = L".png";
                std::wstring prefix = g_app.coversDir + L"\\" + (isHero ? L"custom_hero_" : L"custom_") + wutil::utf8ToWide(gid);
                for (const wchar_t* e2 : { L".jpg", L".jpeg", L".png", L".webp" }) {
                    fs::remove(prefix + e2, ec);
                }
                fs::copy_file(picked, prefix + ext, fs::copy_options::overwrite_existing, ec);
                std::lock_guard<std::mutex> lk(g_app.mtx);
                for (auto& g : g_app.games) if (g.id == gid) {
                    if (isHero) {
                        g.hasCustomHero = true;
                        g.heroUrl = "/api/hero/" + gid + "?t=" + std::to_string(GetTickCount64());
                    } else {
                        g.hasCustomCover = true;
                        g.coverUrl = "/api/cover/" + gid + "?t=" + std::to_string(GetTickCount64());
                    }
                    break;
                }
            }
        }
        sendJson(sock, 200, buildStateJson());
        closesocket(sock); return;
    }

    if (method == "POST" && path == "/api/game/reset-art") {
        jmini::Value reqJ; jmini::parse(body, reqJ);
        std::string gid = reqJ.getStr("gameId");
        if (!gid.empty() && gid.find('/') == std::string::npos && gid.find('\\') == std::string::npos && gid.find("..") == std::string::npos) {
            std::error_code ec;
            std::wstring wid = wutil::utf8ToWide(gid);
            for (const wchar_t* e2 : { L".jpg", L".jpeg", L".png", L".webp" }) {
                fs::remove(g_app.coversDir + L"\\custom_" + wid + e2, ec);
                fs::remove(g_app.coversDir + L"\\custom_hero_" + wid + e2, ec);
            }
            auto steamLibs = scanner::getSteamLibraries();
            {
                std::lock_guard<std::mutex> lk(g_app.mtx);
                for (auto& g : g_app.games) if (g.id == gid) {
                    g.hasCustomCover = false;
                    g.hasCustomHero = false;
                    g.coverUrl.clear();
                    g.heroUrl.clear();
                    scanner::tryResolveCoverArt(g, g_app.coversDir, steamLibs, false);
                    break;
                }
            }
            startCoverFetchAsync();
        }
        sendJson(sock, 200, buildStateJson());
        closesocket(sock); return;
    }

    if (method == "POST" && path == "/api/game/override") {
        jmini::Value reqJ;
        if (jmini::parse(body, reqJ) && reqJ.isObj()) {
            std::string gid = reqJ.getStr("gameId");
            if (!gid.empty()) {
                std::lock_guard<std::mutex> lk(g_app.mtx);
                if (!g_app.settings.get("gameOverrides") || !g_app.settings["gameOverrides"].isObj()) {
                    g_app.settings["gameOverrides"] = jmini::Value::makeObj();
                }
                auto& ov = g_app.settings["gameOverrides"][gid];
                if (!ov.isObj()) ov = jmini::Value::makeObj();
                for (const char* k : { "customName", "pinned", "hidden", "customExe", "launchArgs" }) {
                    if (auto* v = reqJ.get(k)) ov[k] = *v;
                }
                saveSettingsLocked();
            }
        }
        sendJson(sock, 200, buildStateJson());
        closesocket(sock); return;
    }

    if (method == "POST" && path == "/api/game/pick-exe") {
        jmini::Value reqJ; jmini::parse(body, reqJ);
        std::string gid = reqJ.getStr("gameId");
        std::wstring initDir;
        {
            std::lock_guard<std::mutex> lk(g_app.mtx);
            for (const auto& g : g_app.games) if (g.id == gid) { initDir = wutil::utf8ToWide(g.dllDir); break; }
        }
        std::wstring picked = wutil::pickExeFileDialog(initDir);
        if (!picked.empty() && !wutil::isExcludedPath(picked) && !gid.empty()) {
            std::lock_guard<std::mutex> lk(g_app.mtx);
            if (!g_app.settings.get("gameOverrides") || !g_app.settings["gameOverrides"].isObj()) {
                g_app.settings["gameOverrides"] = jmini::Value::makeObj();
            }
            auto& ov = g_app.settings["gameOverrides"][gid];
            if (!ov.isObj()) ov = jmini::Value::makeObj();
            ov["customExe"] = jmini::Value::makeStr(wutil::normalizeSlashes(wutil::wideToUtf8(picked)));
            saveSettingsLocked();
        }
        sendJson(sock, 200, buildStateJson());
        closesocket(sock); return;
    }

    if (method == "POST" && path == "/api/updates/self-update") {
        auto job = createJob("Update NoExcuse Launcher");
        std::thread([job]() {
            updater::ReleaseInfo ri = updater::fetchLatestRelease("launcher", LAUNCHER_REPO, g_app.packagesDir);
            std::wstring setupPath;
            if (!updater::downloadLauncherSetup(ri, g_app.packagesDir, job.get(), setupPath)) {
                appLog("Self-update failed for tag " + ri.latestTag);
                job->finish(false, 1);
                return;
            }
            job->log("[OK] Launching silent updater: " + wutil::wideToUtf8(setupPath));
            appLog("Launching self-update installer: " + wutil::wideToUtf8(setupPath));
            HINSTANCE hi = ShellExecuteW(nullptr, L"open", setupPath.c_str(), L"/S",
                                         fs::path(setupPath).parent_path().wstring().c_str(), SW_SHOWNORMAL);
            if ((intptr_t)hi > 32) {
                job->finish(true, 0);
                appLog("Self-update installer started; signaling immediate graceful exit.");
                g_app.quitFlag.store(true);
            } else {
                job->log("[ERROR] Failed to launch setup executable.");
                job->finish(false, 1);
            }
        }).detach();
        sendJson(sock, 200, job->toJson());
        closesocket(sock); return;
    }

    auto buildCacheInfoJson = [&]() -> jmini::Value {
        auto addStat = [](jmini::Value& obj, const char* key, const std::wstring& p) {
            auto ds = wutil::computeDirStats(p);
            jmini::Value e = jmini::Value::makeObj();
            e["bytes"]  = jmini::Value::makeNum((double)ds.bytes);
            e["files"]  = jmini::Value::makeNum((double)ds.files);
            e["exists"] = jmini::Value::makeBool(ds.exists);
            obj[key] = std::move(e);
        };
        std::wstring local = wutil::getLocalAppData();
        jmini::Value o = jmini::Value::makeObj();
        addStat(o, "packages",    g_app.packagesDir);
        addStat(o, "fgCache",     local + L"\\RDNA3-MLFG");
        addStat(o, "srCache",     local + L"\\FSR412_RDNA3_Opt");
        addStat(o, "covers",      g_app.coversDir);
        addStat(o, "launcherLog", g_app.logPath);
        return o;
    };

    if (method == "GET" && path == "/api/cache/info") {
        sendJson(sock, 200, buildCacheInfoJson());
        closesocket(sock); return;
    }

    if (method == "POST" && path == "/api/cache/clear") {
        jmini::Value reqJ; jmini::parse(body, reqJ);
        std::string target = reqJ.getStr("target");
        std::wstring local = wutil::getLocalAppData();
        std::error_code ec;
        if (target == "packages_old") {
            for (const char* comp : { "fg", "sr" }) {
                std::string bestTag;
                updater::findBestCachedPackage(g_app.packagesDir, comp, bestTag);
                std::wstring compDir = g_app.packagesDir + L"\\" + wutil::utf8ToWide(comp);
                if (!fs::exists(compDir, ec)) continue;
                for (const auto& e : fs::directory_iterator(compDir, fs::directory_options::skip_permission_denied, ec)) {
                    if (ec) { ec.clear(); continue; }
                    if (!e.is_directory(ec)) continue;
                    std::string tag = wutil::wideToUtf8(e.path().filename().wstring());
                    if (!bestTag.empty() && tag != bestTag && !wutil::isExcludedPath(e.path().wstring())) {
                        fs::remove_all(e.path(), ec);
                    }
                }
            }
            // Also prune old cached launcher setup versions (keep latest tag only)
            {
                std::wstring lnDir = g_app.packagesDir + L"\\launcher";
                if (fs::exists(lnDir, ec) && fs::is_directory(lnDir, ec)) {
                    std::string bestLnTag;
                    std::string bestLnTagAny;
                    for (const auto& e : fs::directory_iterator(lnDir, fs::directory_options::skip_permission_denied, ec)) {
                        if (ec) { ec.clear(); continue; }
                        if (!e.is_directory(ec)) continue;
                        std::string tag = wutil::wideToUtf8(e.path().filename().wstring());
                        if (bestLnTagAny.empty() || wutil::compareSemVer(tag, bestLnTagAny) > 0) {
                            bestLnTagAny = tag;
                        }
                        bool hasExe = false;
                        std::error_code ec2;
                        for (const auto& f : fs::directory_iterator(e.path(), fs::directory_options::skip_permission_denied, ec2)) {
                            if (ec2) { ec2.clear(); continue; }
                            if (f.is_regular_file(ec2) && wutil::toLowerW(f.path().extension().wstring()) == L".exe") {
                                hasExe = true;
                                break;
                            }
                        }
                        if (hasExe && (bestLnTag.empty() || wutil::compareSemVer(tag, bestLnTag) > 0)) {
                            bestLnTag = tag;
                        }
                    }
                    if (bestLnTag.empty()) bestLnTag = bestLnTagAny;
                    for (const auto& e : fs::directory_iterator(lnDir, fs::directory_options::skip_permission_denied, ec)) {
                        if (ec) { ec.clear(); continue; }
                        if (!e.is_directory(ec)) continue;
                        std::string tag = wutil::wideToUtf8(e.path().filename().wstring());
                        if (!bestLnTag.empty() && tag != bestLnTag && !wutil::isExcludedPath(e.path().wstring())) {
                            fs::remove_all(e.path(), ec);
                        }
                    }
                }
            }
            appLog("Cleared old cached packages (fg/sr/launcher).");
        } else if (target == "packages_all") {
            if (!wutil::isExcludedPath(g_app.packagesDir)) {
                fs::remove_all(g_app.packagesDir, ec);
                fs::create_directories(g_app.packagesDir, ec);
                std::lock_guard<std::mutex> lk(g_app.mtx);
                g_app.relFg.isCached = false; g_app.relFg.cachedPath.clear();
                g_app.relSr.isCached = false; g_app.relSr.cachedPath.clear();
                g_app.relLauncher.isCached = false; g_app.relLauncher.cachedPath.clear();
            }
            appLog("Cleared all cached packages.");
        } else if (target == "fg_cache") {
            std::wstring p = local + L"\\RDNA3-MLFG";
            if (!local.empty() && !wutil::isExcludedPath(p)) fs::remove_all(p, ec);
            appLog("Cleared FG cache directory.");
        } else if (target == "sr_cache") {
            std::wstring p = local + L"\\FSR412_RDNA3_Opt";
            if (!local.empty() && !wutil::isExcludedPath(p)) fs::remove_all(p, ec);
            appLog("Cleared SR cache directory.");
        } else if (target == "covers") {
            if (fs::exists(g_app.coversDir, ec)) {
                for (const auto& e : fs::directory_iterator(g_app.coversDir, fs::directory_options::skip_permission_denied, ec)) {
                    if (ec) { ec.clear(); continue; }
                    if (!e.is_regular_file(ec)) continue;
                    std::wstring fn = wutil::toLowerW(e.path().filename().wstring());
                    if (fn.rfind(L"custom_", 0) == 0) continue; // Keep user custom artwork
                    fs::remove(e.path(), ec);
                }
            }
            appLog("Cleared automatic cover/hero cache (preserved custom artwork).");
        } else if (target == "launcher_log") {
            fs::remove(g_app.logPath, ec);
            fs::remove(g_app.logPath + L".old", ec);
        }
        sendJson(sock, 200, buildCacheInfoJson());
        closesocket(sock); return;
    }

    if (method == "GET" && path == "/api/launcher/log") {
        jmini::Value o = jmini::Value::makeObj();
        o["log"] = jmini::Value::makeStr(wutil::readTailLines(g_app.logPath, 200));
        sendJson(sock, 200, o);
        closesocket(sock); return;
    }

    if (method == "POST" && path == "/api/diagnostics/bundle") {
        jmini::Value reqJ; jmini::parse(body, reqJ);
        std::string filterGid = reqJ.getStr("gameId");
        bool openExp = reqJ.getBool("openExplorer", !g_app.headlessMode.load());
        if (g_app.headlessMode.load()) openExp = false;

        std::wstring local = wutil::getLocalAppData();
        std::wstring diagDir = g_app.dataDir + L"\\diagnostics";
        std::error_code ec;
        fs::create_directories(diagDir, ec);

        wchar_t tmpBase[MAX_PATH] = {};
        GetTempPathW(MAX_PATH, tmpBase);
        std::wstring stageDir = std::wstring(tmpBase) + L"noexcuse_diag_" + std::to_wstring(GetTickCount64());
        fs::create_directories(stageDir, ec);

        std::ostringstream rep;
        rep << "NoExcuse Launcher Diagnostic Report\r\n"
            << "Launcher Version: " << LAUNCHER_VERSION << "\r\n"
            << "Windows: " << g_app.windowsVersion << "\r\n"
            << "GPU: " << g_app.gpuName << "\r\n"
            << "Games Detected:\r\n";

        std::vector<scanner::GameEntry> snap;
        {
            std::lock_guard<std::mutex> lk(g_app.mtx);
            snap = g_app.games;
        }
        auto safeCopy = [&](const std::wstring& src, const std::wstring& dst) {
            if (!wutil::isExcludedPath(src) && GetFileAttributesW(src.c_str()) != INVALID_FILE_ATTRIBUTES) {
                std::error_code cec;
                fs::create_directories(fs::path(dst).parent_path(), cec);
                fs::copy_file(src, dst, fs::copy_options::overwrite_existing, cec);
            }
        };

        for (const auto& g : snap) {
            rep << "  - " << g.name << " [" << g.source << " | " << g.layout << "]"
                << " FG=" << (g.fgInstalled ? g.fgVersion : "none")
                << (g.fgProxyDll.empty() ? "" : (" (proxy=" + g.fgProxyDll + ")"))
                << " SR=" << (g.srInstalled ? g.srVersion : "none")
                << " ABI=" << g.abiStatus
                << " Backup(FG=" << (g.hasFgBackup ? 1 : 0) << ",SR=" << (g.hasSrBackup ? 1 : 0) << ",Mono=" << (g.hasMonoBackup ? 1 : 0) << ")\r\n";
            bool include = filterGid.empty() ? (g.fgInstalled || g.srInstalled) : (g.id == filterGid);
            if (include) {
                std::wstring gDir = stageDir + L"\\game_" + wutil::utf8ToWide(g.id);
                std::wstring dDir = wutil::utf8ToWide(g.dllDir);
                safeCopy(dDir + L"\\rdna3_mlfg.ini", gDir + L"\\rdna3_mlfg.ini");
                safeCopy(dDir + L"\\noexcuse_sr.ini", gDir + L"\\noexcuse_sr.ini");
                safeCopy(dDir + L"\\rdna_mlfg.log", gDir + L"\\rdna_mlfg.log");
                safeCopy(dDir + L"\\fsr412_rdna3_opt.log", gDir + L"\\fsr412_rdna3_opt.log");
            }
        }
        wutil::writeTextFile(stageDir + L"\\system_report.txt", rep.str());
        safeCopy(g_app.logPath, stageDir + L"\\launcher.log");
        safeCopy(local + L"\\RDNA3-MLFG\\last_run.log", stageDir + L"\\fg_last_run.log");
        safeCopy(local + L"\\FSR412_RDNA3_Opt\\fsr412_rdna3_opt.log", stageDir + L"\\sr_global.log");

        SYSTEMTIME st{};
        GetLocalTime(&st);
        wchar_t zName[96];
        swprintf(zName, 96, L"NoExcuse_Diag_%04d%02d%02d_%02d%02d%02d.zip",
                 st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond);
        std::wstring zipPath = diagDir + L"\\" + zName;

        std::wstring psCmd = L"powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "
                             L"\"Compress-Archive -Path " + wutil::psSingleQuote(stageDir + L"\\*") +
                             L" -DestinationPath " + wutil::psSingleQuote(zipPath) + L" -Force\"";
        int rc = wutil::runProcessStreaming(psCmd, diagDir, nullptr, 120000);
        fs::remove_all(stageDir, ec);

        if (rc != 0 || GetFileAttributesW(zipPath.c_str()) == INVALID_FILE_ATTRIBUTES) {
            jmini::Value e = jmini::Value::makeObj();
            e["error"] = jmini::Value::makeStr("Failed to create diagnostics ZIP (rc=" + std::to_string(rc) + ").");
            sendJson(sock, 500, e);
            closesocket(sock); return;
        }
        uint64_t zSz = fs::file_size(zipPath, ec);
        if (openExp) {
            std::wstring expArgs = L"/select,\"" + zipPath + L"\"";
            ShellExecuteW(nullptr, L"open", L"explorer.exe", expArgs.c_str(), nullptr, SW_SHOWNORMAL);
        }
        appLog("Created diagnostic bundle: " + wutil::wideToUtf8(zipPath));
        jmini::Value o = jmini::Value::makeObj();
        o["ok"]        = jmini::Value::makeBool(true);
        o["zipPath"]   = jmini::Value::makeStr(wutil::wideToUtf8(zipPath));
        o["sizeBytes"] = jmini::Value::makeNum((double)zSz);
        sendJson(sock, 200, o);
        closesocket(sock); return;
    }

    if (method == "POST" && path == "/api/profiles/export") {
        std::wstring outPath = wutil::pickSaveJsonFileDialog(L"noexcuse_launcher_profile.json");
        jmini::Value o = jmini::Value::makeObj();
        if (outPath.empty()) {
            o["ok"] = jmini::Value::makeBool(false);
            o["cancelled"] = jmini::Value::makeBool(true);
            sendJson(sock, 200, o);
            closesocket(sock); return;
        }
        std::string dumpStr;
        {
            std::lock_guard<std::mutex> lk(g_app.mtx);
            dumpStr = jmini::dump(g_app.settings, true);
        }
        bool ok = wutil::writeTextFile(outPath, dumpStr);
        o["ok"] = jmini::Value::makeBool(ok);
        o["path"] = jmini::Value::makeStr(wutil::wideToUtf8(outPath));
        sendJson(sock, ok ? 200 : 500, o);
        closesocket(sock); return;
    }

    if (method == "POST" && path == "/api/profiles/import") {
        std::wstring inPath = wutil::pickOpenJsonFileDialog();
        if (!inPath.empty() && !wutil::isExcludedPath(inPath)) {
            jmini::Value loaded;
            std::string txt = wutil::readTextFile(inPath);
            if (!jmini::parse(txt, loaded) || !loaded.isObj()) {
                jmini::Value e = jmini::Value::makeObj(); e["error"] = jmini::Value::makeStr("Invalid JSON profile file.");
                sendJson(sock, 400, e); closesocket(sock); return;
            }
            const char* allowedKeys[] = {
                "theme","accentColor","cardSize","coverStyle","blurPx","surfaceOpacity","language",
                "showHero","reduceMotion","autoCheckUpdates","autoDownloadUpdates","minimizeToTray",
                "defaultFgConfig","defaultSrConfig","gameOverrides"
            };
            std::lock_guard<std::mutex> lk(g_app.mtx);
            for (const char* k : allowedKeys) {
                if (auto* v = loaded.get(k)) g_app.settings[k] = *v;
            }
            g_app.minimizeToTray.store(g_app.settings.getBool("minimizeToTray", false));
            saveSettingsLocked();
            appLog("Imported profile from " + wutil::wideToUtf8(inPath));
        }
        sendJson(sock, 200, buildStateJson());
        closesocket(sock); return;
    }

    if (method == "POST" && path == "/api/profiles/apply-default") {
        jmini::Value reqJ; jmini::parse(body, reqJ);
        std::string filterGid = reqJ.getStr("gameId");
        jmini::Value defFg, defSr;
        std::vector<scanner::GameEntry> snap;
        {
            std::lock_guard<std::mutex> lk(g_app.mtx);
            if (auto* p = g_app.settings.get("defaultFgConfig"); p && p->isObj()) defFg = *p;
            if (auto* p = g_app.settings.get("defaultSrConfig"); p && p->isObj()) defSr = *p;
            snap = g_app.games;
        }
        int applied = 0;
        jmini::Value errs = jmini::Value::makeArr();
        for (const auto& g : snap) {
            if (!filterGid.empty() && g.id != filterGid) continue;
            std::wstring dDir = wutil::utf8ToWide(g.dllDir);
            bool didAny = false;
            std::string errMsg;
            if ((g.fgInstalled || !filterGid.empty()) && defFg.isObj() && !defFg.obj.empty()) {
                auto kvs = buildFgIniKvs(defFg);
                if (kvs.size() > 1) {
                    if (writeIniBatchSafe(dDir + L"\\rdna3_mlfg.ini", "Settings", kvs, errMsg)) didAny = true;
                    else errs.push(jmini::Value::makeStr(g.name + " (FG): " + errMsg));
                }
            }
            if ((g.srInstalled || !filterGid.empty()) && defSr.isObj() && !defSr.obj.empty()) {
                auto kvs = buildSrIniKvs(defSr);
                if (!kvs.empty()) {
                    if (writeIniBatchSafe(dDir + L"\\noexcuse_sr.ini", "NoExcuseSR", kvs, errMsg)) didAny = true;
                    else errs.push(jmini::Value::makeStr(g.name + " (SR): " + errMsg));
                }
            }
            if (didAny) { ++applied; refreshSingleGame(g.id); }
        }
        jmini::Value o = jmini::Value::makeObj();
        o["ok"] = jmini::Value::makeBool(errs.arr.empty());
        o["appliedCount"] = jmini::Value::makeInt(applied);
        o["errors"] = std::move(errs);
        sendJson(sock, 200, o);
        closesocket(sock); return;
    }

    if (method == "POST" && path == "/api/folders/add") {
        std::wstring picked = wutil::pickFolderDialog(L"Select Game Folder or Library Root");
        if (!picked.empty() && !wutil::isExcludedPath(picked)) {
            std::string utf = wutil::normalizeSlashes(wutil::wideToUtf8(picked));
            std::lock_guard<std::mutex> lk(g_app.mtx);
            auto& arr = g_app.settings["customFolders"];
            bool exists = false;
            for (const auto& x : arr.arr) if (wutil::toLower(x.str) == wutil::toLower(utf)) exists = true;
            if (!exists) { arr.push(jmini::Value::makeStr(utf)); saveSettingsLocked(); }
        }
        rescanGames();
        sendJson(sock, 200, buildStateJson());
        closesocket(sock); return;
    }

    if (method == "POST" && path == "/api/folders/remove") {
        jmini::Value reqJ; jmini::parse(body, reqJ);
        std::string p = wutil::toLower(reqJ.getStr("path"));
        {
            std::lock_guard<std::mutex> lk(g_app.mtx);
            auto& arr = g_app.settings["customFolders"];
            arr.arr.erase(std::remove_if(arr.arr.begin(), arr.arr.end(), [&](const jmini::Value& v) {
                return wutil::toLower(v.str) == p;
            }), arr.arr.end());
            saveSettingsLocked();
        }
        rescanGames();
        sendJson(sock, 200, buildStateJson());
        closesocket(sock); return;
    }

    if (method == "POST" && path == "/api/settings") {
        jmini::Value reqJ;
        std::string syncThemeToPropagate;
        if (jmini::parse(body, reqJ) && reqJ.isObj()) {
            std::lock_guard<std::mutex> lk(g_app.mtx);
            bool prevSync = g_app.settings.getBool("syncThemeWithOverlay", true);
            std::string prevTheme = normalizeThemeName(g_app.settings.getStr("theme", "vice"));
            bool themeUpdated = false;
            bool syncUpdated = false;
            for (const auto& kv : reqJ.obj) {
                if (kv.first == "customFolders" || kv.first == "gameOverrides" || kv.first == "windowBounds") continue;
                if (kv.first == "theme" && kv.second.isStr()) {
                    std::string norm = normalizeThemeName(kv.second.str);
                    g_app.settings["theme"] = jmini::Value::makeStr(norm);
                    if (norm != prevTheme) themeUpdated = true;
                } else {
                    g_app.settings[kv.first] = kv.second;
                }
                if (kv.first == "syncThemeWithOverlay" && kv.second.isBool()) {
                    if (kv.second.b != prevSync) syncUpdated = true;
                }
                if (kv.first == "minimizeToTray" && kv.second.isBool()) {
                    g_app.minimizeToTray.store(kv.second.b);
                }
                if (kv.first == "startWithWindows" && kv.second.isBool()) {
                    wutil::setRunAtStartup(kv.second.b);
                }
            }
            bool curSync = g_app.settings.getBool("syncThemeWithOverlay", true);
            std::string curTheme = normalizeThemeName(g_app.settings.getStr("theme", "vice"));
            if (curSync && (themeUpdated || (syncUpdated && curSync))) {
                if (auto* dfg = g_app.settings.get("defaultFgConfig"); dfg && dfg->isObj()) {
                    g_app.settings["defaultFgConfig"]["theme"] = jmini::Value::makeStr(curTheme);
                }
                writeThemeSyncIniLocked(true, curTheme, true);
                syncThemeToPropagate = curTheme;
            } else if (syncUpdated && !curSync) {
                writeThemeSyncIniLocked(false, curTheme, false);
            }
            saveSettingsLocked();
        }
        if (!syncThemeToPropagate.empty()) {
            propagateThemeToGamesAsync(syncThemeToPropagate);
        }
        sendJson(sock, 200, buildStateJson());
        closesocket(sock); return;
    }

    if (method == "POST" && path == "/api/open-url") {
        jmini::Value reqJ; jmini::parse(body, reqJ);
        std::string url = reqJ.getStr("url");
        if (url.rfind("https://github.com/versodv/", 0) == 0) {
            ShellExecuteW(nullptr, L"open", wutil::utf8ToWide(url).c_str(), nullptr, nullptr, SW_SHOWNORMAL);
        }
        jmini::Value ok = jmini::Value::makeObj(); ok["ok"] = jmini::Value::makeBool(true);
        sendJson(sock, 200, ok);
        closesocket(sock); return;
    }

    if (method == "POST" && path == "/api/shutdown") {
        jmini::Value ok = jmini::Value::makeObj(); ok["ok"] = jmini::Value::makeBool(true);
        sendJson(sock, 200, ok);
        g_app.quitFlag.store(true);
        closesocket(sock); return;
    }

    sendHttpResp(sock, 404, "Not Found", "application/json", "{\"error\":\"Not found\"}");
    closesocket(sock);
}

int WINAPI wWinMain(HINSTANCE, HINSTANCE, PWSTR cmdLine, int) {
    // Prevent duplicate launcher instances by checking named mutex
    HANDLE hMutex = CreateMutexW(nullptr, TRUE, L"Local\\NoExcuseLauncher_SingleInstance");
    if (hMutex && GetLastError() == ERROR_ALREADY_EXISTS) {
        // Still allow --headless-test to run separately if requested
        std::wstring cl = cmdLine ? cmdLine : L"";
        if (cl.find(L"--headless-test") == std::wstring::npos) {
            HWND existing = FindWindowW(L"NoExcuseLauncherMainWnd", nullptr);
            if (existing) {
                ShowWindow(existing, SW_SHOW);
                ShowWindow(existing, SW_RESTORE);
                SetForegroundWindow(existing);
                return 0;
            }
            MessageBoxW(nullptr, L"NoExcuse Launcher is already running.", L"NoExcuse Launcher", MB_OK | MB_ICONINFORMATION);
            return 0;
        }
    }

    int forcedPort = 0;
    {
        std::wstring cl = cmdLine ? cmdLine : L"";
        size_t pos = cl.find(L"--headless-test");
        if (pos != std::wstring::npos) {
            g_app.headlessMode.store(true);
            std::wstring rest = cl.substr(pos + 15);
            forcedPort = _wtoi(rest.c_str());
        }
    }

    g_app.dataDir        = wutil::getLocalAppData() + L"\\NoExcuseLauncher";
    g_app.coversDir      = g_app.dataDir + L"\\covers";
    g_app.packagesDir    = g_app.dataDir + L"\\packages";
    g_app.settingsPath   = g_app.dataDir + L"\\settings.json";
    g_app.themeSyncPath  = g_app.dataDir + L"\\theme_sync.ini";
    g_app.logPath        = g_app.dataDir + L"\\launcher.log";
    g_app.authToken      = genRandomToken();
    {
        GpuInfo gi = detectGpuInfo();
        g_app.gpuName     = gi.name;
        g_app.gpuVendorId = gi.vendorId;
        g_app.gpuDeviceId = gi.deviceId;
        g_app.isRdna4Gpu  = gi.isRdna4;
    }
    g_app.windowsVersion = wutil::getWindowsVersionString();

    std::error_code ec;
    fs::create_directories(g_app.coversDir, ec);
    fs::create_directories(g_app.packagesDir, ec);
    loadSettings();
    {
        char idBuf[48];
        snprintf(idBuf, sizeof(idBuf), " (0x%04X:0x%04X%s)", g_app.gpuVendorId, g_app.gpuDeviceId, g_app.isRdna4Gpu ? ", RDNA 4" : "");
        appLog(std::string("Starting NoExcuse Launcher v") + LAUNCHER_VERSION + (g_app.headlessMode.load() ? " [headless]" : "") + " | " + g_app.windowsVersion + " | GPU: " + g_app.gpuName + idBuf);
    }

    // Fast startup scan, then reconcile theme_sync.ini now that g_app.games is populated
    rescanGames();
    reconcileThemeSyncOnStartup();
    bool autoCheck = true, autoDownload = false;
    {
        std::lock_guard<std::mutex> lk(g_app.mtx);
        autoCheck    = g_app.settings.getBool("autoCheckUpdates", true);
        autoDownload = g_app.settings.getBool("autoDownloadUpdates", false);
    }
    if (autoCheck) {
        std::thread([autoDownload]() {
            checkUpdatesSync();
            if (!autoDownload || g_app.headlessMode.load()) return;
            for (const char* comp : { "fg", "sr" }) {
                std::mutex& pMtx = (std::string(comp) == "fg") ? g_app.pkgMtxFg : g_app.pkgMtxSr;
                std::lock_guard<std::mutex> plk(pMtx);
                updater::ReleaseInfo ri;
                {
                    std::lock_guard<std::mutex> lk(g_app.mtx);
                    ri = (std::string(comp) == "fg") ? g_app.relFg : g_app.relSr;
                }
                if (!ri.isCached && !ri.zipUrl.empty()) {
                    appLog(std::string("Auto-downloading package: ") + comp + " " + ri.latestTag);
                    if (updater::downloadAndVerifyPackage(ri, g_app.packagesDir, nullptr)) {
                        std::lock_guard<std::mutex> lk(g_app.mtx);
                        if (std::string(comp) == "fg") g_app.relFg = ri;
                        else g_app.relSr = ri;
                        appLog(std::string("Auto-download completed: ") + comp + " " + ri.latestTag);
                    }
                }
            }
        }).detach();
    } else {
        // Still load locally cached package metadata
        std::string tFg, tSr;
        auto pFg = updater::findBestCachedPackage(g_app.packagesDir, "fg", tFg);
        auto pSr = updater::findBestCachedPackage(g_app.packagesDir, "sr", tSr);
        std::lock_guard<std::mutex> lk(g_app.mtx);
        if (!pFg.empty()) { g_app.relFg.component="fg"; g_app.relFg.latestTag=tFg; g_app.relFg.cachedPath=wutil::wideToUtf8(pFg); g_app.relFg.isCached=true; }
        if (!pSr.empty()) { g_app.relSr.component="sr"; g_app.relSr.latestTag=tSr; g_app.relSr.cachedPath=wutil::wideToUtf8(pSr); g_app.relSr.isCached=true; }
    }

    WSADATA wsa{};
    if (WSAStartup(MAKEWORD(2, 2), &wsa) != 0) return 1;

    SOCKET srv = socket(AF_INET, SOCK_STREAM, IPPROTO_TCP);
    if (srv == INVALID_SOCKET) { WSACleanup(); return 1; }

    sockaddr_in addr{};
    addr.sin_family = AF_INET;
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    addr.sin_port = htons((u_short)forcedPort);
    if (bind(srv, (sockaddr*)&addr, sizeof(addr)) == SOCKET_ERROR || listen(srv, 32) == SOCKET_ERROR) {
        closesocket(srv); WSACleanup(); return 1;
    }

    int alen = sizeof(addr);
    getsockname(srv, (sockaddr*)&addr, &alen);
    int port = ntohs(addr.sin_port);
    std::string appUrl = "http://127.0.0.1:" + std::to_string(port) + "/";

    HANDLE edgeProc = nullptr;
    uint64_t edgeStartTick = GetTickCount64();
    std::wstring profileDir = g_app.dataDir + L"\\webview";
    fs::create_directories(profileDir, ec);

    auto runServerLoop = [srv]() {
        while (!g_app.quitFlag.load()) {
            fd_set rfds;
            FD_ZERO(&rfds);
            FD_SET(srv, &rfds);
            timeval tv{ 0, 250000 };
            int sel = select(0, &rfds, nullptr, nullptr, &tv);
            if (sel > 0) {
                SOCKET cli = accept(srv, nullptr, nullptr);
                if (cli != INVALID_SOCKET) {
                    std::thread(handleClient, cli).detach();
                }
            } else if (sel == SOCKET_ERROR) {
                break;
            }
        }
    };

    if (g_app.headlessMode.load()) {
        // Print URL + token for automated smoke verification
        FILE* fp = fopen((wutil::wideToUtf8(g_app.dataDir) + "\\headless_ready.txt").c_str(), "w");
        if (fp) { fprintf(fp, "%s\n%s\n", appUrl.c_str(), g_app.authToken.c_str()); fclose(fp); }
        g_app.lastPingTick.store(GetTickCount64());
        runServerLoop();
    } else {
        g_app.lastPingTick.store(GetTickCount64());
        std::thread srvThread(runServerLoop);

        // Preferred: Seamless frameless native Win32 window hosting embedded WebView2
        std::wstring wv2ProfileDir = g_app.dataDir + L"\\webview2";
        fs::create_directories(wv2ProfileDir, ec);
        wv2host::HostOptions hOpts;
        hOpts.minimizeToTray = &g_app.minimizeToTray;
        hOpts.logFn = [](const std::string& m) { appLog(m); };
        {
            std::lock_guard<std::mutex> lk(g_app.mtx);
            if (auto* wb = g_app.settings.get("windowBounds"); wb && wb->isObj() && wb->getBool("valid", false)) {
                hOpts.initialBounds.x = wb->getInt("x", 0);
                hOpts.initialBounds.y = wb->getInt("y", 0);
                hOpts.initialBounds.w = wb->getInt("w", 1320);
                hOpts.initialBounds.h = wb->getInt("h", 840);
                hOpts.initialBounds.maximized = wb->getBool("maximized", false);
                hOpts.initialBounds.valid = true;
            }
        }
        hOpts.onBoundsSave = [](const wv2host::WindowBounds& b) {
            std::lock_guard<std::mutex> lk(g_app.mtx);
            jmini::Value wb = jmini::Value::makeObj();
            wb["x"] = jmini::Value::makeInt(b.x);
            wb["y"] = jmini::Value::makeInt(b.y);
            wb["w"] = jmini::Value::makeInt(b.w);
            wb["h"] = jmini::Value::makeInt(b.h);
            wb["maximized"] = jmini::Value::makeBool(b.maximized);
            wb["valid"] = jmini::Value::makeBool(b.valid);
            g_app.settings["windowBounds"] = std::move(wb);
            saveSettingsLocked();
        };
        bool ranNative = wv2host::runFramelessWindow(
            wutil::utf8ToWide(appUrl),
            L"NoExcuse Launcher",
            wv2ProfileDir,
            g_app.quitFlag,
            hOpts);

        if (ranNative) {
            g_app.quitFlag.store(true);
            closesocket(srv);
            if (srvThread.joinable()) srvThread.join();
            WSACleanup();
            if (hMutex) CloseHandle(hMutex);
            return 0;
        }

        // Fallback: Edge --app window (or system default browser) if WebView2 runtime is unavailable
        std::string edgeExe = wutil::findMsEdgeExe();
        if (!edgeExe.empty()) {
            std::wstring args = L"\"" + wutil::utf8ToWide(edgeExe) + L"\" --app=" + wutil::utf8ToWide(appUrl) +
                                L" --window-size=1320,840 --disable-features=Translate"
                                L" --disable-background-timer-throttling --disable-renderer-backgrounding"
                                L" --disable-backgrounding-occluded-windows"
                                L" --user-data-dir=\"" + profileDir + L"\" --no-first-run --no-default-browser-check";
            STARTUPINFOW si{}; si.cb = sizeof(si);
            PROCESS_INFORMATION pi{};
            if (CreateProcessW(nullptr, args.data(), nullptr, nullptr, FALSE, 0, nullptr, nullptr, &si, &pi)) {
                CloseHandle(pi.hThread);
                edgeProc = pi.hProcess;
                edgeStartTick = GetTickCount64();
            }
        } else {
            ShellExecuteW(nullptr, L"open", wutil::utf8ToWide(appUrl).c_str(), nullptr, nullptr, SW_SHOWNORMAL);
        }

        // Watchdog for fallback mode
        std::thread([srv, edgeProc, edgeStartTick]() {
            bool trackEdgeHandle = (edgeProc != nullptr);
            bool edgeConfirmedAlive = false;
            Sleep(3500);
            while (!g_app.quitFlag.load()) {
                if (trackEdgeHandle) {
                    DWORD waitRc = WaitForSingleObject(edgeProc, 0);
                    if (waitRc == WAIT_TIMEOUT) {
                        edgeConfirmedAlive = true;
                    } else {
                        if (edgeConfirmedAlive && (GetTickCount64() - edgeStartTick) > 3500ULL) {
                            Sleep(1000);
                            if (GetTickCount64() - g_app.lastPingTick.load() > 2500ULL) {
                                g_app.quitFlag.store(true);
                                closesocket(srv);
                                break;
                            }
                        }
                        trackEdgeHandle = false;
                    }
                }
                if (!trackEdgeHandle) {
                    uint64_t age = GetTickCount64() - g_app.lastPingTick.load();
                    if ((g_app.sawClientPing.load() && age > 120000ULL) || (!g_app.sawClientPing.load() && age > 90000ULL)) {
                        g_app.quitFlag.store(true);
                        closesocket(srv);
                        break;
                    }
                }
                Sleep(1500);
            }
            if (edgeProc) CloseHandle(edgeProc);
        }).detach();

        if (srvThread.joinable()) srvThread.join();
    }

    closesocket(srv);
    WSACleanup();
    if (hMutex) CloseHandle(hMutex);
    return 0;
}
