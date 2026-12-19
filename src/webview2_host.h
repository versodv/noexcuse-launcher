#pragma once
#ifndef _WIN32_WINNT
#define _WIN32_WINNT 0x0A00
#endif

#include <windows.h>
#include <dwmapi.h>
#include <objbase.h>
#include <shellapi.h>
#include <string>
#include <vector>
#include <atomic>
#include <functional>
#include <filesystem>
#include <algorithm>
#include "third_party/WebView2.h"

namespace wv2host {

namespace fs = std::filesystem;

#ifndef DWMWA_USE_IMMERSIVE_DARK_MODE
#define DWMWA_USE_IMMERSIVE_DARK_MODE 20
#endif
#ifndef DWMWA_WINDOW_CORNER_PREFERENCE
#define DWMWA_WINDOW_CORNER_PREFERENCE 33
#endif
#ifndef DWMWCP_ROUND
#define DWMWCP_ROUND 2
#endif
#ifndef DWMWCP_DONOTROUND
#define DWMWCP_DONOTROUND 1
#endif

// Minimal COM handler template (no ATL/WRL required for MinGW)
template <typename Interface, typename Arg1, typename Arg2>
class ComHandler2 final : public Interface {
    std::atomic<ULONG> m_ref{1};
    REFIID m_iid;
    std::function<HRESULT(Arg1, Arg2)> m_fn;
public:
    ComHandler2(REFIID iid, std::function<HRESULT(Arg1, Arg2)> fn) : m_iid(iid), m_fn(std::move(fn)) {}
    virtual ~ComHandler2() = default;

    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID riid, void** ppv) override {
        if (!ppv) return E_POINTER;
        if (riid == IID_IUnknown || riid == m_iid) {
            *ppv = static_cast<Interface*>(this);
            AddRef();
            return S_OK;
        }
        *ppv = nullptr;
        return E_NOINTERFACE;
    }
    ULONG STDMETHODCALLTYPE AddRef() override {
        return ++m_ref;
    }
    ULONG STDMETHODCALLTYPE Release() override {
        ULONG r = --m_ref;
        if (r == 0) delete this;
        return r;
    }
    HRESULT STDMETHODCALLTYPE Invoke(Arg1 a, Arg2 b) override {
        return m_fn ? m_fn(a, b) : S_OK;
    }
};

inline std::wstring readRegStr(HKEY root, const wchar_t* subKey, const wchar_t* valueName) {
    HKEY hk = nullptr;
    if (RegOpenKeyExW(root, subKey, 0, KEY_READ | KEY_WOW64_32KEY, &hk) != ERROR_SUCCESS) {
        if (RegOpenKeyExW(root, subKey, 0, KEY_READ, &hk) != ERROR_SUCCESS) return L"";
    }
    wchar_t buf[1024] = {};
    DWORD sz = sizeof(buf);
    DWORD type = 0;
    std::wstring out;
    if (RegQueryValueExW(hk, valueName, nullptr, &type, (LPBYTE)buf, &sz) == ERROR_SUCCESS &&
        (type == REG_SZ || type == REG_EXPAND_SZ)) {
        out = buf;
    }
    RegCloseKey(hk);
    return out;
}

inline std::vector<int> parseVerNums(const std::wstring& s) {
    std::vector<int> v;
    int cur = 0;
    bool inNum = false;
    for (wchar_t c : s) {
        if (c >= L'0' && c <= L'9') {
            cur = cur * 10 + (c - L'0');
            inNum = true;
        } else if (c == L'.') {
            if (!inNum) return {};
            v.push_back(cur);
            cur = 0;
            inNum = false;
        } else {
            return {};
        }
    }
    if (inNum) v.push_back(cur);
    return v;
}

inline std::wstring findEmbeddedBrowserDll() {
    auto tryRoot = [](const std::wstring& appRoot) -> std::wstring {
        if (appRoot.empty()) return L"";
        std::error_code ec;
        if (!fs::is_directory(appRoot, ec)) return L"";
        std::vector<int> bestVer;
        std::wstring bestDll;
        for (const auto& entry : fs::directory_iterator(appRoot, ec)) {
            if (!entry.is_directory(ec)) continue;
            auto name = entry.path().filename().wstring();
            auto ver = parseVerNums(name);
            if (ver.size() < 2) continue;
            std::wstring candidate = entry.path().wstring() + L"\\EBWebView\\x64\\EmbeddedBrowserWebView.dll";
            if (GetFileAttributesW(candidate.c_str()) != INVALID_FILE_ATTRIBUTES) {
                if (bestDll.empty() || ver > bestVer) {
                    bestVer = ver;
                    bestDll = candidate;
                }
            }
        }
        return bestDll;
    };

    const wchar_t* clientKey = L"SOFTWARE\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    for (HKEY root : { HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER }) {
        std::wstring loc = readRegStr(root, clientKey, L"location");
        if (!loc.empty()) {
            std::wstring found = tryRoot(loc);
            if (!found.empty()) return found;
        }
    }

    for (const wchar_t* envVar : { L"ProgramFiles(x86)", L"ProgramFiles", L"LOCALAPPDATA" }) {
        wchar_t buf[MAX_PATH] = {};
        if (GetEnvironmentVariableW(envVar, buf, MAX_PATH) > 0) {
            std::wstring found = tryRoot(std::wstring(buf) + L"\\Microsoft\\EdgeWebView\\Application");
            if (!found.empty()) return found;
        }
    }
    return L"";
}

using CreateEnvInternalFn = HRESULT(STDAPICALLTYPE*)(
    bool checkRunningInstance,
    int runtimeType,
    PCWSTR userDataFolder,
    IUnknown* envOptions,
    ICoreWebView2CreateCoreWebView2EnvironmentCompletedHandler* handler);

struct WindowBounds {
    int x = 0;
    int y = 0;
    int w = 1320;
    int h = 840;
    bool maximized = false;
    bool valid = false;
};

struct HostOptions {
    WindowBounds initialBounds;
    std::atomic<bool>* minimizeToTray = nullptr;
    std::function<void(const WindowBounds&)> onBoundsSave;
    std::function<void(const std::string&)> logFn;
};

struct HostState {
    HWND hwnd = nullptr;
    ICoreWebView2Controller* controller = nullptr;
    ICoreWebView2* webview = nullptr;
    HMODULE wv2Dll = nullptr;
    std::wstring url;
    std::wstring profileDir;
    bool initialized = false;
    bool failed = false;
    bool forceClose = false;
    bool trayAdded = false;
    int dpi = 96;
    std::atomic<bool>* minimizeToTray = nullptr;
    std::function<void(const WindowBounds&)> onBoundsSave;
    std::function<void(const std::string&)> logFn;
};

static HostState* g_host = nullptr;

static constexpr UINT WM_HOST_ACTION = WM_APP + 55;
static constexpr UINT WM_TRAY_ICON   = WM_APP + 56;
static constexpr UINT ID_TRAY_OPEN   = 4001;
static constexpr UINT ID_TRAY_EXIT   = 4002;

inline void saveCurrentBounds(HostState* st) {
    if (!st || !st->onBoundsSave || !st->hwnd || !IsWindow(st->hwnd)) return;
    WINDOWPLACEMENT wp{};
    wp.length = sizeof(wp);
    if (!GetWindowPlacement(st->hwnd, &wp)) return;
    WindowBounds b;
    b.x = wp.rcNormalPosition.left;
    b.y = wp.rcNormalPosition.top;
    b.w = wp.rcNormalPosition.right - wp.rcNormalPosition.left;
    b.h = wp.rcNormalPosition.bottom - wp.rcNormalPosition.top;
    b.maximized = (IsZoomed(st->hwnd) != FALSE) || (wp.showCmd == SW_SHOWMAXIMIZED);
    b.valid = (b.w >= 640 && b.h >= 400);
    if (b.valid) st->onBoundsSave(b);
}

inline void addTrayIcon(HostState* st) {
    if (!st || st->trayAdded || !st->hwnd) return;
    NOTIFYICONDATAW nid{};
    nid.cbSize = sizeof(nid);
    nid.hWnd = st->hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY_ICON;
    nid.hIcon = (HICON)LoadImageW(GetModuleHandleW(nullptr), MAKEINTRESOURCEW(1), IMAGE_ICON, 16, 16, LR_DEFAULTCOLOR);
    wcsncpy(nid.szTip, L"NoExcuse Launcher", 127);
    if (Shell_NotifyIconW(NIM_ADD, &nid)) st->trayAdded = true;
    if (nid.hIcon) DestroyIcon(nid.hIcon);
}

inline void removeTrayIcon(HostState* st) {
    if (!st || !st->trayAdded || !st->hwnd) return;
    NOTIFYICONDATAW nid{};
    nid.cbSize = sizeof(nid);
    nid.hWnd = st->hwnd;
    nid.uID = 1;
    Shell_NotifyIconW(NIM_DELETE, &nid);
    st->trayAdded = false;
}

inline void restoreFromTray(HostState* st) {
    if (!st || !st->hwnd) return;
    removeTrayIcon(st);
    ShowWindow(st->hwnd, SW_SHOW);
    if (IsIconic(st->hwnd)) ShowWindow(st->hwnd, SW_RESTORE);
    SetForegroundWindow(st->hwnd);
}
enum HostAction : WPARAM {
    HA_MINIMIZE = 1,
    HA_MAXIMIZE = 2,
    HA_CLOSE    = 3,
    HA_DRAG     = 4,
    HA_RS_L     = 10,
    HA_RS_R     = 11,
    HA_RS_T     = 12,
    HA_RS_B     = 13,
    HA_RS_TL    = 14,
    HA_RS_TR    = 15,
    HA_RS_BL    = 16,
    HA_RS_BR    = 17,
};

inline void syncMaximizedStateToJs(HostState* st) {
    if (!st || !st->webview) return;
    BOOL zoomed = IsZoomed(st->hwnd);
    // Keep Win11 rounded corners when restored, square when maximized
    DWORD pref = zoomed ? DWMWCP_DONOTROUND : DWMWCP_ROUND;
    DwmSetWindowAttribute(st->hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &pref, sizeof(pref));
    st->webview->ExecuteScript(
        zoomed ? L"window.__onWinMaxChanged && window.__onWinMaxChanged(true);"
               : L"window.__onWinMaxChanged && window.__onWinMaxChanged(false);",
        nullptr);
}

inline void fitWebViewBounds(HostState* st) {
    if (!st || !st->controller || !st->hwnd) return;
    RECT rc{};
    GetClientRect(st->hwnd, &rc);
    st->controller->put_Bounds(rc);
}

inline void handleWebMessage(HostState* st, const std::wstring& msg) {
    if (!st || !st->hwnd) return;
    if (msg == L"win:min")           PostMessageW(st->hwnd, WM_HOST_ACTION, HA_MINIMIZE, 0);
    else if (msg == L"win:max")      PostMessageW(st->hwnd, WM_HOST_ACTION, HA_MAXIMIZE, 0);
    else if (msg == L"win:close")    PostMessageW(st->hwnd, WM_HOST_ACTION, HA_CLOSE, 0);
    else if (msg == L"win:drag")     PostMessageW(st->hwnd, WM_HOST_ACTION, HA_DRAG, 0);
    else if (msg == L"win:resize:l")  PostMessageW(st->hwnd, WM_HOST_ACTION, HA_RS_L, 0);
    else if (msg == L"win:resize:r")  PostMessageW(st->hwnd, WM_HOST_ACTION, HA_RS_R, 0);
    else if (msg == L"win:resize:t")  PostMessageW(st->hwnd, WM_HOST_ACTION, HA_RS_T, 0);
    else if (msg == L"win:resize:b")  PostMessageW(st->hwnd, WM_HOST_ACTION, HA_RS_B, 0);
    else if (msg == L"win:resize:tl") PostMessageW(st->hwnd, WM_HOST_ACTION, HA_RS_TL, 0);
    else if (msg == L"win:resize:tr") PostMessageW(st->hwnd, WM_HOST_ACTION, HA_RS_TR, 0);
    else if (msg == L"win:resize:bl") PostMessageW(st->hwnd, WM_HOST_ACTION, HA_RS_BL, 0);
    else if (msg == L"win:resize:br") PostMessageW(st->hwnd, WM_HOST_ACTION, HA_RS_BR, 0);
}

inline LRESULT CALLBACK HostWndProc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    HostState* st = g_host;
    switch (msg) {
    case WM_NCCALCSIZE:
        if (wp == TRUE) {
            if (IsZoomed(hwnd)) {
                auto* ncc = reinterpret_cast<NCCALCSIZE_PARAMS*>(lp);
                HMONITOR hmon = MonitorFromRect(&ncc->rgrc[0], MONITOR_DEFAULTTONEAREST);
                MONITORINFO mi{};
                mi.cbSize = sizeof(mi);
                if (GetMonitorInfoW(hmon, &mi)) {
                    ncc->rgrc[0] = mi.rcWork;
                }
            }
            return 0; // Entire window is seamless client area
        }
        break;

    case WM_NCACTIVATE:
        // Prevent Windows from repainting a white/classic non-client border on focus change
        return DefWindowProcW(hwnd, msg, wp, -1);

    case WM_NCHITTEST: {
        // Fallback hit-testing for the outer edge when WebView2 isn't covering it yet
        RECT rc{};
        GetWindowRect(hwnd, &rc);
        int x = (int)(short)LOWORD(lp);
        int y = (int)(short)HIWORD(lp);
        int b = 6;
        if (!IsZoomed(hwnd)) {
            bool left   = x < rc.left + b;
            bool right  = x >= rc.right - b;
            bool top    = y < rc.top + b;
            bool bottom = y >= rc.bottom - b;
            if (top && left) return HTTOPLEFT;
            if (top && right) return HTTOPRIGHT;
            if (bottom && left) return HTBOTTOMLEFT;
            if (bottom && right) return HTBOTTOMRIGHT;
            if (left) return HTLEFT;
            if (right) return HTRIGHT;
            if (top) return HTTOP;
            if (bottom) return HTBOTTOM;
        }
        return HTCLIENT;
    }

    case WM_GETMINMAXINFO: {
        auto* mmi = reinterpret_cast<MINMAXINFO*>(lp);
        int dpi = st ? st->dpi : 96;
        mmi->ptMinTrackSize.x = MulDiv(920, dpi, 96);
        mmi->ptMinTrackSize.y = MulDiv(600, dpi, 96);
        HMONITOR hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        MONITORINFO mi{};
        mi.cbSize = sizeof(mi);
        if (GetMonitorInfoW(hmon, &mi)) {
            mmi->ptMaxPosition.x = mi.rcWork.left - mi.rcMonitor.left;
            mmi->ptMaxPosition.y = mi.rcWork.top - mi.rcMonitor.top;
            mmi->ptMaxSize.x = mi.rcWork.right - mi.rcWork.left;
            mmi->ptMaxSize.y = mi.rcWork.bottom - mi.rcWork.top;
        }
        return 0;
    }

    case WM_DPICHANGED: {
        if (st) st->dpi = HIWORD(wp);
        auto* prc = reinterpret_cast<RECT*>(lp);
        SetWindowPos(hwnd, nullptr, prc->left, prc->top,
                     prc->right - prc->left, prc->bottom - prc->top,
                     SWP_NOZORDER | SWP_NOACTIVATE);
        fitWebViewBounds(st);
        return 0;
    }

    case WM_SIZE:
        fitWebViewBounds(st);
        syncMaximizedStateToJs(st);
        return 0;

    case WM_ACTIVATE:
        if (st && st->controller) {
            MARGINS m{ 0, 0, 0, 1 };
            DwmExtendFrameIntoClientArea(hwnd, &m);
        }
        break;

    case WM_ERASEBKGND: {
        HDC hdc = (HDC)wp;
        RECT rc{};
        GetClientRect(hwnd, &rc);
        HBRUSH br = CreateSolidBrush(RGB(18, 9, 31));
        FillRect(hdc, &rc, br);
        DeleteObject(br);
        return 1;
    }

    case WM_HOST_ACTION: {
        auto act = (HostAction)wp;
        if (act == HA_MINIMIZE) {
            ShowWindow(hwnd, SW_MINIMIZE);
        } else if (act == HA_MAXIMIZE) {
            ShowWindow(hwnd, IsZoomed(hwnd) ? SW_RESTORE : SW_MAXIMIZE);
        } else if (act == HA_CLOSE) {
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
        } else if (act == HA_DRAG) {
            POINT pt{};
            GetCursorPos(&pt);
            ReleaseCapture();
            SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION, MAKELPARAM(pt.x, pt.y));
        } else if (act >= HA_RS_L && act <= HA_RS_BR && !IsZoomed(hwnd)) {
            int ht = HTCLIENT;
            switch (act) {
                case HA_RS_L:  ht = HTLEFT; break;
                case HA_RS_R:  ht = HTRIGHT; break;
                case HA_RS_T:  ht = HTTOP; break;
                case HA_RS_B:  ht = HTBOTTOM; break;
                case HA_RS_TL: ht = HTTOPLEFT; break;
                case HA_RS_TR: ht = HTTOPRIGHT; break;
                case HA_RS_BL: ht = HTBOTTOMLEFT; break;
                case HA_RS_BR: ht = HTBOTTOMRIGHT; break;
                default: break;
            }
            POINT pt{};
            GetCursorPos(&pt);
            ReleaseCapture();
            SendMessageW(hwnd, WM_NCLBUTTONDOWN, ht, MAKELPARAM(pt.x, pt.y));
        }
        return 0;
    }

    case WM_TRAY_ICON:
        if (lp == WM_LBUTTONDBLCLK || lp == WM_LBUTTONUP) {
            restoreFromTray(st);
        } else if (lp == WM_RBUTTONUP && st) {
            HMENU menu = CreatePopupMenu();
            if (menu) {
                AppendMenuW(menu, MF_STRING, ID_TRAY_OPEN, L"Aç / Open");
                AppendMenuW(menu, MF_SEPARATOR, 0, nullptr);
                AppendMenuW(menu, MF_STRING, ID_TRAY_EXIT, L"Çıkış / Exit");
                POINT pt{};
                GetCursorPos(&pt);
                SetForegroundWindow(hwnd);
                UINT cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_BOTTOMALIGN | TPM_LEFTALIGN,
                                          pt.x, pt.y, 0, hwnd, nullptr);
                DestroyMenu(menu);
                if (cmd == ID_TRAY_OPEN) restoreFromTray(st);
                else if (cmd == ID_TRAY_EXIT) {
                    st->forceClose = true;
                    DestroyWindow(hwnd);
                }
            }
        }
        return 0;

    case WM_CLOSE:
        saveCurrentBounds(st);
        if (st && !st->forceClose && !st->failed && st->minimizeToTray && st->minimizeToTray->load()) {
            addTrayIcon(st);
            ShowWindow(hwnd, SW_HIDE);
            return 0;
        }
        DestroyWindow(hwnd);
        return 0;

    case WM_DESTROY:
        saveCurrentBounds(st);
        removeTrayIcon(st);
        if (st) {
            if (st->controller) {
                st->controller->Close();
                st->controller->Release();
                st->controller = nullptr;
            }
            if (st->webview) {
                st->webview->Release();
                st->webview = nullptr;
            }
        }
        PostQuitMessage(0);
        return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

// Returns true if WebView2 hosted window ran and closed cleanly.
// Returns false if WebView2 runtime is unavailable/failed before creating window (caller should fall back to Edge --app).
inline bool runFramelessWindow(const std::wstring& url,
                               const std::wstring& title,
                               const std::wstring& profileDir,
                               std::atomic<bool>& quitFlag,
                               const HostOptions& opts = {}) {
    auto logMsg = [&](const std::string& m) { if (opts.logFn) opts.logFn(m); };

    std::wstring dllPath = findEmbeddedBrowserDll();
    if (dllPath.empty()) {
        logMsg("[WV2] EmbeddedBrowserWebView.dll not found — falling back to Edge --app mode.");
        return false;
    }

    HMODULE dll = LoadLibraryW(dllPath.c_str());
    if (!dll) {
        logMsg("[WV2] LoadLibraryW failed (err=" + std::to_string(GetLastError()) + ") — falling back to Edge --app mode.");
        return false;
    }

    auto createEnv = reinterpret_cast<CreateEnvInternalFn>(
        GetProcAddress(dll, "CreateWebViewEnvironmentWithOptionsInternal"));
    if (!createEnv) {
        logMsg("[WV2] CreateWebViewEnvironmentWithOptionsInternal export missing — falling back to Edge --app mode.");
        FreeLibrary(dll);
        return false;
    }

    // Best-effort Per-Monitor DPI V2 awareness
    using SetDpiCtxFn = BOOL(WINAPI*)(HANDLE);
    HMODULE user32 = GetModuleHandleW(L"user32.dll");
    if (user32) {
        auto fn = reinterpret_cast<SetDpiCtxFn>(GetProcAddress(user32, "SetProcessDpiAwarenessContext"));
        if (fn) fn((HANDLE)(intptr_t)-4); // DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2
    }

    HRESULT hrCo = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
    bool needCoUninit = SUCCEEDED(hrCo);

    std::error_code ec;
    fs::create_directories(profileDir, ec);

    HINSTANCE hInst = GetModuleHandleW(nullptr);
    const wchar_t* clsName = L"NoExcuseLauncherMainWnd";

    WNDCLASSEXW wc{};
    wc.cbSize = sizeof(wc);
    wc.style = CS_HREDRAW | CS_VREDRAW;
    wc.lpfnWndProc = HostWndProc;
    wc.hInstance = hInst;
    wc.hCursor = LoadCursorW(nullptr, IDC_ARROW);
    wc.hbrBackground = nullptr;
    wc.lpszClassName = clsName;
    wc.hIcon = (HICON)LoadImageW(hInst, MAKEINTRESOURCEW(1), IMAGE_ICON, 48, 48, LR_DEFAULTCOLOR);
    wc.hIconSm = (HICON)LoadImageW(hInst, MAKEINTRESOURCEW(1), IMAGE_ICON, 16, 16, LR_DEFAULTCOLOR);
    RegisterClassExW(&wc);

    // Compute centered initial size respecting monitor work area
    MONITORINFO mi{};
    mi.cbSize = sizeof(mi);
    POINT zero{ 0, 0 };
    HMONITOR hmon = MonitorFromPoint(zero, MONITOR_DEFAULTTOPRIMARY);
    GetMonitorInfoW(hmon, &mi);
    int workW = mi.rcWork.right - mi.rcWork.left;
    int workH = mi.rcWork.bottom - mi.rcWork.top;

    UINT sysDpi = 96;
    if (user32) {
        using GetDpiForSysFn = UINT(WINAPI*)();
        auto fn = reinterpret_cast<GetDpiForSysFn>(GetProcAddress(user32, "GetDpiForSystem"));
        if (fn) sysDpi = fn();
    }
    int winW = std::min(MulDiv(1320, sysDpi, 96), (int)(workW * 0.94));
    int winH = std::min(MulDiv(840,  sysDpi, 96), (int)(workH * 0.94));
    int winX = mi.rcWork.left + (workW - winW) / 2;
    int winY = mi.rcWork.top  + (workH - winH) / 2;
    bool startMax = false;
    if (opts.initialBounds.valid && opts.initialBounds.w >= 920 && opts.initialBounds.h >= 600) {
        RECT testRc{ opts.initialBounds.x, opts.initialBounds.y,
                     opts.initialBounds.x + opts.initialBounds.w,
                     opts.initialBounds.y + opts.initialBounds.h };
        HMONITOR hmSaved = MonitorFromRect(&testRc, MONITOR_DEFAULTTONULL);
        if (hmSaved) {
            winX = opts.initialBounds.x;
            winY = opts.initialBounds.y;
            winW = opts.initialBounds.w;
            winH = opts.initialBounds.h;
            startMax = opts.initialBounds.maximized;
        }
    }

    DWORD style = WS_POPUP | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU | WS_CLIPCHILDREN;
    HWND hwnd = CreateWindowExW(
        WS_EX_APPWINDOW,
        clsName,
        title.c_str(),
        style,
        winX, winY, winW, winH,
        nullptr, nullptr, hInst, nullptr);

    if (!hwnd) {
        if (needCoUninit) CoUninitialize();
        FreeLibrary(dll);
        return false;
    }

    HostState st;
    st.hwnd = hwnd;
    st.wv2Dll = dll;
    st.url = url;
    st.profileDir = profileDir;
    st.dpi = (int)sysDpi;
    st.minimizeToTray = opts.minimizeToTray;
    st.onBoundsSave = opts.onBoundsSave;
    st.logFn = opts.logFn;
    g_host = &st;

    // Dark immersive frame, rounded corners (Win11), subtle DWM shadow
    BOOL dark = TRUE;
    DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark, sizeof(dark));
    DWORD corner = DWMWCP_ROUND;
    DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner, sizeof(corner));
    MARGINS margins{ 0, 0, 0, 1 };
    DwmExtendFrameIntoClientArea(hwnd, &margins);

    // Trigger WM_NCCALCSIZE before initial show
    SetWindowPos(hwnd, nullptr, 0, 0, 0, 0,
                 SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);

    ShowWindow(hwnd, startMax ? SW_SHOWMAXIMIZED : SW_SHOW);
    UpdateWindow(hwnd);

    auto* envHandler = new ComHandler2<
        ICoreWebView2CreateCoreWebView2EnvironmentCompletedHandler,
        HRESULT,
        ICoreWebView2Environment*>(
        IID_ICoreWebView2CreateCoreWebView2EnvironmentCompletedHandler,
        [&st](HRESULT res, ICoreWebView2Environment* env) -> HRESULT {
        if (FAILED(res) || !env) {
            if (st.logFn) st.logFn("[WV2] Environment creation failed (hr=" + std::to_string((long)res) + ").");
            st.failed = true;
            PostMessageW(st.hwnd, WM_CLOSE, 0, 0);
            return res;
        }
        auto* ctrlHandler = new ComHandler2<
            ICoreWebView2CreateCoreWebView2ControllerCompletedHandler,
            HRESULT,
            ICoreWebView2Controller*>(
            IID_ICoreWebView2CreateCoreWebView2ControllerCompletedHandler,
            [&st](HRESULT res2, ICoreWebView2Controller* ctrl) -> HRESULT {
            if (FAILED(res2) || !ctrl) {
                if (st.logFn) st.logFn("[WV2] Controller creation failed (hr=" + std::to_string((long)res2) + ").");
                st.failed = true;
                PostMessageW(st.hwnd, WM_CLOSE, 0, 0);
                return res2;
            }
            st.controller = ctrl;
            ctrl->AddRef();

            // Set dark background color immediately to prevent white flash
            ICoreWebView2Controller2* ctrl2 = nullptr;
            if (SUCCEEDED(ctrl->QueryInterface(IID_ICoreWebView2Controller2, (void**)&ctrl2)) && ctrl2) {
                COREWEBVIEW2_COLOR bg{ 255, 18, 9, 31 }; // #12091f
                ctrl2->put_DefaultBackgroundColor(bg);
                ctrl2->Release();
            }

            ICoreWebView2* wv = nullptr;
            if (SUCCEEDED(ctrl->get_CoreWebView2(&wv)) && wv) {
                st.webview = wv;

                // Desktop-app polish
                ICoreWebView2Settings* settings = nullptr;
                if (SUCCEEDED(wv->get_Settings(&settings)) && settings) {
                    settings->put_IsStatusBarEnabled(FALSE);
                    settings->put_AreDefaultContextMenusEnabled(FALSE);
                    settings->put_IsBuiltInErrorPageEnabled(FALSE);
                    settings->put_IsZoomControlEnabled(FALSE);
                    settings->put_AreDevToolsEnabled(FALSE);
                    settings->Release();
                }

                // Listen for custom titlebar / resize messages from UI
                EventRegistrationToken tok{};
                auto* msgHandler = new ComHandler2<
                    ICoreWebView2WebMessageReceivedEventHandler,
                    ICoreWebView2*,
                    ICoreWebView2WebMessageReceivedEventArgs*>(
                    IID_ICoreWebView2WebMessageReceivedEventHandler,
                    [&st](ICoreWebView2*, ICoreWebView2WebMessageReceivedEventArgs* args) -> HRESULT {
                        LPWSTR raw = nullptr;
                        if (SUCCEEDED(args->TryGetWebMessageAsString(&raw)) && raw) {
                            handleWebMessage(&st, raw);
                            CoTaskMemFree(raw);
                        }
                        return S_OK;
                    });
                wv->add_WebMessageReceived(msgHandler, &tok);
                msgHandler->Release();

                // Inject flag so UI knows it's running inside the native frameless host
                wv->AddScriptToExecuteOnDocumentCreated(
                    L"window.__NOEXCUSE_NATIVE_HOST__ = true;", nullptr);

                fitWebViewBounds(&st);
                ctrl->put_IsVisible(TRUE);
                wv->Navigate(st.url.c_str());
                st.initialized = true;
                syncMaximizedStateToJs(&st);
            } else {
                st.failed = true;
                PostMessageW(st.hwnd, WM_CLOSE, 0, 0);
            }
            return S_OK;
        });
        env->CreateCoreWebView2Controller(st.hwnd, ctrlHandler);
        ctrlHandler->Release();
        return S_OK;
    });

    HRESULT hr = createEnv(true, 0, profileDir.c_str(), nullptr, envHandler);
    envHandler->Release();
    if (FAILED(hr)) {
        logMsg("[WV2] createEnv call returned hr=" + std::to_string((long)hr) + " — falling back to Edge --app mode.");
        DestroyWindow(hwnd);
        g_host = nullptr;
        if (needCoUninit) CoUninitialize();
        FreeLibrary(dll);
        return false;
    }

    // Message loop
    MSG m{};
    while (!quitFlag.load()) {
        DWORD wait = MsgWaitForMultipleObjects(0, nullptr, FALSE, 150, QS_ALLINPUT);
        if (wait == WAIT_OBJECT_0) {
            while (PeekMessageW(&m, nullptr, 0, 0, PM_REMOVE)) {
                if (m.message == WM_QUIT) {
                    goto done;
                }
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }

    if (IsWindow(hwnd)) {
        DestroyWindow(hwnd);
        while (PeekMessageW(&m, nullptr, 0, 0, PM_REMOVE)) {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }

done:
    bool ok = !st.failed;
    g_host = nullptr;
    if (needCoUninit) CoUninitialize();
    // Keep DLL loaded until process exits (WebView2 teardown safety)
    return ok;
}

} // namespace wv2host
