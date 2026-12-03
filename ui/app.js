(() => {
  'use strict';

  function sendIpc(payload) {
    if (window.ipc && typeof window.ipc.postMessage === 'function') {
      window.ipc.postMessage(JSON.stringify(payload));
    }
  }

  const PROFILES = {
    maxfps: {
      name: 'RTX 3050 Max FPS',
      console: 'series-s',
      xRes: '1440',
      dlss: 'performance',
      fgMult: '2',
      fgType: 'fsr',
      fps: '1000',
      texDim: '512',
      thinThreads: '4',
      upq: '0',
      waterLight: false,
      rtBvh: false,
      aliasRt: true,
      cardWinLate: true
    },
    balanced: {
      name: 'Balanced Clarity',
      console: 'series-s',
      xRes: '1440',
      dlss: 'balanced',
      fgMult: '2',
      fgType: 'fsr',
      fps: '1000',
      texDim: '512',
      thinThreads: '4',
      upq: '0',
      waterLight: true,
      rtBvh: false,
      aliasRt: true,
      cardWinLate: true
    },
    quality: {
      name: 'Sharp Textures',
      console: 'series-s',
      xRes: '1440',
      dlss: 'quality',
      fgMult: '2',
      fgType: 'fsr',
      fps: '1000',
      texDim: '1024',
      thinThreads: '4',
      upq: '0',
      waterLight: true,
      rtBvh: false,
      aliasRt: true,
      cardWinLate: false
    },
    rt: {
      name: 'Experimental RT',
      console: 'series-s',
      xRes: '1440',
      dlss: 'performance',
      fgMult: '2',
      fgType: 'fsr',
      fps: '1000',
      texDim: '512',
      thinThreads: '4',
      upq: '0',
      waterLight: false,
      rtBvh: true,
      aliasRt: true,
      cardWinLate: false
    }
  };

  const CACHED_SHADER_DEFAULTS = {
    nanScrub: true,
    meshLink: true,
    waterLight: false,
    rtBvh: false
  };

  const state = {
    view: 'games',
    profile: 'maxfps',
    slideIdx: 0,
    hydrated: false,
    launchPhase: 'idle',
    gameExe: '',
    vramBudgetMb: 5144,
    warmedPipelines: 3508,
    console: 'series-s',
    outputRes: '',
    xRes: '1440',
    dlss: 'performance',
    dlssPreset: '',
    fgMult: '2',
    fgType: 'fsr',
    fps: '1000',
    texDim: '512',
    thinThreads: '4',
    upq: '0',
    relay: '2',
    cardSteps: '2',
    indirectBatch: '2',
    cardMinKb: '512',
    ambient: '0.8',
    ambientAir: '1.5',
    prompts: '',
    bindings: {
      sensitivity: 0.135,
      entries: []
    },
    toggles: {
      // General & Graphics extras
      autoClose:         { on: true },
      autoWarm:          { on: true },
      imeEnglish:        { on: true },
      mfgUnlocker:       { on: false },
      mnk:               { on: true },
      // Controls (F1 rows)
      nativeMouse:       { group: 'controls', label: 'Native Mouse Camera', desc: 'Direct raw Win32 cursor tracking for third-person camera (`VICTORY_NATIVE_MOUSE`).', on: true },
      vehicleAutoCenter: { group: 'controls', label: 'Vehicle Camera Auto-Center', desc: 'Automatically recenters camera while driving (`VICTORY_VEHICLE_AUTO_CENTER`).', on: false },
      mouseCapture:      { group: 'controls', label: 'Mouse Capture (Clip Cursor)', desc: 'Locks cursor inside game window when controller/non-profile mouse capture is used.', on: false },
      // Lighting & Visuals (F1 + Step 2)
      mirrorAmbient:     { group: 'lighting', label: 'Mirror Ambient Lighting', desc: 'Adds room indirect light to interior mirrors when title RT is off.', on: true, shader: false },
      ambientSpecular:   { group: 'lighting', label: 'Reflection Estimate (`VICTORY_AMBIENT_SPECULAR`)', desc: 'Estimates indirect specular reflections when ray tracing is off.', on: true, shader: false },
      nanScrub:          { group: 'lighting', label: 'NaN / Bloom Scrub', desc: 'Scrubs NaN/Inf pixel and UAV outputs to eliminate black or pink bloom squares.', on: true, shader: true },
      meshLink:          { group: 'lighting', label: 'Mesh Attribute Linking', desc: 'Prunes unread mesh outputs so oversized mesh shaders fit the 32 KiB D3D12 limit.', on: true, shader: true },
      waterLight:        { group: 'lighting', label: 'Water Lighting (Wave32)', desc: 'Full water surface lighting using Wave32 tile allocator (+~1–2 ms GPU).', on: false, shader: true },
      leaveOut:          { group: 'lighting', label: 'Skip Heat Haze & Decal Defrag (`VICTORY_LEAVE_OUT`)', desc: 'Recommended ON — skips smeared heat haze and slow decal heap defragmentation.', on: true, shader: false },
      rtBvh:             { group: 'lighting', label: 'Title Ray Tracing (BVH Builder)', desc: 'Runs console BVH ray tracing (heavy on 6 GB VRAM; automatically disables BVH_MISS).', on: false, shader: true },
      // In-Game Overlay (F3 & FPS only; F1 permanently replaced by Launcher)
      f3Panel:           { group: 'overlay',  label: 'F3 Live Stats Overlay', desc: 'Allow pressing F3 in-game to inspect live frametime and VRAM telemetry.', on: false },
      fpsHud:            { group: 'overlay',  label: 'Top-Left FPS Counter', desc: 'Show a minimal live FPS readout in the corner during gameplay (`VICTORY_FPS_LINE`).', on: false },
      // Engine & Memory (F1 + Step 1)
      aliasRt:           { group: 'engine',   label: 'Transient RT VRAM Aliasing', desc: 'D3D12 Tier-2 reserved physical-page aliasing (~284 MiB local GDDR6 saved).', on: true },
      heapHooks:         { group: 'engine',   label: 'Descriptor Heap Write Hooks', desc: 'Journals exact 32-byte written slots instead of scanning 400k+ slots/frame.', on: true },
      cardCpuHeap:       { group: 'engine',   label: 'Pageable Card CPU Mirrors', desc: 'Moves CPU mirrors to pageable RAM (~743 MiB freed from WDDM shared GPU budget).', on: true },
      cardWinLate:       { group: 'engine',   label: 'Late Hot Card Windows', desc: 'Promotes multi-frame read-only windows onto local GDDR6 up to 93%.', on: true },
      uploadPool:        { group: 'engine',   label: 'Upload & Exact View Pools', desc: '64 MiB copy-source reuse + 64 MiB GPU-quarantined exact buffer recycler.', on: true },
      bufferPool:        { group: 'engine',   label: 'Reuse Temporary Buffers', desc: 'Pools scratch buffers across submissions (`VICTORY_BUFFER_POOL`).', on: true },
      earlyDepth:        { group: 'engine',   label: 'Early Depth Test', desc: 'Preserves console early-Z depth culling (`VICTORY_EARLY_DEPTH`).', on: true },
      wcNoBack:          { group: 'engine',   label: 'Skip Big Copy-Backs', desc: 'Keeps shader writes to write-combined buffers >= 1 MiB on GPU (`VICTORY_WC_NO_BACK`).', on: true },
      softViews:         { group: 'engine',   label: 'Soft Views (No Cutscene Freezes)', desc: 'Keeps page-mapping copies cleanly without freezing at cuts (`VICTORY_SOFT_VIEWS=copies`).', on: true },
      textureNoWait:     { group: 'engine',   label: 'Texture No-Wait', desc: 'Prevents stalling draw threads while streaming mips (`VICTORY_TEXTURE_NO_WAIT`).', on: true },
      narrowBarriers:    { group: 'engine',   label: 'Narrow GPU Barriers', desc: 'Narrows global SYNC_ALL/UAV barriers (`VICTORY_NARROW_BARRIERS`).', on: true },
      joinParts:         { group: 'engine',   label: 'Join Submission Parts (8)', desc: 'Batches command-list submission parts cleanly (`VICTORY_JOIN_PARTS=8`).', on: true },
      asyncSubmit:       { group: 'engine',   label: 'Async Submit (FG Fallback)', desc: 'Dedicated submission lane when THIN list recording is disabled (`VICTORY_ASYNC_SUBMIT`).', on: false },
      portConstants:     { group: 'engine',   label: 'Constants Heap In-Place', desc: 'Advanced constant heap placement switch (`VICTORY_PORT_CONSTANTS`).', on: false },
      cardMeter:         { group: 'engine',   label: 'GPU Pass Profiler (`VICTORY_CARD_METER=1`)', desc: 'Timestamps GPU sync/compare lists in logs (turn ON for a 1-min profile run, OFF for max FPS).', on: false },
      oomGuards:         { group: 'engine',   label: '16 GB RAM OOM Safeguards', desc: 'Allocator trim + compile commit admission to prevent 16 GB RAM OOM crashes.', on: true }
    },
    slides: [
      {
        tag: 'W E L C O M E   T O   L E O N I D A',
        img: 'assets/showcase/artwork-01.jpg',
        caption: 'Jason & Lucia · Vice City Sunset Key Art',
        targetView: null,
        telemetry: false
      },
      {
        tag: 'L O C K   &   L O A D',
        img: 'assets/showcase/artwork-02.jpg',
        caption: 'Jason & Lucia · Xero Gas Heist Artwork',
        targetView: null,
        telemetry: false
      },
      {
        tag: 'V I C E   B E A C H',
        img: 'assets/showcase/artwork-03.jpg',
        caption: 'Marina Waterfront · Vice Beach Pursuit',
        targetView: null,
        telemetry: false
      },
      {
        tag: 'S T A T E   O F   L E O N I D A',
        img: 'assets/showcase/artwork-04.jpg',
        caption: 'Jason & Lucia · Vice City Palms',
        targetView: null,
        telemetry: false
      },
      {
        tag: 'V I S I T   V I C E   C I T Y',
        img: 'assets/showcase/artwork-05.jpg',
        caption: 'Official Vice City Postcard · State of Leonida',
        targetView: null,
        telemetry: false
      },
      {
        tag: 'L I V E   T E L E M E T R Y',
        img: null,
        caption: 'View Full Playtest Benchmarks & Local Frametime Logs',
        targetView: 'benchmarks',
        telemetry: true
      }
    ]
  };

  function exportConfigPayload() {
    return {
      profile: state.profile,
      gameExe: state.gameExe,
      console: state.console,
      outputRes: state.outputRes,
      xRes: state.xRes,
      dlss: state.dlss,
      dlssPreset: state.dlssPreset,
      fgMult: state.fgMult,
      fgType: state.fgType,
      mfgUnlocker: state.toggles.mfgUnlocker.on,
      fps: state.fps,
      fullscreen: true,
      autoClose: state.toggles.autoClose.on,
      autoWarm: state.toggles.autoWarm.on,
      mnk: state.toggles.mnk.on,
      prompts: state.prompts,
      nativeMouse: state.toggles.nativeMouse.on,
      vehicleAutoCenter: state.toggles.vehicleAutoCenter.on,
      mouseCapture: state.toggles.mouseCapture.on,
      imeEnglish: state.toggles.imeEnglish.on,
      mirrorAmbient: state.toggles.mirrorAmbient.on,
      ambient: state.ambient,
      ambientSpecular: state.toggles.ambientSpecular.on,
      ambientAir: state.ambientAir,
      nanScrub: state.toggles.nanScrub.on,
      meshLink: state.toggles.meshLink.on,
      waterLight: state.toggles.waterLight.on,
      rtBvh: state.toggles.rtBvh.on,
      leaveOut: state.toggles.leaveOut.on,
      disableF1: true,
      f3Panel: state.toggles.f3Panel.on,
      fpsHud: state.toggles.fpsHud.on,
      texDim: state.texDim,
      thinThreads: state.thinThreads,
      joinParts: state.toggles.joinParts.on,
      asyncSubmit: state.toggles.asyncSubmit.on,
      upq: state.upq,
      relay: state.relay,
      cardSteps: state.cardSteps,
      indirectBatch: state.indirectBatch,
      cardMinKb: state.cardMinKb,
      aliasRt: state.toggles.aliasRt.on,
      heapHooks: state.toggles.heapHooks.on,
      cardCpuHeap: state.toggles.cardCpuHeap.on,
      cardWinLate: state.toggles.cardWinLate.on,
      uploadPool: state.toggles.uploadPool.on,
      bufferPool: state.toggles.bufferPool.on,
      oomGuards: state.toggles.oomGuards.on,
      earlyDepth: state.toggles.earlyDepth.on,
      wcNoBack: state.toggles.wcNoBack.on,
      softViews: state.toggles.softViews.on,
      textureNoWait: state.toggles.textureNoWait.on,
      narrowBarriers: state.toggles.narrowBarriers.on,
      portConstants: state.toggles.portConstants.on,
      cardMeter: state.toggles.cardMeter.on
    };
  }

  function applyConfigFromHost(cfg) {
    if (!cfg) return;
    state.profile = cfg.profile || 'maxfps';
    state.gameExe = cfg.gameExe || state.gameExe;
    state.console = cfg.console || 'series-s';
    state.outputRes = cfg.outputRes ?? '';
    state.xRes = cfg.xRes || '1440';
    state.dlss = cfg.dlss || 'performance';
    state.dlssPreset = cfg.dlssPreset ?? '';
    state.fgMult = String(cfg.fgMult ?? '2');
    state.fgType = cfg.fgType || 'fsr';
    state.fps = String(cfg.fps || '1000');
    state.texDim = String(cfg.texDim ?? '512');
    state.thinThreads = String(cfg.thinThreads ?? '4');
    state.upq = String(cfg.upq ?? '0');
    state.relay = String(cfg.relay ?? '2');
    state.cardSteps = String(cfg.cardSteps ?? '2');
    state.indirectBatch = String(cfg.indirectBatch ?? '2');
    state.cardMinKb = String(cfg.cardMinKb ?? '512');
    state.ambient = cfg.ambient ?? '0.8';
    state.ambientAir = cfg.ambientAir ?? '1.5';
    state.prompts = cfg.prompts ?? '';

    const boolFields = [
      'autoClose', 'autoWarm', 'imeEnglish', 'mfgUnlocker', 'mnk',
      'nativeMouse', 'vehicleAutoCenter', 'mouseCapture',
      'mirrorAmbient', 'ambientSpecular', 'nanScrub', 'meshLink', 'waterLight', 'rtBvh', 'leaveOut',
      'f3Panel', 'fpsHud',
      'aliasRt', 'heapHooks', 'cardCpuHeap', 'cardWinLate', 'uploadPool', 'bufferPool',
      'oomGuards', 'earlyDepth', 'wcNoBack', 'softViews', 'textureNoWait',
      'narrowBarriers', 'joinParts', 'asyncSubmit', 'portConstants', 'cardMeter'
    ];
    boolFields.forEach((k) => {
      if (typeof cfg[k] === 'boolean' && state.toggles[k]) {
        state.toggles[k].on = cfg[k];
      }
    });
  }

  let toastTimer = null;
  function showToast(msg, isError) {
    const el = document.getElementById('toast');
    el.textContent = msg;
    el.classList.toggle('toast-err', Boolean(isError));
    el.classList.remove('hidden');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => el.classList.add('hidden'), isError ? 4600 : 3200);
  }

  /* ---- Window Chrome & Dragging ---- */
  const titlebar = document.getElementById('titlebar');
  titlebar.addEventListener('mousedown', (e) => {
    if (e.button !== 0) return;
    if (e.target.closest('button, select, input')) return;
    sendIpc({ type: 'window_drag' });
  });
  titlebar.addEventListener('dblclick', (e) => {
    if (e.target.closest('button, select, input')) return;
    sendIpc({ type: 'window_toggle_maximize' });
  });
  document.getElementById('winMinBtn').addEventListener('click', () => sendIpc({ type: 'window_minimize' }));
  document.getElementById('winMaxBtn').addEventListener('click', () => sendIpc({ type: 'window_toggle_maximize' }));
  document.getElementById('winCloseBtn').addEventListener('click', () => sendIpc({ type: 'window_close' }));

  window.__onWindowState = ({ maximized }) => {
    const icon = document.getElementById('winMaxIcon');
    icon.innerHTML = maximized
      ? '<rect x="3" y="1.5" width="7.5" height="7.5" fill="none" stroke="currentColor" stroke-width="1.3"/><path d="M1.5 4 V10.5 H8" fill="none" stroke="currentColor" stroke-width="1.3"/>'
      : '<rect x="1.5" y="1.5" width="9" height="9" fill="none" stroke="currentColor" stroke-width="1.35"/>';
  };

  /* ---- Navigation & Sidebar ---- */
  function setView(view) {
    state.view = view;
    document.querySelectorAll('.view').forEach((v) => v.classList.add('hidden'));
    const target = document.getElementById('view-' + view);
    if (target) target.classList.remove('hidden');
    document.querySelectorAll('.top-tab').forEach((b) => {
      b.dataset.active = String(b.dataset.view === view);
    });
    document.getElementById('profilePopover').classList.add('hidden');
  }

  document.querySelectorAll('.top-tab').forEach((b) => {
    b.addEventListener('click', () => setView(b.dataset.view));
  });
  document.getElementById('brandBtn').addEventListener('click', () => setView('games'));

  document.getElementById('collapseSidebarBtn').addEventListener('click', () => {
    const sb = document.getElementById('sidebar');
    sb.dataset.collapsed = String(sb.dataset.collapsed !== 'true');
  });

  const popover = document.getElementById('profilePopover');
  document.getElementById('avatarBtn').addEventListener('click', (e) => {
    e.stopPropagation();
    popover.classList.toggle('hidden');
  });
  document.addEventListener('click', (e) => {
    if (!popover.classList.contains('hidden') && !e.target.closest('#profilePopover, #avatarBtn')) {
      popover.classList.add('hidden');
    }
  });

  document.querySelectorAll('[data-folder]').forEach((btn) => {
    btn.addEventListener('click', () => sendIpc({ type: 'open_folder', target: btn.dataset.folder }));
  });

  document.querySelectorAll('.s-tab').forEach((btn) => {
    btn.addEventListener('click', () => {
      document.querySelectorAll('.s-tab').forEach((t) => (t.dataset.active = String(t === btn)));
      document.querySelectorAll('.s-pane').forEach((p) => p.classList.add('hidden'));
      document.getElementById('stab-' + btn.dataset.stab).classList.remove('hidden');
    });
  });

  /* ---- Library Profile Switching ---- */
  function applyProfile(key, notify) {
    const p = PROFILES[key];
    if (!p) return;
    state.profile = key;
    state.console = p.console;
    state.outputRes = p.outputRes ?? '';
    state.xRes = p.xRes;
    state.dlss = p.dlss;
    state.fgMult = p.fgMult;
    state.fgType = p.fgType;
    state.fps = p.fps;
    state.texDim = p.texDim;
    state.thinThreads = p.thinThreads;
    state.upq = p.upq;
    state.toggles.waterLight.on = p.waterLight;
    state.toggles.rtBvh.on = p.rtBvh;
    state.toggles.aliasRt.on = p.aliasRt;
    state.toggles.cardWinLate.on = p.cardWinLate;
    syncAll();
    if (notify) {
      sendIpc({ type: 'save_config', config: exportConfigPayload(), bindings: null });
      showToast(`Profile activated: ${p.name}`);
    }
  }

  document.querySelectorAll('.lib-item').forEach((item) => {
    item.addEventListener('click', () => {
      setView('games');
    });
  });

  /* ---- Showcase Carousel ---- */
  const BASE_SLIDE_COUNT = state.slides.length;
  let slideHoverPaused = false;
  let slideAutoTimer = null;

  function resetSlideTimer() {
    clearInterval(slideAutoTimer);
    slideAutoTimer = setInterval(() => {
      if (state.view === 'games' && !slideHoverPaused && state.slides.length > 1) {
        state.slideIdx = (state.slideIdx + 1) % state.slides.length;
        renderSlide();
      }
    }, 8000);
  }

  function renderSlide() {
    const s = state.slides[state.slideIdx];
    document.getElementById('showcaseTag').textContent = s.tag;
    document.getElementById('showcaseCaption').textContent = s.caption;
    const footer = document.getElementById('showcaseFooter');
    if (footer) footer.title = s.targetView ? 'Click to open Benchmarks' : 'Click for next artwork';
    const img = document.getElementById('showcaseImg');
    const tel = document.getElementById('showcaseTelemetry');
    if (s.telemetry) {
      img.classList.add('hidden');
      tel.classList.remove('hidden');
    } else {
      tel.classList.add('hidden');
      img.classList.remove('hidden');
      img.src = s.img;
    }
    const dots = document.getElementById('showcaseDots');
    dots.innerHTML = '';
    state.slides.forEach((_, idx) => {
      const d = document.createElement('button');
      d.className = 's-dot';
      d.dataset.active = String(idx === state.slideIdx);
      d.addEventListener('click', (e) => {
        e.stopPropagation();
        state.slideIdx = idx;
        renderSlide();
        resetSlideTimer();
      });
      dots.appendChild(d);
    });
  }

  const showcaseCard = document.querySelector('.showcase-card');
  if (showcaseCard) {
    showcaseCard.addEventListener('mouseenter', () => { slideHoverPaused = true; });
    showcaseCard.addEventListener('mouseleave', () => { slideHoverPaused = false; });
  }

  document.getElementById('slidePrev').addEventListener('click', (e) => {
    e.stopPropagation();
    state.slideIdx = (state.slideIdx - 1 + state.slides.length) % state.slides.length;
    renderSlide();
    resetSlideTimer();
  });
  document.getElementById('slideNext').addEventListener('click', (e) => {
    e.stopPropagation();
    state.slideIdx = (state.slideIdx + 1) % state.slides.length;
    renderSlide();
    resetSlideTimer();
  });
  document.getElementById('showcaseFooter').addEventListener('click', () => {
    const s = state.slides[state.slideIdx];
    if (s.targetView) {
      setView(s.targetView);
    } else {
      state.slideIdx = (state.slideIdx + 1) % state.slides.length;
      renderSlide();
      resetSlideTimer();
    }
  });
  resetSlideTimer();

  /* ---- Dynamic Toggle & Bindings Renderers ---- */
  let autoSaveTimer = null;
  function scheduleAutoSave() {
    if (!state.hydrated) return;
    clearTimeout(autoSaveTimer);
    autoSaveTimer = setTimeout(() => {
      sendIpc({
        type: 'save_config',
        config: exportConfigPayload(),
        bindings: null
      });
    }, 400);
  }

  function buildSettingsRows(group, containerId) {
    const wrap = document.getElementById(containerId);
    wrap.innerHTML = '';
    Object.entries(state.toggles)
      .filter(([, t]) => t.group === group)
      .forEach(([, t]) => {
        const row = document.createElement('div');
        row.className = 's-row';
        row.innerHTML = `
          <div class="s-info">
            <div class="s-label">
              <span>${t.label}</span>
              ${t.shader ? '<span class="s-chip">SHADER KEY</span>' : ''}
            </div>
            <div class="s-desc">${t.desc}</div>
          </div>
          <button type="button" class="toggle-switch" data-on="${t.on}"><span></span></button>
        `;
        row.querySelector('.toggle-switch').addEventListener('click', () => {
          t.on = !t.on;
          state.profile = 'custom';
          syncAll();
          scheduleAutoSave();
        });
        wrap.appendChild(row);
      });
  }

  function buildEngineGrid() {
    const wrap = document.getElementById('engineToggleGrid');
    if (!wrap) return;
    wrap.innerHTML = '';
    Object.entries(state.toggles)
      .filter(([, t]) => t.group === 'engine')
      .forEach(([, t]) => {
        const tile = document.createElement('button');
        tile.type = 'button';
        tile.className = 'toggle-tile';
        tile.innerHTML = `
          <div>
            <div class="tile-label">${t.label}</div>
            <div class="tile-desc">${t.desc}</div>
          </div>
          <span class="toggle-switch" data-on="${t.on}"><span></span></span>
        `;
        tile.addEventListener('click', () => {
          t.on = !t.on;
          state.profile = 'custom';
          syncAll();
          scheduleAutoSave();
        });
        wrap.appendChild(tile);
      });
  }

  function renderBindingsTable() {
    const wrap = document.getElementById('bindTable');
    wrap.innerHTML = '';
    state.bindings.entries.forEach((entry) => {
      const row = document.createElement('div');
      row.className = 'bind-row';
      const label = document.createElement('span');
      label.textContent = entry.label;
      const input = document.createElement('input');
      input.type = 'text';
      input.className = 'bind-input';
      input.value = entry.value;
      input.spellcheck = false;
      input.addEventListener('input', (e) => {
        entry.value = e.target.value;
      });
      row.appendChild(label);
      row.appendChild(input);
      wrap.appendChild(row);
    });
  }

  function renderSaveBackups(saves) {
    const wrap = document.getElementById('saveBackupList');
    wrap.innerHTML = '';
    const list = saves && Array.isArray(saves.backups) ? saves.backups : [];
    if (list.length === 0) {
      wrap.innerHTML = '<div class="save-empty">No save ZIP backups yet. Click <strong>Export Save ZIP</strong> to create your first backup.</div>';
      return;
    }
    list.forEach((item) => {
      const row = document.createElement('div');
      row.className = 'save-row';

      const meta = document.createElement('div');
      meta.className = 'save-meta';
      const nm = document.createElement('span');
      nm.className = 'save-name mono';
      nm.textContent = item.name;
      const sz = document.createElement('span');
      sz.className = 'save-size';
      sz.textContent = item.sizeKb >= 1024
        ? `${(item.sizeKb / 1024).toFixed(2)} MB`
        : `${item.sizeKb} KB`;
      meta.appendChild(nm);
      meta.appendChild(sz);

      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'ghost-btn';
      btn.textContent = 'Restore';
      let armed = false;
      let armTimer = null;
      btn.addEventListener('click', () => {
        if (!armed) {
          armed = true;
          btn.textContent = 'Confirm?';
          btn.classList.add('accent-btn');
          armTimer = setTimeout(() => {
            armed = false;
            btn.textContent = 'Restore';
            btn.classList.remove('accent-btn');
          }, 3500);
        } else {
          clearTimeout(armTimer);
          armed = false;
          btn.textContent = 'Restoring...';
          btn.disabled = true;
          sendIpc({ type: 'restore_save', name: item.name });
        }
      });

      row.appendChild(meta);
      row.appendChild(btn);
      wrap.appendChild(row);
    });
  }

  document.querySelectorAll('.toggle-switch[data-toggle]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const k = btn.dataset.toggle;
      state.toggles[k].on = !state.toggles[k].on;
      btn.dataset.on = String(state.toggles[k].on);
      if (k === 'mfgUnlocker') {
        if (state.toggles[k].on) {
          if (!sdkUi.mfg.installed) {
            showToast('Install MFG Unlocker in Settings → Saves & SDKs first, then pick DLSS FG.', true);
          } else if (state.fgType === 'fsr') {
            state.fgType = 'dlss';
            showToast('MFG Unlocker enabled · switched FG backend to NVIDIA DLSS.');
          }
        } else if (state.fgType === 'dlss') {
          state.fgType = 'fsr';
          if (Number(state.fgMult) > 2) state.fgMult = '2';
          showToast('MFG Unlocker disabled · switched FG backend back to AMD FSR 3 (2×).');
        }
      }
      state.profile = 'custom';
      syncAll();
      scheduleAutoSave();
    });
  });

  const selectMap = {
    optConsole: 'console',
    optOutputRes: 'outputRes',
    optXRes: 'xRes',
    optDlss: 'dlss',
    optDlssPreset: 'dlssPreset',
    optFgMult: 'fgMult',
    optFgType: 'fgType',
    optFps: 'fps',
    optTexDim: 'texDim',
    optThinThreads: 'thinThreads',
    optUpq: 'upq',
    optRelay: 'relay',
    optCardSteps: 'cardSteps',
    optIndirectBatch: 'indirectBatch',
    optCardMinKb: 'cardMinKb',
    optAmbient: 'ambient',
    optAmbientAir: 'ambientAir',
    optPrompts: 'prompts'
  };
  Object.entries(selectMap).forEach(([id, field]) => {
    const sel = document.getElementById(id);
    if (!sel) return;
    sel.addEventListener('change', (e) => {
      state[field] = e.target.value;
      if (field === 'outputRes' && state.outputRes === '1280x720' && state.dlss === 'ultraperformance') {
        state.dlss = 'quality';
        showToast('Switched DLSS to Quality (853×480 → 720p) to avoid blurry 240p glitches.');
      }
      if (field === 'dlss' && state.dlss === 'ultraperformance' && state.console === 'series-s' && state.outputRes === '1280x720') {
        showToast('Warning: 720p + Ultra Perf renders at 426×240 (very blurry). Prefer Quality/Balanced at 720p.', true);
      }
      if (field === 'fgMult' && Number(state.fgMult) > 2 && state.fgType === 'fsr') {
        state.fgType = 'dlss';
        showToast(
          sdkUi.mfg.installed
            ? `Switched FG backend to DLSS for ${state.fgMult}X (enable MFG Unlocker on RTX 3050).`
            : `FSR 3 max is 2X · switched to DLSS FG. Install MFG Unlocker in Saves & SDKs for ${state.fgMult}X.`,
          !sdkUi.mfg.installed
        );
      }
      state.profile = 'custom';
      syncAll();
      scheduleAutoSave();
    });
  });

  document.getElementById('sensRange').addEventListener('input', (e) => {
    state.bindings.sensitivity = Number(e.target.value);
    document.getElementById('sensReadout').textContent = state.bindings.sensitivity.toFixed(3);
  });

  /* ---- Live VRAM & Config Sync ---- */
  function estimateVram() {
    let texMb = state.texDim === '256'
      ? 1850
      : (state.texDim === '512' ? 2350 : (state.texDim === '1024' ? 2900 : 3550));
    let rtMb = state.toggles.aliasRt.on ? 1050 : 1335;
    if (state.console === 'series-x') rtMb += state.xRes === '4k' ? 680 : 280;
    if (state.console === 'series-s' && state.outputRes === '1280x720') rtMb -= 260;
    if (state.console === 'series-s' && state.outputRes === '1664x936') rtMb -= 120;
    if (state.dlss === 'dlaa') rtMb += 180;
    if (state.toggles.rtBvh.on) rtMb += 420;
    if (state.fgMult !== '0') rtMb += 240;
    let bufMb = 820 + (state.toggles.cardWinLate.on ? 96 : 0) + (state.upq !== '0' ? 32 : 0);
    const total = texMb + rtMb + bufMb;
    const budget = state.vramBudgetMb;
    const pct = Math.round((total / budget) * 100);

    let baseFps = 10.5;
    if (state.console === 'series-s' && state.outputRes === '1280x720') baseFps += 3.8;
    if (state.console === 'series-s' && state.outputRes === '1664x936') baseFps += 1.8;
    if (state.dlss === 'ultraperformance') baseFps += 2.2;
    if (state.dlss === 'balanced') baseFps -= 1.0;
    if (state.dlss === 'quality') baseFps -= 1.9;
    if (state.dlss === 'dlaa' || state.dlss === 'off') baseFps -= 3.2;
    if (state.texDim === '256') baseFps += 0.9;
    if (state.toggles.waterLight.on) baseFps -= 0.7;
    if (state.toggles.rtBvh.on) baseFps -= 3.5;
    if (state.upq === '1') baseFps -= 0.9;
    if (total > budget) baseFps -= 2.5;
    baseFps = Math.max(4.5, baseFps);
    return { texMb, rtMb, bufMb, total, budget, pct, baseFps };
  }

  function syncAll() {
    Object.entries(selectMap).forEach(([id, field]) => {
      const sel = document.getElementById(id);
      if (sel) sel.value = state[field];
    });
    document.querySelectorAll('.toggle-switch[data-toggle]').forEach((btn) => {
      const k = btn.dataset.toggle;
      if (state.toggles[k]) btn.dataset.on = String(state.toggles[k].on);
    });
    document.querySelectorAll('.lib-item').forEach((el) => {
      el.dataset.active = String(el.dataset.profile === state.profile);
    });
    document.getElementById('seriesSOutputRow').classList.toggle('hidden', state.console !== 'series-s');
    document.getElementById('seriesXResRow').classList.toggle('hidden', state.console !== 'series-x');

    // Keep DLSS dropdown internal-resolution labels accurate for active output size
    const dlssSel = document.getElementById('optDlss');
    if (dlssSel) {
      const [outW, outH] = state.console === 'series-x'
        ? (state.xRes === '4k' ? [3840, 2160] : [2560, 1440])
        : (state.outputRes === '1280x720'
          ? [1280, 720]
          : (state.outputRes === '1664x936' ? [1664, 936] : [1920, 1080]));
      const fmt = (s) => `${Math.floor(outW * s)}×${Math.floor(outH * s)} → ${outH}p`;
      const labels = {
        ultraperformance: `Ultra Performance (1/3 · ${fmt(1 / 3)})`,
        performance: `Performance (1/2 · ${fmt(0.5)})`,
        balanced: `Balanced (0.58× · ${fmt(0.58)})`,
        quality: `Quality (2/3 · ${fmt(2 / 3)})`,
        dlaa: `DLAA (Native ${outW}×${outH})`,
        off: 'Off (Title TAAU 720p)'
      };
      Array.from(dlssSel.options).forEach((opt) => {
        if (labels[opt.value]) opt.textContent = labels[opt.value];
      });
    }

    buildSettingsRows('controls', 'controlsRows');
    buildSettingsRows('lighting', 'lightingRows');
    buildSettingsRows('overlay', 'overlayRows');
    buildEngineGrid();

    const resLabel = state.console === 'series-x'
      ? (state.xRes === '4k' ? '4K' : state.xRes)
      : (state.outputRes === '1280x720' ? '720p' : (state.outputRes === '1664x936' ? '936p' : '1080p'));
    const dlssLabel = state.dlss === 'ultraperformance'
      ? 'DLSS UltraPerf'
      : (state.dlss === 'off' ? 'No DLSS' : `DLSS ${state.dlss[0].toUpperCase()}${state.dlss.slice(1)}`);
    const fgNum = Number(state.fgMult || '0');
    const fgLabel = fgNum === 0
      ? 'FG Off'
      : (state.fgType === 'fsr'
        ? 'FSR3 2×'
        : `${state.toggles.mfgUnlocker.on ? 'MFG' : 'DLSS'} ${fgNum}×`);
    const texLabel = state.texDim === '0' ? 'Native Tex' : `${state.texDim}px`;
    document.getElementById('heroProfileName').textContent = `${resLabel} · ${dlssLabel} · ${fgLabel} · ${texLabel}`;
    document.getElementById('popF1').textContent = 'Replaced by Launcher';

    const needsWarm = Object.entries(CACHED_SHADER_DEFAULTS).some(([k, v]) => state.toggles[k].on !== v);
    document.getElementById('shaderWarmTag').classList.toggle('hidden', !needsWarm);
    document.getElementById('heroCacheStatus').textContent = needsWarm
      ? '1-Time Shader Warm Needed'
      : `${state.warmedPipelines.toLocaleString()} Shaders Ready`;

    const m = estimateVram();
    const scale = Math.max(m.budget, m.total);
    const tW = Math.round((m.texMb / scale) * 100) + '%';
    const rW = Math.round((m.rtMb / scale) * 100) + '%';
    const bW = Math.min(100, Math.round((m.bufMb / scale) * 100)) + '%';

    ['vSegTex', 'sSegTex'].forEach((id) => { const el = document.getElementById(id); if (el) el.style.width = tW; });
    ['vSegRt', 'sSegRt'].forEach((id) => { const el = document.getElementById(id); if (el) el.style.width = rW; });
    ['vSegBuf', 'sSegBuf'].forEach((id) => { const el = document.getElementById(id); if (el) el.style.width = bW; });

    const vStr = `${m.total.toLocaleString()} / ${m.budget.toLocaleString()} MiB`;
    ['engVramText', 'setVramText'].forEach((id) => {
      const el = document.getElementById(id);
      if (el) el.textContent = vStr;
    });

    ['engVramPill', 'setVramPill'].forEach((id) => {
      const pill = document.getElementById(id);
      if (!pill) return;
      if (m.pct <= 92) {
        pill.textContent = `Safe (${m.pct}%)`;
        pill.className = 'status-pill ok';
      } else if (m.pct <= 99) {
        pill.textContent = `Tight (${m.pct}%)`;
        pill.className = 'status-pill warn';
      } else {
        pill.textContent = `PCIe Spill (${m.pct}%)`;
        pill.className = 'status-pill err';
      }
    });
    const fgMultNum = Number(state.fgMult || '0');
    const effMult = state.fgType === 'fsr' ? Math.min(fgMultNum, 2) : fgMultNum;
    const fpsEl = document.getElementById('engFpsEst');
    if (fpsEl) {
      fpsEl.textContent =
        effMult === 0 ? `~${m.baseFps.toFixed(1)} FPS` : `~${Math.round(m.baseFps * effMult)} FG FPS (${effMult}×)`;
    }

    const envEl = document.getElementById('envPreview');
    if (envEl) envEl.textContent = [
      `VICTORY_FULLSCREEN=1  VICTORY_F1_MENU=0  VICTORY_SPLASH_IMAGE=intro-banner.jpg`,
      `VICTORY_MENU_CONSOLE=${state.console}  VICTORY_OUTPUT=${state.console === 'series-s' ? (state.outputRes || '1920x1080') : state.xRes}  VICTORY_DLSS=${state.dlss === 'off' ? '0' : '1'} (${state.dlss}${state.dlssPreset ? ' · preset ' + state.dlssPreset : ''})`,
      `VICTORY_MENU_FRAMEGEN=${state.fgMult}  VICTORY_MENU_FG_TYPE=${state.fgType}  VICTORY_MFG_UNLOCKER=${state.toggles.mfgUnlocker.on ? '1' : '0'}  VICTORY_MENU_FPS=${state.fps}`,
      `VICTORY_TEXTURE_MAX_DIM=${state.texDim}  VICTORY_ALIAS_TARGETS=${state.toggles.aliasRt.on ? '1' : '0'}  VICTORY_HEAP_HOOKS=${state.toggles.heapHooks.on ? '1' : '0'}`,
      `VICTORY_THIN=${state.thinThreads === '0' ? '0' : '1'}  VICTORY_THIN_THREADS=${state.thinThreads}  VICTORY_UPLOAD_QUEUE=${state.upq}  VICTORY_RELAY=${state.relay}`,
      `VICTORY_CARD_STEPS=${state.cardSteps}  VICTORY_INDIRECT_BATCH=${state.indirectBatch}  VICTORY_CARD_BUFFERS_MIN_KB=${state.cardMinKb}  VICTORY_CARD_METER=${state.toggles.cardMeter.on ? '1' : '0'}`,
      `VICTORY_NAN_SCRUB=${state.toggles.nanScrub.on ? '1' : '0'}  VICTORY_MESH_LINK=${state.toggles.meshLink.on ? '1' : '0'}  VICTORY_WATER_LIGHT=${state.toggles.waterLight.on ? '1' : '0'}  VICTORY_BVH_BUILDER=${state.toggles.rtBvh.on ? '1' : '0'}`,
      `VICTORY_MNK=${state.toggles.mnk.on ? '1' : '0'}  VICTORY_PROMPTS=${state.prompts || 'auto'}  VICTORY_PANEL=${state.toggles.f3Panel.on ? '1' : '0'}  VICTORY_FPS_LINE=${state.toggles.fpsHud.on ? '1' : '0'}`
    ].join('\n');
  }

  /* ---- Real Phase 2 & 3 Launch Actions ---- */
  function startLaunch(warmOnly, preloadAll) {
    if (state.launchPhase === 'warming' || state.launchPhase === 'launching' || state.launchPhase === 'running') {
      return;
    }
    if (!state.gameExe) {
      showToast('Select game_scarlett_master.exe first in Settings → General.', true);
      setView('settings');
      return;
    }
    setView('games');
    updatePlayUi({
      phase: warmOnly || preloadAll ? 'warming' : 'launching',
      percent: 5,
      message: preloadAll
        ? 'Starting full shader preload...'
        : warmOnly
          ? 'Starting shader warm...'
          : 'Saving profile & starting engine...',
      detail: ''
    });
    sendIpc({
      type: 'launch_game',
      config: exportConfigPayload(),
      bindings: state.bindings,
      warm_only: Boolean(warmOnly),
      preload_all: Boolean(preloadAll)
    });
  }

  function updatePlayUi(ev) {
    state.launchPhase = ev.phase || 'idle';
    const btn = document.getElementById('playBtn');
    const txt = document.getElementById('playBtnText');
    const box = document.getElementById('playFeedback');
    const fbTxt = document.getElementById('playFeedbackText');
    const fbPct = document.getElementById('playFeedbackPct');
    const bar = document.getElementById('playProgressBar');
    const det = document.getElementById('playFeedbackDetail');
    const cancelBtn = document.getElementById('cancelLaunchBtn');
    const badge = document.getElementById('popStatusBadge');

    const busy = ev.phase === 'warming' || ev.phase === 'launching';
    const running = ev.phase === 'running';

    btn.dataset.busy = String(busy);
    btn.dataset.running = String(running);
    btn.disabled = busy || running;

    if (ev.phase === 'warming') {
      txt.textContent = 'WARMING...';
      badge.textContent = 'WARMING';
      cancelBtn.textContent = 'Cancel';
      cancelBtn.classList.remove('hidden');
      box.classList.remove('hidden');
    } else if (ev.phase === 'launching') {
      txt.textContent = 'LAUNCHING...';
      badge.textContent = 'LAUNCHING';
      cancelBtn.classList.add('hidden');
      box.classList.remove('hidden');
    } else if (ev.phase === 'running') {
      txt.textContent = 'RUNNING';
      badge.textContent = 'RUNNING';
      cancelBtn.textContent = 'Stop';
      cancelBtn.classList.toggle('hidden', Boolean(ev.shouldCloseLauncher));
      box.classList.remove('hidden');
    } else {
      txt.textContent = 'PLAY';
      badge.textContent = 'READY';
      cancelBtn.classList.add('hidden');
      if (ev.phase === 'error') {
        showToast(ev.message, true);
        box.classList.add('hidden');
      } else if (ev.phase === 'exited' || ev.phase === 'cancelled' || ev.phase === 'idle') {
        if (ev.message) showToast(ev.message, false);
        setTimeout(() => {
          if (state.launchPhase === 'idle' || state.launchPhase === 'exited' || state.launchPhase === 'cancelled') {
            box.classList.add('hidden');
          }
        }, 2400);
      }
    }

    fbTxt.textContent = ev.message || '';
    fbPct.textContent = `${ev.percent ?? 0}%`;
    bar.style.width = `${ev.percent ?? 0}%`;
    det.textContent = ev.detail || '';
  }

  window.__onLaunchStatus = (ev) => {
    if (ev) updatePlayUi(ev);
  };

  document.getElementById('playBtn').addEventListener('click', () => startLaunch(false, false));
  document.getElementById('warmNowBtn').addEventListener('click', () => startLaunch(true, false));
  document.getElementById('preloadAllBtn').addEventListener('click', () => startLaunch(false, true));
  document.getElementById('cancelLaunchBtn').addEventListener('click', () => {
    sendIpc({ type: 'cancel_launch' });
  });

  document.getElementById('saveSettingsBtn').addEventListener('click', () => {
    sendIpc({
      type: 'save_config',
      config: exportConfigPayload(),
      bindings: state.bindings
    });
  });
  document.getElementById('resetSettingsBtn').addEventListener('click', () => {
    applyProfile('maxfps', true);
  });
  document.getElementById('browseExeBtn').addEventListener('click', () => {
    sendIpc({ type: 'pick_game_exe' });
  });
  document.getElementById('exportSaveBtn').addEventListener('click', () => {
    sendIpc({ type: 'export_save' });
  });
  document.getElementById('refreshBenchBtn').addEventListener('click', () => {
    sendIpc({ type: 'request_bootstrap' });
    showToast('Refreshed local telemetry logs');
  });

  window.__onActionReply = (reply) => {
    if (reply && reply.message) showToast(reply.message, reply.ok === false);
  };

  const sdkUi = {
    dlss: { cap: 'Dlss', busy: false, installed: false, hideTimer: null },
    fsr: { cap: 'Fsr', busy: false, installed: false, hideTimer: null },
    mfg: { cap: 'Mfg', busy: false, installed: false, hideTimer: null }
  };

  function syncSdkCard(target, status, fallbackInstalled) {
    const meta = sdkUi[target];
    if (!meta) return;
    const cap = meta.cap;
    const installed = status ? Boolean(status.installed) : Boolean(fallbackInstalled);
    meta.installed = installed;

    const pill = document.getElementById(`sdk${cap}Pill`);
    const btn = document.getElementById(`install${cap}Btn`);
    const ver = document.getElementById(`sdk${cap}Ver`);
    if (ver && status && status.versionHint) {
      ver.textContent = status.versionHint;
    }
    if (pill) {
      if (installed && status) {
        pill.textContent = `Installed (${status.dllCount}/${status.dllExpected} · ${status.totalMb.toFixed(1)} MB)`;
      } else if (status && status.dllCount > 0) {
        pill.textContent = `Partial (${status.dllCount}/${status.dllExpected})`;
      } else {
        pill.textContent = installed ? 'Installed' : 'Not Installed';
      }
      pill.className = installed ? 'status-pill ok' : 'status-pill warn';
    }
    if (btn && !meta.busy) {
      btn.disabled = false;
      btn.textContent = installed ? 'Update / Re-verify' : 'Install SDK';
    }
  }

  document.querySelectorAll('[data-sdk]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const target = btn.dataset.sdk;
      const meta = sdkUi[target];
      if (!meta || meta.busy) return;
      if (meta.hideTimer) {
        clearTimeout(meta.hideTimer);
        meta.hideTimer = null;
      }
      meta.busy = true;
      btn.disabled = true;
      btn.textContent = 'Installing...';

      const cap = meta.cap;
      const prog = document.getElementById(`sdk${cap}Prog`);
      const bar = document.getElementById(`sdk${cap}ProgBar`);
      const msg = document.getElementById(`sdk${cap}ProgMsg`);
      const pct = document.getElementById(`sdk${cap}ProgPct`);
      const det = document.getElementById(`sdk${cap}ProgDet`);
      if (prog) prog.classList.remove('hidden');
      if (bar) {
        bar.classList.remove('is-done', 'is-err');
        bar.style.width = '4%';
      }
      if (msg) msg.textContent = `Starting ${target.toUpperCase()} installer...`;
      if (pct) pct.textContent = '4%';
      if (det) det.textContent = 'Preparing background PowerShell downloader';

      sendIpc({ type: 'install_sdk', target, force: meta.installed });
    });
  });

  window.__onSdkProgress = (ev) => {
    if (!ev || !sdkUi[ev.target]) return;
    const meta = sdkUi[ev.target];
    const cap = meta.cap;
    const prog = document.getElementById(`sdk${cap}Prog`);
    const bar = document.getElementById(`sdk${cap}ProgBar`);
    const msg = document.getElementById(`sdk${cap}ProgMsg`);
    const pct = document.getElementById(`sdk${cap}ProgPct`);
    const det = document.getElementById(`sdk${cap}ProgDet`);
    const btn = document.getElementById(`install${cap}Btn`);

    if (prog) prog.classList.remove('hidden');
    if (msg) msg.textContent = ev.message || '';
    if (pct) pct.textContent = `${ev.percent ?? 0}%`;
    if (det) det.textContent = ev.detail || '';
    if (bar) {
      bar.classList.toggle('is-done', ev.phase === 'done');
      bar.classList.toggle('is-err', ev.phase === 'error');
      bar.style.width = `${ev.percent ?? 0}%`;
    }

    if (ev.phase === 'done' || ev.phase === 'error') {
      meta.busy = false;
      if (btn) {
        btn.disabled = false;
        btn.textContent = meta.installed ? 'Update / Re-verify' : 'Install SDK';
      }
      if (ev.phase === 'done') {
        showToast(ev.message || 'SDK installed cleanly');
        meta.hideTimer = setTimeout(() => {
          if (!meta.busy && prog) prog.classList.add('hidden');
        }, 3500);
      } else {
        showToast(ev.detail || ev.message || 'SDK download failed', true);
      }
    }
  };

  /* ---- Real Rust Telemetry & Config Hydration ---- */
  window.__onLauncherData = (data) => {
    if (!data) return;
    state.vramBudgetMb = data.vramBudgetMb || 5144;
    state.warmedPipelines = data.warmedPipelines || 3508;
    if (data.gameExePath) state.gameExe = data.gameExePath;

    if (!state.hydrated && data.config) {
      applyConfigFromHost(data.config);
      state.hydrated = true;
    }
    if (data.bindings) {
      state.bindings = {
        sensitivity: Number(data.bindings.sensitivity || 0.135),
        entries: Array.isArray(data.bindings.entries) ? data.bindings.entries : []
      };
      document.getElementById('sensRange').value = state.bindings.sensitivity;
      document.getElementById('sensReadout').textContent = state.bindings.sensitivity.toFixed(3);
      renderBindingsTable();
    }

    document.getElementById('popGpu').textContent = data.gpuName || 'NVIDIA GeForce RTX 3050';
    document.getElementById('popMem').textContent = `${Math.round((data.vramTotalMb || 6002) / 1000)} GB · ${data.ramTotalGb || 16} GB RAM`;
    document.getElementById('popDlss').textContent = data.dlssInstalled ? 'Installed ✓' : 'Missing';
    document.getElementById('popDlss').className = data.dlssInstalled ? 'ok' : 'warn';
    document.getElementById('popFsr').textContent = data.fsrFgInstalled ? 'Installed ✓' : 'Missing';
    document.getElementById('popFsr').className = data.fsrFgInstalled ? 'ok' : 'warn';
    document.getElementById('popCache').textContent = data.cacheReady
      ? `${state.warmedPipelines.toLocaleString()} Warmed`
      : 'Needs First Warm';
    if (state.launchPhase === 'idle') {
      document.getElementById('popStatusBadge').textContent = data.victoryExeFound ? 'READY' : 'NO ENGINE';
    }

    syncSdkCard('dlss', data.dlssStatus, data.dlssInstalled);
    syncSdkCard('fsr', data.fsrStatus, data.fsrFgInstalled);
    syncSdkCard('mfg', data.mfgStatus, data.mfgInstalled);

    if (data.gameExePath) document.getElementById('setExePath').textContent = data.gameExePath;

    renderSaveBackups(data.saves);

    if (Array.isArray(data.extraBanners) && data.extraBanners.length > 0) {
      const baseSlides = state.slides.slice(0, BASE_SLIDE_COUNT);
      data.extraBanners.forEach((file) => {
        baseSlides.push({
          tag: 'C U S T O M   G A L L E R Y',
          img: 'assets/' + encodeURIComponent(file),
          caption: `Custom Artwork · ${file}`,
          targetView: null,
          telemetry: false
        });
      });
      state.slides = baseSlides;
      renderSlide();
    }

    const runs = Array.isArray(data.recentRuns) ? data.recentRuns : [];
    const tbody = document.getElementById('benchRows');
    if (runs.length === 0) {
      tbody.innerHTML = '<tr><td colspan="7" class="empty-cell">No rtx3050-*.frames.csv playtest logs found yet.</td></tr>';
    } else {
      const latest = runs[0];
      const medFps = latest.mediumP50Ms > 0 ? (1000 / latest.mediumP50Ms) : 0;

      document.getElementById('stRunTitle').textContent = `Run ${latest.id} · ${latest.label}`;
      document.getElementById('stMedFps').textContent = `${latest.mediumP50Ms.toFixed(1)} ms`;
      document.getElementById('stMedSub').textContent = `${medFps.toFixed(1)} base / ~${Math.round(medFps * 2)} FG`;
      document.getElementById('stVram').textContent = `${latest.vramPeakMib.toLocaleString()} MiB`;
      document.getElementById('stErrors').textContent = `${latest.errors} Errors`;
      document.getElementById('stFrames').textContent = `${latest.worldFrames.toLocaleString()} world frames`;

      const bestMed = runs.reduce((best, r) => (r.mediumP50Ms > 0 && r.mediumP50Ms < best.mediumP50Ms ? r : best), latest);
      const bestMedFps = bestMed.mediumP50Ms > 0 ? (1000 / bestMed.mediumP50Ms) : 0;
      document.getElementById('kpiMed').textContent = `${bestMed.mediumP50Ms.toFixed(1)} ms`;
      document.getElementById('kpiMedSub').textContent = `${bestMedFps.toFixed(1)} base / ~${Math.round(bestMedFps * 2)} FG (Run ${bestMed.id})`;
      document.getElementById('kpiHeavy').textContent = latest.heavyP50Ms > 0 ? `${latest.heavyP50Ms.toFixed(1)} ms` : '—';
      document.getElementById('kpiVram').textContent = `${latest.vramPeakMib.toLocaleString()} MiB`;
      document.getElementById('kpiVramSub').textContent = `vs ${state.vramBudgetMb.toLocaleString()} MiB DXGI budget`;
      document.getElementById('kpiErr').textContent = String(latest.errors);

      tbody.innerHTML = runs.map((r) => {
        const mf = r.mediumP50Ms > 0 ? `${(1000 / r.mediumP50Ms).toFixed(1)} / ~${Math.round((1000 / r.mediumP50Ms) * 2)}` : '—';
        const hf = r.heavyP50Ms > 0 ? `${r.heavyP50Ms.toFixed(1)} ms` : '—';
        return `
          <tr class="${r.isLatest ? 'latest-row' : ''}">
            <td class="mono">${r.id}${r.isLatest ? ' ★' : ''}</td>
            <td>${r.label}</td>
            <td class="num">${r.worldFrames.toLocaleString()}</td>
            <td class="num ${r.isLatest ? 'ok' : ''}">${r.mediumP50Ms.toFixed(1)} ms (${mf})</td>
            <td class="num">${hf}</td>
            <td class="num cyan">${r.vramPeakMib.toLocaleString()} MiB</td>
            <td class="num ${r.errors === 0 ? 'ok' : 'warn'}">${r.errors}</td>
          </tr>
        `;
      }).join('');
    }
    syncAll();
  };

  /* ---- Keyboard Shortcuts ---- */
  document.addEventListener('keydown', (e) => {
    if (document.activeElement && document.activeElement.tagName === 'INPUT') return;
    if (e.key === 'Escape') {
      if (!popover.classList.contains('hidden')) {
        popover.classList.add('hidden');
      } else if (state.view !== 'games') {
        setView('games');
      }
    } else if (state.view === 'games' && e.key === 'ArrowLeft') {
      state.slideIdx = (state.slideIdx - 1 + state.slides.length) % state.slides.length;
      renderSlide();
    } else if (state.view === 'games' && e.key === 'ArrowRight') {
      state.slideIdx = (state.slideIdx + 1) % state.slides.length;
      renderSlide();
    }
  });

  renderSlide();
  syncAll();
  sendIpc({ type: 'ui_ready' });
})();
