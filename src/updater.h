#pragma once
#include "win_util.h"
#include "json_mini.h"
#include <mutex>
#include <atomic>

namespace updater {

struct ReleaseInfo {
    std::string component;   // "fg", "sr", "launcher"
    std::string repo;
    std::string latestTag;
    std::string title;
    std::string publishedAt;
    std::string body;
    std::string zipName;
    std::string zipUrl;
    std::string setupName;
    std::string setupUrl;
    uint64_t    setupSize = 0;
    std::string sumsUrl;
    uint64_t    zipSize = 0;
    std::string expectedSha256;
    std::string cachedPath;  // Extracted folder inside %LOCALAPPDATA%\NoExcuseLauncher\packages\...
    bool        isCached = false;
    std::string error;
};

struct JobState {
    std::string id;
    std::string title;
    std::string status; // "running", "done", "error"
    int         progress = 0;
    int         exitCode = 0;
    std::vector<std::string> logs;
    std::mutex  mtx;

    void log(const std::string& line) {
        std::lock_guard<std::mutex> lk(mtx);
        if (logs.size() > 500) logs.erase(logs.begin());
        logs.push_back(line);
    }
    void setProgress(int p) {
        std::lock_guard<std::mutex> lk(mtx);
        progress = std::clamp(p, 0, 100);
    }
    void finish(bool ok, int rc) {
        std::lock_guard<std::mutex> lk(mtx);
        status = ok ? "done" : "error";
        exitCode = rc;
        if (ok) progress = 100;
    }
    jmini::Value toJson() {
        std::lock_guard<std::mutex> lk(mtx);
        jmini::Value o = jmini::Value::makeObj();
        o["id"] = jmini::Value::makeStr(id);
        o["title"] = jmini::Value::makeStr(title);
        o["status"] = jmini::Value::makeStr(status);
        o["progress"] = jmini::Value::makeInt(progress);
        o["exitCode"] = jmini::Value::makeInt(exitCode);
        jmini::Value la = jmini::Value::makeArr();
        for (const auto& s : logs) la.push(jmini::Value::makeStr(s));
        o["logs"] = std::move(la);
        return o;
    }
};

inline std::wstring resolvePackageScriptDir(const std::wstring& tagDir) {
    if (tagDir.empty() || wutil::isExcludedPath(tagDir)) return L"";
    if (GetFileAttributesW((tagDir + L"\\install_game.ps1").c_str()) != INVALID_FILE_ATTRIBUTES) {
        return tagDir;
    }
    std::error_code ec;
    if (!fs::exists(tagDir, ec) || !fs::is_directory(tagDir, ec)) return L"";
    for (const auto& e : fs::directory_iterator(tagDir, fs::directory_options::skip_permission_denied, ec)) {
        if (ec) { ec.clear(); continue; }
        if (!e.is_directory(ec)) continue;
        std::wstring sub = e.path().wstring();
        if (GetFileAttributesW((sub + L"\\install_game.ps1").c_str()) != INVALID_FILE_ATTRIBUTES) {
            return sub;
        }
    }
    return L"";
}

inline std::wstring findBestCachedPackage(const std::wstring& pkgRoot, const std::string& comp, std::string& outTag) {
    outTag.clear();
    std::wstring compDir = pkgRoot + L"\\" + wutil::utf8ToWide(comp);
    std::error_code ec;
    if (!fs::exists(compDir, ec) || !fs::is_directory(compDir, ec)) return L"";
    std::wstring bestPath;
    std::string bestTag;
    for (const auto& e : fs::directory_iterator(compDir, fs::directory_options::skip_permission_denied, ec)) {
        if (ec) { ec.clear(); continue; }
        if (!e.is_directory(ec)) continue;
        std::string tag = wutil::wideToUtf8(e.path().filename().wstring());
        std::wstring resolved = resolvePackageScriptDir(e.path().wstring());
        if (resolved.empty()) continue;
        if (bestTag.empty() || wutil::compareSemVer(tag, bestTag) > 0) {
            bestTag = tag;
            bestPath = resolved;
        }
    }
    outTag = bestTag;
    return bestPath;
}

inline ReleaseInfo fetchLatestRelease(const std::string& comp, const std::string& repo, const std::wstring& pkgRoot) {
    ReleaseInfo ri;
    ri.component = comp;
    ri.repo = repo;

    std::string cachedTag;
    std::wstring cached = findBestCachedPackage(pkgRoot, comp, cachedTag);
    if (!cached.empty()) {
        ri.cachedPath = wutil::wideToUtf8(cached);
        ri.isCached = true;
        ri.latestTag = cachedTag;
    }

    std::string url = "https://api.github.com/repos/" + repo + "/releases/latest";
    std::vector<uint8_t> body;
    int status = 0;
    if (!wutil::httpGet(url, body, &status, L"", 12000) || status != 200) {
        ri.error = (status == 404) ? "No published release yet" : ("GitHub API HTTP " + std::to_string(status));
        return ri;
    }
    jmini::Value j;
    if (!jmini::parse(std::string(body.begin(), body.end()), j)) {
        ri.error = "Invalid GitHub JSON";
        return ri;
    }

    ri.latestTag   = j.getStr("tag_name", ri.latestTag);
    ri.title       = j.getStr("name", ri.latestTag);
    ri.publishedAt = j.getStr("published_at", "");
    ri.body        = j.getStr("body", "");
    if (ri.body.size() > 2800) ri.body = ri.body.substr(0, 2800) + "\n...";

    auto* assets = j.get("assets");
    if (assets && assets->isArr()) {
        for (const auto& a : assets->arr) {
            std::string nm = a.getStr("name");
            std::string dl = a.getStr("browser_download_url");
            std::string nl = wutil::toLower(nm);
            if (nl.size() > 4 && nl.substr(nl.size() - 4) == ".zip" && ri.zipUrl.empty()) {
                ri.zipName = nm;
                ri.zipUrl  = dl;
                ri.zipSize = (uint64_t)a.getNum("size", 0);
            } else if (nl.size() > 4 && nl.substr(nl.size() - 4) == ".exe" && nl.find("setup") != std::string::npos && ri.setupUrl.empty()) {
                ri.setupName = nm;
                ri.setupUrl  = dl;
                ri.setupSize = (uint64_t)a.getNum("size", 0);
            } else if (nl == "sha256sums.txt") {
                ri.sumsUrl = dl;
            }
        }
    }

    // Check if this exact latest tag is already cached (supports single subfolder inside zip)
    std::wstring exactDir = pkgRoot + L"\\" + wutil::utf8ToWide(comp) + L"\\" + wutil::utf8ToWide(ri.latestTag);
    std::wstring resolvedExact = resolvePackageScriptDir(exactDir);
    if (!resolvedExact.empty()) {
        ri.cachedPath = wutil::wideToUtf8(resolvedExact);
        ri.isCached = true;
    } else {
        ri.cachedPath.clear();
        ri.isCached = false;
    }
    return ri;
}

inline std::string lookupShaInSums(const std::string& sumsText, const std::string& fileName) {
    std::string target = wutil::toLower(fileName);
    std::istringstream iss(sumsText);
    std::string line;
    while (std::getline(iss, line)) {
        if (!line.empty() && line.back() == '\r') line.pop_back();
        std::string t = wutil::trim(line);
        if (t.size() < 66) continue;
        std::string hash = wutil::toLower(t.substr(0, 64));
        std::string rest = wutil::toLower(wutil::trim(t.substr(64)));
        if (!rest.empty() && rest[0] == '*') rest = wutil::trim(rest.substr(1));
        if (rest == target || (rest.size() >= target.size() && rest.substr(rest.size() - target.size()) == target)) {
            return hash;
        }
    }
    return "";
}

inline bool downloadAndVerifyPackage(ReleaseInfo& ri, const std::wstring& pkgRoot, JobState* job) {
    if (ri.zipUrl.empty() || ri.latestTag.empty()) {
        if (job) job->log("[ERROR] No ZIP release asset available for " + ri.repo);
        return false;
    }
    std::wstring compDir = pkgRoot + L"\\" + wutil::utf8ToWide(ri.component);
    std::wstring dstDir  = compDir + L"\\" + wutil::utf8ToWide(ri.latestTag);
    std::wstring tmpZip  = compDir + L"\\" + wutil::utf8ToWide(ri.zipName.empty() ? "pkg.zip" : ri.zipName);
    std::error_code ec;
    fs::create_directories(compDir, ec);

    // Download SHA256SUMS.txt if present
    std::string expectedHash;
    if (!ri.sumsUrl.empty()) {
        if (job) job->log("Fetching SHA256SUMS.txt from GitHub...");
        std::vector<uint8_t> sBody;
        int sSt = 0;
        if (wutil::httpGet(ri.sumsUrl, sBody, &sSt, L"", 15000) && sSt == 200) {
            expectedHash = lookupShaInSums(std::string(sBody.begin(), sBody.end()), ri.zipName);
            ri.expectedSha256 = expectedHash;
        }
    }

    if (job) { job->log("Downloading " + ri.zipName + " (" + ri.latestTag + ")..."); job->setProgress(10); }
    int lastPct = 10;
    std::vector<uint8_t> dummy;
    int st = 0;
    bool dlOk = wutil::httpGet(ri.zipUrl, dummy, &st, tmpZip, 60000, [&](uint64_t got, uint64_t total) {
        if (!job) return;
        uint64_t denom = (total > 0) ? total : (ri.zipSize > 0 ? ri.zipSize : 1);
        int pct = 10 + (int)std::min<uint64_t>(60, (got * 60) / denom);
        if (pct >= lastPct + 5) { lastPct = pct; job->setProgress(pct); }
    });
    if (!dlOk || st < 200 || st >= 300) {
        if (job) job->log("[ERROR] Download failed (HTTP " + std::to_string(st) + ")");
        fs::remove(tmpZip, ec);
        return false;
    }

    if (job) { job->log("Verifying SHA-256 checksum (Windows CNG)..."); job->setProgress(75); }
    std::string actualHash = wutil::sha256HexFile(tmpZip);
    if (!expectedHash.empty() && actualHash != expectedHash) {
        if (job) job->log("[ERROR] SHA-256 MISMATCH! Expected " + expectedHash + " got " + actualHash);
        fs::remove(tmpZip, ec);
        return false;
    }
    if (!expectedHash.empty()) {
        if (job) job->log("[OK] SHA-256 verified: " + actualHash.substr(0, 16) + "...");
    } else {
        if (job) job->log("[INFO] Downloaded SHA-256: " + actualHash.substr(0, 16) + "... (no SHA256SUMS.txt asset)");
    }

    if (job) { job->log("Extracting package to local cache..."); job->setProgress(85); }
    if (fs::exists(dstDir, ec)) fs::remove_all(dstDir, ec);
    fs::create_directories(dstDir, ec);

    std::wstring psCmd = L"powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "
                         L"\"Expand-Archive -LiteralPath " + wutil::psSingleQuote(tmpZip) +
                         L" -DestinationPath " + wutil::psSingleQuote(dstDir) + L" -Force\"";
    int rc = wutil::runProcessStreaming(psCmd, compDir, [&](const std::string& l) {
        if (job) job->log(l);
    }, 120000);
    fs::remove(tmpZip, ec);

    if (rc != 0) {
        if (job) job->log("[ERROR] Extraction failed (rc=" + std::to_string(rc) + ")");
        return false;
    }

    // Resolve install_game.ps1 either at root or inside a single subfolder wrapper
    std::wstring resolved = resolvePackageScriptDir(dstDir);
    if (resolved.empty()) {
        if (job) job->log("[ERROR] install_game.ps1 not found in extracted package!");
        return false;
    }

    ri.cachedPath = wutil::wideToUtf8(resolved);
    ri.isCached = true;
    if (job) { job->log("[OK] Package ready: " + ri.latestTag); job->setProgress(100); }
    return true;
}

inline bool downloadLauncherSetup(ReleaseInfo& ri, const std::wstring& pkgRoot, JobState* job, std::wstring& outSetupPath) {
    outSetupPath.clear();
    if (ri.setupUrl.empty() || ri.latestTag.empty()) {
        if (job) job->log("[ERROR] No Setup EXE release asset available for " + ri.repo);
        return false;
    }
    std::wstring dstDir = pkgRoot + L"\\launcher\\" + wutil::utf8ToWide(ri.latestTag);
    std::wstring dstExe = dstDir + L"\\" + wutil::utf8ToWide(ri.setupName.empty() ? "NoExcuseLauncher-Setup.exe" : ri.setupName);
    std::error_code ec;
    fs::create_directories(dstDir, ec);

    std::string expectedHash;
    if (!ri.sumsUrl.empty()) {
        if (job) job->log("Fetching SHA256SUMS.txt from GitHub...");
        std::vector<uint8_t> sBody;
        int sSt = 0;
        if (wutil::httpGet(ri.sumsUrl, sBody, &sSt, L"", 15000) && sSt == 200) {
            expectedHash = lookupShaInSums(std::string(sBody.begin(), sBody.end()), ri.setupName);
        }
    }

    if (job) { job->log("Downloading " + ri.setupName + " (" + ri.latestTag + ")..."); job->setProgress(15); }
    int lastPct = 15;
    std::vector<uint8_t> dummy;
    int st = 0;
    bool dlOk = wutil::httpGet(ri.setupUrl, dummy, &st, dstExe, 60000, [&](uint64_t got, uint64_t total) {
        if (!job) return;
        uint64_t denom = (total > 0) ? total : (ri.setupSize > 0 ? ri.setupSize : 1);
        int pct = 15 + (int)std::min<uint64_t>(70, (got * 70) / denom);
        if (pct >= lastPct + 5) { lastPct = pct; job->setProgress(pct); }
    });
    if (!dlOk || st < 200 || st >= 300) {
        if (job) job->log("[ERROR] Setup download failed (HTTP " + std::to_string(st) + ")");
        fs::remove(dstExe, ec);
        return false;
    }

    if (job) { job->log("Verifying SHA-256 checksum (Windows CNG)..."); job->setProgress(90); }
    std::string actualHash = wutil::sha256HexFile(dstExe);
    if (!expectedHash.empty() && actualHash != expectedHash) {
        if (job) job->log("[ERROR] SHA-256 MISMATCH! Expected " + expectedHash + " got " + actualHash);
        fs::remove(dstExe, ec);
        return false;
    }
    if (job) {
        if (!expectedHash.empty()) job->log("[OK] Setup SHA-256 verified: " + actualHash.substr(0, 16) + "...");
        else job->log("[INFO] Downloaded Setup SHA-256: " + actualHash.substr(0, 16) + "...");
        job->setProgress(100);
    }
    outSetupPath = dstExe;
    return true;
}

inline jmini::Value releaseToJson(const ReleaseInfo& r) {
    jmini::Value o = jmini::Value::makeObj();
    o["component"]   = jmini::Value::makeStr(r.component);
    o["repo"]        = jmini::Value::makeStr(r.repo);
    o["latestTag"]   = jmini::Value::makeStr(r.latestTag);
    o["title"]       = jmini::Value::makeStr(r.title);
    o["publishedAt"] = jmini::Value::makeStr(r.publishedAt);
    o["body"]        = jmini::Value::makeStr(r.body);
    o["zipName"]     = jmini::Value::makeStr(r.zipName);
    o["zipSize"]     = jmini::Value::makeNum((double)r.zipSize);
    o["setupName"]   = jmini::Value::makeStr(r.setupName);
    o["setupUrl"]    = jmini::Value::makeStr(r.setupUrl);
    o["setupSize"]   = jmini::Value::makeNum((double)r.setupSize);
    o["isCached"]    = jmini::Value::makeBool(r.isCached);
    o["cachedPath"]  = jmini::Value::makeStr(r.cachedPath);
    o["error"]       = jmini::Value::makeStr(r.error);
    return o;
}

} // namespace updater
