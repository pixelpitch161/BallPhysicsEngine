/*SIM-START*/
const TAU = Math.PI * 2, UP = -Math.PI / 2, DOWN = Math.PI / 2;
const TEAMS = [
  { name: 'Blue', c: '#2f5cf0', lite: '#9db2ff', dark: '#1a2a66' },
  { name: 'Red', c: '#d93a25', lite: '#ffab9b', dark: '#5e190f' },
];
const KIND = {
  spear:  { name: 'Spearmen', r: 2.2, sp: 5.2, speed: 13, hp: 3, reach: 5.5, hit: 0.55, turn: 1.6 },
  archer: { name: 'Archers', r: 1.9, sp: 6.4, speed: 15, hp: 1, reach: 3, hit: 0.3, turn: 5, range: 135 },
  rider:  { name: 'Riders', r: 3.1, sp: 8.5, speed: 36, hp: 4, reach: 4.5, hit: 0.6, turn: 3 },
};
/* How tightly a squad keeps its ranks, 1 (drilled) to 0 (every fighter for themselves). null = the first build. */
const WAYS = {
  now:   { name: 'As it is now', order: () => null },
  ranks: { name: 'Keep ranks', order: () => 1 },
  loose: { name: 'Loose band', order: () => 0.5 },
  free:  { name: 'Every fighter for themselves', order: () => 0 },
  kind:  { name: 'Each kind its own way', order: k => k === 'spear' ? 0.9 : k === 'archer' ? 0.45 : 0.6 },
};
function rng(seed) { let a = seed >>> 0; return () => { a |= 0; a = a + 0x6D2B79F5 | 0; let t = Math.imul(a ^ a >>> 15, 1 | a); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296; }; }
function angDiff(a, b) { return ((b - a + Math.PI) % TAU + TAU) % TAU - Math.PI; }
function angTo(a, b, max) { const d = angDiff(a, b); return a + Math.max(-max, Math.min(max, d)); }
const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
const lerp = (a, b, t) => a + (b - a) * t;
const LUNGE = 0.26;

/* every squad starts facing its nearest enemy squad */
function faceSetup(setup) {
  for (const s of setup) { let best = null, bd = 1e9; for (const o of setup) if (o.side !== s.side) { const d = Math.hypot(o.x - s.x, o.y - s.y); if (d < bd) { bd = d; best = o; } } s.a = best ? Math.atan2(best.y - s.y, best.x - s.x) : (s.side ? DOWN : UP); }
}
function makeBattle(setup, seed, rout, way) {
  const sim = { squads: [], fighters: [], arrows: [], fallen: [], sparks: [], t: 0, winner: null, seed, rout: !!rout, way: way || 'now' };
  const rand = rng(seed), CELL = 10, GW = 29, GH = 50; let grid = [];
  function slot(f) { const q = f.q, ca = Math.cos(q.a), sa = Math.sin(q.a); f.sx = q.x - sa * f.ox - ca * f.oy; f.sy = q.y + ca * f.ox - sa * f.oy; }
  faceSetup(setup);
  let nid = 0;
  for (const s of setup) {
    const k = KIND[s.kind], o = WAYS[sim.way].order(s.kind);
    const q = { id: s.id, team: s.side, kind: s.kind, o, x: s.x, y: s.y, a: s.a, n0: s.cols * s.rows, alive: s.cols * s.rows, state: 'advance', word: 'ready', target: null, contact: 0, quiet: 0, stuck: 0, cornered: false, mx: s.x, my: s.y, f: [],
      rows0: s.rows, cols0: s.cols, halfW: s.cols * k.sp / 2, lag: 0, held: 0, moving: false, tvx: 0, tvy: 0 };
    for (let r = 0; r < s.rows; r++) for (let c = 0; c < s.cols; c++) {
      const f = { id: nid++, r, c, ox: (c - (s.cols - 1) / 2) * k.sp, oy: (r - (s.rows - 1) / 2) * k.sp, x: 0, y: 0, vx: 0, vy: 0, kvx: 0, kvy: 0, a: s.a, team: s.side, kind: s.kind, q, hp: k.hp, cool: rand() * 1.2, alive: true, charged: false,
        pace: 0.88 + rand() * 0.24, wit: 0.08 + rand() * 0.4, foe: null, look: null, pickAt: rand() * 0.5, idle: 0, rest: true, startAt: -1, wx: 0, wy: 0, wanderAt: rand() * 3, lunge: 0, struck: true, flash: 0, stun: 0, s: 0, ka: s.a, seeAt: 0, eng: 0, aim: 0, tg: null, ph: rand() * TAU };
      if (o !== null) { const amp = (1 - o) * k.sp * 0.8; f.wx = (rand() - 0.5) * 2 * amp; f.wy = (rand() - 0.5) * 2 * amp; }
      slot(f); f.x = f.sx + f.wx; f.y = f.sy + f.wy; q.f.push(f); sim.fighters.push(f);
    }
    sim.squads.push(q);
  }
  /* ranks close up: each file steps forward into a gap, empty files close towards the middle, and the last man of a deep file goes to a short one */
  function dress(q) {
    const k = KIND[q.kind], files = new Map();
    for (const f of q.f) if (f.alive) { if (!files.has(f.c)) files.set(f.c, []); files.get(f.c).push(f); }
    const cols = [...files.keys()].sort((a, b) => a - b).map(c => files.get(c).sort((a, b) => a.r - b.r));
    if (!cols.length) return;
    for (let guard = 0; guard < 400; guard++) {
      let lo = 0, hi = 0; for (let i = 1; i < cols.length; i++) { if (cols[i].length < cols[lo].length) lo = i; if (cols[i].length > cols[hi].length) hi = i; }
      if (cols[hi].length - cols[lo].length < 2) break; cols[lo].push(cols[hi].pop());
    }
    const front = -(q.rows0 - 1) / 2 * k.sp;
    cols.forEach((file, i) => file.forEach((f, j) => { f.c = i; f.r = j; f.ox = (i - (cols.length - 1) / 2) * k.sp; f.oy = front + j * k.sp; }));
    q.cols0 = cols.length;
  }
  /* about turn: nobody walks anywhere, the rear rank becomes the front and every fighter turns round where it stands */
  function aboutTurn(q) {
    /* a worn block first takes its depth as it now is, with its anchor in the middle of the block, so that no place moves */
    let D = 0; for (const f of q.f) if (f.alive) D = Math.max(D, f.r + 1); if (!D) return;
    const k = KIND[q.kind], shift = ((q.rows0 - 1) / 2 - (D - 1) / 2) * k.sp; q.x += Math.cos(q.a) * shift; q.y += Math.sin(q.a) * shift; q.rows0 = D;
    const C = q.cols0; q.a += Math.PI; for (const f of q.f) { f.r = D - 1 - f.r; f.c = C - 1 - f.c; } dress(q);
  }
  function hurt(f, dmg) { f.hp -= dmg; if (f.q.o !== null) f.flash = 0.16; if (f.hp <= 0 && f.alive) { f.alive = false; sim.fallen.push({ x: f.x, y: f.y, team: f.team, t: sim.t, a: f.a }); if (f.q.o !== null && f.q.o > 0.35) dress(f.q); } }
  /* back away from a threat; true while there is still room to do it */
  function backAway(q, th, dt, speed) {
    const d = Math.hypot(q.x - th.mx, q.y - th.my) || 1, ox = q.x, oy = q.y;
    q.x = clamp(q.x + (q.x - th.mx) / d * speed * dt, 8, 262); q.y = clamp(q.y + (q.y - th.my) / d * speed * dt, 8, 472);
    if (q.o === null) q.a = angTo(q.a, Math.atan2(q.y - th.my, q.x - th.mx), 3 * dt);
    else { q.a = angTo(q.a, Math.atan2(th.my - q.y, th.mx - q.x), 1.2 * dt); q.moving = true; q.tvx = (q.x - ox) / dt; q.tvy = (q.y - oy) / dt; }
    if (Math.hypot(q.x - ox, q.y - oy) < speed * dt * 0.35) { q.stuck += dt; if (q.stuck > 0.5) q.cornered = true; } else q.stuck = 0;
  }
  function think(q, dt) {
    const k = KIND[q.kind];
    q.moving = false; q.tvx = 0; q.tvy = 0;
    if (q.state === 'rout') return;
    const foes = sim.squads.filter(o => o.alive && o.state !== 'rout' && o.team !== q.team);
    let best = null, bd = 1e9; for (const o of foes) { const d = Math.hypot(o.mx - q.mx, o.my - q.my); if (d < bd) { bd = d; best = o; } }
    if (sim.rout && q.n0 > 1 && q.alive < q.n0 * 0.34) { q.state = 'rout'; q.word = 'run!'; q.runA = best ? Math.atan2(q.my - best.my, q.mx - best.mx) : q.a + Math.PI; return; }
    q.target = best;
    if (!best) { q.state = 'hold'; q.word = sim.winner !== null ? 'won' : 'hold'; return; }
    let speed = k.speed, gx = best.mx, gy = best.my;
    if (q.contact > 0) { q.state = 'fight'; q.quiet = 0; }
    else if (q.state === 'fight') { q.quiet += dt; if (q.quiet > 0.8) { q.state = 'advance'; if (q.kind === 'rider') for (const f of q.f) f.charged = false; } }
    if (q.state === 'fight') { q.word = 'fight'; speed *= 0.22; }
    else if (q.kind === 'archer') {
      let th = null, td = 1e9; for (const o of foes) if (o.kind !== 'archer') { const d = Math.hypot(o.mx - q.x, o.my - q.y); if (d < td) { td = d; th = o; } }
      if (q.cornered && td > 95) q.cornered = false;
      if (th && !q.cornered && td < (q.state === 'away' ? 78 : 50)) { q.state = 'away'; q.word = 'keep away'; backAway(q, th, dt, k.speed); return; }
      if (bd < k.range) { q.state = 'shoot'; q.word = 'shoot'; speed = 0; } else { q.state = 'advance'; q.word = 'advance'; }
    }
    else if (q.kind === 'rider') {
      let tgt = null, bs = 1e9;
      for (const o of foes) { const d = Math.hypot(o.mx - q.mx, o.my - q.my), sc = d - (o.kind === 'archer' ? 120 : 0) - (o.state === 'fight' ? 70 : 0) + (o.kind === 'spear' && o.state !== 'fight' ? 160 : 0); if (sc < bs) { bs = sc; tgt = o; } }
      q.target = tgt; bd = Math.hypot(tgt.mx - q.mx, tgt.my - q.my); gx = tgt.mx; gy = tgt.my;
      if (q.cornered && bd > 95) q.cornered = false;
      if (q.state === 'charge' && q.chargeT === tgt) q.word = 'charge';
      else if (tgt.kind === 'spear' && tgt.state !== 'fight') {
        q.state = 'wait'; q.word = 'wait';
        if (bd < 55 && !q.cornered) { backAway(q, tgt, dt, k.speed * 0.5); return; }
        speed = 0;
      }
      else if (tgt.kind === 'archer') { q.state = 'charge'; q.chargeT = tgt; q.word = 'charge'; }
      else {
        const fx = Math.cos(tgt.a), fy = Math.sin(tgt.a), rx = q.x - tgt.mx, ry = q.y - tgt.my;
        if (rx * fx + ry * fy > 8 && bd > 26) {
          const side = rx * -fy + ry * fx >= 0 ? 1 : -1;
          gx = clamp(tgt.mx - fy * side * 62 - fx * 14, 12, 258); gy = clamp(tgt.my + fx * side * 62 - fy * 14, 10, 470); q.state = 'flank'; q.word = 'go round';
          if (Math.hypot(gx - q.x, gy - q.y) < 16) { q.state = 'charge'; q.chargeT = tgt; }
        } else { q.state = 'charge'; q.chargeT = tgt; q.word = 'charge'; }
      }
    }
    else { q.state = 'advance'; q.word = 'advance'; }
    const dx = gx - q.x, dy = gy - q.y, d = Math.hypot(dx, dy);
    if (d > 1) {
      const want = Math.atan2(dy, dx), base = q.kind === 'rider' ? 2.4 : 1.4;
      if (q.o === null) { q.a = angTo(q.a, want, base * dt); const s = Math.min(d, speed * dt); q.x += Math.cos(want) * s; q.y += Math.sin(want) * s; }
      else {
        /* the squad's intent: where its places are and which way they face. A wide block turns its places slower than a
           narrow one (its outside fighters still have to hurry, so the line bends as it comes round), slows while it
           turns, and waits for fighters who have fallen behind. */
        let diff = angDiff(q.a, want);
        if (Math.abs(diff) > 2.2 && q.o > 0.35) { aboutTurn(q); diff = angDiff(q.a, want); }
        const wheel = 2 * k.speed / (q.halfW + k.sp);
        q.a = angTo(q.a, want, lerp(base * 1.6, Math.min(base, wheel), q.o) * dt);
        let sp = speed * 0.92 * lerp(1, 0.25 + 0.75 * Math.max(0, Math.cos(diff)), q.o) * clamp(1 - (q.lag - 5) / 14, 0.3, 1);
        /* in a fight the places don't press on into the enemy: they hold where the fighters are, and follow when the front moves up */
        if (q.state === 'fight') { sp = speed * clamp(1 - (q.held - 1) / 2, 0, 1); if (q.held > 3) { const b = Math.min(k.speed * 0.5, (q.held - 3) * 2) * dt; q.x -= Math.cos(q.a) * b; q.y -= Math.sin(q.a) * b; } }
        const s = Math.min(d, sp * dt); q.x += Math.cos(want) * s; q.y += Math.sin(want) * s;
        if (s > 0.02) { q.moving = true; q.tvx = Math.cos(want) * s / dt; q.tvy = Math.sin(want) * s / dt; }
      }
    }
    q.x = clamp(q.x, 8, 262); q.y = clamp(q.y, 8, 472);
  }
  function odds(f, foe) {
    let p = KIND[f.kind].hit, dmg = 1, back = false;
    const front = Math.cos(foe.a) * (f.x - foe.x) + Math.sin(foe.a) * (f.y - foe.y) > 1;
    if (!front) { dmg = 2; p += 0.2; }
    const first = f.kind === 'rider' && !f.charged;
    if (first) { f.charged = true; if (front && foe.kind === 'spear') { p = 0.2; back = rand() < 0.6; } else { p = 0.95; dmg = 3; } }
    if (f.kind === 'spear' && foe.kind === 'rider') p += 0.15;
    return { p, dmg, back, first };
  }
  /* ---------- the first build's fighter: walk to your place in the block, fight whoever is nearest ---------- */
  function strike(f, foe, dt) {
    f.cool -= dt; if (f.cool > 0) return; f.cool = 0.5 + rand() * 0.5;
    const o = odds(f, foe); if (o.back) hurt(f, 2); if (rand() < o.p) hurt(foe, o.dmg);
  }
  function shoot(f, dt) {
    f.cool -= dt; if (f.cool > 0) return; f.cool = 1.5 + rand() * 1.1;
    const t = f.q.target; if (!t || !t.alive) return;
    const live = t.f.filter(o => o.alive), g = live[(rand() * live.length) | 0]; if (!g) return;
    loose(f, g);
  }
  function loose(f, g) {
    const d = Math.hypot(g.x - f.x, g.y - f.y); if (d > KIND.archer.range + 25) return;
    sim.arrows.push({ x0: f.x, y0: f.y, x1: g.x + (rand() - 0.5) * 9, y1: g.y + (rand() - 0.5) * 9, t0: sim.t, T: 0.45 + d / 190, team: f.team });
  }
  function near(x, y, rad, fn) {
    const span = Math.ceil(rad / CELL), cx = (x / CELL + 1) | 0, cy = (y / CELL + 1) | 0;
    for (let yy = cy - span; yy <= cy + span; yy++) { if (yy < 0 || yy >= GH) continue; for (let xx = cx - span; xx <= cx + span; xx++) { if (xx < 0 || xx >= GW) continue; const cell = grid[yy * GW + xx]; if (cell) for (const o of cell) if (o.alive) fn(o); } }
  }
  function actNow(f, dt) {
    const q = f.q, k = KIND[f.kind];
    let foe = null, fd = f.kind === 'rider' ? 30 : 20;
    near(f.x, f.y, fd, o => { if (o.team !== f.team) { const d = Math.hypot(o.x - f.x, o.y - f.y); if (d < fd) { fd = d; foe = o; } } });
    if (foe && fd < 13) q.contact++;
    const shooter = f.kind === 'archer' && q.state === 'shoot', busy = q.state === 'flank' || q.state === 'away' || q.state === 'wait';
    let tx, ty;
    if (foe && !(shooter && fd > 14) && !(busy && fd > 9)) {
      f.a = angTo(f.a, Math.atan2(foe.y - f.y, foe.x - f.x), k.turn * dt);
      if (fd <= k.reach + KIND[foe.kind].r) { strike(f, foe, dt); tx = f.x; ty = f.y; } else { tx = foe.x; ty = foe.y; }
    } else { slot(f); tx = f.sx; ty = f.sy; f.a = angTo(f.a, q.a, 4 * dt); if (shooter) shoot(f, dt); }
    const dx = tx - f.x, dy = ty - f.y, d = Math.hypot(dx, dy);
    if (d > 0.01) { const s = Math.min(d, k.speed * 1.3 * dt); f.x += dx / d * s; f.y += dy / d * s; }
  }
  /* ---------- the new fighter: its own eyes, legs, pace and timing, under what its squad wants ---------- */
  /* choose an enemy to fight: near, in front of my file if I keep ranks, not already mobbed, and better still with his back to me */
  function pick(f, sight) {
    const q = f.q, o = q.o, ca = Math.cos(q.a), sa = Math.sin(q.a); let best = null, bs = 1e9, look = null, ld = 60;
    near(f.x, f.y, Math.max(sight, 60), e => {
      if (e.team === f.team) return; const dx = e.x - f.x, dy = e.y - f.y, d = Math.hypot(dx, dy);
      if (d < ld) { ld = d; look = e; }
      if (d > sight) return;
      let sc = d + 5 * Math.max(0, e.eng - (f.foe === e ? 1 : 0) - 1) + o * Math.abs(-sa * dx + ca * dy) * 0.8;
      if (Math.cos(e.a) * -dx + Math.sin(e.a) * -dy <= 1) sc -= 6 * (1 - o * 0.7);
      if (e === f.foe) sc -= 4;
      if (sc < bs) { bs = sc; best = e; }
    });
    f.look = look; return best;
  }
  function actOwn(f, dt) {
    const q = f.q, k = KIND[f.kind], o = q.o, top = k.speed * f.pace;
    f.stun = Math.max(0, f.stun - dt); f.flash = Math.max(0, f.flash - dt);
    if (sim.t >= f.seeAt) { f.seeAt = sim.t + 0.15 + f.wit; f.ka = q.a; }
    /* who is close: the nearest enemy (contact, self-defence) and, for archers, anyone crowding them */
    let nearE = null, nd = f.kind === 'archer' ? 24 : 14;
    near(f.x, f.y, nd, e => { if (e.team !== f.team) { const d = Math.hypot(e.x - f.x, e.y - f.y); if (d < nd) { nd = d; nearE = e; } } });
    if (nearE && nd < 13) q.contact++;
    const shooter = f.kind === 'archer' && q.state === 'shoot', busy = q.state === 'flank' || q.state === 'away' || q.state === 'wait';
    /* how far this fighter will leave its place to get at someone */
    let sight = lerp(75, 14, o) + (f.kind === 'rider' ? 10 : 0);
    if (q.state === 'fight') sight = Math.min(lerp(80, 26, o), sight + f.idle * lerp(18, 6, o));
    if (q.state === 'charge') sight = Math.max(sight, 30);
    if (busy) sight = 9; else if (shooter || q.state === 'hold') sight = 14;
    if (f.foe && (!f.foe.alive || Math.hypot(f.foe.x - f.x, f.foe.y - f.y) > sight * 1.25 + 4)) { f.foe = null; f.pickAt = 0; }
    if (sim.t >= f.pickAt) { f.pickAt = sim.t + 0.35 + f.wit * 0.8; if (f.lunge <= 0) f.foe = pick(f, sight); }
    const foe = f.foe;
    let dvx = 0, dvy = 0, faceA = null, faceRate = k.turn;
    if (f.lunge > 0) {
      f.lunge -= dt;
      if (!f.struck && f.lunge <= LUNGE * 0.5) { f.struck = true; const e = f.tg; if (e && e.alive && Math.hypot(e.x - f.x, e.y - f.y) <= k.reach + KIND[e.kind].r + 2) land(f, e); }
    }
    if (foe) {
      f.idle = 0; f.rest = false; f.aim = 0;
      const dx = foe.x - f.x, dy = foe.y - f.y, fd = Math.hypot(dx, dy) || 0.01, ux = dx / fd, uy = dy / fd, range = k.reach + KIND[foe.kind].r;
      faceA = Math.atan2(dy, dx);
      if (fd <= range) {
        f.cool -= dt;
        if (f.cool <= 0 && f.stun <= 0 && f.lunge <= 0 && Math.abs(angDiff(f.a, faceA)) < 0.9) { f.lunge = LUNGE; f.struck = false; f.tg = foe; f.cool = 0.5 + rand() * 0.5 + LUNGE; }
        /* in reach: hold the line if drilled, shift and circle if not; give a little ground when too close */
        const side = f.id & 1 ? 1 : -1, circ = (1 - o) * 2.2;
        dvx = -uy * side * circ; dvy = ux * side * circ;
        if (fd < range - 1.8) { dvx -= ux * 5; dvy -= uy * 5; }
      } else {
        /* close in. A friend in the way: the drilled wait behind him, the loose go round */
        let blocked = false;
        near(f.x, f.y, 6, m => { if (m !== f && m.team === f.team) { const px = m.x - f.x, py = m.y - f.y, along = px * ux + py * uy; if (along > 0.5 && along < Math.min(fd, 7) && Math.abs(-uy * px + ux * py) < 2.6) blocked = true; } });
        const run = top * (fd > 8 ? 1.25 : 1);
        if (!blocked) { dvx = ux * run; dvy = uy * run; }
        else if (o < 0.75) { const side = f.id & 1 ? 1 : -1; dvx = (ux * 0.35 - uy * side) * run * 0.8; dvy = (uy * 0.35 + ux * side) * run * 0.8; }
        else { slot(f); const sx = f.sx - f.x, sy = f.sy - f.y, sd = Math.hypot(sx, sy); if (sd > 0.5) { const v = Math.min(top, sd * 3); dvx = sx / sd * v; dvy = sy / sd * v; } }
        if (fd > 16 && Math.hypot(f.vx, f.vy) > k.speed * 0.3) faceA = Math.atan2(f.vy, f.vx);
      }
    } else {
      if (q.state === 'fight') f.idle += dt; else f.idle = 0;
      /* an archer with someone crowding it steps back on its own, before the squad decides anything */
      if (f.kind === 'archer' && nearE && nearE.kind !== 'archer' && !q.cornered && nd > 9) {
        const dx = f.x - nearE.x, dy = f.y - nearE.y; dvx = dx / nd * top; dvy = dy / nd * top; f.aim = 0; f.rest = false;
      } else {
        slot(f); const tx = f.sx + f.wx, ty = f.sy + f.wy, dx = tx - f.x, dy = ty - f.y, d = Math.hypot(dx, dy), free = (1 - o) * k.sp * 1.1;
        if (f.rest) { if (d > 1.2 + free) { if (f.startAt < 0) f.startAt = sim.t + f.wit * (1 + 0.3 * f.r); if (sim.t >= f.startAt) { f.rest = false; f.startAt = -1; } } else f.startAt = -1; }
        else if (d < 0.7 + free * 0.5 && !q.moving) f.rest = true;
        if (!f.rest) {
          if (q.moving) { dvx = q.tvx * f.pace; dvy = q.tvy * f.pace; }
          const pull = Math.min(top * 1.25, Math.max(0, d - free * 0.6) * 3); if (d > 0.01) { dvx += dx / d * pull; dvy += dy / d * pull; }
          const m = Math.hypot(dvx, dvy), cap = top * (d > 4 + free ? 1.25 : 1.05); if (m > cap) { dvx *= cap / m; dvy *= cap / m; }
        }
        if (shooter) aimAndLoose(f, dt);
      }
      const sp = Math.hypot(f.vx, f.vy);
      if (f.aim > 0 && f.tg) faceA = Math.atan2(f.tg.y - f.y, f.tg.x - f.x);
      else if (sp > k.speed * 0.3) { faceA = Math.atan2(f.vy, f.vx); faceRate = k.turn * 2; }
      else if (f.look && f.look.alive && o < 0.7 && Math.hypot(f.look.x - f.x, f.look.y - f.y) < 55) faceA = Math.atan2(f.look.y - f.y, f.look.x - f.x);
      else faceA = f.ka;
    }
    if (sim.t >= f.wanderAt && o < 1) { f.wanderAt = sim.t + 3 + rand() * 4; const amp = (1 - o) * k.sp * 0.8; f.wx = (rand() - 0.5) * 2 * amp; f.wy = (rand() - 0.5) * 2 * amp; }
    /* legs */
    if (f.kind === 'rider') {
      /* a horse can't step sideways: it turns as it goes, wider the faster it is */
      const want = Math.hypot(dvx, dvy);
      if (want < 3) { f.s = Math.max(0, f.s - 70 * dt); f.vx = Math.cos(f.a) * f.s + dvx; f.vy = Math.sin(f.a) * f.s + dvy; if (faceA !== null && f.s < 4) f.a = angTo(f.a, faceA, k.turn * dt); }
      else {
        const wa = Math.atan2(dvy, dvx), diff = angDiff(f.a, wa);
        f.a = angTo(f.a, wa, (3.6 - 1.9 * Math.min(1, f.s / k.speed)) * dt);
        const goal = want * Math.max(0.3, Math.cos(diff)); f.s += clamp(goal - f.s, -70 * dt, 34 * dt);
        f.vx = Math.cos(f.a) * f.s; f.vy = Math.sin(f.a) * f.s;
      }
    } else {
      const ax = dvx - f.vx, ay = dvy - f.vy, am = Math.hypot(ax, ay), lim = 70 * dt;
      if (am > lim) { f.vx += ax / am * lim; f.vy += ay / am * lim; } else { f.vx = dvx; f.vy = dvy; }
      if (faceA !== null) f.a = angTo(f.a, faceA, faceRate * dt);
    }
    f.x += (f.vx + f.kvx) * dt; f.y += (f.vy + f.kvy) * dt;
    const dec = Math.exp(-9 * dt); f.kvx *= dec; f.kvy *= dec;
  }
  /* a strike lands or doesn't: the struck fighter is knocked back and staggers for a moment */
  function land(f, e) {
    const od = odds(f, e), dx = e.x - f.x, dy = e.y - f.y, d = Math.hypot(dx, dy) || 1, ux = dx / d, uy = dy / d;
    if (od.back) { hurt(f, 2); f.kvx -= ux * 20; f.kvy -= uy * 20; f.stun = 0.5; f.s = 0; }
    if (rand() < od.p) {
      const w = (od.first ? 30 : 9) * (e.kind === 'rider' ? 0.4 : 1);
      e.kvx += ux * w; e.kvy += uy * w; e.stun = 0.25; hurt(e, od.dmg);
      sim.sparks.push({ x: e.x - ux * KIND[e.kind].r, y: e.y - uy * KIND[e.kind].r, t: sim.t, hit: true });
    } else { f.kvx -= ux * 3; f.kvy -= uy * 3; sim.sparks.push({ x: e.x - ux * KIND[e.kind].r, y: e.y - uy * KIND[e.kind].r, t: sim.t, hit: false }); }
  }
  /* each archer picks its own mark (the nearest of three it glances at), takes a moment to draw, then looses */
  function aimAndLoose(f, dt) {
    if (f.aim > 0) { f.aim -= dt; if (f.aim <= 0) { if (f.tg && f.tg.alive) loose(f, f.tg); f.tg = null; } return; }
    f.cool -= dt; if (f.cool > 0 || Math.hypot(f.vx, f.vy) > 2) return;
    f.cool = 1.5 + rand() * 1.1;
    const t = f.q.target; if (!t || !t.alive) return;
    const live = t.f.filter(o => o.alive); if (!live.length) return;
    let g = null, gd = 1e9; for (let i = 0; i < 3; i++) { const c = live[(rand() * live.length) | 0], d = Math.hypot(c.x - f.x, c.y - f.y); if (d < gd) { gd = d; g = c; } }
    if (gd > KIND.archer.range + 25) return;
    f.tg = g; f.aim = 0.35;
  }
  function act(f, dt) {
    const q = f.q, k = KIND[f.kind];
    if (q.state === 'rout') { f.a = q.runA; f.x += Math.cos(q.runA) * k.speed * 1.2 * dt; f.y += Math.sin(q.runA) * k.speed * 1.2 * dt; if (f.x < -6 || f.x > 276 || f.y < -6 || f.y > 486) f.alive = false; return; }
    if (q.o === null) actNow(f, dt); else actOwn(f, dt);
  }
  function separate() {
    for (const f of sim.fighters) { if (!f.alive) continue; const rf = KIND[f.kind].r, cx = (f.x / CELL + 1) | 0, cy = (f.y / CELL + 1) | 0;
      for (let yy = cy - 1; yy <= cy + 1; yy++) { if (yy < 0 || yy >= GH) continue; for (let xx = cx - 1; xx <= cx + 1; xx++) { if (xx < 0 || xx >= GW) continue; const cell = grid[yy * GW + xx]; if (!cell) continue;
        for (const o of cell) { if (o === f || !o.alive) continue; const dx = f.x - o.x, dy = f.y - o.y, d = Math.hypot(dx, dy), min = rf + KIND[o.kind].r;
          if (d < min && d > 0.001) { const w = o.kind === 'rider' && f.kind !== 'rider' ? 0.8 : f.kind === 'rider' && o.kind !== 'rider' ? 0.2 : 0.5, push = (min - d) * w * 0.6; f.x += dx / d * push; f.y += dy / d * push; } } } } }
  }
  function census() {
    for (const q of sim.squads) { let n = 0, sx = 0, sy = 0, ax = 0, ay = 0, hw = 0, hn = 0, held = 0; const ca = Math.cos(q.a), sa = Math.sin(q.a);
      for (const f of q.f) if (f.alive) { n++; sx += f.x; sy += f.y; ax += f.ox; ay += f.oy; hw = Math.max(hw, Math.abs(f.ox));
        /* how far the fighters who are fighting stand behind their places: the squad holds its places back for them */
        if (f.foe) { hn++; held += (q.x - sa * f.ox - ca * f.oy - f.x) * ca + (q.y + ca * f.ox - sa * f.oy - f.y) * sa; } }
      q.alive = n; q.held = hn ? held / hn : 0; if (n) { q.mx = sx / n; q.my = sy / n; q.halfW = hw; ax /= n; ay /= n; q.lag = Math.hypot(q.x - sa * ax - ca * ay - q.mx, q.y + ca * ax - sa * ay - q.my); } }
  }
  sim.step = function (dt) {
    sim.t += dt;
    grid = new Array(GW * GH);
    for (const f of sim.fighters) if (f.alive) { const c = clamp((f.y / CELL + 1) | 0, 0, GH - 1) * GW + clamp((f.x / CELL + 1) | 0, 0, GW - 1); (grid[c] || (grid[c] = [])).push(f); f.eng = 0; }
    for (const f of sim.fighters) if (f.alive && f.foe && f.foe.alive) f.foe.eng++;
    census();
    for (const q of sim.squads) if (q.alive) think(q, dt);
    for (const q of sim.squads) q.contact = 0;
    for (const f of sim.fighters) if (f.alive) act(f, dt);
    separate();
    for (const f of sim.fighters) if (f.alive && f.q.state !== 'rout') { const r = KIND[f.kind].r; f.x = clamp(f.x, r, 270 - r); f.y = clamp(f.y, r, 480 - r); }
    for (let i = sim.arrows.length - 1; i >= 0; i--) { const w = sim.arrows[i]; if (sim.t < w.t0 + w.T) continue; sim.arrows.splice(i, 1);
      let hit = null, hd = 4.5; for (const o of sim.fighters) if (o.alive && o.team !== w.team) { const d = Math.hypot(o.x - w.x1, o.y - w.y1); if (d < hd) { hd = d; hit = o; } }
      if (hit && rand() < (hit.kind === 'spear' ? 0.3 : 0.55)) hurt(hit, 1); }
    while (sim.sparks.length && sim.t - sim.sparks[0].t > 0.25) sim.sparks.shift();
    if (sim.winner === null) {
      const live = sim.squads.filter(q => q.alive && q.state !== 'rout'), has = [live.some(q => q.team === 0), live.some(q => q.team === 1)];
      if (!has[0] || !has[1]) sim.winner = has[0] ? 0 : has[1] ? 1 : -1; else if (sim.t > 240) sim.winner = -1;
    }
  };
  sim.count = team => { let n = 0; for (const q of sim.squads) if (q.team === team && q.state !== 'rout') n += q.alive; return n; };
  return sim;
}
let nextId = 1;
const sq = (side, kind, x, y, cols, rows) => ({ id: nextId++, side, kind, x, y, cols, rows });
const SCENES = {
  mixed: { name: 'Mixed armies', make: () => [
    sq(0, 'spear', 92, 362, 9, 3), sq(0, 'spear', 178, 362, 9, 3), sq(0, 'archer', 135, 404, 11, 2), sq(0, 'rider', 240, 380, 3, 3),
    sq(1, 'spear', 135, 122, 12, 4), sq(1, 'archer', 135, 76, 13, 2), sq(1, 'rider', 36, 108, 3, 4), sq(1, 'rider', 234, 108, 3, 4)] },
  lines: { name: 'Line against line', make: () => [sq(0, 'spear', 135, 350, 22, 4), sq(1, 'spear', 135, 130, 14, 6)] },
  turn: { name: 'Having to turn', make: () => [sq(0, 'spear', 110, 300, 14, 4), sq(1, 'spear', 110, 215, 5, 2), sq(1, 'spear', 232, 400, 6, 8)] },
  hunt: { name: 'Riders after archers', make: () => [
    sq(1, 'archer', 135, 86, 12, 2), sq(1, 'spear', 135, 150, 8, 3),
    sq(0, 'rider', 40, 390, 4, 4), sq(0, 'rider', 230, 390, 4, 4), sq(0, 'archer', 135, 410, 12, 2), sq(0, 'spear', 135, 345, 10, 3)] },
  big: { name: 'A bigger battle', make: () => [
    sq(0, 'spear', 48, 330, 16, 5), sq(0, 'spear', 135, 330, 16, 5), sq(0, 'spear', 222, 330, 16, 5), sq(0, 'archer', 88, 392, 14, 3), sq(0, 'archer', 182, 392, 14, 3), sq(0, 'rider', 26, 430, 4, 4), sq(0, 'rider', 244, 430, 4, 4),
    sq(1, 'spear', 48, 150, 16, 5), sq(1, 'spear', 135, 150, 16, 5), sq(1, 'spear', 222, 150, 16, 5), sq(1, 'archer', 88, 88, 14, 3), sq(1, 'archer', 182, 88, 14, 3), sq(1, 'rider', 26, 50, 4, 4), sq(1, 'rider', 244, 50, 4, 4)] },
};
/*SIM-END*/
if (typeof module !== 'undefined') module.exports = { makeBattle, SCENES, WAYS, KIND };
