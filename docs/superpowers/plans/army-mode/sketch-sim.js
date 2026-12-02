// The battle rules of the playable sketch Aedan tested on 2026-12-01 and called good
// (https://claude.ai/artifact/DN71TnY6Nq1h5quCC6fpfa). This is the reference for how the first Army build
// behaves: `bpe-army` ports these rules. It is not built or run by the project. Where the plan
// (part-a-engine.md, "How the engine differs from the sketch") says otherwise, the plan wins.
// Field units: the field is 270 wide and 480 tall, y down. UP is -PI/2, DOWN is PI/2, TAU is 2 PI.
// makeBattle(setup, seed, rout): setup is a list of { id, side (0 Blue, 1 Red), kind, x, y, cols, rows }.

const TAU = Math.PI * 2, UP = -Math.PI / 2, DOWN = Math.PI / 2;
const TEAMS = [
  { name: 'Blue', c: '#3d6bff', lite: '#a9bcff', dark: '#1a2a66' },
  { name: 'Red', c: '#e0402a', lite: '#ffb2a3', dark: '#5e190f' },
];
const KIND = {
  spear:  { name: 'Spearmen', r: 2.2, sp: 5.2, speed: 13, hp: 3, reach: 5.5, hit: 0.55, turn: 1.6 },
  archer: { name: 'Archers', r: 1.9, sp: 6.4, speed: 15, hp: 1, reach: 3, hit: 0.3, turn: 5, range: 135 },
  rider:  { name: 'Riders', r: 3.1, sp: 8.5, speed: 36, hp: 4, reach: 4.5, hit: 0.6, turn: 3 },
};
function rng(seed) { let a = seed >>> 0; return () => { a |= 0; a = a + 0x6D2B79F5 | 0; let t = Math.imul(a ^ a >>> 15, 1 | a); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296; }; }
function angTo(a, b, max) { const d = ((b - a + Math.PI) % TAU + TAU) % TAU - Math.PI; return a + Math.max(-max, Math.min(max, d)); }
const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));

/* every squad starts facing its nearest enemy squad */
function faceSetup(setup) {
  for (const s of setup) { let best = null, bd = 1e9; for (const o of setup) if (o.side !== s.side) { const d = Math.hypot(o.x - s.x, o.y - s.y); if (d < bd) { bd = d; best = o; } } s.a = best ? Math.atan2(best.y - s.y, best.x - s.x) : (s.side ? DOWN : UP); }
}
function makeBattle(setup, seed, rout) {
  const sim = { squads: [], fighters: [], arrows: [], fallen: [], t: 0, winner: null, seed, rout: !!rout };
  const rand = rng(seed), CELL = 10, GW = 29, GH = 50; let grid = [];
  function slot(f) { const q = f.q, ca = Math.cos(q.a), sa = Math.sin(q.a); f.sx = q.x - sa * f.ox - ca * f.oy; f.sy = q.y + ca * f.ox - sa * f.oy; }
  faceSetup(setup);
  for (const s of setup) {
    const k = KIND[s.kind], q = { id: s.id, team: s.side, kind: s.kind, x: s.x, y: s.y, a: s.a, n0: s.cols * s.rows, alive: s.cols * s.rows, state: 'advance', word: 'ready', target: null, contact: 0, quiet: 0, stuck: 0, cornered: false, mx: s.x, my: s.y, f: [] };
    for (let r = 0; r < s.rows; r++) for (let c = 0; c < s.cols; c++) { const f = { ox: (c - (s.cols - 1) / 2) * k.sp, oy: (r - (s.rows - 1) / 2) * k.sp, x: 0, y: 0, a: s.a, team: s.side, kind: s.kind, q, hp: k.hp, cool: rand() * 1.2, alive: true, charged: false }; slot(f); f.x = f.sx; f.y = f.sy; q.f.push(f); sim.fighters.push(f); }
    sim.squads.push(q);
  }
  function hurt(f, dmg) { f.hp -= dmg; if (f.hp <= 0 && f.alive) { f.alive = false; sim.fallen.push({ x: f.x, y: f.y, team: f.team, t: sim.t, a: f.a }); } }
  /* back away from a threat; true while there is still room to do it */
  function backAway(q, th, dt, speed) {
    const d = Math.hypot(q.x - th.mx, q.y - th.my) || 1, ox = q.x, oy = q.y;
    q.x = clamp(q.x + (q.x - th.mx) / d * speed * dt, 8, 262); q.y = clamp(q.y + (q.y - th.my) / d * speed * dt, 8, 472);
    q.a = angTo(q.a, Math.atan2(q.y - th.my, q.x - th.mx), 3 * dt);
    if (Math.hypot(q.x - ox, q.y - oy) < speed * dt * 0.35) { q.stuck += dt; if (q.stuck > 0.5) q.cornered = true; } else q.stuck = 0;
  }
  function think(q, dt) {
    const k = KIND[q.kind];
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
        // nothing better than the front of ready spearmen: wait, and give ground if they come on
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
    if (d > 1) { const want = Math.atan2(dy, dx); q.a = angTo(q.a, want, (q.kind === 'rider' ? 2.4 : 1.4) * dt); const s = Math.min(d, speed * dt); q.x += Math.cos(want) * s; q.y += Math.sin(want) * s; }
    q.x = clamp(q.x, 8, 262); q.y = clamp(q.y, 8, 472);
  }
  function strike(f, foe, dt) {
    f.cool -= dt; if (f.cool > 0) return; f.cool = 0.5 + rand() * 0.5;
    let p = KIND[f.kind].hit, dmg = 1;
    const front = Math.cos(foe.a) * (f.x - foe.x) + Math.sin(foe.a) * (f.y - foe.y) > 1;
    if (!front) { dmg = 2; p += 0.2; }
    if (f.kind === 'rider' && !f.charged) { f.charged = true; if (front && foe.kind === 'spear') { p = 0.2; if (rand() < 0.6) hurt(f, 2); } else { p = 0.95; dmg = 3; } }
    if (f.kind === 'spear' && foe.kind === 'rider') p += 0.15;
    if (rand() < p) hurt(foe, dmg);
  }
  function shoot(f, dt) {
    f.cool -= dt; if (f.cool > 0) return; f.cool = 1.5 + rand() * 1.1;
    const t = f.q.target; if (!t || !t.alive) return;
    const live = t.f.filter(o => o.alive), g = live[(rand() * live.length) | 0]; if (!g) return;
    const d = Math.hypot(g.x - f.x, g.y - f.y); if (d > KIND.archer.range + 25) return;
    sim.arrows.push({ x0: f.x, y0: f.y, x1: g.x + (rand() - 0.5) * 9, y1: g.y + (rand() - 0.5) * 9, t0: sim.t, T: 0.45 + d / 190, team: f.team });
  }
  function act(f, dt) {
    const q = f.q, k = KIND[f.kind];
    if (q.state === 'rout') { f.a = q.runA; f.x += Math.cos(q.runA) * k.speed * 1.2 * dt; f.y += Math.sin(q.runA) * k.speed * 1.2 * dt; if (f.x < -6 || f.x > 276 || f.y < -6 || f.y > 486) f.alive = false; return; }
    let foe = null, fd = f.kind === 'rider' ? 30 : 20;
    const cx = (f.x / CELL + 1) | 0, cy = (f.y / CELL + 1) | 0;
    for (let yy = cy - 3; yy <= cy + 3; yy++) { if (yy < 0 || yy >= GH) continue; for (let xx = cx - 3; xx <= cx + 3; xx++) { if (xx < 0 || xx >= GW) continue; const cell = grid[yy * GW + xx]; if (!cell) continue; for (const o of cell) if (o.alive && o.team !== f.team) { const d = Math.hypot(o.x - f.x, o.y - f.y); if (d < fd) { fd = d; foe = o; } } } }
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
  function separate() {
    for (const f of sim.fighters) { if (!f.alive) continue; const rf = KIND[f.kind].r, cx = (f.x / CELL + 1) | 0, cy = (f.y / CELL + 1) | 0;
      for (let yy = cy - 1; yy <= cy + 1; yy++) { if (yy < 0 || yy >= GH) continue; for (let xx = cx - 1; xx <= cx + 1; xx++) { if (xx < 0 || xx >= GW) continue; const cell = grid[yy * GW + xx]; if (!cell) continue;
        for (const o of cell) { if (o === f || !o.alive) continue; const dx = f.x - o.x, dy = f.y - o.y, d = Math.hypot(dx, dy), min = rf + KIND[o.kind].r;
          if (d < min && d > 0.001) { const w = o.kind === 'rider' && f.kind !== 'rider' ? 0.8 : f.kind === 'rider' && o.kind !== 'rider' ? 0.2 : 0.5, push = (min - d) * w * 0.6; f.x += dx / d * push; f.y += dy / d * push; } } } } }
  }
  sim.step = function (dt) {
    sim.t += dt;
    grid = new Array(GW * GH);
    for (const f of sim.fighters) if (f.alive) { const c = clamp((f.y / CELL + 1) | 0, 0, GH - 1) * GW + clamp((f.x / CELL + 1) | 0, 0, GW - 1); (grid[c] || (grid[c] = [])).push(f); }
    for (const q of sim.squads) { let n = 0, sx = 0, sy = 0; for (const f of q.f) if (f.alive) { n++; sx += f.x; sy += f.y; } q.alive = n; if (n) { q.mx = sx / n; q.my = sy / n; } }
    for (const q of sim.squads) if (q.alive) think(q, dt);
    for (const q of sim.squads) q.contact = 0;
    for (const f of sim.fighters) if (f.alive) act(f, dt);
    separate();
    for (let i = sim.arrows.length - 1; i >= 0; i--) { const w = sim.arrows[i]; if (sim.t < w.t0 + w.T) continue; sim.arrows.splice(i, 1);
      let hit = null, hd = 4.5; for (const o of sim.fighters) if (o.alive && o.team !== w.team) { const d = Math.hypot(o.x - w.x1, o.y - w.y1); if (d < hd) { hd = d; hit = o; } }
      if (hit && rand() < (hit.kind === 'spear' ? 0.3 : 0.55)) hurt(hit, 1); }
    if (sim.winner === null) {
      const live = sim.squads.filter(q => q.alive && q.state !== 'rout'), has = [live.some(q => q.team === 0), live.some(q => q.team === 1)];
      if (!has[0] || !has[1]) sim.winner = has[0] ? 0 : has[1] ? 1 : -1; else if (sim.t > 150) sim.winner = -1;
    }
  };
  sim.count = team => { let n = 0; for (const q of sim.squads) if (q.team === team && q.state !== 'rout') n += q.alive; return n; };
  return sim;
}
