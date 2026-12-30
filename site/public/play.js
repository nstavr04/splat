// The page is the demo: your Mac, your friend's Mac, one file. Same drawings as the app.
const LINE = '#120E12', AMMO = ['tomato', 'slime', 'egg', 'snowball'], calm = matchMedia('(prefers-reduced-motion:reduce)').matches;
const $ = id => document.getElementById(id), scene = $('scene'), cv = $('c'), g = cv.getContext('2d'), hint = $('hint'), ask = $('ask');
const art = {}; let ready = false; const names = ['arm', 'patch', 'burst', 'stall', 'sign', 'dot', 'mega', 'splatted', ...AMMO.flatMap(a => ['toy_' + a, 'splat_' + a, 'curl_' + a])], get = n => new Promise((ok, no) => { const i = art[n] = new Image(); i.onload = ok; i.onerror = no; i.src = `/art/${n}.webp` });
let W, H, me, pal, k, K, mode = 'load', round = 0, t0 = 0, file, ball = { x: 0, y: 0, vx: 0, vy: 0 }, hold = null, ptr = { x: 0, y: 0 }, ghost = 0, hand = null, rubbed = 0, last = null, bits = [], stall = 0, from = null, busy = false, caught = false, trail = [];
const goo = document.createElement('canvas'), gg = goo.getContext('2d'), now = () => performance.now() / 1000, ammo = () => AMMO[round % 4];
const SHELF = { snowball: [-133, 92], tomato: [-116, 176], egg: [135, 94], slime: [117, 176] }, shelf = a => ({ x: me.x + me.w / 2 + SHELF[a][0] * K, y: me.y + SHELF[a][1] * K });
const across = () => pal.y === me.y, sign = () => across() ? { x: me.x + me.w * .9, y: me.y + 96 * k } : { x: me.x + me.w * .17, y: me.y + 72 * k }, pulled = () => { const a = rest(); return hold === 'ball' ? Math.hypot(ball.x - a.x, ball.y - a.y) / k : 0 };
const home = () => ({ x: me.x + me.w * .13, y: me.y + me.h * .52 }), rest = () => ({ x: me.x + me.w / 2, y: me.y + 128 * K });

function size() {
  const r = scene.getBoundingClientRect(); if (r.width === W && r.height === H) return; ghost = 0; hand = null; // a phone's toolbar coming and going changes nothing here
  const d = Math.min(devicePixelRatio || 1, 2); W = r.width; H = r.height; cv.width = W * d; cv.height = H * d; g.setTransform(d, 0, 0, d, 0, 0);
  const tall = W / H < 1.25, gap = tall ? 54 : W * .06, w = tall ? Math.min(W * .9, (H - gap - 74) / 2 / .60) : Math.min((W - gap) / 2 - 30, (H - 66) / .66, 700), h = w * .60;
  if (tall) { const y = Math.max(18, (H - 2 * h - gap - 40) / 2); pal = { x: (W - w) / 2, y, w, h }; me = { x: (W - w) / 2, y: y + h + gap, w, h } }
  else { const y = (H - h) / 2 - 12; me = { x: W / 2 - gap / 2 - w, y, w, h }; pal = { x: W / 2 + gap / 2, y, w, h } }
  k = w / 560; K = k * (tall ? .78 : .64); // K is for the shop and the slingshot: small, like in the app
  goo.width = pal.w * d; goo.height = pal.h * d; gg.setTransform(d, 0, 0, d, 0, 0); set(mode === 'ready' ? 'ready' : 'load');
}
function set(m) {
  mode = m; t0 = now(); hold = null; ask.hidden = m !== 'ask'; if (m === 'load') { file = home(); caught = false }
  if (m === 'load' || m === 'ready') Object.assign(ball, rest(), { vx: 0, vy: 0 });
  if (m === 'hit') { rubbed = 0; last = null; trail = []; gg.globalCompositeOperation = 'source-over'; gg.clearRect(0, 0, pal.w, pal.h); const s = pal.w * 1.02; gg.drawImage(art['splat_' + ammo()], (pal.w - s) / 2, pal.h * .5 - s * .40, s, s * 1240 / 1520); for (let i = 0; i < 9; i++) bits.push({ x: pal.x + pal.w / 2, y: pal.y + pal.h / 2, vx: (Math.random() - .5) * 900 * k, vy: -Math.random() * 620 * k, r: (4 + Math.random() * 7) * k, t: now() }) }
  const say = !ready ? '' : { load: 'Drop the file on the ball', ready: 'Pull it back and let go', hit: 'Now rub it off', done: caught ? 'Got it!' : 'Ducked!' }[m] || '', on = m === 'hit' || m === 'done' ? pal : me;
  hint.textContent = say; hint.style.left = on.x + on.w / 2 + 'px'; hint.style.top = on.y + on.h - Math.min(20, on.h * .14) + 'px';
  if (m === 'ask') { ask.style.left = pal.x + pal.w / 2 + 'px'; ask.style.top = pal.y + pal.h / 2 + 'px' }
}

// Pointer: yours, or the little demo hand's.
const near = (p, q, r) => Math.hypot(p.x - q.x, p.y - q.y) < r;
function down(p) { if (!ready) return false; if (mode === 'load' && near(p, file, 52 * k + 14)) hold = 'file'; else if (mode === 'ready' && near(p, ball, 60 * k + 16)) hold = 'ball'; else if ((mode === 'load' || mode === 'ready') && AMMO.some(a => near(p, shelf(a), 38 * K))) round = AMMO.findIndex(a => near(p, shelf(a), 38 * K)); else if (mode === 'load' && near(p, ball, 50 * k)) hint.textContent = 'The file first!'; return !!hold }
function move(p) {
  if (hold === 'file') file = p; if (hold === 'ball') { hint.textContent = ''; const a = rest(), d = Math.hypot(p.x - a.x, p.y - a.y), m = Math.min(1, 170 * k / (d || 1)); ball.x = a.x + (p.x - a.x) * m; ball.y = a.y + (p.y - a.y) * m }
  if (mode === 'hit' && now() - t0 > .25) {
    const q = { x: p.x - pal.x, y: p.y - pal.y }; if (last && q.x > -40 && q.y > -40 && q.x < pal.w + 40 && q.y < pal.h + 40) { gg.lineCap = 'round'; for (const [how, w] of [['source-atop', 92 * k + 7], ['destination-out', 92 * k]]) { gg.globalCompositeOperation = how; gg.lineWidth = w; gg.strokeStyle = LINE; for (const [a, b] of [...trail, [last, q]]) { gg.beginPath(); gg.moveTo(a.x, a.y); gg.lineTo(b.x, b.y); gg.stroke() } } trail = [...trail, [last, q]].slice(-40); rubbed += Math.hypot(q.x - last.x, q.y - last.y) } last = q; if (rubbed > pal.w * 1.15) set('ask')
  } ptr = p;
}
function up() {
  const h = hold; hold = null; if (h === 'file') { near(file, ball, 76 * k + 10) ? set('ready') : file = home() }
  if (h === 'ball') { const a = rest(); if (Math.hypot(ball.x - a.x, ball.y - a.y) > 42 * k) { from = { x: ball.x, y: ball.y }; set('fly') } else hint.textContent = 'Pull further' }
}
const at = e => { const r = cv.getBoundingClientRect(); return { x: e.clientX - r.left, y: e.clientY - r.top } };
let touched = 0;
function mine() { touched = now(); if (ghost) { ghost = 0; hand = null; if (mode !== 'hit' && mode !== 'ask') set(mode === 'ready' ? 'ready' : 'load') } busy = true }
cv.addEventListener('pointerdown', e => { mine(); cv.setPointerCapture(e.pointerId); last = null; down(at(e)); move(at(e)) });
cv.addEventListener('pointermove', e => { touched = now(); if (!ghost) move(at(e)); const p = at(e); cv.style.cursor = hold ? 'grabbing' : mode === 'load' && near(p, file, 60 * k) || mode === 'ready' && near(p, ball, 70 * k) ? 'grab' : (mode === 'load' || mode === 'ready') && AMMO.some(a => near(p, shelf(a), 38 * K)) ? 'pointer' : '' });
cv.addEventListener('pointerup', () => { if (!ghost) up() }); cv.addEventListener('pointercancel', () => { if (!ghost) up() });
function answer(yes) { if (mode !== 'ask') return; caught = yes; set('done'); setTimeout(() => { round++; set('load'); if (ghost) demo() }, 2300) }
$('catch').onclick = () => { mine(); answer(true) }; $('duck').onclick = () => { mine(); answer(false) };

// Shows itself off until you touch it.
async function demo() {
  const id = ghost = Math.random() + 1, wait = s => new Promise(r => setTimeout(r, s * 1000)), live = () => ghost === id;
  const go = async (b, s) => { const a = hand || { x: me.x + me.w * .6, y: me.y + me.h * .9 }, t = now(); while (live()) { const q = Math.min(1, (now() - t) / s), e = q * q * (3 - 2 * q); hand = { x: a.x + (b.x - a.x) * e, y: a.y + (b.y - a.y) * e }; move(hand); if (q === 1) return; await new Promise(requestAnimationFrame) } };
  await wait(.9); await go(home(), .7); if (!live()) return; down(hand); await go(rest(), .8); if (!live()) return; up(); await wait(.35); down(hand); const a = rest(), tall = pal.y !== me.y; await go({ x: a.x - (tall ? -85 : 120) * k, y: a.y + (tall ? 120 : 95) * k }, .8); await wait(.25); if (!live()) return; up();
  while (live() && mode !== 'hit') await wait(.05); await wait(.7); for (let i = 0; i < 5 && live() && mode === 'hit'; i++) await go({ x: pal.x + pal.w * (i % 2 ? .14 : .86), y: pal.y + pal.h * (.30 + i * .11) }, .42);
  await wait(.9); if (live() && mode === 'ask') { const r = $('catch').getBoundingClientRect(), s = scene.getBoundingClientRect(); await go({ x: r.left - s.left + r.width / 2, y: r.top - s.top + r.height / 2 }, .5); await wait(.2); if (live()) { hand = null; answer(true) } }
}

const box = (x, y, w, h, r) => { g.beginPath(); g.roundRect(x, y, w, h, r) }, pen = (w, c = LINE) => { g.lineWidth = w; g.strokeStyle = c; g.lineJoin = g.lineCap = 'round'; g.stroke() };
const put = (n, x, y, s, r = 0) => { const i = art[n]; if (!i.width) return; g.save(); g.translate(x, y); g.rotate(r); g.drawImage(i, -s / 2, -s / 2 * i.height / i.width, s, s * i.height / i.width); g.restore() };
function mac(m, sky, sand) {
  g.fillStyle = '#E4E1EA'; box(m.x - 24 * k, m.y + m.h + 3, m.w + 48 * k, 9 * k + 3, [2, 2, 8 * k, 8 * k]); g.fill(); pen(4); g.fillStyle = LINE; box(m.x - 5, m.y - 5, m.w + 10, m.h + 10, 12); g.fill();
  g.save(); box(m.x, m.y, m.w, m.h, 8); g.clip(); g.fillStyle = sky; g.fillRect(m.x, m.y, m.w, m.h); g.fillStyle = '#fff'; g.beginPath(); g.arc(m.x + m.w * .82, m.y + m.h * .34, 26 * k, 0, 7); g.fill();
  sand.forEach((c, n) => { g.fillStyle = c; g.beginPath(); g.moveTo(m.x, m.y + m.h); for (let i = 0; i <= 30; i++) { const x = i / 30; g.lineTo(m.x + x * m.w, m.y + m.h * (.60 + n * .13 - .05 * Math.sin(x * (4 + n) + n * 1.9))) } g.lineTo(m.x + m.w, m.y + m.h); g.fill(); pen(2.5) });
  // A menu bar, like any Mac.
  g.fillStyle = '#ffffffb0'; g.fillRect(m.x, m.y, m.w, 19 * k); g.fillStyle = LINE; g.font = `600 ${11 * k}px "Chalkboard SE","Comic Neue","Comic Sans MS",sans-serif`; g.textAlign = 'left'; g.fillText('Finder   File   Edit', m.x + 12 * k, m.y + 13.5 * k); g.textAlign = 'right'; g.fillText('9:41', m.x + m.w - 12 * k, m.y + 13.5 * k);
}
// What your friend was doing until now.
function work(m) {
  const x = m.x + m.w * .2, y = m.y + m.h * .2, w = m.w * .5, h = m.h * .62; g.fillStyle = '#fff'; box(x, y, w, h, 7); g.fill(); pen(3); g.fillStyle = '#E4E1EA'; box(x, y, w, 20 * k, [7, 7, 0, 0]); g.fill(); pen(3);
  ['#FF5456', '#FFDB4D', '#5EC47A'].forEach((c, i) => { g.fillStyle = c; g.beginPath(); g.arc(x + (13 + i * 14) * k, y + 10 * k, 4.2 * k, 0, 7); g.fill() }); g.fillStyle = LINE; g.textAlign = 'left'; g.font = `600 ${16 * k}px "Chalkboard SE","Comic Neue","Comic Sans MS",sans-serif`; g.fillText('Very serious report', x + 16 * k, y + 46 * k);
  g.fillStyle = '#CFCAD8'; [.88, .8, .85, .6, .82, .4].forEach((l, i) => g.fillRect(x + 16 * k, y + (62 + i * 19) * k, (w - 32 * k) * l, 6 * k));
}
const lid = (m, who) => { g.restore(); g.fillStyle = LINE; box(m.x + m.w / 2 - 44 * k, m.y - 4, 88 * k, 19 * k + 4, [0, 0, 7, 7]); g.fill(); g.font = '600 15px "Chalkboard SE","Comic Neue","Comic Sans MS",sans-serif'; g.textAlign = 'center'; g.fillStyle = LINE; g.fillText(who, m.x + m.w / 2, m.y + m.h + 9 * k + 24) };
function photo(x, y, s, r = 0, name) {
  g.save(); g.translate(x, y); g.rotate(r); g.fillStyle = '#fff'; box(-s / 2, -s * .4, s, s * .8, 4); g.fill(); pen(3.5); g.fillStyle = '#FFDB4D'; g.fillRect(-s * .39, -s * .29, s * .78, s * .58); g.fillStyle = '#5C86F0'; g.fillRect(-s * .39, s * .05, s * .78, s * .24); g.fillStyle = '#FF5456'; g.beginPath(); g.arc(s * .12, -s * .07, s * .11, 0, 7); g.fill(); g.restore();
  if (name) { g.font = `600 ${Math.max(10.5, 14 * k)}px "Chalkboard SE","Comic Neue","Comic Sans MS",sans-serif`; g.textAlign = 'center'; x = Math.max(x, me.x + g.measureText(name).width / 2 + 5); g.lineWidth = 4; g.strokeStyle = '#fff'; g.lineJoin = 'round'; g.strokeText(name, x, y + s * .4 + 17 * Math.max(k, .8)); g.fillStyle = LINE; g.fillText(name, x, y + s * .4 + 17 * Math.max(k, .8)) }
}
let tick = now();
function draw() {
  const t = now(), dt = Math.min(.03, t - tick), age = t - t0; tick = t; g.clearRect(0, 0, W, H); const a = rest(), toy = 'toy_' + ammo();
  if (hold !== 'ball' && mode !== 'fly') { ball.vx += ((a.x - ball.x) * 420 - ball.vx * 20) * dt; ball.vy += ((a.y - ball.y) * 420 - ball.vy * 20) * dt; ball.x += ball.vx * dt; ball.y += ball.vy * dt }
  // Your Mac, with the slingshot hanging out of the notch.
  mac(me, '#CFE7FF', ['#F2A98A', '#E58A78', '#C76B75']); if (mode === 'load' && hold !== 'file') photo(file.x, file.y, 62 * k, -.05, k > .4 && 'holiday.png');
  const out = ready && (mode === 'load' || mode === 'ready') && hold !== 'ball'; stall += ((out ? 1 : 0) - stall) * Math.min(1, dt * 14);
  if (stall > .01) { g.save(); g.translate(0, (stall - 1) * 262 * K); if (art.stall.width) g.drawImage(art.stall, me.x + me.w / 2 - 195 * K, me.y - 2, 390 * K, 252 * K); for (const a of AMMO) { const s = shelf(a); if (a === ammo()) put('burst', s.x, s.y, 74 * K); put('toy_' + a, s.x, s.y, (a === ammo() ? 74 : 66) * K) } g.restore() }
  // Pull, and the shop gives way to your friend's sign and the line it'll fly.
  if (stall < .5 && (hold === 'ball' || mode === 'fly')) { const s = sign(), hot = pulled() > 42, r = (hot || mode === 'fly' ? 66 : 54) * (across() ? .8 : .78); put('sign', s.x, s.y, r * k); g.fillStyle = LINE; g.textAlign = 'center'; g.font = `700 ${r * .42 * k}px "Chalkboard SE","Comic Neue","Comic Sans MS",sans-serif`; g.fillText('F', s.x, s.y + r * .15 * k); g.font = `700 ${12 * k}px "Chalkboard SE","Comic Neue","Comic Sans MS",sans-serif`; g.fillStyle = '#fff'; box(s.x - 28 * k, s.y + (r / 2 + 3) * k, 56 * k, 17 * k, 4 * Math.min(1, k * 1.5)); g.fill(); pen(Math.min(2.5, 4 * k)); g.fillStyle = LINE; g.fillText('FRIEND', s.x, s.y + (r / 2 + 16) * k); if (hot) for (let i = 1; i < 7; i++) { const q = i / 7.6; put('dot', a.x + (s.x - a.x) * q, a.y + (s.y - a.y) * q - Math.sin(q * 3.14) * 26 * k, 11 * k) } }
  const ends = [-1, 1].map(s => ({ x: me.x + me.w / 2 + s * 52 * K, y: me.y + 84 * K })), loose = mode === 'fly' || mode === 'hit' || mode === 'ask' || mode === 'done', b = loose ? a : ball, turn = Math.atan2(b.x - a.x, Math.max(b.y - a.y, 0) + 60 * K) * -1;
  const band = e => { g.beginPath(); g.moveTo(e.x, e.y); g.lineTo(b.x + (e.x < a.x ? -25 : 25) * K * Math.cos(turn), b.y + 8 * K + (e.x < a.x ? -25 : 25) * K * Math.sin(turn)); pen(9 * K + 2); pen(4.5 * K, '#FF5456') };
  const i = art.arm, w = 66 * K; if (ready) for (const [n, e] of ends.entries()) { g.save(); g.translate(e.x, e.y); g.rotate(n ? -.07 : .07); g.drawImage(i, -w / 2, -w / 80 * 346, w, w * i.height / i.width); g.restore() }
  if (ready) ends.forEach(band); if (ready && !loose) { put(toy, b.x, b.y, 88 * K); if (mode === 'ready') photo(b.x, b.y, 32 * K, -.12) } if (ready) put('patch', b.x, b.y + 20 * K, 72 * K, turn); if (pulled() > 150) put('mega', me.x + me.w / 2, me.y + me.h * .9, 190 * k); lid(me, 'You');
  // Your friend's Mac.
  mac(pal, '#FFD9C2', ['#8E6FB5', '#6C4F95', '#4B3672']); work(pal); if (mode === 'done' && caught) { const p = Math.min(1, age / .25); photo(pal.x + pal.w / 2, pal.y + pal.h * .46, 104 * k * (p + .25 * Math.sin(p * Math.PI)), -.05, 'holiday.png') }
  if (mode === 'hit' || mode === 'ask' || mode === 'done') {
    const s = mode === 'hit' && !calm ? [.35, .8, 1.05, 1][Math.min(3, age * 14 | 0)] : 1, fall = mode === 'done' ? (age / .4) ** 2 * pal.h : 0;
    if (mode === 'hit' && age < .1) put('burst', pal.x + pal.w / 2, pal.y + pal.h / 2, pal.w * .9); g.drawImage(goo, pal.x + pal.w / 2 * (1 - s), pal.y + pal.h / 2 * (1 - s) + fall, pal.w * s, pal.h * s);
    if (mode === 'hit' && last && rubbed > 20) put('curl_' + ammo(), pal.x + last.x, pal.y + last.y, 118 * k)
    if (mode === 'hit' && age > .2) put('splatted', pal.x + pal.w / 2, pal.y + 52 * k, 440 * k * Math.min(1, (age - .2) * 8))
  } lid(pal, 'Your friend');
  if (hold === 'file') photo(file.x, file.y, 68 * k, -.1);
  if (mode === 'fly') { const q = Math.min(1, age / .62), u = 1 - q, to = { x: pal.x + pal.w / 2, y: pal.y + pal.h / 2 }, c = { x: (from.x + to.x) / 2, y: Math.min(from.y, to.y) - (pal.y === me.y ? 190 : 40) * k }; put(toy, u * u * from.x + 2 * u * q * c.x + q * q * to.x, u * u * from.y + 2 * u * q * c.y + q * q * to.y, (88 * K / k + 44 * Math.sin(q * 3.14)) * k, q * 7); if (q === 1) set('hit') }
  const col = { tomato: '#FF5456', slime: '#86D844', egg: '#FFDB4D', snowball: '#fff' }[ammo()]; bits = bits.filter(p => t - p.t < 1.2); for (const p of bits) { const s = t - p.t; g.fillStyle = col; g.beginPath(); g.arc(p.x + p.vx * s, p.y + p.vy * s + 900 * k * s * s, p.r, 0, 7); g.fill(); pen(3) }
  if (hand) { g.save(); g.translate(hand.x, hand.y); g.beginPath(); for (const [x, y] of [[0, 0], [0, 25], [6, 20], [10, 30], [16, 27], [11, 18], [19, 18]]) g.lineTo(x, y); g.closePath(); g.fillStyle = '#fff'; g.fill(); pen(3); g.restore() }
  requestAnimationFrame(draw);
}
// Safari may run this before the styles are in, so measure again whenever the space changes, not only when the window does.
size(); new ResizeObserver(size).observe(scene); requestAnimationFrame(draw);
// Nothing is thrown before every picture is here. One that fails gets a second go.
Promise.all(names.map(n => get(n).catch(() => get(n)).catch(() => {}))).then(() => { ready = true; set('load'); if (!calm) setTimeout(() => { if (!busy) demo() }, 500) });
// Left alone for a bit, it starts showing itself off again.
if (!calm) setInterval(() => { if (ready && !ghost && !hold && now() - touched > 5 && now() > 5) { round++; set('load'); demo() } }, 500);
