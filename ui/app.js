/* ============================================================
   NoExcuse Launcher — Frontend Controller (Vanilla ES2020)
   ============================================================ */

(() => {
  const TOKEN = document.querySelector('meta[name="ne-token"]')?.content || "";
  const API = async (path, opts = {}) => {
    const res = await fetch(path, {
      ...opts,
      headers: {
        "Content-Type": "application/json",
        "X-NoExcuse-Token": TOKEN,
        ...(opts.headers || {})
      }
    });
    if (!res.ok) {
      let msg = `HTTP ${res.status}`;
      try {
        const errBody = await res.json();
        if (errBody?.error) msg = errBody.error;
      } catch {}
      throw new Error(msg);
    }
    return res.json();
  };

  const I18N = {
    tr: {
      navLibrary: "Kütüphane", navUpdates: "Güncellemeler", navCustomize: "Özelleştir", navFolders: "Klasörler", navSystem: "Sistem",
      btnScan: "Tara", searchPlaceholder: "Oyun ara...",
      filterAll: "Tümü", filterModded: "Kurulu", filterUpdates: "Güncelleme", filterFavorites: "Favoriler", filterHidden: "Gizli",
      srcAll: "Tüm Kaynaklar", sortInstalled: "Kurulu Öncelikli", sortAZ: "İsim (A→Z)", sortZA: "İsim (Z→A)", sortRecent: "Son Oynanan",
      btnCheckUpdates: "Güncellemeleri Kontrol Et", detectedGames: "Algılanan Oyunlar",
      btnAddFolder: "+ Klasör Ekle", btnUpdateAll: "Tümünü Güncelle",
      emptyTitle: "Oyun bulunamadı", emptyDesc: "FSR destekli bir oyun klasörü eklemek için \"+ Klasör Ekle\" butonunu kullanın.",
      updateCenterTitle: "GitHub Güncelleme Merkezi", btnRefreshGitHub: "GitHub'dan Kontrol Et",
      customizeTitle: "Görünüm ve Özelleştirme", themeHeading: "Tema", accentHeading: "Özel Vurgu Rengi",
      btnReset: "Sıfırla", layoutHeading: "Kart Görünümü", coverPortrait: "Dikey Poster (2:3)", coverLandscape: "Yatay Banner (16:9)",
      sizeHeading: "Kart Boyutu", sizeCompact: "Kompakt", sizeNormal: "Normal", sizeLarge: "Büyük",
      effectsHeading: "Efektler & Davranış", blurLabel: "Cam Bulanıklığı (Blur)",
      optShowHero: "Üst Hero Banner'ı Göster", optReduceMotion: "Animasyonları Azalt",
      optAutoCheck: "Açılışta GitHub Güncellemelerini Kontrol Et", langHeading: "Dil / Language",
      foldersTitle: "Özel Oyun Klasörleri",
      foldersDesc: "Steam, Epic, GOG, Xbox, EA ve Ubisoft kütüphaneleri otomatik taranır. Farklı bir sürücü veya klasördeki oyunlar için buraya ekleyin.",
      tabInstall: "Kurulum", tabLogs: "Loglar", tabGame: "Oyun",
      btnLaunch: "Oyna", btnManage: "Yönet & Kur", btnUpdate: "Güncelle",
      btnInstallSel: "Seçilenleri Kur / Güncelle", btnUninstall: "Kaldır & Yedekleri Geri Yükle",
      btnOpenFolder: "Klasörü Aç", btnCustomCover: "Kapak Seç", btnSave: "Kaydet",
      savedToast: "Ayarlar kaydedildi!", updChecked: "GitHub güncellemeleri kontrol edildi.",
      dlReady: "Önbellekte hazır", dlNow: "İndir & Doğrula", dlUpdate: "Güncellemeyi İndir",
      notInstalled: "Kurulu değil", updateAvail: "Güncelleme var",
      noCustomFolders: "Henüz özel klasör eklenmedi.",
      abiV1Active: "✓ Birleşik [Home] Menü (ABI v1 Aktif)",
      abiLegacySr: "⚠ SR sürümü eski — Legacy fallback (SR v2.1.3+ önerilir)",
      abiLegacyFg: "⚠ FG sürümü eski — ABI v1 için FG v1.5.7.7+ önerilir",
      abiLegacyBoth: "⚠ Eski FG & SR sürümleri — Güncelleme önerilir",
      abiSrStandalone: "✓ NoExcuse-SR ABI v1 Hazır (FG kurulursa birleşik menü aktif)",
      abiFgReady: "✓ NoExcuse-FG ABI v1 Hazır",
      saveFailed: "Kaydedilemedi: ",
      selectComponentWarn: "Lütfen en az bir bileşen (FG veya SR) seçin.",
      opacityLabel: "Cam Yüzey Opaklığı", optAutoDownload: "Yeni Paketleri Otomatik İndir",
      optMinToTray: "Kapatınca Sistem Tepsisine Küçült", optStartWithWin: "Windows Başlangıcında Çalıştır",
      profileBackupHeading: "Profil Yedekleme", btnExportProfile: "Dışa Aktar (JSON)", btnImportProfile: "İçe Aktar (JSON)",
      systemTitle: "Sistem & Tanılama", btnDiagBundle: "Tanı Paketi Oluştur (ZIP)",
      sysInfoHeading: "Sistem Özeti", cacheHeading: "Önbellek & Disk Yönetimi",
      defaultProfileHeading: "Global Varsayılan Profil Şablonu", btnApplyAllGames: "Tüm Kurulu Oyunlara Uygula",
      btnRefresh: "Yenile", btnClear: "Temizle", btnCleanOld: "Eski Sürümler",
      btnSelfUpdate: "Otomatik Güncelle (Self-Update)", btnUpToDate: "✓ Güncel",
      btnHeroArt: "Hero Banner Seç", btnResetArt: "Görselleri Sıfırla",
      btnPickExe: "EXE Seç", btnApplyDefaultGame: "Varsayılan Şablonu Uygula",
      diagDone: "Tanı paketi oluşturuldu!",
      optSyncTheme: "Overlay Temasını Senkronize Et",
      optSyncThemeHint: "Açıkken Launcher ve oyun içi NoExcuse-FG overlay teması birlikte değişir. Kapatarak ikisini ayrı temalarda kullanabilirsiniz.",
      acBadge: "⚠ AC",
      acAlertTitle: "⚠ Anti-Cheat İzi Tespit Edildi",
      acAlertDesc: "Bu oyunun klasöründe anti-cheat dosyaları bulundu. Çevrimiçi modda DLL proxy kullanmak hesap yasaklanmasına yol açabilir.",
      acModalTitle: "⚠ Anti-Cheat Uyarısı",
      acModalDesc: "Bu oyun klasöründe aşağıdaki anti-cheat izleri tespit edildi. Çevrimiçi/çok oyunculu oyunlarda kurulum hesabınızın yasaklanmasına neden olabilir. Yalnızca çevrimdışı/tek oyunculu kullanacağınızdan eminseniz devam edin.",
      acModalAck: "Riski anlıyorum; bu oyunu yalnızca çevrimdışı/tek oyunculu modda kullanacağım ve kurulum sorumluluğunu kabul ediyorum.",
      acCancel: "İptal",
      acProceed: "Riski Kabul Et ve Kur",
      installedPrefix: "Kurulu: v",
      serverDisconnected: "Sunucu bağlantısı koptu — NoExcuse Launcher'ı yeniden açın.",
      settingsConnLost: "Bağlantı kesildi — ayarlar kaydedilemedi, NoExcuse Launcher'ı yeniden açın.",
      btnLaunching: "Başlatılıyor...",
      launchStarted: "Başlatılıyor: ",
      launchCooldown: "Oyun zaten başlatılıyor — lütfen bekleyin...",
      fgAntiGhost: "Anti-Ghosting (Hayalet Önleme 3×–6×)",
      fgHighPrioPresent: "Yüksek Öncelikli Present Kuyruğu",
      rdna4SkipSr: "RDNA 4 algılandı — donanımsal FSR 4 aktif, NoExcuse-SR atlanıyor."
    },
    en: {
      navLibrary: "Library", navUpdates: "Updates", navCustomize: "Customize", navFolders: "Folders", navSystem: "System",
      btnScan: "Scan", searchPlaceholder: "Search games...",
      filterAll: "All", filterModded: "Installed", filterUpdates: "Updates", filterFavorites: "Favorites", filterHidden: "Hidden",
      srcAll: "All Sources", sortInstalled: "Installed First", sortAZ: "Name (A→Z)", sortZA: "Name (Z→A)", sortRecent: "Recently Played",
      btnCheckUpdates: "Check Updates", detectedGames: "Detected Games",
      btnAddFolder: "+ Add Folder", btnUpdateAll: "Update All",
      emptyTitle: "No games found", emptyDesc: "Use \"+ Add Folder\" to add a game or library folder containing FidelityFX DLLs.",
      updateCenterTitle: "GitHub Update Center", btnRefreshGitHub: "Check GitHub",
      customizeTitle: "Appearance & Customization", themeHeading: "Theme", accentHeading: "Custom Accent Color",
      btnReset: "Reset", layoutHeading: "Card Layout", coverPortrait: "Portrait Poster (2:3)", coverLandscape: "Landscape Banner (16:9)",
      sizeHeading: "Card Size", sizeCompact: "Compact", sizeNormal: "Normal", sizeLarge: "Large",
      effectsHeading: "Effects & Behavior", blurLabel: "Glass Blur",
      optShowHero: "Show Hero Spotlight", optReduceMotion: "Reduce Motion",
      optAutoCheck: "Check GitHub Updates on Startup", langHeading: "Language / Dil",
      foldersTitle: "Custom Game Folders",
      foldersDesc: "Steam, Epic, GOG, Xbox, EA, and Ubisoft libraries are scanned automatically. Add any extra folders here.",
      tabInstall: "Install", tabLogs: "Logs", tabGame: "Game",
      btnLaunch: "Play", btnManage: "Manage & Install", btnUpdate: "Update",
      btnInstallSel: "Install / Update Selected", btnUninstall: "Uninstall & Restore Backup",
      btnOpenFolder: "Open Folder", btnCustomCover: "Set Cover", btnSave: "Save",
      savedToast: "Settings saved!", updChecked: "Checked GitHub releases.",
      dlReady: "Cached locally", dlNow: "Download & Verify", dlUpdate: "Download Update",
      notInstalled: "Not installed", updateAvail: "Update ready",
      noCustomFolders: "No custom folders added yet.",
      abiV1Active: "✓ Unified [Home] Menu (ABI v1 Active)",
      abiLegacySr: "⚠ Outdated SR — Legacy fallback (SR v2.1.3+ recommended)",
      abiLegacyFg: "⚠ Outdated FG — FG v1.5.7.7+ recommended for ABI v1",
      abiLegacyBoth: "⚠ Outdated FG & SR — Update recommended",
      abiSrStandalone: "✓ NoExcuse-SR ABI v1 Ready (unified menu with FG)",
      abiFgReady: "✓ NoExcuse-FG ABI v1 Ready",
      saveFailed: "Save failed: ",
      selectComponentWarn: "Please select at least one component (FG or SR).",
      opacityLabel: "Glass Surface Opacity", optAutoDownload: "Auto-Download New Packages",
      optMinToTray: "Minimize to Tray on Close", optStartWithWin: "Start with Windows",
      profileBackupHeading: "Profile Backup", btnExportProfile: "Export (JSON)", btnImportProfile: "Import (JSON)",
      systemTitle: "System & Diagnostics", btnDiagBundle: "Create Support Bundle (ZIP)",
      sysInfoHeading: "System Summary", cacheHeading: "Cache & Disk Management",
      defaultProfileHeading: "Global Default Profile Template", btnApplyAllGames: "Apply to All Installed Games",
      btnRefresh: "Refresh", btnClear: "Clear", btnCleanOld: "Old Versions",
      btnSelfUpdate: "Self-Update Now", btnUpToDate: "✓ Up to date",
      btnHeroArt: "Set Hero Banner", btnResetArt: "Reset Artwork",
      btnPickExe: "Pick EXE", btnApplyDefaultGame: "Apply Default Template",
      diagDone: "Diagnostic bundle created!",
      optSyncTheme: "Sync Theme with In-Game Overlay",
      optSyncThemeHint: "When enabled, changing the theme in either the Launcher or the NoExcuse-FG overlay updates both. Turn off to use different themes.",
      acBadge: "⚠ AC",
      acAlertTitle: "⚠ Anti-Cheat Artifacts Detected",
      acAlertDesc: "Anti-cheat files were found in this game folder. Using DLL proxies online can trigger an account ban.",
      acModalTitle: "⚠ Anti-Cheat Warning",
      acModalDesc: "The following anti-cheat artifacts were detected in this game folder. Installing into online/multiplayer games can result in a permanent account ban. Proceed only if you intend to play strictly offline/single-player.",
      acModalAck: "I understand the ban risk; I will only use this in offline/single-player mode and accept responsibility for installing.",
      acCancel: "Cancel",
      acProceed: "Accept Risk & Install",
      installedPrefix: "Installed: v",
      serverDisconnected: "Server connection lost — please reopen NoExcuse Launcher.",
      settingsConnLost: "Connection lost — settings could not be saved, please reopen NoExcuse Launcher.",
      btnLaunching: "Launching...",
      launchStarted: "Launching ",
      launchCooldown: "Already launching — please wait...",
      fgAntiGhost: "Anti-Ghosting (3×–6×)",
      fgHighPrioPresent: "High-Priority Present Queue",
      rdna4SkipSr: "RDNA 4 detected — native FSR 4 active, skipping NoExcuse-SR."
    }
  };

  const THEMES = [
    { id: "vice",     name: "Vice Sunset",   accent: "#ff4ca6", swatch: "linear-gradient(135deg,#220d36 0%,#ff4ca6 52%,#34e8ff 100%)" },
    { id: "fluent",   name: "Fluent Glass",  accent: "#52b8ff", swatch: "linear-gradient(135deg,#17202e 0%,#52b8ff 60%,#6ce5e8 100%)" },
    { id: "tactical", name: "Tactical HUD",  accent: "#f5b43e", swatch: "linear-gradient(135deg,#131b1f 0%,#f5b43e 55%,#38e298 100%)" },
    { id: "minimal",  name: "Minimal OLED",  accent: "#a87cff", swatch: "linear-gradient(135deg,#000000 0%,#a87cff 55%,#38d9ff 100%)" },
    { id: "compact",  name: "Compact Pro",   accent: "#38bdf8", swatch: "linear-gradient(135deg,#131824 0%,#38bdf8 55%,#818cf8 100%)" },
    { id: "classic",  name: "Classic",       accent: "#22d3ee", swatch: "linear-gradient(135deg,#080c12 0%,#22d3ee 52%,#34d399 100%)" },
    { id: "crimson",  name: "Crimson",       accent: "#ff4769", swatch: "linear-gradient(135deg,#240c13 0%,#ff4769 55%,#ffa052 100%)" },
    { id: "light",    name: "Minimal Light", accent: "#db2777", swatch: "linear-gradient(135deg,#eef2f9 0%,#db2777 58%,#0284c7 100%)" }
  ];
  const normalizeThemeId = (id) => {
    const k = String(id || "vice").toLowerCase();
    if (k === "oled") return "minimal";
    return THEMES.some((x) => x.id === k) ? k : "vice";
  };
  const normalizeSrMode = (raw) => {
    const k = String(raw || "FSR4+").trim().toLowerCase();
    if (k === "fsr4- lite" || k === "fsr4-lite" || k === "fsr4lite" || k === "lite" || k === "2") return "FSR4- Lite";
    if (k === "fsr4-" || k === "turbo" || k === "1") return "FSR4-";
    return "FSR4+";
  };
  const parseSrSharpness = (raw) => {
    const s = String(raw ?? "Auto").trim();
    const sl = s.toLowerCase();
    if (!s || sl === "auto" || sl === "-1") return { mode: "Auto", pct: 40 };
    if (sl === "off" || sl === "disabled" || sl === "0" || sl === "0.0" || sl === "0.00") return { mode: "Off", pct: 0 };
    const norm = s.replace(",", ".");
    const num = parseFloat(norm);
    if (!Number.isFinite(num) || num < 0) return { mode: "Auto", pct: 40 };
    if (num === 0) return { mode: "Off", pct: 0 };
    const pct = (norm.includes(".") && num <= 1.0) ? Math.round(num * 100) : Math.round(num);
    return { mode: "Custom", pct: Math.max(10, Math.min(100, pct)) };
  };
  const normalizeDefSrSharp = (raw) => {
    const p = parseSrSharpness(raw);
    if (p.mode === "Auto") return "Auto";
    if (p.mode === "Off") return "0.00";
    const f = (p.pct / 100).toFixed(2);
    return ["0.30", "0.50", "0.70"].includes(f) ? f : "Auto";
  };

  let state = null;
  let activeView = "library";
  let activeFilter = "all";
  let activeSource = "all";
  let activeSort = "installed";
  let searchQuery = "";
  let selectedGameId = null;
  let drawerTab = "install";
  let jobTimer = null;
  let coverPollTimer = null;
  let settingsSeq = 0;
  let offlineWarned = false;
  const LAUNCH_COOLDOWN_MS = 3500;
  const launchCooldownUntil = new Map();

  const $ = (s) => document.querySelector(s);
  const t = (k) => (I18N[state?.settings?.language || "en"]?.[k]) || I18N.en[k] || k;
  const displayName = (g) => g?.override?.customName?.trim() || g?.name || "";
  const fmtBytes = (b) => {
    const n = Number(b) || 0;
    if (n < 1024) return n + " B";
    if (n < 1048576) return (n / 1024).toFixed(1) + " KB";
    if (n < 1073741824) return (n / 1048576).toFixed(1) + " MB";
    return (n / 1073741824).toFixed(2) + " GB";
  };
  const compareSemVer = (a, b) => {
    const pa = String(a || "").replace(/^[^0-9]*/, "").split(".").map((x) => parseInt(x, 10) || 0);
    const pb = String(b || "").replace(/^[^0-9]*/, "").split(".").map((x) => parseInt(x, 10) || 0);
    const n = Math.max(pa.length, pb.length);
    for (let i = 0; i < n; i++) {
      const va = pa[i] || 0, vb = pb[i] || 0;
      if (va < vb) return -1;
      if (va > vb) return 1;
    }
    return 0;
  };
  const escapeHtml = (s) => String(s ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");

  function showToast(msg) {
    const el = $("#toast");
    el.textContent = msg;
    el.classList.remove("hidden");
    clearTimeout(showToast._t);
    showToast._t = setTimeout(() => el.classList.add("hidden"), 2500);
  }

  function isGameLaunching(gameId) {
    return Date.now() < (launchCooldownUntil.get(gameId) || 0);
  }

  function syncLaunchButtons(gameId) {
    const busy = isGameLaunching(gameId);
    const label = busy ? t("btnLaunching") : t("btnLaunch");
    const heroBtn = $("#heroPlayBtn");
    if (heroBtn && heroBtn.dataset.gameId === gameId) {
      heroBtn.disabled = busy;
      heroBtn.textContent = label;
    }
    const drwBtn = $("#btnDrwLaunch");
    if (drwBtn && drwBtn.dataset.gameId === gameId) {
      drwBtn.disabled = busy;
      drwBtn.textContent = label;
    }
  }

  async function launchGame(game) {
    if (!game) return;
    if (isGameLaunching(game.id)) {
      showToast(t("launchCooldown"));
      return;
    }
    launchCooldownUntil.set(game.id, Date.now() + LAUNCH_COOLDOWN_MS);
    syncLaunchButtons(game.id);
    const timer = setTimeout(() => {
      if (!isGameLaunching(game.id)) {
        launchCooldownUntil.delete(game.id);
        syncLaunchButtons(game.id);
      }
    }, LAUNCH_COOLDOWN_MS + 50);
    try {
      const res = await API("/api/game/launch", { method: "POST", body: JSON.stringify({ gameId: game.id }) });
      if (res?.deduplicated) {
        showToast(t("launchCooldown"));
      } else {
        showToast(t("launchStarted") + displayName(game));
      }
    } catch (err) {
      clearTimeout(timer);
      launchCooldownUntil.delete(game.id);
      syncLaunchButtons(game.id);
      showToast(err?.message || "Error");
    }
  }

  function applySettingsVisual() {
    const s = state.settings || {};
    const html = document.documentElement;
    const normTheme = normalizeThemeId(s.theme);
    html.setAttribute("data-theme", normTheme);
    if (s.accentColor && /^#[0-9a-fA-F]{6}$/.test(s.accentColor)) {
      html.style.setProperty("--accent", s.accentColor);
      $("#accentPicker").value = s.accentColor;
      $("#accentHex").textContent = s.accentColor;
    } else {
      html.style.removeProperty("--accent");
      const thObj = THEMES.find((x) => x.id === normTheme) || THEMES[0];
      const defAccent = thObj.accent || "#ff4ca6";
      $("#accentPicker").value = defAccent;
      $("#accentHex").textContent = defAccent;
    }
    if ($("#optSyncTheme")) $("#optSyncTheme").checked = s.syncThemeWithOverlay !== false;
    const blur = Number.isFinite(s.blurPx) ? s.blurPx : 18;
    html.style.setProperty("--blur", `${blur}px`);
    $("#blurSlider").value = blur;
    $("#blurVal").textContent = `${blur}px`;
    const op = Number.isFinite(s.surfaceOpacity) ? s.surfaceOpacity : 76;
    html.style.setProperty("--surface-op", `${op}%`);
    if ($("#opacitySlider")) { $("#opacitySlider").value = op; $("#opacityVal").textContent = `${op}%`; }
    document.body.classList.toggle("reduce-motion", !!s.reduceMotion);
    $("#heroBanner").classList.toggle("hidden", s.showHero === false);
    $("#optShowHero").checked = s.showHero !== false;
    $("#optReduceMotion").checked = !!s.reduceMotion;
    $("#optAutoCheck").checked = s.autoCheckUpdates !== false;
    if ($("#optAutoDownload")) $("#optAutoDownload").checked = !!s.autoDownloadUpdates;
    if ($("#optMinToTray")) $("#optMinToTray").checked = !!s.minimizeToTray;
    if ($("#optStartWithWin")) $("#optStartWithWin").checked = !!s.startWithWindows;

    const grid = $("#gamesGrid");
    grid.className = `games-grid size-${s.cardSize || "normal"} aspect-${s.coverStyle || "portrait"}`;

    const curLang = s.language || "en";
    html.setAttribute("lang", curLang);
    $("#btnLangToggle").textContent = curLang.toUpperCase();
    document.querySelectorAll("[data-i18n]").forEach((el) => { el.textContent = t(el.dataset.i18n); });
    document.querySelectorAll("[data-i18n-placeholder]").forEach((el) => { el.placeholder = t(el.dataset.i18nPlaceholder); });

    document.querySelectorAll("#coverStyleGroup button").forEach((b) => b.classList.toggle("active", b.dataset.val === (s.coverStyle || "portrait")));
    document.querySelectorAll("#cardSizeGroup button").forEach((b) => b.classList.toggle("active", b.dataset.val === (s.cardSize || "normal")));
    document.querySelectorAll("#langGroup button").forEach((b) => b.classList.toggle("active", b.dataset.val === curLang));
  }

  function renderThemeGrid() {
    const cur = normalizeThemeId(state?.settings?.theme);
    $("#themeGrid").innerHTML = THEMES.map((th) => `
      <div class="theme-card ${th.id === cur ? "active" : ""}" data-theme-id="${th.id}">
        <div class="theme-swatch" style="background:${th.swatch}"></div>
        <div class="theme-name">${th.name}</div>
      </div>
    `).join("");
    document.querySelectorAll(".theme-card").forEach((c) => {
      c.onclick = () => updateSettings({ theme: c.dataset.themeId, accentColor: "" });
    });
  }

  function getFilteredGames() {
    const q = searchQuery.trim().toLowerCase();
    const list = (state.games || []).filter((g) => {
      const ov = g.override || {};
      const isHidden = !!ov.hidden;
      if (activeFilter === "hidden") { if (!isHidden) return false; }
      else if (isHidden) return false;
      if (activeFilter === "favorites" && !ov.pinned) return false;
      if (activeFilter === "modded" && !(g.fgInstalled || g.srInstalled)) return false;
      if (activeFilter === "update" && !(g.fgUpdateAvail || g.srUpdateAvail)) return false;
      if (activeSource !== "all" && g.source !== activeSource) return false;
      const dn = displayName(g).toLowerCase();
      if (q && !dn.includes(q) && !g.name.toLowerCase().includes(q) && !g.source.toLowerCase().includes(q)) return false;
      return true;
    });
    list.sort((a, b) => {
      const ap = a.override?.pinned ? 1 : 0;
      const bp = b.override?.pinned ? 1 : 0;
      if (ap !== bp) return bp - ap;
      if (activeSort === "az") return displayName(a).toLowerCase().localeCompare(displayName(b).toLowerCase());
      if (activeSort === "za") return displayName(b).toLowerCase().localeCompare(displayName(a).toLowerCase());
      if (activeSort === "recent") return (b.override?.lastPlayed || 0) - (a.override?.lastPlayed || 0);
      const am = (a.fgInstalled || a.srInstalled) ? 1 : 0;
      const bm = (b.fgInstalled || b.srInstalled) ? 1 : 0;
      if (am !== bm) return bm - am;
      return displayName(a).toLowerCase().localeCompare(displayName(b).toLowerCase());
    });
    return list;
  }

  function initials(name) {
    const parts = (name || "G").split(/\s+/).filter(Boolean);
    return (parts[0]?.[0] || "G").toUpperCase() + (parts[1]?.[0] || "").toUpperCase();
  }

  function renderHero(game) {
    if (!game || state.settings.showHero === false) {
      $("#heroBanner").classList.add("hidden");
      return;
    }
    $("#heroBanner").classList.remove("hidden");
    const bgUrl = game.heroUrl || game.coverUrl || "";
    $("#heroBackdrop").style.backgroundImage = bgUrl ? `url("${bgUrl}")` : "none";
    const poster = $("#heroPoster");
    if (game.coverUrl) { poster.src = game.coverUrl; poster.style.visibility = "visible"; }
    else { poster.removeAttribute("src"); poster.style.visibility = "hidden"; }

    $("#heroMeta").innerHTML = `
      <span class="badge">${escapeHtml(game.source)}</span>
      <span class="badge">${escapeHtml(String(game.layout || "").toUpperCase())}</span>
      ${game.steamAppId ? `<span class="badge">AppID ${escapeHtml(game.steamAppId)}</span>` : ""}
    `;
    $("#heroTitle").textContent = displayName(game);
    $("#heroBadges").innerHTML = `
      <span class="badge ${game.fgInstalled ? (game.fgUpdateAvail ? "warn" : "accent") : ""}">
        FG: ${game.fgInstalled ? "v" + escapeHtml(game.fgVersion) + (game.fgUpdateAvail ? " ↑" : "") : t("notInstalled")}
      </span>
      <span class="badge ${game.srInstalled ? (game.srUpdateAvail ? "warn" : "cyan") : ""}">
        SR: ${game.srInstalled ? "v" + escapeHtml(game.srVersion) + (game.srConfig?.mode ? " · " + escapeHtml(normalizeSrMode(game.srConfig.mode)) : "") + (game.srUpdateAvail ? " ↑" : "") : t("notInstalled")}
      </span>
    `;
    const hasUpd = game.fgUpdateAvail || game.srUpdateAvail;
    const launching = isGameLaunching(game.id);
    $("#heroActions").innerHTML = `
      <button class="btn btn-accent" id="heroPlayBtn" data-game-id="${escapeHtml(game.id)}" ${launching ? "disabled" : ""}>${launching ? t("btnLaunching") : t("btnLaunch")}</button>
      <button class="btn btn-primary" id="heroManageBtn">${hasUpd ? t("btnUpdate") : t("btnManage")}</button>
      <button class="btn btn-ghost" id="heroFolderBtn">${t("btnOpenFolder")}</button>
    `;
    $("#heroPlayBtn").onclick = () => launchGame(game);
    $("#heroManageBtn").onclick = () => openDrawer(game.id, "install");
    $("#heroFolderBtn").onclick = async () => {
      try { await API("/api/game/open-folder", { method: "POST", body: JSON.stringify({ gameId: game.id }) }); }
      catch (err) { showToast(err?.message || "Error"); }
    };
  }

  function renderLibrary() {
    const games = getFilteredGames();
    $("#navGameCount").textContent = state.games.length;
    const updCount = state.updateCount || 0;
    $("#navUpdateBadge").textContent = updCount;
    $("#navUpdateBadge").classList.toggle("hidden", updCount === 0);
    $("#btnUpdateAllInline").classList.toggle("hidden", updCount === 0);

    if (!selectedGameId && state.games.length > 0) selectedGameId = state.games[0].id;
    const sel = state.games.find((g) => g.id === selectedGameId) || games[0] || null;
    renderHero(sel);

    $("#emptyState").classList.toggle("hidden", games.length > 0);
    $("#gamesGrid").innerHTML = games.map((g) => {
      const dn = displayName(g);
      return `
      <div class="game-card ${g.id === selectedGameId ? "selected" : ""}" data-id="${escapeHtml(g.id)}">
        <div class="card-art">
          ${g.coverUrl
            ? `<img src="${escapeHtml(g.coverUrl)}" loading="lazy" alt="${escapeHtml(dn)}" />`
            : `<div class="card-fallback"><div class="mono">${escapeHtml(initials(dn))}</div><div style="font-size:12px;opacity:.85">${escapeHtml(dn)}</div></div>`
          }
          <div class="card-badges-top">
            <div style="display:flex;gap:4px">
              ${g.override?.pinned ? `<span class="mini-tag pin">★</span>` : ""}
              <span class="mini-tag">${escapeHtml(g.source)}</span>
            </div>
            <div style="display:flex;gap:4px">
              ${g.antiCheatDetected ? `<span class="mini-tag ac" title="${escapeHtml((g.antiCheatVendors || []).join(", "))}">${t("acBadge")}</span>` : ""}
              ${(g.fgUpdateAvail || g.srUpdateAvail) ? `<span class="mini-tag upd">↑ UPD</span>` : ""}
              ${g.fgInstalled ? `<span class="mini-tag fg">FG</span>` : ""}
              ${g.srInstalled ? `<span class="mini-tag sr">SR</span>` : ""}
            </div>
          </div>
        </div>
        <div class="card-footer">
          <div class="card-title" title="${escapeHtml(dn)}">${escapeHtml(dn)}</div>
          <div class="card-sub">
            <span>${escapeHtml(g.fgProxyDll ? "ZT:" + g.fgProxyDll : g.layout)}</span>
            <span>${g.fgInstalled || g.srInstalled ? "✓" : ""}</span>
          </div>
        </div>
      </div>
    `;
    }).join("");

    document.querySelectorAll(".game-card").forEach((c) => {
      c.onclick = () => {
        selectedGameId = c.dataset.id;
        renderLibrary();
      };
      c.ondblclick = () => openDrawer(c.dataset.id, "install");
    });
  }

  function renderUpdates() {
    const r = state.releases || {};
    const items = [
      { key: "fg", title: "NoExcuse-FG", data: r.fg },
      { key: "sr", title: "NoExcuse-SR", data: r.sr },
      { key: "launcher", title: "NoExcuse Launcher", data: r.launcher }
    ];
    $("#releaseCards").innerHTML = items.map(({ key, title, data }) => {
      if (!data) return "";
      const mb = data.zipSize ? (data.zipSize / 1048576).toFixed(2) + " MB" : "";
      const date = (data.publishedAt || "").slice(0, 10);
      return `
        <div class="rel-card glass">
          <div class="rel-head">
            <div>
              <div class="rel-title">${escapeHtml(title)}</div>
              <div class="rel-repo">${escapeHtml(data.repo || "")} ${date ? "· " + escapeHtml(date) : ""} ${mb ? "· " + escapeHtml(mb) : ""}</div>
            </div>
            <span class="badge ${data.latestTag ? "ok" : "warn"}">${escapeHtml(data.latestTag || "—")}</span>
          </div>
          ${data.error ? `<div class="muted" style="color:var(--warn)">${escapeHtml(data.error)}</div>` : ""}
          <div class="rel-notes">${escapeHtml(data.body || "Release notes unavailable.")}</div>
          <div style="display:flex;gap:8px;align-items:center;margin-top:auto">
            ${key !== "launcher"
              ? `<button class="btn ${data.isCached ? "btn-ghost" : "btn-accent"} btn-sm" data-dl="${escapeHtml(key)}">
                   ${data.isCached ? "✓ " + t("dlReady") : t("dlNow")}
                 </button>`
              : (data.latestTag && compareSemVer(state.launcherVersion, data.latestTag) < 0 && data.setupUrl
                  ? `<button class="btn btn-accent btn-sm" id="btnSelfUpdate">${t("btnSelfUpdate")}</button>`
                  : `<span class="badge ok">${t("btnUpToDate")}</span>`)
            }
            <button class="btn btn-ghost btn-sm" data-open-url="https://github.com/${escapeHtml(data.repo)}/releases/latest">Release Page</button>
          </div>
        </div>
      `;
    }).join("");

    if ($("#btnSelfUpdate")) {
      $("#btnSelfUpdate").onclick = async () => {
        try {
          const job = await API("/api/updates/self-update", { method: "POST" });
          trackJob(job.id);
        } catch (err) {
          showToast(err?.message || "Error");
        }
      };
    }

    document.querySelectorAll("[data-dl]").forEach((b) => {
      b.onclick = async () => {
        try {
          const job = await API("/api/updates/download", { method: "POST", body: JSON.stringify({ component: b.dataset.dl }) });
          trackJob(job.id);
        } catch (err) {
          showToast(err?.message || "Error");
        }
      };
    });
    document.querySelectorAll("[data-open-url]").forEach((b) => {
      b.onclick = async () => {
        try { await API("/api/open-url", { method: "POST", body: JSON.stringify({ url: b.dataset.openUrl }) }); }
        catch (err) { showToast(err?.message || "Error"); }
      };
    });
  }

  function renderFolders() {
    const folders = state?.settings?.customFolders || [];
    if (folders.length === 0) {
      $("#folderList").innerHTML = `<div class="muted">${t("noCustomFolders")}</div>`;
      return;
    }
    $("#folderList").innerHTML = folders.map((p) => `
      <div class="folder-item">
        <span style="word-break:break-all">${escapeHtml(p)}</span>
        <button class="btn btn-sm btn-danger" data-rm-folder="${escapeHtml(p)}">✕</button>
      </div>
    `).join("");
    document.querySelectorAll("[data-rm-folder]").forEach((b) => {
      b.onclick = async () => {
        try {
          state = await API("/api/folders/remove", { method: "POST", body: JSON.stringify({ path: b.dataset.rmFolder }) });
          renderAll();
        } catch (err) {
          showToast(err?.message || "Error");
        }
      };
    });
  }

  function openDrawer(gameId, tab = "install") {
    selectedGameId = gameId;
    drawerTab = tab;
    $("#drawerBackdrop").classList.remove("hidden");
    $("#gameDrawer").classList.remove("hidden");
    renderDrawer();
  }

  function closeAntiCheatModal() {
    $("#acModalBackdrop")?.classList.add("hidden");
    $("#acModal")?.classList.add("hidden");
    if ($("#acAckCheckbox")) $("#acAckCheckbox").checked = false;
    if ($("#btnAcConfirm")) {
      $("#btnAcConfirm").disabled = true;
      $("#btnAcConfirm").onclick = null;
    }
  }

  function openAntiCheatModal(g, onConfirm) {
    $("#acModalTitle").textContent = t("acModalTitle");
    $("#acModalDesc").textContent = t("acModalDesc");
    $("#acModalVendors").textContent = (g.antiCheatVendors || []).join(", ");
    $("#acModalMatches").textContent = (g.antiCheatMatches || []).join("\n");
    $("#acModalAckText").textContent = t("acModalAck");
    $("#btnAcCancel").textContent = t("acCancel");
    $("#btnAcConfirm").textContent = t("acProceed");
    const chk = $("#acAckCheckbox");
    const btnOk = $("#btnAcConfirm");
    chk.checked = false;
    btnOk.disabled = true;
    chk.onchange = () => { btnOk.disabled = !chk.checked; };
    btnOk.onclick = () => {
      if (!chk.checked) return;
      closeAntiCheatModal();
      if (onConfirm) onConfirm();
    };
    $("#btnAcCancel").onclick = closeAntiCheatModal;
    $("#btnAcClose").onclick = closeAntiCheatModal;
    $("#acModalBackdrop").onclick = closeAntiCheatModal;
    $("#acModalBackdrop").classList.remove("hidden");
    $("#acModal").classList.remove("hidden");
  }

  function closeDrawer() {
    $("#drawerBackdrop").classList.add("hidden");
    $("#gameDrawer").classList.add("hidden");
  }

  async function renderDrawer() {
    const g = state.games.find((x) => x.id === selectedGameId);
    if (!g) return closeDrawer();
    $("#drawerSub").textContent = `${g.source} · ${g.layout.toUpperCase()} · ${g.dllDir}`;
    $("#drawerTitle").textContent = g.name;
    document.querySelectorAll(".dtab").forEach((b) => b.classList.toggle("active", b.dataset.dtab === drawerTab));

    const body = $("#drawerBody");
    if (drawerTab === "install") {
      const lFg = state.releases?.fg?.latestTag || "";
      const lSr = state.releases?.sr?.latestTag || "";
      const abiMap = {
        abi_v1:           { cls: "ok",   txt: t("abiV1Active") },
        legacy_sr:        { cls: "warn", txt: t("abiLegacySr") },
        legacy_fg:        { cls: "warn", txt: t("abiLegacyFg") },
        legacy_both:      { cls: "warn", txt: t("abiLegacyBoth") },
        sr_v1_standalone: { cls: "cyan", txt: t("abiSrStandalone") },
        fg_v1_ready:      { cls: "cyan", txt: t("abiFgReady") }
      };
      const abiInfo = abiMap[g.abiStatus];
      const backupTags = [];
      if (g.hasFgBackup) backupTags.push("FG .old");
      if (g.hasSrBackup) backupTags.push("SR .old");
      if (g.hasMonoBackup) backupTags.push("Mono .old");
      body.innerHTML = `
        ${abiInfo ? `<div class="install-box" style="padding:10px 12px"><span class="badge ${abiInfo.cls}" style="white-space:normal;text-align:left">${abiInfo.txt}</span></div>` : ""}
        ${g.antiCheatDetected ? `
          <div class="ac-alert">
            <div class="ac-alert-title">${t("acAlertTitle")}: ${escapeHtml((g.antiCheatVendors || []).join(", "))}</div>
            <div>${t("acAlertDesc")}</div>
            <pre class="log-pre ac-matches-pre">${escapeHtml((g.antiCheatMatches || []).join("\n"))}</pre>
          </div>
        ` : ""}
        <div style="display:flex;gap:6px;flex-wrap:wrap">
          <span class="badge">${escapeHtml(g.fgProxyDll ? ("Zero-Touch: " + g.fgProxyDll) : ("Layout: " + g.layout))}</span>
          ${backupTags.length > 0 ? `<span class="badge ok">Backup: ${escapeHtml(backupTags.join(", "))}</span>` : ""}
        </div>
        <div class="install-box">
          <label>
            <input type="checkbox" id="chkFg" ${g.hasFgDll || g.hasMonoDll || g.hasLoaderDll || !g.hasSrDll ? "checked" : ""} />
            <div>
              <strong>NoExcuse-FG (2×–6× MLFG)</strong>
              <small>${g.fgInstalled ? t("installedPrefix") + escapeHtml(g.fgVersion) : t("notInstalled")} ${lFg ? "· GitHub: " + escapeHtml(lFg) : ""}</small>
            </div>
          </label>
          <span class="badge ${g.fgUpdateAvail ? "warn" : (g.fgInstalled ? "ok" : "")}">${g.fgUpdateAvail ? "↑" : (g.fgInstalled ? "✓" : "—")}</span>
        </div>

        <div class="install-box" ${state.isRdna4Gpu ? 'style="opacity:.72"' : ""}>
          <label>
            <input type="checkbox" id="chkSr" ${!state.isRdna4Gpu && (g.hasSrDll || g.hasMonoDll) ? "checked" : ""} ${state.isRdna4Gpu ? "disabled" : ""} />
            <div>
              <strong>NoExcuse-SR (FSR4+ / FSR4- / FSR4- Lite + RCAS)</strong>
              ${state.isRdna4Gpu
                ? `<small style="color:var(--accent)">${escapeHtml(t("rdna4SkipSr"))}</small>`
                : `<small>${g.srInstalled ? t("installedPrefix") + escapeHtml(g.srVersion) : t("notInstalled")} ${lSr ? "· GitHub: " + escapeHtml(lSr) : ""}</small>`}
            </div>
          </label>
          <span class="badge ${state.isRdna4Gpu ? "" : (g.srUpdateAvail ? "warn" : (g.srInstalled ? "ok" : ""))}">${state.isRdna4Gpu ? "RDNA 4" : (g.srUpdateAvail ? "↑" : (g.srInstalled ? "✓" : "—"))}</span>
        </div>

        <button class="btn btn-accent" id="btnDoInstall">${t("btnInstallSel")}</button>

        <div style="display:flex;gap:8px;flex-wrap:wrap">
          <button class="btn btn-ghost btn-sm" id="btnDrwCover">${t("btnCustomCover")}</button>
          <button class="btn btn-ghost btn-sm" id="btnDrwOpen">${t("btnOpenFolder")}</button>
          <button class="btn btn-primary btn-sm" id="btnDrwLaunch" data-game-id="${escapeHtml(g.id)}" ${isGameLaunching(g.id) ? "disabled" : ""}>${isGameLaunching(g.id) ? t("btnLaunching") : t("btnLaunch")}</button>
        </div>

        ${(g.fgInstalled || g.srInstalled) ? `<button class="btn btn-danger btn-sm" id="btnDoUninstall" style="margin-top:auto">${t("btnUninstall")}</button>` : ""}
      `;
      $("#btnDoInstall").onclick = async () => {
        const installFg = $("#chkFg").checked;
        const installSr = !state.isRdna4Gpu && $("#chkSr").checked;
        if (!installFg && !installSr) {
          showToast(t("selectComponentWarn"));
          return;
        }
        const runInstall = async (ackRisk) => {
          try {
            const job = await API("/api/install", {
              method: "POST",
              body: JSON.stringify({ gameId: g.id, installFg, installSr, acknowledgeAntiCheatRisk: !!ackRisk })
            });
            trackJob(job.id);
          } catch (err) {
            showToast(err?.message || "Error");
          }
        };
        if (g.antiCheatDetected) {
          openAntiCheatModal(g, () => runInstall(true));
        } else {
          runInstall(false);
        }
      };
      $("#btnDrwCover").onclick = async () => {
        try {
          state = await API("/api/game/custom-cover", { method: "POST", body: JSON.stringify({ gameId: g.id }) });
          renderAll();
        } catch (err) {
          showToast(err?.message || "Error");
        }
      };
      $("#btnDrwOpen").onclick = async () => {
        try { await API("/api/game/open-folder", { method: "POST", body: JSON.stringify({ gameId: g.id }) }); }
        catch (err) { showToast(err?.message || "Error"); }
      };
      $("#btnDrwLaunch").onclick = () => launchGame(g);
      if ($("#btnDoUninstall")) {
        $("#btnDoUninstall").onclick = async () => {
          try {
            const job = await API("/api/uninstall", { method: "POST", body: JSON.stringify({ gameId: g.id, removeFg: g.fgInstalled, removeSr: g.srInstalled }) });
            trackJob(job.id);
          } catch (err) {
            showToast(err?.message || "Error");
          }
        };
      }
    } else if (drawerTab === "fg") {
      const c = g.fgConfig || {};
      const curMode = String(c.mode || "DFG").toUpperCase();
      const isDfg = (curMode === "AUTO" || curMode === "DFG" || curMode === "0");
      const menuKeys = ["Home","Insert","End","Delete","F9","F10","F11","F12"];
      const fpsKeys = ["PageUp","PageDown","F8","F9","ScrollLock"];
      body.innerHTML = `
        <div class="field">
          <span>Frame Gen Mode</span>
          <select id="fgMode">
            <option value="DFG" ${isDfg ? "selected" : ""}>DFG / AUTO (Dynamic 2×–6×)</option>
            <option value="2" ${curMode === "2" ? "selected" : ""}>2×</option>
            <option value="3" ${curMode === "3" ? "selected" : ""}>3×</option>
            <option value="4" ${curMode === "4" ? "selected" : ""}>4×</option>
            <option value="5" ${curMode === "5" ? "selected" : ""}>5×</option>
            <option value="6" ${curMode === "6" ? "selected" : ""}>6×</option>
          </select>
        </div>
        <label class="toggle-row"><span>DFG Auto Target</span><input type="checkbox" id="fgDfgAuto" ${(c.dfgAuto ?? 1) ? "checked" : ""} /><span class="switch"></span></label>
        <div class="field">
          <span>DFG Target FPS</span>
          <input type="number" id="fgDfgTarget" min="40" max="600" value="${c.dfgTarget || 180}" />
        </div>
        <div class="field">
          <span>VRR Cap Mode</span>
          <select id="fgVrr">
            <option value="1" ${(c.vrrMode ?? 1) === 1 ? "selected" : ""}>AUTO (Monitor Hz × 0.965)</option>
            <option value="2" ${c.vrrMode === 2 ? "selected" : ""}>OFF (Uncapped)</option>
            <option value="0" ${c.vrrMode === 0 ? "selected" : ""}>MANUAL Hz</option>
          </select>
        </div>
        <div class="field">
          <span>Manual VRR Hz</span>
          <input type="number" id="fgHz" min="30" max="600" value="${c.manualHz || 144}" />
        </div>
        <div class="field">
          <span>In-Game Overlay Theme</span>
          <select id="fgTheme">
            ${["vice","fluent","tactical","minimal","compact","classic","crimson","light"].map((th) => `<option value="${th}" ${normalizeThemeId(c.theme) === th ? "selected" : ""}>${th.toUpperCase()}</option>`).join("")}
          </select>
        </div>
        <div class="field">
          <span>RDNA2 INT8 Profile</span>
          <select id="fgRdna2Int8">
            <option value="3" ${(c.rdna2Int8 ?? 3) === 3 ? "selected" : ""}>FAST (INT8 Static + Scale)</option>
            <option value="2" ${c.rdna2Int8 === 2 ? "selected" : ""}>BALANCED (INT8 Static)</option>
            <option value="1" ${c.rdna2Int8 === 1 ? "selected" : ""}>QUALITY (INT8 Dynamic)</option>
            <option value="0" ${c.rdna2Int8 === 0 ? "selected" : ""}>NATIVE (FP16)</option>
          </select>
        </div>
        <div class="field">
          <span>Neural Scale</span>
          <select id="fgNeuralScale">
            <option value="0" ${(c.neuralScale ?? 0) === 0 ? "selected" : ""}>Auto (Recommended)</option>
            <option value="100" ${c.neuralScale === 100 ? "selected" : ""}>100% (Native)</option>
            <option value="75" ${c.neuralScale === 75 ? "selected" : ""}>75%</option>
            <option value="50" ${c.neuralScale === 50 ? "selected" : ""}>50%</option>
          </select>
        </div>
        <div class="field">
          <span>HUD-less Mode</span>
          <select id="fgDisableHudless">
            <option value="0" ${(c.disableHudless ?? 0) === 0 ? "selected" : ""}>Auto</option>
            <option value="1" ${c.disableHudless === 1 ? "selected" : ""}>Force Disable</option>
            <option value="2" ${c.disableHudless === 2 ? "selected" : ""}>Never (Keep HUD-less)</option>
          </select>
        </div>
        <div class="field">
          <span>Menu Hotkey</span>
          <select id="fgMenuKey">
            ${menuKeys.map((k) => `<option value="${k}" ${(c.menuKey || "Home").toLowerCase() === k.toLowerCase() ? "selected" : ""}>${k}</option>`).join("")}
          </select>
        </div>
        <div class="field">
          <span>FPS Counter Hotkey</span>
          <select id="fgFpsKey">
            ${fpsKeys.map((k) => `<option value="${k}" ${(c.fpsCounterKey || "PageUp").toLowerCase() === k.toLowerCase() ? "selected" : ""}>${k}</option>`).join("")}
          </select>
        </div>
        <label class="toggle-row"><span>Depth-Aware Occlusion (3×–6×)</span><input type="checkbox" id="fgDepth" ${c.depthAware ? "checked" : ""} /><span class="switch"></span></label>
        <label class="toggle-row"><span>FG Guard (Head/Whip Protection)</span><input type="checkbox" id="fgGuard" ${c.fgGuard ? "checked" : ""} /><span class="switch"></span></label>
        <label class="toggle-row"><span>${t("fgAntiGhost")}</span><input type="checkbox" id="fgAntiGhost" ${c.antiGhostMfg ? "checked" : ""} /><span class="switch"></span></label>
        <label class="toggle-row"><span>${t("fgHighPrioPresent")}</span><input type="checkbox" id="fgHighPrioPresent" ${(c.highPrioPresentQueue ?? 1) ? "checked" : ""} /><span class="switch"></span></label>
        <label class="toggle-row"><span>Tear-Free Mailbox</span><input type="checkbox" id="fgTear" ${c.tearFree ? "checked" : ""} /><span class="switch"></span></label>
        <label class="toggle-row"><span>FPS Counter on Launch</span><input type="checkbox" id="fgFpsCounter" ${c.fpsCounter ? "checked" : ""} /><span class="switch"></span></label>
        <label class="toggle-row"><span>Telemetry Overlay</span><input type="checkbox" id="fgTelemetry" ${(c.telemetry ?? 1) ? "checked" : ""} /><span class="switch"></span></label>
        <label class="toggle-row"><span>Block Game Input in Menu</span><input type="checkbox" id="fgBlockInput" ${(c.blockInput ?? 1) ? "checked" : ""} /><span class="switch"></span></label>
        <button class="btn btn-accent" id="btnSaveFg">${t("btnSave")}</button>
      `;
      $("#btnSaveFg").onclick = async () => {
        const mode = $("#fgMode").value;
        try {
          state = await API("/api/game/config", {
            method: "POST",
            body: JSON.stringify({
              gameId: g.id,
              fg: {
                mode,
                multiplier: mode === "DFG" ? (c.multiplier || 4) : parseInt(mode, 10),
                dfgAuto: $("#fgDfgAuto").checked ? 1 : 0,
                dfgTarget: parseInt($("#fgDfgTarget").value, 10) || 180,
                vrrMode: parseInt($("#fgVrr").value, 10),
                manualHz: parseInt($("#fgHz").value, 10) || 144,
                theme: $("#fgTheme").value,
                rdna2Int8: parseInt($("#fgRdna2Int8").value, 10),
                neuralScale: parseInt($("#fgNeuralScale").value, 10),
                disableHudless: parseInt($("#fgDisableHudless").value, 10),
                menuKey: $("#fgMenuKey").value,
                fpsCounterKey: $("#fgFpsKey").value,
                depthAware: $("#fgDepth").checked ? 1 : 0,
                fgGuard: $("#fgGuard").checked ? 1 : 0,
                antiGhostMfg: $("#fgAntiGhost").checked ? 1 : 0,
                highPrioPresentQueue: $("#fgHighPrioPresent").checked ? 1 : 0,
                tearFree: $("#fgTear").checked ? 1 : 0,
                fpsCounter: $("#fgFpsCounter").checked ? 1 : 0,
                telemetry: $("#fgTelemetry").checked ? 1 : 0,
                blockInput: $("#fgBlockInput").checked ? 1 : 0
              }
            })
          });
          showToast(t("savedToast"));
          renderAll();
        } catch (err) {
          showToast(t("saveFailed") + (err?.message || "error"));
        }
      };
    } else if (drawerTab === "sr") {
      const c = g.srConfig || {};
      const curSrMode = normalizeSrMode(c.mode);
      const parsedSh = parseSrSharpness(c.sharpness);
      const shVal = parsedSh.mode === "Custom" ? parsedSh.pct : 40;
      body.innerHTML = `
        <div class="field">
          <span>NoExcuse-SR Mode</span>
          <select id="srMode">
            <option value="FSR4+" ${curSrMode === "FSR4+" ? "selected" : ""}>FSR4+ (RDNA4 FP8 Quality)</option>
            <option value="FSR4-" ${curSrMode === "FSR4-" ? "selected" : ""}>FSR4- (Half-Width Fast)</option>
            <option value="FSR4- Lite" ${curSrMode === "FSR4- Lite" ? "selected" : ""}>FSR4- Lite (Quarter 2×2 Max Performance)</option>
          </select>
        </div>
        <div class="field">
          <span>Pre-HUD RCAS Sharpness</span>
          <select id="srSharpMode">
            <option value="Auto" ${parsedSh.mode === "Auto" ? "selected" : ""}>Auto (Game Default)</option>
            <option value="Off" ${parsedSh.mode === "Off" ? "selected" : ""}>Off (0.00 — Force Disabled)</option>
            <option value="Custom" ${parsedSh.mode === "Custom" ? "selected" : ""}>Custom (%)</option>
          </select>
        </div>
        <label class="slider-row">
          <span>RCAS %</span>
          <input type="range" id="srSharpSlider" min="10" max="100" step="10" value="${shVal}" />
          <span class="val" id="srSharpVal">${shVal}%</span>
        </label>
        <button class="btn btn-accent" id="btnSaveSr">${t("btnSave")}</button>
      `;
      $("#srSharpSlider").oninput = (e) => { $("#srSharpVal").textContent = e.target.value + "%"; $("#srSharpMode").value = "Custom"; };
      $("#btnSaveSr").onclick = async () => {
        const sm = $("#srSharpMode").value;
        let sharpness = "Auto";
        if (sm === "Off") sharpness = "0.00";
        else if (sm === "Custom") sharpness = (parseInt($("#srSharpSlider").value, 10) / 100).toFixed(2);
        try {
          state = await API("/api/game/config", {
            method: "POST",
            body: JSON.stringify({ gameId: g.id, sr: { mode: normalizeSrMode($("#srMode").value), sharpness } })
          });
          showToast(t("savedToast"));
          renderAll();
        } catch (err) {
          showToast(t("saveFailed") + (err?.message || "error"));
        }
      };
    } else if (drawerTab === "custom") {
      const ov = g.override || {};
      body.innerHTML = `
        <div class="field">
          <span>Custom Display Name</span>
          <input type="text" id="ovName" value="${escapeHtml(ov.customName || "")}" placeholder="${escapeHtml(g.name)}" />
        </div>
        <label class="toggle-row"><span>★ Pin / Favorite (always on top)</span><input type="checkbox" id="ovPin" ${ov.pinned ? "checked" : ""} /><span class="switch"></span></label>
        <label class="toggle-row"><span>Hide from main library</span><input type="checkbox" id="ovHide" ${ov.hidden ? "checked" : ""} /><span class="switch"></span></label>
        <div class="field">
          <span>Custom Executable</span>
          <div style="display:flex;gap:6px">
            <input type="text" id="ovExe" style="flex:1" value="${escapeHtml(ov.customExe || "")}" placeholder="${escapeHtml(g.exePath || "(auto)")}" />
            <button class="btn btn-sm btn-ghost" id="btnPickExe">${t("btnPickExe")}</button>
          </div>
        </div>
        <div class="field">
          <span>Launch Arguments</span>
          <input type="text" id="ovArgs" value="${escapeHtml(ov.launchArgs || "")}" placeholder="-dx12 -fullscreen ..." />
        </div>
        <div style="display:flex;gap:8px;flex-wrap:wrap">
          <button class="btn btn-sm btn-ghost" id="btnCustCover">${t("btnCustomCover")}</button>
          <button class="btn btn-sm btn-ghost" id="btnCustHero">${t("btnHeroArt")}</button>
          <button class="btn btn-sm btn-danger" id="btnResetArt">${t("btnResetArt")}</button>
        </div>
        <button class="btn btn-sm btn-primary" id="btnApplyDefOne">${t("btnApplyDefaultGame")}</button>
        <button class="btn btn-accent" id="btnSaveOv">${t("btnSave")}</button>
      `;
      $("#btnPickExe").onclick = async () => {
        try {
          state = await API("/api/game/pick-exe", { method: "POST", body: JSON.stringify({ gameId: g.id }) });
          renderAll(); renderDrawer();
        } catch (err) { showToast(err?.message || "Error"); }
      };
      $("#btnCustCover").onclick = async () => {
        try {
          state = await API("/api/game/custom-cover", { method: "POST", body: JSON.stringify({ gameId: g.id, kind: "cover" }) });
          renderAll();
        } catch (err) { showToast(err?.message || "Error"); }
      };
      $("#btnCustHero").onclick = async () => {
        try {
          state = await API("/api/game/custom-cover", { method: "POST", body: JSON.stringify({ gameId: g.id, kind: "hero" }) });
          renderAll();
        } catch (err) { showToast(err?.message || "Error"); }
      };
      $("#btnResetArt").onclick = async () => {
        try {
          state = await API("/api/game/reset-art", { method: "POST", body: JSON.stringify({ gameId: g.id }) });
          renderAll();
        } catch (err) { showToast(err?.message || "Error"); }
      };
      $("#btnApplyDefOne").onclick = async () => {
        try {
          const r = await API("/api/profiles/apply-default", { method: "POST", body: JSON.stringify({ gameId: g.id }) });
          showToast(r.ok ? t("savedToast") : (r.errors?.[0] || "Error"));
          state = await API("/api/state"); renderAll(); renderDrawer();
        } catch (err) { showToast(err?.message || "Error"); }
      };
      $("#btnSaveOv").onclick = async () => {
        try {
          state = await API("/api/game/override", {
            method: "POST",
            body: JSON.stringify({
              gameId: g.id,
              customName: $("#ovName").value.trim(),
              pinned: $("#ovPin").checked,
              hidden: $("#ovHide").checked,
              customExe: $("#ovExe").value.trim(),
              launchArgs: $("#ovArgs").value.trim()
            })
          });
          showToast(t("savedToast"));
          renderAll(); renderDrawer();
        } catch (err) { showToast(err?.message || "Error"); }
      };
    } else if (drawerTab === "logs") {
      body.innerHTML = `<div class="muted">Loading logs...</div>`;
      try {
        const data = await API(`/api/game/logs/${g.id}`);
        body.innerHTML = `
          <button class="btn btn-sm btn-accent" id="btnGameDiag">📦 ${t("btnDiagBundle")}</button>
          <div class="field"><span>${escapeHtml(data.fgLogSource || "rdna_mlfg.log")}</span><pre class="log-pre">${escapeHtml(data.fgLog || "(empty)")}</pre></div>
          <div class="field"><span>${escapeHtml(data.srLogSource || "fsr412_rdna3_opt.log")}</span><pre class="log-pre">${escapeHtml(data.srLog || "(empty)")}</pre></div>
        `;
        $("#btnGameDiag").onclick = async () => {
          try {
            const res = await API("/api/diagnostics/bundle", { method: "POST", body: JSON.stringify({ gameId: g.id }) });
            showToast(t("diagDone") + " (" + fmtBytes(res.sizeBytes) + ")");
          } catch (err) { showToast(err?.message || "Error"); }
        };
      } catch (err) {
        body.innerHTML = `<div class="muted" style="color:var(--danger)">${escapeHtml(err?.message || "Failed to load logs")}</div>`;
      }
    }
  }

  function trackJob(jobId) {
    $("#jobToast").classList.remove("hidden");
    clearInterval(jobTimer);
    const poll = async () => {
      try {
        const j = await API(`/api/jobs/${jobId}`);
        $("#jobTitle").textContent = `${j.title} (${j.progress}%)`;
        $("#jobFill").style.width = `${j.progress}%`;
        const logEl = $("#jobLog");
        logEl.textContent = (j.logs || []).join("\n");
        logEl.scrollTop = logEl.scrollHeight;
        if (j.status !== "running") {
          clearInterval(jobTimer);
          state = await API("/api/state");
          renderAll();
          if (!$("#gameDrawer").classList.contains("hidden")) renderDrawer();
        }
      } catch {
        clearInterval(jobTimer);
      }
    };
    poll();
    jobTimer = setInterval(poll, 500);
  }

  async function updateSettings(patch) {
    if (!state) state = { settings: {}, games: [] };
    if (!state.settings) state.settings = {};
    // Apply optimistically so theme/layout/accent/language react instantaneously
    state.settings = { ...state.settings, ...patch };
    const mySeq = ++settingsSeq;
    applySettingsVisual();
    renderThemeGrid();
    renderLibrary();
    try {
      const next = await API("/api/settings", { method: "POST", body: JSON.stringify(patch) });
      offlineWarned = false;
      if (mySeq === settingsSeq) {
        state = next;
        applySettingsVisual();
        renderThemeGrid();
        renderLibrary();
      }
    } catch {
      showToast(t("settingsConnLost"));
    }
  }

  async function renderSystem() {
    if (!state) return;
    $("#sysSummary").innerHTML = `
      <span class="badge accent">Launcher v${escapeHtml(state.launcherVersion)}</span>
      <span class="badge cyan">${escapeHtml(state.windowsVersion || "Windows")}</span>
      <span class="badge ok">${escapeHtml(state.gpuName || "GPU")}</span>
      <span class="badge">${escapeHtml(state.dataDir || "")}</span>
    `;
    const dfg = state.settings?.defaultFgConfig || {};
    const dsr = state.settings?.defaultSrConfig || {};
    if ($("#defFgMode"))  $("#defFgMode").value  = dfg.mode || "DFG";
    if ($("#defFgVrr"))   $("#defFgVrr").value   = String(dfg.vrrMode ?? 1);
    if ($("#defFgTheme")) $("#defFgTheme").value = normalizeThemeId(dfg.theme || "vice");
    if ($("#defFgAntiGhost")) $("#defFgAntiGhost").checked = !!dfg.antiGhostMfg;
    if ($("#defSrMode"))  $("#defSrMode").value  = normalizeSrMode(dsr.mode);
    if ($("#defSrSharp")) $("#defSrSharp").value = normalizeDefSrSharp(dsr.sharpness);

    try {
      const [ci, llog] = await Promise.all([API("/api/cache/info"), API("/api/launcher/log")]);
      const rows = [
        { label: "Downloaded Packages", info: ci.packages, acts: [{ k: "packages_old", txt: t("btnCleanOld"), cls: "btn-ghost" }, { k: "packages_all", txt: t("btnClear"), cls: "btn-danger" }] },
        { label: "FG Shader Cache (RDNA3-MLFG)", info: ci.fgCache, acts: [{ k: "fg_cache", txt: t("btnClear"), cls: "btn-danger" }] },
        { label: "SR Shader Cache (FSR412_RDNA3_Opt)", info: ci.srCache, acts: [{ k: "sr_cache", txt: t("btnClear"), cls: "btn-danger" }] },
        { label: "Auto Cover / Hero Cache", info: ci.covers, acts: [{ k: "covers", txt: t("btnClear"), cls: "btn-danger" }] }
      ];
      $("#cacheList").innerHTML = rows.map((r) => `
        <div class="cache-row">
          <div class="cache-meta">
            <strong>${escapeHtml(r.label)}</strong>
            <small>${fmtBytes(r.info?.bytes)} · ${Number(r.info?.files || 0)} files</small>
          </div>
          <div class="cache-actions">
            ${r.acts.map((a) => `<button class="btn btn-sm ${a.cls}" data-clear-cache="${a.k}">${a.txt}</button>`).join("")}
          </div>
        </div>
      `).join("");
      document.querySelectorAll("[data-clear-cache]").forEach((b) => {
        b.onclick = async () => {
          try {
            await API("/api/cache/clear", { method: "POST", body: JSON.stringify({ target: b.dataset.clearCache }) });
            showToast(t("savedToast"));
            renderSystem();
          } catch (err) { showToast(err?.message || "Error"); }
        };
      });
      $("#launcherLogPre").textContent = llog.log || "(empty)";
    } catch (err) {
      $("#cacheList").innerHTML = `<div class="muted" style="color:var(--danger)">${escapeHtml(err?.message || "Error")}</div>`;
    }
  }

  function renderAll() {
    if (!state) return;
    $("#launcherVerSub").textContent = `Launcher v${state.launcherVersion}`;
    $("#gpuName").textContent = state.gpuName || "AMD GPU";
    applySettingsVisual();
    renderThemeGrid();
    renderLibrary();
    renderUpdates();
    renderFolders();
    if (activeView === "system") renderSystem();
  }

  function switchView(name) {
    activeView = name;
    document.querySelectorAll(".nav-item").forEach((b) => b.classList.toggle("active", b.dataset.view === name));
    document.querySelectorAll(".view").forEach((v) => v.classList.toggle("active", v.id === `view-${name}`));
    if (name === "system") renderSystem();
  }

  // ---- Wire Events ----
  document.querySelectorAll(".nav-item").forEach((b) => b.onclick = () => switchView(b.dataset.view));
  document.querySelectorAll("#filterPills .pill").forEach((p) => {
    p.onclick = () => {
      activeFilter = p.dataset.filter;
      document.querySelectorAll("#filterPills .pill").forEach((x) => x.classList.toggle("active", x === p));
      renderLibrary();
    };
  });
  $("#searchInput").oninput = (e) => { searchQuery = e.target.value; renderLibrary(); };
  $("#btnRescan").onclick = async () => {
    try { state = await API("/api/scan", { method: "POST" }); renderAll(); startCoverPoll(); }
    catch (err) { showToast(err?.message || "Error"); }
  };
  $("#btnLangToggle").onclick = () => updateSettings({ language: (state.settings.language || "en") === "en" ? "tr" : "en" });
  $("#btnTopCheckUpd").onclick = $("#btnCheckUpdatesNow").onclick = async () => {
    showToast(t("btnCheckUpdates") + "...");
    try {
      state = await API("/api/updates/check", { method: "POST" });
      renderAll();
      showToast(t("updChecked"));
    } catch (err) {
      showToast(err?.message || "Error");
    }
  };
  $("#btnUpdateAllInline").onclick = $("#btnUpdateAllGames").onclick = async () => {
    try {
      const job = await API("/api/update-all", { method: "POST" });
      trackJob(job.id);
    } catch (err) {
      showToast(err?.message || "Error");
    }
  };
  $("#btnAddGameInline").onclick = $("#btnAddFolderMain").onclick = async () => {
    try {
      state = await API("/api/folders/add", { method: "POST" });
      renderAll();
      startCoverPoll();
    } catch (err) {
      showToast(err?.message || "Error");
    }
  };
  $("#accentPicker").oninput = (e) => {
    document.documentElement.style.setProperty("--accent", e.target.value);
    $("#accentHex").textContent = e.target.value;
  };
  $("#accentPicker").onchange = (e) => updateSettings({ accentColor: e.target.value });
  $("#btnResetAccent").onclick = () => updateSettings({ accentColor: "" });
  $("#blurSlider").oninput = (e) => {
    document.documentElement.style.setProperty("--blur", `${e.target.value}px`);
    $("#blurVal").textContent = `${e.target.value}px`;
  };
  $("#blurSlider").onchange = (e) => updateSettings({ blurPx: parseInt(e.target.value, 10) });
  if ($("#opacitySlider")) {
    $("#opacitySlider").oninput = (e) => {
      document.documentElement.style.setProperty("--surface-op", `${e.target.value}%`);
      $("#opacityVal").textContent = `${e.target.value}%`;
    };
    $("#opacitySlider").onchange = (e) => updateSettings({ surfaceOpacity: parseInt(e.target.value, 10) });
  }
  if ($("#optSyncTheme")) $("#optSyncTheme").onchange = (e) => updateSettings({ syncThemeWithOverlay: e.target.checked });
  $("#optShowHero").onchange = (e) => updateSettings({ showHero: e.target.checked });
  $("#optReduceMotion").onchange = (e) => updateSettings({ reduceMotion: e.target.checked });
  $("#optAutoCheck").onchange = (e) => updateSettings({ autoCheckUpdates: e.target.checked });
  if ($("#optAutoDownload")) $("#optAutoDownload").onchange = (e) => updateSettings({ autoDownloadUpdates: e.target.checked });
  if ($("#optMinToTray")) $("#optMinToTray").onchange = (e) => updateSettings({ minimizeToTray: e.target.checked });
  if ($("#optStartWithWin")) $("#optStartWithWin").onchange = (e) => updateSettings({ startWithWindows: e.target.checked });
  if ($("#sourceFilter")) $("#sourceFilter").onchange = (e) => { activeSource = e.target.value; renderLibrary(); };
  if ($("#sortSelect")) $("#sortSelect").onchange = (e) => { activeSort = e.target.value; renderLibrary(); };
  if ($("#btnExportProfile")) $("#btnExportProfile").onclick = async () => {
    try {
      const r = await API("/api/profiles/export", { method: "POST" });
      if (r.ok) showToast(t("savedToast"));
    } catch (err) { showToast(err?.message || "Error"); }
  };
  if ($("#btnImportProfile")) $("#btnImportProfile").onclick = async () => {
    try {
      state = await API("/api/profiles/import", { method: "POST" });
      showToast(t("savedToast")); renderAll();
    } catch (err) { showToast(err?.message || "Error"); }
  };
  if ($("#btnDiagBundle")) $("#btnDiagBundle").onclick = async () => {
    try {
      const r = await API("/api/diagnostics/bundle", { method: "POST", body: JSON.stringify({}) });
      showToast(t("diagDone") + " (" + fmtBytes(r.sizeBytes) + ")");
    } catch (err) { showToast(err?.message || "Error"); }
  };
  if ($("#btnRefreshLauncherLog")) $("#btnRefreshLauncherLog").onclick = renderSystem;
  if ($("#btnClearLauncherLog")) $("#btnClearLauncherLog").onclick = async () => {
    try { await API("/api/cache/clear", { method: "POST", body: JSON.stringify({ target: "launcher_log" }) }); renderSystem(); }
    catch (err) { showToast(err?.message || "Error"); }
  };
  if ($("#btnSaveDefProfile")) $("#btnSaveDefProfile").onclick = async () => {
    const prevDfg = state?.settings?.defaultFgConfig || {};
    await updateSettings({
      defaultFgConfig: {
        ...prevDfg,
        mode: $("#defFgMode").value,
        vrrMode: parseInt($("#defFgVrr").value, 10),
        theme: $("#defFgTheme").value,
        antiGhostMfg: $("#defFgAntiGhost")?.checked ? 1 : 0
      },
      defaultSrConfig: { mode: normalizeSrMode($("#defSrMode").value), sharpness: $("#defSrSharp").value }
    });
    showToast(t("savedToast"));
  };
  if ($("#btnApplyDefAll")) $("#btnApplyDefAll").onclick = async () => {
    try {
      const prevDfg = state?.settings?.defaultFgConfig || {};
      await updateSettings({
        defaultFgConfig: {
          ...prevDfg,
          mode: $("#defFgMode").value,
          vrrMode: parseInt($("#defFgVrr").value, 10),
          theme: $("#defFgTheme").value,
          antiGhostMfg: $("#defFgAntiGhost")?.checked ? 1 : 0
        },
        defaultSrConfig: { mode: normalizeSrMode($("#defSrMode").value), sharpness: $("#defSrSharp").value }
      });
      const r = await API("/api/profiles/apply-default", { method: "POST", body: JSON.stringify({}) });
      showToast(`${r.appliedCount} game(s) updated` + (r.errors?.length ? ` (${r.errors.length} err)` : ""));
      state = await API("/api/state"); renderAll();
    } catch (err) { showToast(err?.message || "Error"); }
  };
  document.addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f") {
      e.preventDefault();
      $("#searchInput")?.focus();
      $("#searchInput")?.select();
    } else if (e.key === "Escape") {
      if ($("#acModal") && !$("#acModal").classList.contains("hidden")) closeAntiCheatModal();
      else if (!$("#gameDrawer").classList.contains("hidden")) closeDrawer();
      else if ($("#searchInput").value) { $("#searchInput").value = ""; searchQuery = ""; renderLibrary(); }
    } else if (e.key === "F5") {
      e.preventDefault();
      $("#btnRescan")?.click();
    }
  });
  document.querySelectorAll("#coverStyleGroup button").forEach((b) => b.onclick = () => updateSettings({ coverStyle: b.dataset.val }));
  document.querySelectorAll("#cardSizeGroup button").forEach((b) => b.onclick = () => updateSettings({ cardSize: b.dataset.val }));
  document.querySelectorAll("#langGroup button").forEach((b) => b.onclick = () => updateSettings({ language: b.dataset.val }));
  $("#drawerBackdrop").onclick = $("#btnCloseDrawer").onclick = closeDrawer;
  document.querySelectorAll(".dtab").forEach((b) => b.onclick = () => { drawerTab = b.dataset.dtab; renderDrawer(); });
  $("#btnCloseJob").onclick = () => $("#jobToast").classList.add("hidden");

  function startCoverPoll() {
    clearInterval(coverPollTimer);
    let tries = 0;
    coverPollTimer = setInterval(async () => {
      tries++;
      const seqBefore = settingsSeq;
      try {
        const fresh = await API("/api/state");
        if (settingsSeq !== seqBefore && state?.settings) {
          fresh.settings = { ...fresh.settings, ...state.settings };
        }
        state = fresh;
        renderLibrary();
        renderUpdates();
        if (!state.coversBusy || tries > 15) clearInterval(coverPollTimer);
      } catch {
        clearInterval(coverPollTimer);
      }
    }, 1500);
  }

  function setupNativeWindowControls() {
    const wv = window.chrome?.webview;
    if (!window.__NOEXCUSE_NATIVE_HOST__ || !wv) return;
    document.body.classList.add("native-host");

    const post = (msg) => {
      try { wv.postMessage(msg); } catch {}
    };

    window.__onWinMaxChanged = (isMax) => {
      document.body.classList.toggle("maximized", !!isMax);
    };

    $("#winMin")?.addEventListener("click", () => post("win:min"));
    $("#winMax")?.addEventListener("click", () => post("win:max"));
    $("#winClose")?.addEventListener("click", () => post("win:close"));

    const isInteractive = (el) =>
      !!el?.closest("button, input, textarea, select, a, label, .search-wrap, .filter-pills, .win-controls");

    document.querySelectorAll('[data-drag-region="true"]').forEach((region) => {
      region.addEventListener("mousedown", (e) => {
        if (e.button !== 0 || isInteractive(e.target)) return;
        e.preventDefault();
        post("win:drag");
      });
      region.addEventListener("dblclick", (e) => {
        if (e.button !== 0 || isInteractive(e.target)) return;
        post("win:max");
      });
    });

    document.querySelectorAll("[data-resize]").forEach((handle) => {
      handle.addEventListener("mousedown", (e) => {
        if (e.button !== 0) return;
        e.preventDefault();
        post("win:resize:" + handle.dataset.resize);
      });
    });
  }

  async function init() {
    setupNativeWindowControls();
    const sendPing = () => {
      API("/api/ping", { method: "POST" }).then((res) => {
        offlineWarned = false;
        if (state?.settings && res && typeof res === "object") {
          let dirty = false;
          if (typeof res.syncThemeWithOverlay === "boolean" && state.settings.syncThemeWithOverlay !== res.syncThemeWithOverlay) {
            state.settings.syncThemeWithOverlay = res.syncThemeWithOverlay;
            dirty = true;
          }
          if (res.theme) {
            const incoming = normalizeThemeId(res.theme);
            if (normalizeThemeId(state.settings.theme) !== incoming) {
              state.settings.theme = incoming;
              state.settings.accentColor = "";
              if (state.settings.defaultFgConfig) state.settings.defaultFgConfig.theme = incoming;
              dirty = true;
            }
          }
          if (dirty) {
            applySettingsVisual();
            renderThemeGrid();
            if ($("#defFgTheme") && state.settings.defaultFgConfig?.theme) {
              $("#defFgTheme").value = normalizeThemeId(state.settings.defaultFgConfig.theme);
            }
          }
        }
      }).catch(() => {
        if (!offlineWarned) {
          offlineWarned = true;
          showToast(t("serverDisconnected"));
        }
      });
    };
    setInterval(sendPing, 3000);
    document.addEventListener("visibilitychange", () => { if (!document.hidden) sendPing(); });
    window.addEventListener("focus", sendPing);
    window.addEventListener("pagehide", () => {
      try {
        fetch("/api/bye", {
          method: "POST",
          headers: { "Content-Type": "application/json", "X-NoExcuse-Token": TOKEN },
          keepalive: true
        }).catch(() => {});
      } catch {}
    });

    sendPing();
    const initSeq = settingsSeq;
    state = await API("/api/state");
    renderAll();
    if (state.coversBusy) startCoverPoll();
    // Refresh once after startup GitHub update check completes without clobbering newer local settings
    setTimeout(async () => {
      try {
        const fresh = await API("/api/state");
        if (settingsSeq !== initSeq && state?.settings) {
          fresh.settings = { ...fresh.settings, ...state.settings };
        }
        state = fresh;
        renderAll();
      } catch {}
    }, 2800);
  }
  init();
})();
