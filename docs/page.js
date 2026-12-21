// The working harbour, the theme switch, and links to the project on GitHub.
(() => {
  'use strict';

  // Links to the project work themselves out on GitHub Pages (name.github.io/project).
  // On a domain of your own, write the address here, such as 'https://github.com/name/project'.
  const PROJECT = 'https://github.com/jparkerweb/highwater';

  const $ = (s) => document.querySelector(s);
  const root = document.documentElement;

  const owner = location.hostname.match(/^([^.]+)\.github\.io$/);
  const name = location.pathname.split('/')[1];
  const project = PROJECT || (owner && name ? `https://github.com/${owner[1]}/${name}` : '');
  if (project) {
    document.querySelectorAll('[data-repo]').forEach((a) => { a.href = project + a.dataset.repo; });
    const clone = $('#clone');
    clone.textContent = `git clone ${project}\ncd ${project.split('/').pop()}\n`;
    clone.hidden = false;
  }

  // ---- themes -------------------------------------------------------------
  let look = {};
  function readLook() {
    const css = getComputedStyle(root);
    const v = (n) => css.getPropertyValue(n).trim();
    look = { scene: v('--scene'), ink: v('--ink'), panel: v('--panel'), plenty: v('--plenty') };
    for (const n of ['day-top', 'day-low', 'dusk-top', 'dusk-low', 'far', 'near', 'fill', 'deep', 'craft', 'trim', 'glow']) look[n] = v('--s-' + n);
    const dusk = v('color-scheme') === 'dark' || css.colorScheme === 'dark';
    look.sky = dusk ? [look['dusk-top'], look['dusk-low']] : [look['day-top'], look['day-low']];
    look.dusk = dusk;
  }
  function setTheme(id, save) {
    if (id === 'tide-table') delete root.dataset.theme; else root.dataset.theme = id;
    document.querySelectorAll('[data-shot]').forEach((el) => {
      const src = `img/${el.dataset.shot}-${id}.webp`;
      if (el.tagName === 'SOURCE') el.srcset = src; else el.src = src;
    });
    if (save) try { localStorage.setItem('highwater-theme', id); } catch (e) { /* private window */ }
    readLook();
    draw();
  }
  const choices = [...document.querySelectorAll('input[name=theme]')];
  choices.forEach((c) => c.addEventListener('change', () => setTheme(c.value, true)));

  // ---- the gauge: the app's own rules -------------------------------------
  const left = $('#left'), time = $('#time'), busy = $('#busy');
  function verdict(have, hours) {
    const ratio = have / 100 / Math.max(hours / 168, 0.005);
    if (have <= 0) return ['critical', 'Run out', 'Used up until it renews.'];
    if (ratio >= 2 && have >= 20) return ['plenty', 'Plenty available', hours < 48 ? 'Use the surplus before it renews.' : 'More than twice what the clock says you need.'];
    if (ratio >= 0.9) return ['steady', 'On pace', 'Roughly level with the week.'];
    if (ratio >= 0.5) return ['tight', 'Getting tight', 'Ease off a little to make it to renewal.'];
    return ['critical', 'Very tight', "You'll likely run short before renewal."];
  }
  function read() {
    const have = +left.value, hours = +time.value;
    const [level, title, words] = verdict(have, hours);
    $('#number').textContent = have;
    $('#span').textContent = hours >= 48 ? Math.round(hours / 24) + 'd' : hours + 'h';
    $('#gauge').style.setProperty('--level', `var(--${level})`);
    const b = $('#verdict b'), s = $('#verdict span');
    if (b.textContent !== title) b.textContent = title;
    if (s.textContent !== words) s.textContent = words;
    for (const r of [left, time, busy]) r.style.setProperty('--v', ((r.value - r.min) / (r.max - r.min)) * 100 + '%');
    left.setAttribute('aria-valuetext', have + ' percent');
    time.setAttribute('aria-valuetext', hours >= 48 ? Math.round(hours / 24) + ' days' : hours + ' hours');
    if (still.matches) { level_ = have / 100; burn = busy.value / 100; draw(); }
  }

  // ---- the scene ----------------------------------------------------------
  const canvas = $('#scene'), g = canvas.getContext('2d');
  const still = matchMedia('(prefers-reduced-motion: reduce)');
  let W = 0, H = 0, t = 2, level_ = left.value / 100, burn = busy.value / 100;

  const poly = (pts, c) => {
    g.fillStyle = c; g.beginPath();
    pts.forEach(([x, y], i) => (i ? g.lineTo(x, y) : g.moveTo(x, y)));
    g.closePath(); g.fill();
  };
  const dot = (x, y, r, c) => { g.fillStyle = c; g.beginPath(); g.arc(x, y, r, 0, 7); g.fill(); };
  const land = (base, tall, seed, c) => {
    const pts = [[0, H]];
    for (let x = 0; x <= W + 12; x += 12) {
      const u = x / 520;
      pts.push([x, base - Math.max(0, Math.sin(u * 2.3 + seed) * 0.5 + Math.sin(u * 5.1 + seed * 2) * 0.25 + 0.62) * tall]);
    }
    pts.push([W + 12, H]); poly(pts, c);
  };

  function harbour() {
    land(H * 0.37, H * 0.14, 1, look.far);
    land(H * 0.42, H * 0.05, 3, look.near);
    g.globalAlpha = 0.14; land(H * 0.68, H * 0.05, 5, look.trim); g.globalAlpha = 1;

    // The lighthouse
    const lx = W * 0.86, foot = H * 0.36, tall = H * 0.2;
    const band = (a, b, c) => {
      const half = (f) => H * (0.03 - 0.011 * f), y = (f) => foot - tall * f;
      poly([[lx - half(a), y(a)], [lx - half(b), y(b)], [lx + half(b), y(b)], [lx + half(a), y(a)]], c);
    };
    band(-0.25, 0.33, look.craft); band(0.33, 0.66, look.trim); band(0.66, 1, look.craft);
    dot(lx, foot - tall * 1.1, H * 0.024, look.dusk ? look.glow : look.trim);

    const top = H * (0.9 - 0.52 * level_);
    const swell = H * (0.007 + 0.034 * burn), pace = 0.7 + 1.9 * burn;
    const wave = (x, k) => {
      const u = x / Math.max(90, H * 0.42);
      return top + k * H * 0.045 + swell * (Math.sin(u * 2.1 + t * pace + k * 1.7) + 0.5 * Math.sin(u * 3.7 - t * pace * 0.7 + k));
    };
    const sea = (k, alpha) => {
      const fill = g.createLinearGradient(0, top, 0, H);
      fill.addColorStop(0, look.fill); fill.addColorStop(1, look.deep);
      g.globalAlpha = alpha; g.fillStyle = fill; g.beginPath(); g.moveTo(0, H);
      for (let x = 0; x <= W + 8; x += 8) g.lineTo(x, wave(x, k));
      g.lineTo(W + 8, H); g.closePath(); g.fill(); g.globalAlpha = 1;
    };
    sea(0, 0.78);
    boat(W * (0.5 + 0.02 * Math.sin(t * 0.21)), wave);
    sea(1, 0.84);
    g.strokeStyle = look.craft; g.globalAlpha = 0.55; g.lineWidth = 1.5; g.beginPath();
    for (let x = 0; x <= W + 8; x += 8) g.lineTo(x, wave(x, 1));
    g.stroke(); g.globalAlpha = 1;
    staff();
  }

  function boat(x, wave) {
    const s = H * 0.0125, d = 14 * s;
    const slope = Math.atan((wave(x + d, 0.5) - wave(x - d, 0.5)) / (2 * d)) * 0.8 - 0.05 * burn;
    g.save(); g.translate(x, wave(x, 0.5)); g.rotate(slope); g.scale(s, s);
    const { craft, trim } = look, dark = look.dusk ? look.deep : look.ink;
    if (burn < 0.08) {
      poly([[-13, -4], [14, -5], [9, 3], [-9, 3]], craft);
      poly([[-13, -4], [14, -5], [13.4, -3.4], [-12.5, -2.4]], trim);
    } else if (burn < 0.6) {
      const belly = 1 + 3 * burn + Math.sin(t * 1.3) * 0.6;
      poly([[-0.6, -4], [-0.6, -33], [0.6, -33], [0.6, -4]], dark);
      poly([[-1.2, -31], [-1.2, -7], [-15, -7], [-10 - belly, -15]], craft);
      poly([[1.2, -29], [11 + belly, -13], [13, -7], [1.2, -7]], trim);
      poly([[-16, -5], [18, -6], [12, 4], [-12, 4]], craft);
      poly([[-16, -5], [18, -6], [16.9, -4], [-15, -3]], trim);
    } else {
      for (let i = 0; i < 8; i++) {
        const age = (t * 0.5 + i / 8) % 1;
        g.globalAlpha = (1 - age) * 0.6; dot(-4 - age * 44, -25 - age * 13, 2.2 + age * 7, craft);
      }
      g.globalAlpha = 1;
      poly([[-7, -24], [-1, -24], [0, -12], [-8, -12]], trim);
      poly([[-7, -24], [-1, -24], [-0.8, -21.5], [-7.2, -21.5]], dark);
      poly([[-14, -13], [10, -13], [12, -5], [-15, -5]], craft);
      for (let i = 0; i < 4; i++) dot(-10 + i * 6, -9, 1.3, look.dusk ? look.glow : dark);
      poly([[-21, -5.5], [25, -7], [17, 5], [-17, 5]], dark);
      poly([[-21, -5.5], [25, -7], [23.6, -4.6], [-20.2, -3.4]], trim);
    }
    g.restore();
  }

  function staff() {
    const wide = Math.max(20, H * 0.075), x = Math.max(20, (W - 1160) / 2);
    const y = (f) => H * (0.9 - 0.52 * f);
    g.fillStyle = look.ink; g.fillRect(x - 2, y(1) - 2, wide + 4, H);
    g.fillStyle = look.craft; g.fillRect(x, y(1), wide, H);
    g.fillStyle = look.dusk ? look.deep : look.ink;
    for (let i = 0; i < 10; i++) g.fillRect(i % 2 ? x + wide / 2 : x, y((i + 1) / 10), wide / 2, y(i / 10) - y((i + 1) / 10));
    g.globalAlpha = 0.5; g.fillStyle = look.fill; g.fillRect(x - 2, y(level_), wide + 4, H); g.globalAlpha = 1;
  }

  function campfire() {
    const ground = H * 0.8;
    land(ground, H * 0.34, 1, look.far);
    for (let i = 0; i < W / 30; i++) {
      const k = ((i * 7919 + 131) % 100) / 100, x = i * 30 + k * 14, tall = H * (0.2 + 0.2 * k), sway = Math.sin(t * 0.6 + k * 9) * 2;
      for (const [a, b, half] of [[0, 0.62, 16], [0.38, 1, 11]]) poly([[x - half, ground + 3 - tall * a], [x + sway * b, ground - tall * b], [x + half, ground + 3 - tall * a]], look.near);
    }
    poly([[0, ground], [W, ground], [W, H], [0, H]], look.trim);
    g.globalAlpha = 0.72; poly([[0, ground], [W, ground], [W, H], [0, H]], look.near); g.globalAlpha = 1;

    const r = H * 0.05, px = Math.max(30, (W - 1160) / 2 + 20);
    for (let row = 0, n = 0; row < 4; row++) for (let i = 0; i < 4 - row; i++, n++) {
      const x = px + r * (1.2 + row + i * 2.05), y = ground + H * 0.07 - r * (1 + row * 1.78);
      const have = Math.min(1, Math.max(0, level_ * 10 - n));
      if (have > 0.02) {
        dot(x, y, r, look.trim); dot(x, y, r * 0.8 * Math.max(0.45, have), look.craft);
        g.strokeStyle = look.trim; g.lineWidth = 1.5; g.beginPath(); g.arc(x, y, r * 0.42 * Math.max(0.45, have), 0, 7); g.stroke();
      } else {
        g.globalAlpha = 0.45; g.strokeStyle = look.craft; g.lineWidth = 1.5; g.beginPath(); g.arc(x, y, r * 0.9, 0, 7); g.stroke(); g.globalAlpha = 1;
      }
    }
    const x = W * 0.6, y = ground + H * 0.06, tall = H * (0.1 + 0.52 * burn), base = H * (0.07 + 0.06 * burn);
    const glow = g.createRadialGradient(x, y - H * 0.12, 0, x, y - H * 0.12, H * (0.3 + 0.55 * burn));
    glow.addColorStop(0, look.fill); glow.addColorStop(1, 'transparent');
    g.globalAlpha = 0.34; g.fillStyle = glow; g.fillRect(0, 0, W, H); g.globalAlpha = 1;
    for (const [k, c, seed] of [[1, look.deep, 1], [0.74, look.fill, 5], [0.44, look.glow, 9]]) {
      const l = [], rr = [], n = 18, tt = t * (1.6 + burn);
      for (let i = 0; i <= n; i++) {
        const u = i / n, wide = i === n ? 0 : base * k * Math.max(0, Math.sin(u * Math.PI * 0.92 + 0.35)) * (1 - u * 0.55);
        const sway = u * u * base * k * (0.75 * Math.sin(tt * 2.3 + u * 3 + seed) + 0.4 * Math.sin(tt * 4.1 + u * 5));
        const yy = y - u * tall * k * (1 + 0.08 * Math.sin(tt * 3.7 + seed));
        l.push([x + sway - wide, yy]); rr.unshift([x + sway + wide, yy]);
      }
      poly(l.concat(rr), c);
    }
    for (let i = 0; i < 2 + 10 * burn; i++) {
      const age = (t * (0.25 + 0.3 * burn) + i * 0.618) % 1;
      g.globalAlpha = 1 - age;
      dot(x + (Math.sin(i * 2.4) * base + Math.sin(t * 2 + i * 1.7) * 9) * (0.4 + age), y - tall * 0.6 - age * H * 0.6, 2.2, look.glow);
    }
    g.globalAlpha = 1; g.lineCap = 'round'; g.lineWidth = H * 0.04; g.strokeStyle = look.trim;
    for (const d of [-1, 1]) { g.beginPath(); g.moveTo(x - d * H * 0.12, y + H * 0.045); g.lineTo(x + d * H * 0.12, y + H * 0.01); g.stroke(); dot(x + d * H * 0.12, y + H * 0.01, H * 0.019, look.craft); }
  }

  // No scenery: the week as a plain line.
  function line() {
    const at = 0.62, y = (v) => H * (0.9 - 0.78 * v), pts = [];
    for (let i = 0; i <= 40; i++) {
      const u = i / 40;
      pts.push([W * at * u, y(1 - (1 - level_) * (u + 0.03 * Math.sin(u * 40) * u * (1 - u) * 4))]);
    }
    g.globalAlpha = 0.16; poly([[0, H], ...pts, [W * at, H]], look.plenty); g.globalAlpha = 1;
    g.strokeStyle = look.ink; g.setLineDash([8, 8]); g.lineWidth = 1.5; g.beginPath(); g.moveTo(0, y(1)); g.lineTo(W, y(0)); g.stroke(); g.setLineDash([]);
    g.strokeStyle = look.plenty; g.lineWidth = 4; g.beginPath(); pts.forEach((p) => g.lineTo(...p)); g.stroke();
    const end = pts[pts.length - 1]; dot(end[0], end[1], 9, look.plenty);
  }

  function draw() {
    if (!W || !look.sky) return;
    if (look.scene === 'none') { g.fillStyle = look.panel; g.fillRect(0, 0, W, H); line(); return; }
    const sky = g.createLinearGradient(0, 0, 0, H * 0.8);
    sky.addColorStop(0, look.sky[0]); sky.addColorStop(1, look.sky[1]);
    g.fillStyle = sky; g.fillRect(0, 0, W, H);
    dot(W * 0.72, H * (look.dusk ? 0.2 : 0.16), H * 0.05, look.glow);
    if (look.scene === 'campfire') campfire(); else harbour();
  }

  function size() {
    const r = canvas.getBoundingClientRect(), k = Math.min(2, devicePixelRatio || 1);
    W = r.width; H = canvas.clientHeight;
    canvas.width = Math.round(W * k); canvas.height = Math.round(H * k);
    g.setTransform(k, 0, 0, k, 0, 0);
    draw();
  }

  let seen = true, last = 0, running = false;
  function tick(now) {
    if (!seen || document.hidden || still.matches) { running = false; return; }
    const dt = Math.min(0.05, (now - last) / 1000 || 0); last = now; t += dt;
    level_ += (left.value / 100 - level_) * Math.min(1, dt * 5);
    burn += (busy.value / 100 - burn) * Math.min(1, dt * 3);
    draw();
    requestAnimationFrame(tick);
  }
  const go = () => { if (!running && seen && !document.hidden && !still.matches) { running = true; last = performance.now(); requestAnimationFrame(tick); } };

  for (const r of [left, time, busy]) r.addEventListener('input', read);
  $('#gauge').addEventListener('submit', (e) => e.preventDefault());
  new ResizeObserver(size).observe(canvas);
  new IntersectionObserver((e) => { seen = e[0].isIntersecting; go(); }).observe(canvas);
  document.addEventListener('visibilitychange', go);
  still.addEventListener('change', go);

  const known = choices.map((c) => c.value);
  const start = known.includes(root.dataset.theme) ? root.dataset.theme : 'tide-table';
  choices.forEach((c) => { c.checked = c.value === start; });
  setTheme(start, false);
  read();
  size();
  go();
})();
