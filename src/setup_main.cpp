#ifndef UNICODE
#define UNICODE
#endif
#ifndef _UNICODE
#define _UNICODE
#endif
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX

#include <windows.h>
#include <commctrl.h>
#include <dwmapi.h>
#include <objbase.h>
#include <shellapi.h>
#include <shlobj.h>
#include <shobjidl.h>
#include <tlhelp32.h>

#include <atomic>
#include <cmath>
#include <cstdint>
#include <filesystem>
#include <string>
#include <thread>
#include <vector>

#include "version.h"

namespace {

constexpr wchar_t kAppName[]     = L"NoExcuse Launcher";
constexpr wchar_t kAppVersion[]  = NE_LAUNCHER_VER_WSTR;
constexpr wchar_t kPublisher[]   = L"versodv";
constexpr wchar_t kExeName[]     = L"NoExcuseLauncher.exe";
constexpr wchar_t kIcoName[]     = L"noexcuse.ico";
constexpr wchar_t kUninstName[]  = L"Uninstall.exe";
constexpr wchar_t kRegSubKey[]   = L"SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\NoExcuseLauncher";
constexpr wchar_t kWndClass[]    = L"NoExcuseLauncherSetupWnd";

constexpr int kResIcon     = 1;
constexpr int kResExe      = 201;
constexpr int kResIcoFile  = 202;

constexpr int kIdDirEdit     = 1001;
constexpr int kIdBrowseBtn   = 1002;
constexpr int kIdChkDesktop  = 1003;
constexpr int kIdChkStart    = 1004;
constexpr int kIdChkLaunch   = 1005;
constexpr int kIdInstallBtn  = 1006;
constexpr int kIdCancelBtn   = 1007;

constexpr UINT WM_SETUP_PROGRESS = WM_APP + 10;
constexpr UINT WM_SETUP_DONE     = WM_APP + 11;

// Theme colors (Vice Sunset Dark)
constexpr COLORREF cBg          = RGB(11, 13, 20);
constexpr COLORREF cCard        = RGB(20, 24, 36);
constexpr COLORREF cCardBorder  = RGB(40, 48, 70);
constexpr COLORREF cInputBg     = RGB(13, 16, 25);
constexpr COLORREF cInputBorder = RGB(56, 66, 94);
constexpr COLORREF cText        = RGB(238, 241, 248);
constexpr COLORREF cMuted       = RGB(148, 159, 184);
constexpr COLORREF cDim         = RGB(104, 114, 138);
constexpr COLORREF cAccent1     = RGB(255, 94, 126);  // Vice pink
constexpr COLORREF cAccent2     = RGB(124, 92, 255);  // Electric violet
constexpr COLORREF cAccent3     = RGB(56, 189, 248);  // Sky cyan
constexpr COLORREF cSuccess     = RGB(52, 211, 153);
constexpr COLORREF cDanger      = RGB(248, 113, 113);
constexpr COLORREF cBtnSecBg    = RGB(29, 35, 52);
constexpr COLORREF cBtnSecHover = RGB(40, 48, 70);
constexpr COLORREF cTrack       = RGB(28, 33, 50);

struct Options {
    bool silent = false;
    bool uninstall = false;
    bool noLaunch = false;
    bool noShortcuts = false;
    bool noReg = false;
    bool purgeData = false;
    bool desktopShortcut = true;
    bool startMenuShortcut = true;
    bool launchAfter = true;
    std::wstring installDir;
};

struct UiState {
    HWND hwnd = nullptr;
    HWND dirEdit = nullptr;
    HWND browseBtn = nullptr;
    HWND chkDesktop = nullptr;
    HWND chkStart = nullptr;
    HWND chkLaunch = nullptr;
    HWND installBtn = nullptr;
    HWND cancelBtn = nullptr;

    HFONT fontTitle = nullptr;
    HFONT fontSub = nullptr;
    HFONT fontLabel = nullptr;
    HFONT fontBody = nullptr;
    HFONT fontSmall = nullptr;
    HFONT fontBadge = nullptr;
    HICON iconBig = nullptr;
    HICON iconSmall = nullptr;
    HBRUSH brBg = nullptr;
    HBRUSH brCard = nullptr;
    HBRUSH brInput = nullptr;

    int dpi = 96;
    std::atomic<int> progress{0};
    std::atomic<bool> installing{false};
    std::atomic<bool> finished{false};
    std::atomic<bool> failed{false};
    int hoverBtnId = 0;

    bool desktopChecked = true;
    bool startChecked = true;
    bool launchChecked = true;

    std::wstring status = L"Ready to install.";
    std::wstring installedExePath;
    Options opts;
} g_ui;

int S(int v) { return MulDiv(v, g_ui.dpi, 96); }

std::wstring getEnv(const wchar_t* name) {
    DWORD needed = GetEnvironmentVariableW(name, nullptr, 0);
    if (needed == 0) return L"";
    std::wstring out(needed - 1, L'\0');
    GetEnvironmentVariableW(name, &out[0], needed);
    return out;
}

std::wstring getKnownPath(REFKNOWNFOLDERID id) {
    PWSTR p = nullptr;
    if (FAILED(SHGetKnownFolderPath(id, 0, nullptr, &p)) || !p) return L"";
    std::wstring s(p);
    CoTaskMemFree(p);
    return s;
}

std::wstring trimTrailingSlash(std::wstring s) {
    while (s.size() > 3 && (s.back() == L'\\' || s.back() == L'/')) s.pop_back();
    return s;
}

std::wstring joinPath(const std::wstring& a, const std::wstring& b) {
    if (a.empty()) return b;
    if (a.back() == L'\\' || a.back() == L'/') return a + b;
    return a + L"\\" + b;
}

std::wstring getSelfPath() {
    wchar_t buf[MAX_PATH * 2]{};
    DWORD n = GetModuleFileNameW(nullptr, buf, MAX_PATH * 2);
    return std::wstring(buf, n);
}

std::wstring readRegString(HKEY root, const wchar_t* subKey, const wchar_t* value) {
    HKEY hKey = nullptr;
    if (RegOpenKeyExW(root, subKey, 0, KEY_READ, &hKey) != ERROR_SUCCESS) return L"";
    DWORD type = 0, bytes = 0;
    std::wstring out;
    if (RegQueryValueExW(hKey, value, nullptr, &type, nullptr, &bytes) == ERROR_SUCCESS &&
        (type == REG_SZ || type == REG_EXPAND_SZ) && bytes >= sizeof(wchar_t)) {
        out.resize(bytes / sizeof(wchar_t));
        if (RegQueryValueExW(hKey, value, nullptr, &type, reinterpret_cast<LPBYTE>(&out[0]), &bytes) == ERROR_SUCCESS) {
            while (!out.empty() && out.back() == L'\0') out.pop_back();
        } else {
            out.clear();
        }
    }
    RegCloseKey(hKey);
    return out;
}

std::wstring defaultInstallDir() {
    std::wstring existing = readRegString(HKEY_CURRENT_USER, kRegSubKey, L"InstallLocation");
    if (!existing.empty()) return trimTrailingSlash(existing);
    std::wstring local = getKnownPath(FOLDERID_LocalAppData);
    if (local.empty()) local = getEnv(L"LOCALAPPDATA");
    return joinPath(joinPath(local, L"Programs"), kAppName);
}

bool ensureDirRecursive(const std::wstring& dir) {
    std::wstring d = trimTrailingSlash(dir);
    if (d.empty()) return false;
    DWORD attr = GetFileAttributesW(d.c_str());
    if (attr != INVALID_FILE_ATTRIBUTES && (attr & FILE_ATTRIBUTE_DIRECTORY)) return true;
    int rc = SHCreateDirectoryExW(nullptr, d.c_str(), nullptr);
    return rc == ERROR_SUCCESS || rc == ERROR_ALREADY_EXISTS || rc == ERROR_FILE_EXISTS;
}

bool loadResource(int id, const void** dataOut, DWORD* sizeOut) {
    HRSRC hRes = FindResourceW(nullptr, MAKEINTRESOURCEW(id), RT_RCDATA);
    if (!hRes) return false;
    DWORD sz = SizeofResource(nullptr, hRes);
    HGLOBAL hMem = LoadResource(nullptr, hRes);
    if (!hMem || sz == 0) return false;
    const void* ptr = LockResource(hMem);
    if (!ptr) return false;
    *dataOut = ptr;
    *sizeOut = sz;
    return true;
}

bool writeFileExact(const std::wstring& path, const void* data, DWORD size) {
    HANDLE h = CreateFileW(path.c_str(), GENERIC_WRITE, 0, nullptr, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, nullptr);
    if (h == INVALID_HANDLE_VALUE) return false;
    DWORD total = 0;
    const uint8_t* p = static_cast<const uint8_t*>(data);
    while (total < size) {
        DWORD chunk = std::min<DWORD>(size - total, 1024 * 1024);
        DWORD written = 0;
        if (!WriteFile(h, p + total, chunk, &written, nullptr) || written == 0) {
            CloseHandle(h);
            return false;
        }
        total += written;
    }
    FlushFileBuffers(h);
    CloseHandle(h);
    return total == size;
}

void killRunningLauncher() {
    struct ProcItem {
        DWORD pid;
        HANDLE handle;
    };
    std::vector<ProcItem> procs;
    DWORD selfPid = GetCurrentProcessId();

    HANDLE snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    if (snap == INVALID_HANDLE_VALUE) return;
    PROCESSENTRY32W pe{};
    pe.dwSize = sizeof(pe);
    if (Process32FirstW(snap, &pe)) {
        do {
            if (pe.th32ProcessID != selfPid && _wcsicmp(pe.szExeFile, kExeName) == 0) {
                HANDLE hp = OpenProcess(PROCESS_TERMINATE | SYNCHRONIZE, FALSE, pe.th32ProcessID);
                if (!hp) hp = OpenProcess(SYNCHRONIZE, FALSE, pe.th32ProcessID);
                if (hp) procs.push_back({pe.th32ProcessID, hp});
            }
        } while (Process32NextW(snap, &pe));
    }
    CloseHandle(snap);

    if (procs.empty()) return;

    // Request polite shutdown for any top-level launcher windows (e.g. manual Setup runs)
    struct CloseCtx { const std::vector<ProcItem>* procs; };
    CloseCtx ctx{ &procs };
    EnumWindows([](HWND w, LPARAM lp) -> BOOL {
        auto* c = reinterpret_cast<CloseCtx*>(lp);
        DWORD pid = 0;
        GetWindowThreadProcessId(w, &pid);
        for (const auto& item : *c->procs) {
            if (item.pid == pid) {
                PostMessageW(w, WM_CLOSE, 0, 0);
                break;
            }
        }
        return TRUE;
    }, reinterpret_cast<LPARAM>(&ctx));

    // Wait up to 4000ms for graceful exit (WebView2 + settings.json flush) before TerminateProcess fallback
    const ULONGLONG deadline = GetTickCount64() + 4000ULL;
    for (;;) {
        bool anyAlive = false;
        for (const auto& item : procs) {
            if (WaitForSingleObject(item.handle, 0) == WAIT_TIMEOUT) {
                anyAlive = true;
                break;
            }
        }
        if (!anyAlive) break;
        ULONGLONG now = GetTickCount64();
        if (now >= deadline) break;
        DWORD step = static_cast<DWORD>(std::min<ULONGLONG>(100ULL, deadline - now));
        Sleep(step);
    }

    // Fallback: forcefully terminate any instance still alive after the grace window
    for (const auto& item : procs) {
        if (WaitForSingleObject(item.handle, 0) == WAIT_TIMEOUT) {
            TerminateProcess(item.handle, 0);
            WaitForSingleObject(item.handle, 2000);
        }
        CloseHandle(item.handle);
    }
}

bool createShortcut(const std::wstring& lnkPath, const std::wstring& targetExe, const std::wstring& workDir, const std::wstring& desc) {
    IShellLinkW* psl = nullptr;
    if (FAILED(CoCreateInstance(CLSID_ShellLink, nullptr, CLSCTX_INPROC_SERVER, IID_IShellLinkW, reinterpret_cast<void**>(&psl))))
        return false;
    psl->SetPath(targetExe.c_str());
    psl->SetWorkingDirectory(workDir.c_str());
    psl->SetDescription(desc.c_str());
    psl->SetIconLocation(targetExe.c_str(), 0);
    IPersistFile* ppf = nullptr;
    bool ok = false;
    if (SUCCEEDED(psl->QueryInterface(IID_IPersistFile, reinterpret_cast<void**>(&ppf)))) {
        ok = SUCCEEDED(ppf->Save(lnkPath.c_str(), TRUE));
        ppf->Release();
    }
    psl->Release();
    return ok;
}

bool registerUninstall(const std::wstring& installDir, const std::wstring& exePath, const std::wstring& uninstPath, DWORD sizeBytes) {
    HKEY hKey = nullptr;
    if (RegCreateKeyExW(HKEY_CURRENT_USER, kRegSubKey, 0, nullptr, 0, KEY_WRITE, nullptr, &hKey, nullptr) != ERROR_SUCCESS)
        return false;

    auto setSz = [&](const wchar_t* name, const std::wstring& val) {
        RegSetValueExW(hKey, name, 0, REG_SZ,
                       reinterpret_cast<const BYTE*>(val.c_str()),
                       static_cast<DWORD>((val.size() + 1) * sizeof(wchar_t)));
    };
    auto setDw = [&](const wchar_t* name, DWORD val) {
        RegSetValueExW(hKey, name, 0, REG_DWORD, reinterpret_cast<const BYTE*>(&val), sizeof(val));
    };

    std::wstring iconLoc = exePath + L",0";
    std::wstring uninstCmd = L"\"" + uninstPath + L"\" --uninstall";
    DWORD sizeKb = (sizeBytes + 1023) / 1024;

    setSz(L"DisplayName", kAppName);
    setSz(L"DisplayVersion", kAppVersion);
    setSz(L"Publisher", kPublisher);
    setSz(L"DisplayIcon", iconLoc);
    setSz(L"InstallLocation", installDir);
    setSz(L"UninstallString", uninstCmd);
    setSz(L"QuietUninstallString", uninstCmd + L" /S");
    setSz(L"URLInfoAbout", L"https://github.com/versodv");
    setDw(L"NoModify", 1);
    setDw(L"NoRepair", 1);
    setDw(L"EstimatedSize", sizeKb);

    RegCloseKey(hKey);
    return true;
}

void postProgress(HWND hwnd, int pct, const std::wstring& msg) {
    g_ui.progress.store(pct);
    if (!hwnd) return;
    wchar_t* copy = new wchar_t[msg.size() + 1];
    memcpy(copy, msg.c_str(), (msg.size() + 1) * sizeof(wchar_t));
    PostMessageW(hwnd, WM_SETUP_PROGRESS, static_cast<WPARAM>(pct), reinterpret_cast<LPARAM>(copy));
}

void postDone(HWND hwnd, bool ok, const std::wstring& msg) {
    g_ui.finished.store(true);
    g_ui.failed.store(!ok);
    g_ui.installing.store(false);
    if (!hwnd) return;
    wchar_t* copy = new wchar_t[msg.size() + 1];
    memcpy(copy, msg.c_str(), (msg.size() + 1) * sizeof(wchar_t));
    PostMessageW(hwnd, WM_SETUP_DONE, ok ? 1 : 0, reinterpret_cast<LPARAM>(copy));
}

bool performInstall(const Options& opt, HWND hwnd, std::wstring& outExe, std::wstring& outErr) {
    std::wstring dir = trimTrailingSlash(opt.installDir);
    if (dir.size() < 4 || dir[1] != L':') {
        outErr = L"Invalid installation folder.";
        return false;
    }

    postProgress(hwnd, 10, L"Checking for running instances...");
    if (!opt.noReg) {
        killRunningLauncher();
        Sleep(250);
    }

    postProgress(hwnd, 25, L"Preparing installation folder...");
    if (!ensureDirRecursive(dir)) {
        outErr = L"Could not create installation folder:\n" + dir;
        return false;
    }

    postProgress(hwnd, 45, L"Extracting NoExcuseLauncher.exe...");
    const void* exeData = nullptr;
    DWORD exeSize = 0;
    if (!loadResource(kResExe, &exeData, &exeSize)) {
        outErr = L"Failed to read embedded application data.";
        return false;
    }

    std::wstring exeDest = joinPath(dir, kExeName);
    bool wroteExe = false;
    for (int attempt = 0; attempt < 6; ++attempt) {
        if (writeFileExact(exeDest, exeData, exeSize)) {
            wroteExe = true;
            break;
        }
        Sleep(250);
    }
    if (!wroteExe) {
        outErr = L"Could not write file (the app may be open or permissions are insufficient):\n" + exeDest;
        return false;
    }

    postProgress(hwnd, 65, L"Copying icon and uninstaller...");
    const void* icoData = nullptr;
    DWORD icoSize = 0;
    if (loadResource(kResIcoFile, &icoData, &icoSize)) {
        writeFileExact(joinPath(dir, kIcoName), icoData, icoSize);
    }

    std::wstring selfPath = getSelfPath();
    std::wstring uninstDest = joinPath(dir, kUninstName);
    if (!selfPath.empty() && _wcsicmp(selfPath.c_str(), uninstDest.c_str()) != 0) {
        if (!CopyFileW(selfPath.c_str(), uninstDest.c_str(), FALSE)) {
            outErr = L"Could not copy uninstaller:\n" + uninstDest;
            return false;
        }
    }

    int shortcutFails = 0;
    if (!opt.noShortcuts) {
        postProgress(hwnd, 82, L"Creating shortcuts...");
        std::wstring desc = L"NoExcuse Launcher - Unified Manager for NoExcuse-FG & NoExcuse-SR";
        if (opt.desktopShortcut) {
            std::wstring desk = getKnownPath(FOLDERID_Desktop);
            if (desk.empty() || !createShortcut(joinPath(desk, std::wstring(kAppName) + L".lnk"), exeDest, dir, desc)) {
                ++shortcutFails;
            }
        }
        if (opt.startMenuShortcut) {
            std::wstring menu = getKnownPath(FOLDERID_Programs);
            if (menu.empty() || !createShortcut(joinPath(menu, std::wstring(kAppName) + L".lnk"), exeDest, dir, desc)) {
                ++shortcutFails;
            }
        }
    }

    if (!opt.noReg) {
        postProgress(hwnd, 94, L"Registering in Windows Apps & Features...");
        if (!registerUninstall(dir, exeDest, uninstDest, exeSize)) {
            outErr = L"Could not register uninstall entry in Windows.";
            return false;
        }
    }

    outExe = exeDest;
    postProgress(hwnd, 100, shortcutFails > 0
        ? L"Installation complete (some shortcuts could not be created)."
        : L"Installation completed successfully!");
    return true;
}

bool performUninstall(bool silent, bool purgeData) {
    if (!silent) {
        int res = MessageBoxW(nullptr,
                              L"Uninstall NoExcuse Launcher from your computer?\n\n"
                              L"(Your NoExcuse-FG / SR installations inside game folders will not be affected.)",
                              L"Uninstall NoExcuse Launcher",
                              MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2);
        if (res != IDYES) return false;
    }

    std::wstring dir = trimTrailingSlash(readRegString(HKEY_CURRENT_USER, kRegSubKey, L"InstallLocation"));
    if (dir.empty()) {
        std::wstring local = getKnownPath(FOLDERID_LocalAppData);
        if (!local.empty()) dir = joinPath(joinPath(local, L"Programs"), kAppName);
    }

    killRunningLauncher();
    Sleep(300);

    std::wstring desk = getKnownPath(FOLDERID_Desktop);
    if (!desk.empty()) DeleteFileW(joinPath(desk, std::wstring(kAppName) + L".lnk").c_str());
    std::wstring menu = getKnownPath(FOLDERID_Programs);
    if (!menu.empty()) DeleteFileW(joinPath(menu, std::wstring(kAppName) + L".lnk").c_str());

    RegDeleteKeyW(HKEY_CURRENT_USER, kRegSubKey);
    {
        HKEY hRun = nullptr;
        if (RegOpenKeyExW(HKEY_CURRENT_USER, L"SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run", 0, KEY_SET_VALUE, &hRun) == ERROR_SUCCESS) {
            RegDeleteValueW(hRun, L"NoExcuseLauncher");
            RegCloseKey(hRun);
        }
    }

    if (!dir.empty() && dir.size() > 10) {
        DeleteFileW(joinPath(dir, kExeName).c_str());
        DeleteFileW(joinPath(dir, kIcoName).c_str());
        DeleteFileW(joinPath(dir, L"uninstall.ps1").c_str());

        // Schedule self + folder cleanup after exit
        std::wstring uninstPath = joinPath(dir, kUninstName);
        std::wstring cmd = L"/c ping 127.0.0.1 -n 3 > nul & del /f /q \"" + uninstPath +
                           L"\" & rmdir /q \"" + dir + L"\"";
        ShellExecuteW(nullptr, L"open", L"cmd.exe", cmd.c_str(), nullptr, SW_HIDE);
    }

    std::wstring localApp = getKnownPath(FOLDERID_LocalAppData);
    if (localApp.empty()) localApp = getEnv(L"LOCALAPPDATA");
    if (!localApp.empty()) {
        std::wstring dataDir = joinPath(localApp, L"NoExcuseLauncher");
        std::error_code ec;
        if (std::filesystem::exists(dataDir, ec)) {
            bool shouldPurge = purgeData;
            if (!silent && !shouldPurge) {
                std::wstring q = L"Also delete user data (settings, cover cache, and downloaded packages)?\n\n" + dataDir;
                shouldPurge = (MessageBoxW(nullptr, q.c_str(), L"NoExcuse Launcher Data",
                                           MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES);
            }
            if (shouldPurge && dataDir.size() > 20 &&
                std::filesystem::path(dataDir).filename() == L"NoExcuseLauncher") {
                std::filesystem::remove_all(dataDir, ec);
            }
        }
    }

    if (!silent) {
        MessageBoxW(nullptr, L"NoExcuse Launcher was uninstalled successfully.", L"NoExcuse Launcher", MB_OK | MB_ICONINFORMATION);
    }
    return true;
}

void launchApp(const std::wstring& exePath) {
    if (exePath.empty()) return;
    std::wstring dir = exePath;
    size_t pos = dir.find_last_of(L"\\/");
    if (pos != std::wstring::npos) dir = dir.substr(0, pos);
    ShellExecuteW(nullptr, L"open", exePath.c_str(), nullptr, dir.c_str(), SW_SHOWNORMAL);
}

void browseFolder(HWND hwnd) {
    IFileOpenDialog* pfd = nullptr;
    if (FAILED(CoCreateInstance(CLSID_FileOpenDialog, nullptr, CLSCTX_INPROC_SERVER, IID_IFileOpenDialog, reinterpret_cast<void**>(&pfd))))
        return;
    DWORD opts = 0;
    pfd->GetOptions(&opts);
    pfd->SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST);
    pfd->SetTitle(L"Select NoExcuse Launcher Installation Folder");

    wchar_t cur[MAX_PATH * 2]{};
    GetWindowTextW(g_ui.dirEdit, cur, MAX_PATH * 2);
    IShellItem* psiCur = nullptr;
    if (cur[0] && SUCCEEDED(SHCreateItemFromParsingName(cur, nullptr, IID_IShellItem, reinterpret_cast<void**>(&psiCur)))) {
        pfd->SetFolder(psiCur);
        psiCur->Release();
    }

    if (SUCCEEDED(pfd->Show(hwnd))) {
        IShellItem* psi = nullptr;
        if (SUCCEEDED(pfd->GetResult(&psi))) {
            PWSTR path = nullptr;
            if (SUCCEEDED(psi->GetDisplayName(SIGDN_FILESYSPATH, &path)) && path) {
                std::wstring chosen = trimTrailingSlash(path);
                CoTaskMemFree(path);
                if (chosen.find(L"NoExcuse") == std::wstring::npos) {
                    chosen = joinPath(chosen, kAppName);
                }
                SetWindowTextW(g_ui.dirEdit, chosen.c_str());
            }
            psi->Release();
        }
    }
    pfd->Release();
}

COLORREF lerpColor(COLORREF a, COLORREF b, float t) {
    if (t < 0.0f) t = 0.0f;
    if (t > 1.0f) t = 1.0f;
    int r = static_cast<int>(GetRValue(a) + (GetRValue(b) - GetRValue(a)) * t);
    int g = static_cast<int>(GetGValue(a) + (GetGValue(b) - GetGValue(a)) * t);
    int bl = static_cast<int>(GetBValue(a) + (GetBValue(b) - GetBValue(a)) * t);
    return RGB(r, g, bl);
}

void fillGradientRectH(HDC hdc, const RECT& rc, COLORREF c1, COLORREF c2) {
    int w = rc.right - rc.left;
    if (w <= 0) return;
    for (int x = 0; x < w; ++x) {
        COLORREF c = lerpColor(c1, c2, static_cast<float>(x) / std::max(1, w - 1));
        HBRUSH b = CreateSolidBrush(c);
        RECT slice = {rc.left + x, rc.top, rc.left + x + 1, rc.bottom};
        FillRect(hdc, &slice, b);
        DeleteObject(b);
    }
}

void drawRoundRect(HDC hdc, const RECT& rc, int rad, COLORREF fill, COLORREF border, int borderW = 1) {
    HBRUSH br = CreateSolidBrush(fill);
    HPEN pen = CreatePen(PS_SOLID, borderW, border);
    HGDIOBJ oldBr = SelectObject(hdc, br);
    HGDIOBJ oldPen = SelectObject(hdc, pen);
    RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, rad, rad);
    SelectObject(hdc, oldBr);
    SelectObject(hdc, oldPen);
    DeleteObject(br);
    DeleteObject(pen);
}

void drawGradientButton(HDC hdc, const RECT& rc, const wchar_t* text, bool hover, bool disabled, bool primary) {
    int rad = S(10);
    if (primary) {
        if (disabled) {
            drawRoundRect(hdc, rc, rad, RGB(42, 48, 66), RGB(56, 64, 86));
        } else {
            // Clipped rounded horizontal gradient
            HRGN rgn = CreateRoundRectRgn(rc.left, rc.top, rc.right + 1, rc.bottom + 1, rad, rad);
            SelectClipRgn(hdc, rgn);
            COLORREF a = hover ? RGB(255, 118, 146) : cAccent1;
            COLORREF b = hover ? RGB(144, 114, 255) : cAccent2;
            fillGradientRectH(hdc, rc, a, b);
            SelectClipRgn(hdc, nullptr);
            DeleteObject(rgn);
        }
    } else {
        COLORREF bg = hover ? cBtnSecHover : cBtnSecBg;
        drawRoundRect(hdc, rc, rad, bg, cCardBorder);
    }

    SetBkMode(hdc, TRANSPARENT);
    SetTextColor(hdc, disabled ? cDim : cText);
    HGDIOBJ oldF = SelectObject(hdc, g_ui.fontLabel);
    RECT tr = rc;
    DrawTextW(hdc, text, -1, &tr, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    SelectObject(hdc, oldF);
}

void drawCheckbox(HDC hdc, const RECT& rc, const wchar_t* text, bool checked, bool disabled) {
    int box = S(16);
    int cy = (rc.top + rc.bottom) / 2;
    RECT brc = {rc.left, cy - box / 2, rc.left + box, cy - box / 2 + box};
    if (checked) {
        HRGN rgn = CreateRoundRectRgn(brc.left, brc.top, brc.right + 1, brc.bottom + 1, S(5), S(5));
        SelectClipRgn(hdc, rgn);
        fillGradientRectH(hdc, brc, disabled ? RGB(80, 56, 72) : cAccent1, disabled ? RGB(66, 56, 98) : cAccent2);
        SelectClipRgn(hdc, nullptr);
        DeleteObject(rgn);

        HPEN pen = CreatePen(PS_SOLID, S(2), cText);
        HGDIOBJ oldP = SelectObject(hdc, pen);
        MoveToEx(hdc, brc.left + S(4), cy, nullptr);
        LineTo(hdc, brc.left + S(7), brc.bottom - S(4));
        LineTo(hdc, brc.right - S(3), brc.top + S(4));
        SelectObject(hdc, oldP);
        DeleteObject(pen);
    } else {
        drawRoundRect(hdc, brc, S(5), cInputBg, cInputBorder);
    }

    SetBkMode(hdc, TRANSPARENT);
    SetTextColor(hdc, disabled ? cDim : cText);
    HGDIOBJ oldF = SelectObject(hdc, g_ui.fontBody);
    RECT tr = {brc.right + S(10), rc.top, rc.right, rc.bottom};
    DrawTextW(hdc, text, -1, &tr, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    SelectObject(hdc, oldF);
}

void createFonts() {
    auto mk = [](int pt, int weight) -> HFONT {
        int h = -MulDiv(pt, g_ui.dpi, 72);
        return CreateFontW(h, 0, 0, 0, weight, FALSE, FALSE, FALSE,
                           DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS,
                           CLEARTYPE_QUALITY, DEFAULT_PITCH | FF_SWISS, L"Segoe UI");
    };
    g_ui.fontTitle = mk(19, FW_BOLD);
    g_ui.fontSub   = mk(9, FW_NORMAL);
    g_ui.fontLabel = mk(9, FW_SEMIBOLD);
    g_ui.fontBody  = mk(9, FW_NORMAL);
    g_ui.fontSmall = mk(8, FW_NORMAL);
    g_ui.fontBadge = mk(8, FW_BOLD);
}

void enableDarkTitleBar(HWND hwnd) {
    BOOL dark = TRUE;
    DwmSetWindowAttribute(hwnd, 20 /*DWMWA_USE_IMMERSIVE_DARK_MODE*/, &dark, sizeof(dark));
    COLORREF cap = cBg;
    DwmSetWindowAttribute(hwnd, 35 /*DWMWA_CAPTION_COLOR*/, &cap, sizeof(cap));
    COLORREF txt = cText;
    DwmSetWindowAttribute(hwnd, 36 /*DWMWA_TEXT_COLOR*/, &txt, sizeof(txt));
}

void startInstall(HWND hwnd) {
    if (g_ui.installing.load()) return;

    wchar_t dirBuf[MAX_PATH * 2]{};
    GetWindowTextW(g_ui.dirEdit, dirBuf, MAX_PATH * 2);
    g_ui.opts.installDir = trimTrailingSlash(dirBuf);
    g_ui.opts.desktopShortcut = g_ui.desktopChecked;
    g_ui.opts.startMenuShortcut = g_ui.startChecked;
    g_ui.opts.launchAfter = g_ui.launchChecked;

    g_ui.installing.store(true);
    g_ui.finished.store(false);
    g_ui.failed.store(false);
    EnableWindow(g_ui.dirEdit, FALSE);
    EnableWindow(g_ui.browseBtn, FALSE);
    EnableWindow(g_ui.chkDesktop, FALSE);
    EnableWindow(g_ui.chkStart, FALSE);
    EnableWindow(g_ui.chkLaunch, FALSE);
    EnableWindow(g_ui.installBtn, FALSE);
    EnableWindow(g_ui.cancelBtn, FALSE);
    InvalidateRect(hwnd, nullptr, FALSE);

    Options optCopy = g_ui.opts;
    std::thread([hwnd, optCopy]() {
        CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
        std::wstring outExe, outErr;
        bool ok = performInstall(optCopy, hwnd, outExe, outErr);
        CoUninitialize();
        if (ok) {
            g_ui.installedExePath = outExe;
            postDone(hwnd, true, L"Installation complete! Click Launch to open.");
        } else {
            postDone(hwnd, false, outErr);
        }
    }).detach();
}

LRESULT CALLBACK wndProc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    switch (msg) {
    case WM_CREATE: {
        g_ui.hwnd = hwnd;
        HDC hdc = GetDC(hwnd);
        g_ui.dpi = GetDeviceCaps(hdc, LOGPIXELSY);
        ReleaseDC(hwnd, hdc);

        createFonts();
        g_ui.brBg    = CreateSolidBrush(cBg);
        g_ui.brCard  = CreateSolidBrush(cCard);
        g_ui.brInput = CreateSolidBrush(cInputBg);

        HINSTANCE hInst = GetModuleHandleW(nullptr);
        g_ui.iconBig   = static_cast<HICON>(LoadImageW(hInst, MAKEINTRESOURCEW(kResIcon), IMAGE_ICON, S(54), S(54), LR_DEFAULTCOLOR));
        g_ui.iconSmall = static_cast<HICON>(LoadImageW(hInst, MAKEINTRESOURCEW(kResIcon), IMAGE_ICON, S(16), S(16), LR_DEFAULTCOLOR));
        SendMessageW(hwnd, WM_SETICON, ICON_BIG, reinterpret_cast<LPARAM>(g_ui.iconBig));
        SendMessageW(hwnd, WM_SETICON, ICON_SMALL, reinterpret_cast<LPARAM>(g_ui.iconSmall));

        enableDarkTitleBar(hwnd);

        // Input edit box
        g_ui.dirEdit = CreateWindowExW(
            0, L"EDIT", g_ui.opts.installDir.c_str(),
            WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL | WS_TABSTOP,
            S(48), S(140), S(388), S(26),
            hwnd, reinterpret_cast<HMENU>(static_cast<INT_PTR>(kIdDirEdit)), hInst, nullptr);
        SendMessageW(g_ui.dirEdit, WM_SETFONT, reinterpret_cast<WPARAM>(g_ui.fontBody), TRUE);

        // Browse button (owner-drawn)
        g_ui.browseBtn = CreateWindowExW(
            0, L"BUTTON", L"Browse...",
            WS_CHILD | WS_VISIBLE | BS_OWNERDRAW | WS_TABSTOP,
            S(444), S(136), S(74), S(34),
            hwnd, reinterpret_cast<HMENU>(static_cast<INT_PTR>(kIdBrowseBtn)), hInst, nullptr);

        // Checkboxes (owner-drawn; state tracked in g_ui because BS_OWNERDRAW ignores BM_GETCHECK/BM_SETCHECK)
        g_ui.desktopChecked = g_ui.opts.desktopShortcut;
        g_ui.startChecked   = g_ui.opts.startMenuShortcut;
        g_ui.launchChecked  = g_ui.opts.launchAfter;

        g_ui.chkDesktop = CreateWindowExW(
            0, L"BUTTON", L"Create Desktop shortcut",
            WS_CHILD | WS_VISIBLE | BS_OWNERDRAW | WS_TABSTOP,
            S(42), S(182), S(460), S(24),
            hwnd, reinterpret_cast<HMENU>(static_cast<INT_PTR>(kIdChkDesktop)), hInst, nullptr);

        g_ui.chkStart = CreateWindowExW(
            0, L"BUTTON", L"Create Start Menu shortcut",
            WS_CHILD | WS_VISIBLE | BS_OWNERDRAW | WS_TABSTOP,
            S(42), S(208), S(460), S(24),
            hwnd, reinterpret_cast<HMENU>(static_cast<INT_PTR>(kIdChkStart)), hInst, nullptr);

        g_ui.chkLaunch = CreateWindowExW(
            0, L"BUTTON", L"Launch NoExcuse Launcher after installation",
            WS_CHILD | WS_VISIBLE | BS_OWNERDRAW | WS_TABSTOP,
            S(42), S(234), S(460), S(24),
            hwnd, reinterpret_cast<HMENU>(static_cast<INT_PTR>(kIdChkLaunch)), hInst, nullptr);

        // Action buttons
        g_ui.cancelBtn = CreateWindowExW(
            0, L"BUTTON", L"Cancel",
            WS_CHILD | WS_VISIBLE | BS_OWNERDRAW | WS_TABSTOP,
            S(338), S(328), S(90), S(36),
            hwnd, reinterpret_cast<HMENU>(static_cast<INT_PTR>(kIdCancelBtn)), hInst, nullptr);

        g_ui.installBtn = CreateWindowExW(
            0, L"BUTTON", L"Install",
            WS_CHILD | WS_VISIBLE | BS_OWNERDRAW | WS_TABSTOP,
            S(438), S(328), S(98), S(36),
            hwnd, reinterpret_cast<HMENU>(static_cast<INT_PTR>(kIdInstallBtn)), hInst, nullptr);
        return 0;
    }

    case WM_CTLCOLOREDIT: {
        HDC hdc = reinterpret_cast<HDC>(wp);
        SetBkColor(hdc, cInputBg);
        SetTextColor(hdc, IsWindowEnabled(reinterpret_cast<HWND>(lp)) ? cText : cDim);
        return reinterpret_cast<LRESULT>(g_ui.brInput);
    }

    case WM_DRAWITEM: {
        auto* dis = reinterpret_cast<DRAWITEMSTRUCT*>(lp);
        if (!dis) break;
        int id = static_cast<int>(dis->CtlID);
        bool disabled = (dis->itemState & ODS_DISABLED) != 0;
        bool hover = (g_ui.hoverBtnId == id);
        HDC hdc = dis->hDC;
        RECT rc = dis->rcItem;

        if (id == kIdChkDesktop || id == kIdChkStart || id == kIdChkLaunch) {
            FillRect(hdc, &rc, g_ui.brCard);
            wchar_t txt[160]{};
            GetWindowTextW(dis->hwndItem, txt, 160);
            bool checked = (id == kIdChkDesktop) ? g_ui.desktopChecked
                         : (id == kIdChkStart)   ? g_ui.startChecked
                                                 : g_ui.launchChecked;
            drawCheckbox(hdc, rc, txt, checked, disabled);
            return TRUE;
        }
        if (id == kIdBrowseBtn) {
            FillRect(hdc, &rc, g_ui.brCard);
            drawGradientButton(hdc, rc, L"Browse...", hover, disabled, false);
            return TRUE;
        }
        if (id == kIdCancelBtn) {
            FillRect(hdc, &rc, g_ui.brBg);
            wchar_t txt[64]{};
            GetWindowTextW(dis->hwndItem, txt, 64);
            drawGradientButton(hdc, rc, txt, hover, disabled, false);
            return TRUE;
        }
        if (id == kIdInstallBtn) {
            FillRect(hdc, &rc, g_ui.brBg);
            wchar_t txt[64]{};
            GetWindowTextW(dis->hwndItem, txt, 64);
            drawGradientButton(hdc, rc, txt, hover, disabled, true);
            return TRUE;
        }
        break;
    }

    case WM_COMMAND: {
        int id = LOWORD(wp);
        if (id == kIdChkDesktop || id == kIdChkStart || id == kIdChkLaunch) {
            HWND chk = reinterpret_cast<HWND>(lp);
            if (id == kIdChkDesktop) g_ui.desktopChecked = !g_ui.desktopChecked;
            else if (id == kIdChkStart) g_ui.startChecked = !g_ui.startChecked;
            else g_ui.launchChecked = !g_ui.launchChecked;
            InvalidateRect(chk, nullptr, FALSE);
            return 0;
        }
        if (id == kIdBrowseBtn) {
            browseFolder(hwnd);
            return 0;
        }
        if (id == kIdCancelBtn) {
            if (!g_ui.installing.load()) DestroyWindow(hwnd);
            return 0;
        }
        if (id == kIdInstallBtn) {
            if (g_ui.finished.load() && !g_ui.failed.load()) {
                launchApp(g_ui.installedExePath);
                DestroyWindow(hwnd);
            } else {
                startInstall(hwnd);
            }
            return 0;
        }
        break;
    }

    case WM_SETUP_PROGRESS: {
        wchar_t* msgPtr = reinterpret_cast<wchar_t*>(lp);
        if (msgPtr) {
            g_ui.status = msgPtr;
            delete[] msgPtr;
        }
        InvalidateRect(hwnd, nullptr, FALSE);
        return 0;
    }

    case WM_SETUP_DONE: {
        bool ok = (wp == 1);
        wchar_t* msgPtr = reinterpret_cast<wchar_t*>(lp);
        if (msgPtr) {
            g_ui.status = msgPtr;
            delete[] msgPtr;
        }
        EnableWindow(g_ui.cancelBtn, TRUE);
        SetWindowTextW(g_ui.cancelBtn, L"Close");
        if (ok) {
            if (g_ui.opts.launchAfter) {
                launchApp(g_ui.installedExePath);
                DestroyWindow(hwnd);
                return 0;
            }
            EnableWindow(g_ui.installBtn, TRUE);
            SetWindowTextW(g_ui.installBtn, L"Launch");
        } else {
            EnableWindow(g_ui.dirEdit, TRUE);
            EnableWindow(g_ui.browseBtn, TRUE);
            EnableWindow(g_ui.chkDesktop, TRUE);
            EnableWindow(g_ui.chkStart, TRUE);
            EnableWindow(g_ui.chkLaunch, TRUE);
            EnableWindow(g_ui.installBtn, TRUE);
            MessageBoxW(hwnd, g_ui.status.c_str(), L"Installation Error", MB_OK | MB_ICONERROR);
        }
        InvalidateRect(hwnd, nullptr, FALSE);
        return 0;
    }

    case WM_PAINT: {
        PAINTSTRUCT ps;
        HDC hdc = BeginPaint(hwnd, &ps);
        RECT client;
        GetClientRect(hwnd, &client);

        // Background
        FillRect(hdc, &client, g_ui.brBg);

        // Top Vice Sunset accent strip
        RECT topBar = {0, 0, client.right, S(4)};
        fillGradientRectH(hdc, topBar, cAccent1, cAccent3);

        // Header icon
        if (g_ui.iconBig) {
            DrawIconEx(hdc, S(26), S(26), g_ui.iconBig, S(54), S(54), 0, nullptr, DI_NORMAL);
        }

        // Title + version pill + subtitle
        SetBkMode(hdc, TRANSPARENT);
        HGDIOBJ oldF = SelectObject(hdc, g_ui.fontTitle);
        SetTextColor(hdc, cText);
        RECT rTitle = {S(94), S(26), S(380), S(58)};
        DrawTextW(hdc, kAppName, -1, &rTitle, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

        RECT rCalc = {0, 0, 0, 0};
        DrawTextW(hdc, kAppName, -1, &rCalc, DT_CALCRECT | DT_SINGLELINE);
        int pillX = S(94) + (rCalc.right - rCalc.left) + S(12);
        RECT rPill = {pillX, S(34), pillX + S(112), S(52)};
        drawRoundRect(hdc, rPill, S(9), RGB(44, 28, 48), cAccent1);
        SelectObject(hdc, g_ui.fontBadge);
        SetTextColor(hdc, RGB(255, 168, 186));
        std::wstring verBadge = std::wstring(L"v") + kAppVersion;
        DrawTextW(hdc, verBadge.c_str(), -1, &rPill, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

        SelectObject(hdc, g_ui.fontSub);
        SetTextColor(hdc, cMuted);
        RECT rSub = {S(95), S(58), S(530), S(80)};
        DrawTextW(hdc, L"Unified Setup Wizard for NoExcuse-FG & NoExcuse-SR", -1, &rSub, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

        // Main card
        RECT rCard = {S(24), S(100), S(536), S(268)};
        drawRoundRect(hdc, rCard, S(14), cCard, cCardBorder);

        SelectObject(hdc, g_ui.fontLabel);
        SetTextColor(hdc, RGB(208, 216, 232));
        RECT rLbl = {S(42), S(113), S(320), S(132)};
        DrawTextW(hdc, L"Installation Folder", -1, &rLbl, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

        // Rounded input frame around EDIT control
        RECT rInputFrame = {S(42), S(136), S(438), S(170)};
        drawRoundRect(hdc, rInputFrame, S(8), cInputBg, cInputBorder);

        // Status text
        SelectObject(hdc, g_ui.fontSmall);
        if (g_ui.failed.load()) SetTextColor(hdc, cDanger);
        else if (g_ui.finished.load()) SetTextColor(hdc, cSuccess);
        else SetTextColor(hdc, cMuted);
        RECT rStatus = {S(26), S(278), S(470), S(296)};
        DrawTextW(hdc, g_ui.status.c_str(), -1, &rStatus, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);

        int pct = g_ui.progress.load();
        std::wstring pctStr = std::to_wstring(pct) + L"%";
        RECT rPct = {S(476), S(278), S(534), S(296)};
        DrawTextW(hdc, pctStr.c_str(), -1, &rPct, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);

        // Progress bar
        RECT rBar = {S(26), S(300), S(534), S(308)};
        drawRoundRect(hdc, rBar, S(4), cTrack, cCardBorder);
        if (pct > 0) {
            int fillW = MulDiv(rBar.right - rBar.left, pct, 100);
            if (fillW < S(8)) fillW = S(8);
            RECT rFill = {rBar.left, rBar.top, rBar.left + fillW, rBar.bottom};
            HRGN rgn = CreateRoundRectRgn(rFill.left, rFill.top, rFill.right + 1, rFill.bottom + 1, S(4), S(4));
            SelectClipRgn(hdc, rgn);
            fillGradientRectH(hdc, rBar, g_ui.failed.load() ? cDanger : cAccent1, g_ui.finished.load() && !g_ui.failed.load() ? cSuccess : cAccent2);
            SelectClipRgn(hdc, nullptr);
            DeleteObject(rgn);
        }

        // Footer hint
        SelectObject(hdc, g_ui.fontSmall);
        SetTextColor(hdc, cDim);
        RECT rFoot = {S(26), S(334), S(320), S(358)};
        DrawTextW(hdc, L"versodv • No admin required • ~21 MB", -1, &rFoot, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

        SelectObject(hdc, oldF);
        EndPaint(hwnd, &ps);
        return 0;
    }

    case WM_CLOSE:
        if (g_ui.installing.load()) return 0;
        DestroyWindow(hwnd);
        return 0;

    case WM_DESTROY:
        if (g_ui.fontTitle) DeleteObject(g_ui.fontTitle);
        if (g_ui.fontSub)   DeleteObject(g_ui.fontSub);
        if (g_ui.fontLabel) DeleteObject(g_ui.fontLabel);
        if (g_ui.fontBody)  DeleteObject(g_ui.fontBody);
        if (g_ui.fontSmall) DeleteObject(g_ui.fontSmall);
        if (g_ui.fontBadge) DeleteObject(g_ui.fontBadge);
        if (g_ui.iconBig)   DestroyIcon(g_ui.iconBig);
        if (g_ui.iconSmall) DestroyIcon(g_ui.iconSmall);
        if (g_ui.brBg)      DeleteObject(g_ui.brBg);
        if (g_ui.brCard)    DeleteObject(g_ui.brCard);
        if (g_ui.brInput)   DeleteObject(g_ui.brInput);
        PostQuitMessage(0);
        return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

Options parseArgs() {
    Options opt;
    opt.installDir = defaultInstallDir();

    int argc = 0;
    LPWSTR* argv = CommandLineToArgvW(GetCommandLineW(), &argc);
    if (!argv) return opt;

    for (int i = 1; i < argc; ++i) {
        std::wstring a(argv[i]);
        if (_wcsicmp(a.c_str(), L"/S") == 0 || _wcsicmp(a.c_str(), L"--silent") == 0) {
            opt.silent = true;
        } else if (_wcsicmp(a.c_str(), L"--uninstall") == 0 || _wcsicmp(a.c_str(), L"/uninstall") == 0) {
            opt.uninstall = true;
        } else if (_wcsicmp(a.c_str(), L"--no-launch") == 0) {
            opt.noLaunch = true;
            opt.launchAfter = false;
        } else if (_wcsicmp(a.c_str(), L"--no-shortcuts") == 0) {
            opt.noShortcuts = true;
            opt.desktopShortcut = false;
            opt.startMenuShortcut = false;
        } else if (_wcsicmp(a.c_str(), L"--no-reg") == 0) {
            opt.noReg = true;
        } else if (_wcsicmp(a.c_str(), L"--purge-data") == 0) {
            opt.purgeData = true;
        } else if (a.size() > 3 && (_wcsnicmp(a.c_str(), L"/D=", 3) == 0)) {
            opt.installDir = trimTrailingSlash(a.substr(3));
        } else if (a.size() > 6 && (_wcsnicmp(a.c_str(), L"--dir=", 6) == 0)) {
            opt.installDir = trimTrailingSlash(a.substr(6));
        }
    }
    LocalFree(argv);
    return opt;
}

void enableDpiAwareness() {
    HMODULE u32 = GetModuleHandleW(L"user32.dll");
    if (!u32) return;
    using SetCtxFn = BOOL(WINAPI*)(HANDLE);
    auto fn = reinterpret_cast<SetCtxFn>(GetProcAddress(u32, "SetProcessDpiAwarenessContext"));
    if (fn) {
        fn(reinterpret_cast<HANDLE>(-4) /*DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2*/);
    }
}

} // namespace

int WINAPI wWinMain(HINSTANCE hInst, HINSTANCE, LPWSTR, int nCmdShow) {
    enableDpiAwareness();
    CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);

    Options opts = parseArgs();

    if (opts.uninstall) {
        bool ok = performUninstall(opts.silent, opts.purgeData);
        CoUninitialize();
        return ok ? 0 : 1;
    }

    if (opts.silent) {
        std::wstring outExe, outErr;
        bool ok = performInstall(opts, nullptr, outExe, outErr);
        if (ok && !opts.noLaunch) launchApp(outExe);
        CoUninitialize();
        return ok ? 0 : 1;
    }

    g_ui.opts = opts;

    WNDCLASSEXW wc{};
    wc.cbSize        = sizeof(wc);
    wc.lpfnWndProc   = wndProc;
    wc.hInstance     = hInst;
    wc.hCursor       = LoadCursorW(nullptr, IDC_ARROW);
    wc.lpszClassName = kWndClass;
    wc.hbrBackground = nullptr;
    RegisterClassExW(&wc);

    HDC screenDc = GetDC(nullptr);
    int dpi = GetDeviceCaps(screenDc, LOGPIXELSY);
    ReleaseDC(nullptr, screenDc);

    DWORD style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
    RECT wr = {0, 0, MulDiv(560, dpi, 96), MulDiv(384, dpi, 96)};
    AdjustWindowRectEx(&wr, style, FALSE, 0);
    int winW = wr.right - wr.left;
    int winH = wr.bottom - wr.top;
    int sx = GetSystemMetrics(SM_CXSCREEN);
    int sy = GetSystemMetrics(SM_CYSCREEN);
    int px = (sx - winW) / 2;
    int py = (sy - winH) / 2;

    HWND hwnd = CreateWindowExW(
        0, kWndClass, L"NoExcuse Launcher v" NE_LAUNCHER_VER_WSTR L" — Setup",
        style, px, py, winW, winH,
        nullptr, nullptr, hInst, nullptr);
    if (!hwnd) {
        CoUninitialize();
        return 1;
    }

    ShowWindow(hwnd, nCmdShow);
    UpdateWindow(hwnd);

    MSG msg;
    while (GetMessageW(&msg, nullptr, 0, 0) > 0) {
        if (!IsDialogMessageW(hwnd, &msg)) {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    CoUninitialize();
    return 0;
}
