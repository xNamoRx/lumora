// Setup wizard: describe any PC's lighting with yes/no questions and live previews.
(function () {
  const $ = id => document.getElementById(id);
  const api = () => window.pywebview && window.pywebview.api;
  const sleep = ms => new Promise(r => setTimeout(r, ms));
  const I = window.RGBI18N || { html: () => null };
  const PROBE = 300;
  const TYPES = { fan: 'Вентилятор (кільце)', strip: 'Стрічка / підсвітка корпусу', cable: 'Кабель з підсвіткою', other: 'Інше' };
  const STEPS = ['Пристрої', 'Роз\'єми ARGB', 'Частини', 'Висота', 'Готово'];
  let W = null;      // wizard state
  let busy = false;

  const esc = s => String(s).replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
  const kindLabel = (d) => d.kind === 'dram' ? "Оперативна пам'ять" : d.kind === 'gpu' ? 'Відеокарта' : d.name;

  // ------------------------------------------------------------------ engine helpers
  async function pattern(p) { await api().test_pattern(p || {}); }
  function light(entry, ranges) {   // ranges: [[start,end,color]]
    const p = {}; p[entry.dev] = ranges.map(([a, b, c]) => ({ zone: entry.zone || '', start: a, end: b, color: c || '#ffffff' }));
    return pattern(p);
  }
  async function waitZone(dev, zone, want) {
    for (let i = 0; i < 40; i++) {
      await sleep(500);
      const info = await api().wizard_info();
      const d = (info.devices || []).find(x => x.name === dev);
      const z = d && d.zones.find(x => x.name === zone);
      const st = await api().state();
      if (z && z.leds === want && st.engine === 'running') return true;
    }
    return false;
  }

  // ------------------------------------------------------------------ start
  async function start() {
    const info = await api().wizard_info();
    const S = await api().state();
    const entries = [];
    for (const d of info.devices || []) {
      const multi = d.kind === 'default' && d.zones.length > 1;
      if (!multi) {
        entries.push({ dev: d.name, zone: null, title: kindLabel(d), kind: d.kind, resizable: false, count: d.leds,
          parts: [{ label: kindLabel(d), type: 'other', start: 0, end: d.leds }] });
        continue;
      }
      for (const z of d.zones) {
        const e = { dev: d.name, zone: z.name, title: z.name, kind: d.kind, resizable: z.resizable, count: z.resizable ? null : z.leds,
          known: (S.zone_sizes || {})[z.name], parts: [] };
        if (!z.resizable) e.parts = [{ label: z.name === 'Aura Mainboard' ? 'Підсвітка материнки' : z.name, type: 'other', start: 0, end: z.leds }];
        entries.push(e);
      }
    }
    W = { step: 0, entries, search: null, heights: {} };
    render();
  }

  // ------------------------------------------------------------------ LED count search (yes / no)
  async function search(i) {
    const e = W.entries[i];
    const orig = e.count ?? (e.known != null ? e.known : 0);
    busy = true; W.search = { i, phase: 'prep', orig }; render();
    await api().update({ zone_sizes: { [e.zone]: PROBE } });
    await waitZone(e.dev, e.zone, PROBE);
    W.search = { i, phase: 'any', lo: 0, hi: PROBE, step: 1, orig };
    await light(e, [[0, PROBE]]);
    busy = false; render();
  }
  async function answer(yes) {
    const s = W.search, e = W.entries[s.i];
    busy = true; render();
    if (s.phase === 'any') {
      if (!yes) return finishSearch(0);
      s.phase = 'bin';
    } else {
      if (yes) s.lo = s.mid; else s.hi = s.mid;
      s.step++;
    }
    if (s.hi - s.lo <= 1) return finishSearch(s.hi);
    s.mid = Math.floor((s.lo + s.hi) / 2);
    await light(e, [[s.mid, PROBE]]);
    busy = false; render();
  }
  async function finishSearch(count) {
    const e = W.entries[W.search.i];
    await pattern({});
    W.search = { i: W.search.i, phase: 'save' }; render();
    await api().update({ zone_sizes: { [e.zone]: count } });
    await waitZone(e.dev, e.zone, count);
    e.count = count;
    e.parts = count ? [{ label: 'Частина 1', type: 'fan', start: 0, end: count }] : [];
    W.search = null; busy = false; render();
  }
  async function setManual(i, v) {
    const e = W.entries[i];
    const n = Math.max(0, Math.min(500, parseInt(v) || 0));
    busy = true; render();
    await api().update({ zone_sizes: { [e.zone]: n } });
    await waitZone(e.dev, e.zone, n);
    e.count = n; e.parts = n ? [{ label: 'Частина 1', type: 'fan', start: 0, end: n }] : [];
    busy = false; render();
  }

  // ------------------------------------------------------------------ parts editing
  function showPart(i, j) {
    const e = W.entries[i], p = e.parts[j];
    light(e, [[p.start, p.end, '#ffffff']]);
  }
  function previewSplit(i, j, k) {
    const e = W.entries[i], p = e.parts[j];
    light(e, [[p.start, k, '#00e05a'], [k, p.end, '#ff7a00']]);
  }
  function split(i, j, k) {
    const e = W.entries[i], p = e.parts[j];
    if (k <= p.start || k >= p.end) return;
    e.parts.splice(j + 1, 0, { label: 'Частина ' + (e.parts.length + 1), type: p.type, start: k, end: p.end });
    p.end = k; W.splitting = null; pattern({}); render();
  }
  function splitEven(i, j, n) {
    const e = W.entries[i], p = e.parts[j];
    n = Math.max(2, Math.min(20, n | 0));
    const len = p.end - p.start, out = [];
    for (let q = 0; q < n; q++) {
      const a = p.start + Math.round(len * q / n), b = p.start + Math.round(len * (q + 1) / n);
      out.push({ label: `${p.label} ${q + 1}`, type: p.type, start: a, end: b });
    }
    e.parts.splice(j, 1, ...out); render();
  }
  function merge(i, j) {
    const e = W.entries[i];
    if (j === 0) return;
    e.parts[j - 1].end = e.parts[j].end; e.parts.splice(j, 1); render();
  }

  // ------------------------------------------------------------------ save
  async function save() {
    const parts = [], groups = [], layout = {}, used = new Set();
    const slug = s => s.toLowerCase().replace(/[^a-z0-9а-яіїєґ]+/gi, '_').replace(/^_|_$/g, '') || 'part';
    let hasFans = false, hasStrips = false;
    W.entries.forEach((e, ei) => e.parts.forEach((p, pi) => {
      let id = slug(p.label); while (used.has(id)) id += '_' + pi; used.add(id);
      const wholeDevice = e.zone === null;
      const t = wholeDevice ? (e.kind === 'dram' ? 'ram' : e.kind === 'gpu' ? 'gpu' : 'other') : p.type;
      const grp = t === 'fan' ? 'fans_all' : t === 'strip' ? 'case_all' : id;
      if (t === 'fan') hasFans = true;
      if (t === 'strip') hasStrips = true;
      parts.push({
        id, label: p.label, device: e.dev, zone: e.zone, start: p.start, end: p.end,
        span: t === 'cable' ? 0.2 : t === 'ram' ? 0.15 : 0,
        x: t === 'fan' ? 0.86 : t === 'cable' ? 0.62 : t === 'ram' ? 0.45 : (t === 'strip' || t === 'gpu') ? null : 0.5,
        ring: t === 'fan', strip: t === 'strip' ? 'strip_' + ei : null, group: grp,
      });
      if (grp === id) groups.push({ id, label: p.label });
      layout[id] = W.heights[ei + ':' + pi] ?? (t === 'ram' ? 65 : t === 'gpu' ? 35 : 50);
    }));
    if (hasStrips) groups.unshift({ id: 'case_all', label: 'Стрічки та підсвітка корпусу' });
    if (hasFans) groups.unshift({ id: 'fans_all', label: 'Вентилятори' });
    busy = true; render();
    await pattern({});
    await api().update({ parts, groups, layout });
    busy = false; W = null;
    document.querySelector('#nav button[data-p="effects"]').click();
  }

  // ------------------------------------------------------------------ render
  function stepper() {
    return `<div class="wsteps">${STEPS.map((s, i) => `<div class="${i === W.step ? 'on' : i < W.step ? 'done' : ''}"><b>${i + 1}</b>${s}</div>`).join('')}</div>`;
  }
  function nav(back, next, nextLabel = 'Далі', nextDisabled = false) {
    return `<div class="wnav">${back ? '<button class="btn" data-w="back">← Назад</button>' : '<span></span>'}
      ${next ? `<button class="btn primary" data-w="next" ${nextDisabled || busy ? 'disabled' : ''}>${nextLabel} →</button>` : ''}</div>`;
  }

  function render() {
    const root = $('wiz'); if (!root) return;
    if (!W) {
      const intro = I.html('wizIntro') || `Майстер допоможе описати підсвітку цього ПК: скільки світлодіодів на кожному роз'ємі,
        що саме до них підключено (вентилятори, стрічки, кабелі) і де це стоїть у корпусі. Відповідай кнопками <b>«Так» / «Ні»</b>,
        дивлячись на корпус. Поточні ефекти на час майстра призупиняться.`;
      root.innerHTML = `<div class="card"><h2>Майстер налаштування</h2>
        <p class="hint" style="font-size:14px;line-height:1.6;margin:0 0 16px">${intro}</p>
        <button class="btn primary" data-w="start">Почати</button></div>`;
      return;
    }
    let h = stepper();
    const ent = W.entries;
    if (W.step === 0) {
      h += `<div class="card"><h2>Знайдені пристрої</h2>` + ent.map(e => `<div class="wrow"><div><b>${esc(e.title)}</b>
        <small>${esc(e.dev)}${e.zone ? ' · зона «' + esc(e.zone) + '»' : ''}</small></div>
        <span class="tag">${e.resizable ? "роз'єм ARGB" : (e.count + ' світлодіодів')}</span></div>`).join('') +
        `<p class="hint" style="margin-top:14px">Роз'єми ARGB на материнці не знають, скільки світлодіодів до них підключено — визначимо на наступному кроці.</p></div>` +
        nav(false, true);
    } else if (W.step === 1) {
      const argb = ent.map((e, i) => [e, i]).filter(([e]) => e.resizable);
      const s = W.search;
      h += `<div class="card"><h2>Роз'єми ARGB</h2>`;
      if (s) {
        const e = ent[s.i];
        if (s.phase === 'prep' || s.phase === 'save') h += `<div class="ask"><div class="q">Готую роз'єм «${esc(e.zone)}»…</div></div>`;
        else {
          const total = Math.ceil(Math.log2(PROBE)) + 1;
          const q = s.phase === 'any' ? (I.html('wizAskAny') || 'Щось засвітилося <b>білим</b>?') : (I.html('wizAskBin') || 'Зараз світиться <b>білим</b> хоч щось?');
          h += `<div class="ask"><div class="prog">Роз'єм «${esc(e.zone)}» · питання ${s.phase === 'any' ? 1 : s.step + 1} з ~${total}</div>
            <div class="q">${q}</div>
            <div class="hint">${I.html('wizLookAll') || '⚠ Дивись на <b>весь корпус</b>: вентилятори, кабелі, стрічки, низ і верх — не тільки на одну частину.'}</div>
            <div class="yn"><button class="btn primary" data-w="yes" ${busy ? 'disabled' : ''}>Так</button><button class="btn" data-w="no" ${busy ? 'disabled' : ''}>Ні</button></div></div>`;
        }
      } else {
        h += argb.length ? argb.map(([e, i]) => `<div class="wrow"><div><b>${esc(e.zone)}</b>
            <small>${e.count === null ? (e.known != null ? 'збережено: ' + e.known + ' — перевір' : 'кількість невідома') : (e.count ? e.count + ' світлодіодів' : 'нічого не підключено')}</small></div>
            <div class="acts"><input type="number" min="0" max="500" placeholder="вручну" value="${e.count ?? ''}" data-man="${i}">
            <button class="btn primary" data-search="${i}" ${busy ? 'disabled' : ''}>Визначити</button></div></div>`).join('')
          : '<p class="hint">Роз\'ємів ARGB не знайдено — цей крок можна пропустити.</p>';
        h += `<p class="hint" style="margin-top:14px">«Визначити» засвічує роз'єм білим і за ~9 питань «Так / Ні» знаходить точну кількість світлодіодів. Можна ввести число вручну.</p>`;
      }
      h += `</div>` + nav(!s, !s, 'Далі', argb.some(([e]) => e.count === null));
    } else if (W.step === 2) {
      h += ent.map((e, i) => {
        if (e.resizable && !e.count) return '';
        const whole = e.zone === null;
        return `<div class="card"><h2>${esc(e.title)}${e.count ? ' · ' + e.count + ' світлодіодів' : ''}</h2>` +
          e.parts.map((p, j) => {
            const sp = W.splitting && W.splitting.i === i && W.splitting.j === j;
            return `<div class="wpart">
              <input class="name" data-label="${i}:${j}" value="${esc(p.label)}">
              ${whole ? '' : `<select data-type="${i}:${j}">${Object.entries(TYPES).map(([k, v]) => `<option value="${esc(k)}"${p.type === k ? ' selected' : ''}>${esc(v)}</option>`).join('')}</select>`}
              <small>${p.start + 1}–${p.end}</small>
              <div class="acts"><button class="btn" data-show="${i}:${j}">Показати</button>
              ${whole ? '' : `<button class="btn" data-split="${i}:${j}">Розділити</button>
              ${p.type === 'fan' ? `<button class="btn" data-even="${i}:${j}">На N вентиляторів</button>` : ''}
              ${j > 0 ? `<button class="btn" data-merge="${i}:${j}" title="Об'єднати з попередньою">✕</button>` : ''}`}</div>
              ${sp ? `<div class="splitbox"><span class="hint">Межа: зелене — перша частина, помаранчеве — друга</span>
                <input type="range" min="${p.start + 1}" max="${p.end - 1}" value="${W.splitting.k}" data-splitk="${i}:${j}">
                <b>${W.splitting.k - p.start} | ${p.end - W.splitting.k}</b><button class="btn primary" data-splitok="${i}:${j}">Розділити тут</button></div>` : ''}
              ${W.even && W.even.i === i && W.even.j === j ? `<div class="splitbox"><span class="hint">Скільки однакових вентиляторів у цій частині?</span>
                <input type="number" min="2" max="20" value="2" id="evenN"><button class="btn primary" data-evenok="${i}:${j}">Розбити</button></div>` : ''}
            </div>`;
          }).join('') + `</div>`;
      }).join('') + `<p class="hint">Порада: якщо вентилятори з'єднані ланцюжком, «Розділити» або «На N вентиляторів» допоможе виділити кожен окремо — тоді «Обертання» і «Радар» працюватимуть по кожному кільцю.</p>` + nav(true, true);
    } else if (W.step === 3) {
      h += `<div class="card"><h2>Де стоїть кожна частина</h2><p class="hint" style="margin-top:-4px">0 — низ корпусу, 100 — верх. Потрібно для ефектів «Вгору/Вниз», «Радар», «Завіса», «Пульс», «З екраном».</p>` +
        ent.flatMap((e, i) => e.parts.map((p, j) => {
          const key = i + ':' + j, v = W.heights[key] ?? (e.kind === 'dram' ? 65 : e.kind === 'gpu' ? 35 : 50);
          return `<div class="lay"><span>${esc(p.label)}</span><input type="range" min="0" max="100" value="${v}" data-h="${key}"><small>${v}</small><button class="btn" data-show="${key}">Показати</button></div>`;
        })).join('') + `</div>` + nav(true, true);
    } else {
      const n = ent.reduce((a, e) => a + e.parts.length, 0);
      h += `<div class="card"><h2>Усе готово</h2><p class="hint" style="font-size:14px;margin:0">${I.html('wizDone', n) || `Описано частин: <b>${n}</b>. Після збереження вони з'являться на сторінках «Пристрої» та «За частинами», а ефекти знову запрацюють.`}</p></div>` +
        nav(true, true, 'Зберегти');
    }
    root.innerHTML = h;
  }

  // ------------------------------------------------------------------ events
  document.addEventListener('click', async ev => {
    const t = ev.target.closest('button'); if (!t || !t.closest('#wiz')) return;
    const d = t.dataset, ij = s => s.split(':').map(Number);
    if (d.w === 'start') return start();
    if (d.w === 'back') { pattern({}); W.splitting = W.even = null; W.step = Math.max(0, W.step - 1); return render(); }
    if (d.w === 'next') {
      pattern({}); W.splitting = W.even = null;
      if (W.step === 4) return save();
      W.step++; return render();
    }
    if (d.w === 'yes') return answer(true);
    if (d.w === 'no') return answer(false);
    if (d.search) return search(+d.search);
    if (d.show) { const [i, j] = ij(d.show); return showPart(i, j); }
    if (d.split) { const [i, j] = ij(d.split); const p = W.entries[i].parts[j]; W.even = null;
      W.splitting = { i, j, k: Math.round((p.start + p.end) / 2) }; previewSplit(i, j, W.splitting.k); return render(); }
    if (d.splitok) { const [i, j] = ij(d.splitok); return split(i, j, W.splitting.k); }
    if (d.even) { const [i, j] = ij(d.even); W.splitting = null; W.even = { i, j }; return render(); }
    if (d.evenok) { const [i, j] = ij(d.evenok); W.even = null; return splitEven(i, j, +$('evenN').value); }
    if (d.merge) { const [i, j] = ij(d.merge); return merge(i, j); }
  });
  document.addEventListener('input', ev => {
    const t = ev.target; if (!t.closest || !t.closest('#wiz') || !W) return;
    const d = t.dataset, ij = s => s.split(':').map(Number);
    if (d.splitk) { const [i, j] = ij(d.splitk); W.splitting.k = +t.value; t.nextElementSibling.textContent = `${W.splitting.k - W.entries[i].parts[j].start} | ${W.entries[i].parts[j].end - W.splitting.k}`; previewSplit(i, j, W.splitting.k); }
    if (d.label) { const [i, j] = ij(d.label); W.entries[i].parts[j].label = t.value; }
    if (d.h) { W.heights[d.h] = +t.value; t.nextElementSibling.textContent = t.value; const [i, j] = ij(d.h); showPart(i, j); }
  });
  document.addEventListener('change', ev => {
    const t = ev.target; if (!t.closest || !t.closest('#wiz') || !W) return;
    const d = t.dataset, ij = s => s.split(':').map(Number);
    if (d.type) { const [i, j] = ij(d.type); W.entries[i].parts[j].type = t.value; render(); }
    if (d.man !== undefined && t.value !== '') setManual(+d.man, t.value);
  });

  // Leaving the wizard mid-search: put the probed zone back to its previous size.
  function cancel() {
    if (W && W.search && W.search.orig != null && W.search.phase !== 'save') {
      const e = W.entries[W.search.i];
      api().update({ zone_sizes: { [e.zone]: W.search.orig } });
    }
    if (W) { W.search = null; W.splitting = W.even = null; }
    pattern({});
  }
  window.RGBWizard = { render, cancel, open: () => { cancel(); W = null; render(); } };
})();
