use crate::gameplay::{
    entities::Entity,
    inventory::{Bag, Stack, Storage},
};
use crate::{
    gameplay::player::{Effect, Player},
    world::lighting::rebuild,
};
use crate::{
    gameplay::redstone::Circuit,
    world::persistence::{load_chunk, Action, Session},
};
use crate::{
    gameplay::registry::Registry,
    meshing::greedy,
    world::{chunk::*, generator::generate},
};
use glam::Vec3;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::{
    sync::Arc,
    thread,
    time::{Duration, Instant},
};
use tauri::{ipc::Response, State};
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Input {
    pub yaw: f32,
    pub pitch: f32,
    pub keys: u16,
    pub slot: usize,
}
type Delivery = (Key, Result<Chunk, String>, bool);
pub struct Game {
    deliveries: (
        std::sync::mpsc::Sender<Delivery>,
        std::sync::mpsc::Receiver<Delivery>,
    ),
    pub w: World,
    pub session: Session,
    pub circuit: Circuit,
    pub bag: Bag,
    pub stores: Vec<Storage>,
    pub entities: Vec<Entity>,
    pub next_uid: u64,
    pub player: Player,
    pub events: Vec<Effect>,
    pub pos: Vec3,
    pub input: Input,
    pending_keys: u16,
    pub ticks: u64,
    pub tick_ms: f32,
    pub mesh_ms: f32,
    pub epoch: u64,
    pub paused: bool,
    pub last_center: Key,
}
pub type Shared = Arc<Mutex<Game>>;
pub fn new_game(reg: Arc<Registry>, seed: u64) -> Shared {
    let mut w = World::new(reg, seed);
    let mut c = generate(seed, (0, 0));
    rebuild(&mut c, &w.reg);
    w.insert((0, 0), c);
    let pos = Vec3::new(8.5, w.surface(8, 8) as f32 + 1., 8.5);
    Arc::new(Mutex::new(Game {
        deliveries: std::sync::mpsc::channel(),
        w,
        session: Session::default(),
        circuit: Circuit::default(),
        bag: Bag::default(),
        stores: Vec::new(),
        entities: Vec::new(),
        next_uid: 0,
        player: Player::default(),
        events: Vec::new(),
        pos,
        input: Input::default(),
        pending_keys: 0,
        ticks: 4000,
        tick_ms: 0.,
        mesh_ms: 0.,
        epoch: 0,
        paused: false,
        last_center: (0, 0),
    }))
}
fn dist(a: Key, b: Key) -> i32 {
    (a.0 - b.0).abs().max((a.1 - b.1).abs())
}
impl Game {
    pub fn tick(&mut self) {
        let held = self.input.keys;
        self.input.keys |= std::mem::take(&mut self.pending_keys);
        if !self.run_step() {
            return;
        }
        self.ticks += 1;
        self.signal();
        self.advance();
        self.actors();
        self.survival();
        for p in self.w.simulate(self.ticks) {
            self.event(p.as_vec3(), "hiss", 21);
        }
        if !self.session.replay {
            self.input.keys = held;
        }
        self.w.relight();
        if self.session.elapsed % 1200 == 0 {
            if let Err(e) = self.save() {
                self.session.error = Some(e)
            }
        }
    }
    fn stream(&mut self) {
        let center = key(self.pos.floor().as_ivec3());
        if self.last_center != center
            || self.w.chunks.len() > ((self.w.radius * 2 + 5).pow(2)) as usize
        {
            if let Err(e) = self
                .queue_save(Some((center, self.w.radius + 2)))
                .and_then(|_| self.flush())
            {
                self.session.error = Some(e);
                return;
            }
        }
        let w = &mut self.w;
        let r = w.radius;
        if self.last_center != center {
            for c in w.chunks.iter() {
                let k = *c.key();
                if dist(k, self.last_center) > r && dist(k, center) <= r {
                    w.updates.insert(k);
                }
            }
            self.last_center = center;
        }
        let retired: Vec<_> = w
            .chunks
            .iter()
            .filter_map(|entry| {
                let k = *entry.key();
                (dist(k, center) > r + 2 && (!entry.read().dirty || self.session.dir.is_none()))
                    .then_some(k)
            })
            .collect();
        for k in retired {
            w.retire(k);
        }
        // Workers never acquire the simulation lock. Lighting can safely use the same Rayon pool.
        while let Ok((k, result, modified)) = self.deliveries.1.try_recv() {
            w.pending.remove(&k);
            if dist(center, k) > r + 2 || w.chunks.contains_key(&k) {
                continue;
            }
            match result {
                Ok(c) => {
                    w.insert(k, c);
                    if modified {
                        w.lighting.insert(k);
                    }
                }
                Err(e) => {
                    self.session.error = Some(e);
                    self.paused = true;
                    return;
                }
            }
        }
        let mut requests = Vec::new();
        for x in -r..=r {
            for z in -r..=r {
                let k = (center.0 + x, center.1 + z);
                if !w.chunks.contains_key(&k) && !w.pending.contains(&k) && !w.restore(k) {
                    requests.push((x * x + z * z, k))
                }
            }
        }
        requests.sort_unstable();
        for (_, k) in requests
            .into_iter()
            .take(8usize.saturating_sub(w.pending.len()))
        {
            w.pending.insert(k);
            let tx = self.deliveries.0.clone();
            let seed = w.seed;

            let reg = w.reg.clone();
            let dir = self.session.dir.clone();
            rayon::spawn(move || {
                let chunk = load_chunk(dir.as_deref(), k, seed, &reg);
                let modified =
                    dir.is_some_and(|d| d.join(format!("region_{}_{}.bshaft", k.0, k.1)).exists());
                let _ = tx.send((k, chunk, modified));
            });
        }
    }
}
pub fn ticker(s: &Shared) {
    let shared = Arc::downgrade(s);
    thread::spawn(move || {
        let mut next = Instant::now();
        while let Some(s) = shared.upgrade() {
            {
                let mut g = s.lock();
                if !g.paused {
                    let start = Instant::now();
                    g.tick();
                    g.stream();
                    g.tick_ms = start.elapsed().as_secs_f32() * 1000.;
                }
            }
            next += Duration::from_millis(50);
            if next.elapsed() > Duration::from_millis(250) {
                next = Instant::now()
            }
            thread::sleep(next.saturating_duration_since(Instant::now()));
        }
    });
}
#[derive(Serialize)]
pub struct Frame {
    elapsed: u64,
    challenge: bool,
    replay: bool,
    corners: Vec<glam::IVec3>,
    error: Option<String>,
    yaw: f32,
    pitch: f32,
    slot: usize,
    bag: Bag,
    station: Option<Storage>,
    recipe: Stack,
    armor: u8,
    entities: Vec<Entity>,
    player: Player,
    events: Vec<Effect>,
    held: u16,
    pos: Vec3,
    ticks: u64,
    radius: i32,
    updated: Vec<Key>,
    chunks: usize,
    tick: f32,
    mesh: f32,
    ram: usize,
}
#[tauri::command]
pub fn frame(s: State<'_, Shared>, input: Input) -> Frame {
    let mut g = s.lock();
    if !g.session.replay {
        g.pending_keys |= input.keys & !g.input.keys;
        g.input = input;
    }
    let ram = std::fs::read_to_string("/proc/self/statm")
        .ok()
        .and_then(|v| v.split_whitespace().nth(1)?.parse::<usize>().ok())
        .map_or(g.w.chunks.len() * 192 / 1024, |n| n / 256);
    Frame {
        elapsed: g.session.elapsed,
        challenge: g.session.challenge,
        replay: g.session.replay,
        corners: g.session.corners.clone(),
        error: g.session.error.clone(),
        yaw: g.input.yaw,
        pitch: g.input.pitch,
        slot: g.input.slot,
        bag: g.bag.clone(),
        armor: g.bag.defense(&g.w.reg),
        station: g
            .stores
            .iter()
            .find(|s| s.p == g.bag.location && s.kind == g.bag.open)
            .cloned(),
        recipe: g.bag.recipe(&g.w.reg),
        entities: g.entities.clone(),
        player: g.player.clone(),
        held: g.held(),
        events: std::mem::take(&mut g.events),
        pos: g.pos,
        ticks: g.ticks,
        radius: g.w.radius,
        updated: g.w.updates.drain().collect(),
        chunks: g.w.chunks.len(),
        tick: g.tick_ms,
        mesh: g.mesh_ms,
        ram,
    }
}
#[tauri::command]
pub async fn mesh(s: State<'_, Shared>, x: i32, z: i32) -> Result<Response, String> {
    let k = (x, z);
    let (chunks, r, p) = {
        let g = s.lock();
        (g.w.near(k), g.w.reg.clone(), g.pos)
    };
    let start = Instant::now();
    let (tx, rx) = tokio::sync::oneshot::channel();
    rayon::spawn(move || {
        let _ = tx.send(greedy::build(k, chunks, &r, p));
    });
    let data = rx.await.map_err(|e| e.to_string())?;
    s.lock().mesh_ms = start.elapsed().as_secs_f32() * 1000.;
    Ok(Response::new(data))
}
#[tauri::command]
pub fn command(s: State<'_, Shared>, line: String) -> Result<String, String> {
    let mut g = s.lock();
    let a: Vec<_> = line.split_whitespace().collect();
    if g.session.challenge
        && matches!(
            a.first().copied(),
            Some("/tp" | "/give" | "/gamemode" | "/fly" | "/time")
        )
    {
        return Err("Недоступно в испытании".into());
    }
    if g.session.replay
        && matches!(
            a.first().copied(),
            Some("/inventory" | "/close" | "/blueprint")
        )
    {
        return Err("Идёт повтор".into());
    }
    match a.as_slice() {
        ["/fly"] => {
            g.player.movement.fly = !g.player.movement.fly;
        }
        ["/gamemode", mode @ ("survival" | "spectator" | "creative")] => {
            g.player.mode = mode.to_string();
            g.player.movement.fly = *mode == "spectator";
        }
        ["/save"] => g.save()?,
        ["/menu"] => {
            g.save()?;
            g.paused = true;
            g.session.dir = None;
            g.epoch += 1;
            g.w.chunks.clear();
            g.w.clear_cache();
            g.w.pending.clear();
            g.deliveries = std::sync::mpsc::channel();
            g.session.log.clear();
            g.stores.clear();
            g.entities.clear();
        }
        ["/pause"] => g.paused = true,
        ["/resume"] => g.paused = false,
        ["/blueprint"] => return g.blueprint(),
        ["/inventory"] => {
            if g.bag.open == 0 {
                g.action(Action::Open)
            } else {
                g.action(Action::Close)
            }
        }
        ["/close"] => g.action(Action::Close),
        ["/give", k, ..] => {
            let Some(id) = g.w.reg.id(k).filter(|v| *v != 0) else {
                return Err("Предмет не найден".into());
            };
            let n = a
                .get(2)
                .map_or(Ok(1), |v| v.parse::<u16>())
                .map_err(|_| "Количество")?
                .clamp(1, 64);
            let r = g.w.reg.clone();
            let v = g.bag.add(&r, Stack::new(id, n));
            if v.n > 0 {
                let p = g.pos;
                g.drop_at(p, v)
            }
        }
        ["/seed"] => return Ok(g.w.seed.to_string()),
        ["/tp", x, y, z] => {
            let parse = |v: &str| {
                v.parse::<f32>()
                    .ok()
                    .filter(|n| n.abs() < 2_000_000.)
                    .ok_or("Неверные координаты")
            };
            g.pos = Vec3::new(parse(x)?, parse(y)?.clamp(1., 320.), parse(z)?);
        }
        ["/time", "set", v] => {
            g.ticks = match *v {
                "day" => 5000,
                "night" => 18000,
                _ => v.parse::<u64>().map_err(|_| "Неверное время")? % 24000,
            }
        }
        ["/radius", v] => {
            g.queue_save(None)?;
            g.flush()?;
            g.w.radius = v.parse::<i32>().map_err(|_| "Дальность 2–16")?.clamp(2, 16);
            let keys: Vec<_> = g.w.chunks.iter().map(|v| *v.key()).collect();
            g.w.updates.extend(keys);
        }
        _ => return Err("Неизвестная команда".into()),
    }
    Ok(line)
}

#[tauri::command]
pub fn slot(s: State<'_, Shared>, index: usize, right: bool, shift: bool) {
    let mut g = s.lock();
    if !g.session.replay {
        g.action(Action::Slot(index, right, shift));
    }
}
#[test]
fn streaming_is_bounded() -> Result<(), Box<dyn std::error::Error>> {
    let game = new_game(Arc::new(crate::gameplay::registry::load()?), 22);
    let mut g = game.lock();
    g.w.radius = 2;
    let mut references = Vec::new();
    for i in 0..15 {
        let k = (i * 15, 0);
        g.pos.x = k.0 as f32 * 16. + 0.5;
        g.w.insert(k, Chunk::default());
        references.push(Arc::downgrade(g.w.chunks.get(&k).ok_or("chunk")?.value()));
        g.stream();
        g.w.updates.clear();
        assert!(g.w.chunks.len() <= 81);
        assert!(g.w.pending.len() <= 8);
    }
    assert!(references[..14].iter().all(|v| v.upgrade().is_none()));
    Ok(())
}
