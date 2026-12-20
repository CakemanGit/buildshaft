use super::{chunk::*, generator::generate, lighting::rebuild};
use crate::{
    gameplay::{
        entities::Entity,
        inventory::{Bag, Storage},
        player::Player,
        redstone::Circuit,
        registry::Registry,
    },
    ipc::commands::{new_game, Game, Input, Shared},
};
use glam::{IVec3 as P, Vec3};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc::{self, SyncSender},
    thread,
};
use tauri::{AppHandle, Manager, State};
type Res<T> = Result<T, String>;
fn err(e: impl ToString) -> String {
    e.to_string()
}
fn region(dir: &Path, k: Key) -> PathBuf {
    dir.join(format!("region_{}_{}.bshaft", k.0, k.1))
}
fn encode(c: &Chunk) -> Vec<u8> {
    let mut data = Vec::from(*b"BS01");
    data.extend(c.biome);
    let mut start = 0;
    while start < SIZE {
        let val = c.cells[start];
        let mut end = start + 1;
        while end < SIZE && end - start < 65535 && c.cells[end] == val {
            end += 1
        }
        data.extend_from_slice(&val.to_le_bytes());
        data.extend_from_slice(&((end - start) as u16).to_le_bytes());
        start = end
    }
    lz4_flex::compress_prepend_size(&data)
}
fn decode(src: &[u8], r: &Registry) -> Res<Chunk> {
    if src.len() < 8 || u32::from_le_bytes([src[0], src[1], src[2], src[3]]) > 4 * SIZE as u32 + 260
    {
        return Err("Неверный размер региона".into());
    }
    let data = lz4_flex::decompress_size_prepended(src).map_err(err)?;
    if data.len() < 264 || &data[..4] != b"BS01" || data.len() % 4 != 0 {
        return Err("Формат региона".into());
    }
    let mut c = Chunk::default();
    c.biome.copy_from_slice(&data[4..260]);
    let mut offset = 0;
    for v in data[260..].chunks_exact(4) {
        let id = u16::from_le_bytes([v[0], v[1]]);
        let n = u16::from_le_bytes([v[2], v[3]]) as usize;
        if n == 0 || offset + n > SIZE || (id & 4095) as usize >= r.blocks.len() {
            return Err("Повреждён RLE".into());
        }
        c.cells[offset..offset + n].fill(id);
        offset += n
    }
    if offset != SIZE {
        return Err("Неполный чанк".into());
    }
    Ok(c)
}
pub fn load_chunk(dir: Option<&Path>, k: Key, seed: u64, r: &Registry) -> Res<Chunk> {
    let path = dir.map(|path| region(path, k)).filter(|p| p.exists());
    let mut c = if let Some(p) = path {
        decode(&fs::read(p).map_err(err)?, r)?
    } else {
        generate(seed, k)
    };
    rebuild(&mut c, r);
    Ok(c)
}
pub fn atomic(path: &Path, bytes: &[u8]) -> Res<()> {
    let tmp = path.with_extension("part");
    fs::write(&tmp, bytes).map_err(err)?;
    fs::rename(tmp, path).map_err(err)
}
enum Work {
    Save(PathBuf, Box<Chunk>),
    Barrier(mpsc::Sender<Res<()>>),
}
pub struct Writer(SyncSender<Work>);
impl Writer {
    fn new() -> Self {
        let (tx, rx) = mpsc::sync_channel(32);
        thread::spawn(move || {
            let mut problem = None;
            for job in rx {
                match job {
                    Work::Save(p, c) => {
                        if let Err(e) = atomic(&p, &encode(&c)) {
                            problem = Some(e)
                        }
                    }
                    Work::Barrier(reply) => {
                        let _ = reply.send(problem.clone().map_or(Ok(()), Err));
                    }
                }
            }
        });
        Self(tx)
    }
    fn finish(&self) -> Res<()> {
        let (tx, rx) = mpsc::channel();
        self.0.send(Work::Barrier(tx)).map_err(err)?;
        rx.recv().map_err(err)?
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub enum Action {
    Slot(usize, bool, bool),
    Open,
    Close,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Step {
    input: Input,
    actions: Vec<Action>,
}
#[derive(Default)]
pub struct Session {
    pub dir: Option<PathBuf>,
    pub elapsed: u64,
    pub challenge: bool,
    pub replay: bool,
    pub log: Vec<Step>,
    pub actions: Vec<Action>,
    pub error: Option<String>,
    pub corners: Vec<P>,
    writer: Option<Writer>,
    pending: bool,
}
#[derive(Serialize, Deserialize)]
struct Level {
    seed: u64,
    ticks: u64,
    elapsed: u64,
    pos: Vec3,
    player: Player,
    bag: Bag,
    stores: Vec<Storage>,
    entities: Vec<Entity>,
    next_uid: u64,
    active: Vec<P>,
    circuit: Circuit,
    challenge: bool,
    input: Input,
}
impl Game {
    pub fn queue_save(&mut self, evict: Option<(Key, i32)>) -> Res<()> {
        let Some(dir) = &self.session.dir else {
            return Ok(());
        };
        let writer = self.session.writer.get_or_insert_with(Writer::new);
        for entry in self.w.chunks.iter() {
            let k = *entry.key();
            if let Some((center, r)) = evict {
                if (center.0 - k.0).abs().max((center.1 - k.1).abs()) <= r {
                    continue;
                }
            }
            if !entry.read().dirty {
                continue;
            }
            let mut c = entry.write();
            writer
                .0
                .send(Work::Save(region(dir, k), Box::new(c.clone())))
                .map_err(err)?;
            c.dirty = false;
            self.session.pending = true;
        }
        Ok(())
    }
    pub fn flush(&mut self) -> Res<()> {
        if self.session.pending {
            if let Some(writer) = &self.session.writer {
                writer.finish()?
            }
            self.session.pending = false
        }
        Ok(())
    }
    pub fn save(&mut self) -> Res<()> {
        if self.session.dir.is_none() || self.session.replay {
            return Ok(());
        }
        self.queue_save(None)?;
        self.flush()?;
        let Some(dir) = &self.session.dir else {
            return Ok(());
        };
        let level = Level {
            seed: self.w.seed,
            ticks: self.ticks,
            elapsed: self.session.elapsed,
            pos: self.pos,
            player: self.player.clone(),
            bag: self.bag.clone(),
            stores: self.stores.clone(),
            entities: self.entities.clone(),
            next_uid: self.next_uid,
            active: self.w.scheduled(),
            circuit: self.circuit.clone(),
            challenge: self.session.challenge,
            input: self.input.clone(),
        };
        if level.challenge {
            atomic(
                &dir.join("run.replay"),
                &bincode::serialize(&self.session.log).map_err(err)?,
            )?
        }
        atomic(
            &dir.join("level.json"),
            &serde_json::to_vec(&level).map_err(err)?,
        )
    }
    pub fn action(&mut self, a: Action) {
        if self.session.challenge && !self.session.replay {
            self.session.actions.push(a.clone())
        }
        match a {
            Action::Slot(i, right, shift) => self.slot_action(i, right, shift),
            Action::Open => self.bag.open = 1,
            Action::Close => self.close_box(),
        }
    }
    pub fn run_step(&mut self) -> bool {
        if self.session.challenge {
            // Keep the simulated area deterministic while the render perimeter streams asynchronously.
            let (x, z) = key(self.pos.floor().as_ivec3());
            for a in x - 2..=x + 2 {
                for b in z - 2..=z + 2 {
                    if !self.w.chunks.contains_key(&(a, b)) && !self.w.restore((a, b)) {
                        match load_chunk(
                            self.session.dir.as_deref(),
                            (a, b),
                            self.w.seed,
                            &self.w.reg,
                        ) {
                            Ok(c) => self.w.insert((a, b), c),
                            Err(e) => {
                                self.session.error = Some(e);
                                return false;
                            }
                        }
                    }
                }
            }
            if self.session.replay {
                let Some(step) = self.session.log.get(self.session.elapsed as usize).cloned()
                else {
                    self.paused = true;
                    return false;
                };
                self.input = step.input;
                for a in step.actions {
                    self.action(a)
                }
            } else {
                self.session.log.push(Step {
                    input: self.input.clone(),
                    actions: std::mem::take(&mut self.session.actions),
                })
            }
        }
        self.session.elapsed += 1;
        true
    }
    pub fn open_dir(&mut self, dir: PathBuf, seed: u64, action: &str) -> Res<()> {
        self.save()?;
        let saved = dir.join("level.json");
        let existing = matches!(action, "load" | "replay");
        if !existing && saved.exists() {
            return Err("Это имя уже занято".into());
        }
        let level: Option<Level> = if existing {
            Some(serde_json::from_slice(&fs::read(saved).map_err(err)?).map_err(err)?)
        } else {
            None
        };
        let seed = level.as_ref().map_or(seed, |v| v.seed);
        let instance = new_game(self.w.reg.clone(), seed);
        let mut g = std::sync::Arc::try_unwrap(instance)
            .map_err(|_| "Мир занят")?
            .into_inner();
        g.epoch = self.epoch + 1;
        g.paused = false;
        g.w.radius = self.w.radius;
        fs::create_dir_all(&dir).map_err(err)?;
        g.session.challenge = action == "challenge" || level.as_ref().is_some_and(|v| v.challenge);
        g.session.replay = action == "replay";
        if g.session.challenge && existing {
            g.session.log = bincode::deserialize(&fs::read(dir.join("run.replay")).map_err(err)?)
                .map_err(err)?
        }
        if !g.session.replay {
            if let Some(l) = level {
                if l.bag.slots.len() != 49
                    || l.stores
                        .iter()
                        .any(|s| s.slots.len() != if s.kind == 19 { 27 } else { 3 })
                    || !l.pos.is_finite()
                {
                    return Err("Ошибка структуры сохранения".into());
                }
                g.input = l.input;
                g.input.keys = 0;
                g.ticks = l.ticks;
                g.session.elapsed = l.elapsed;
                g.pos = l.pos;
                g.player = l.player;
                g.bag = l.bag;
                g.stores = l.stores;
                g.entities = l.entities;
                g.next_uid = l.next_uid;
                g.circuit = l.circuit;
                g.w.active = l.active.into_iter().collect();
                g.w.chunks.clear();
                g.w.updates.clear();
                let center = key(g.pos.floor().as_ivec3());
                let chunk = load_chunk(Some(&dir), center, seed, &g.w.reg)?;
                g.w.insert(center, chunk);
            }
            g.session.dir = Some(dir);
            g.save()?;
        }
        *self = g;
        Ok(())
    }
    pub fn blueprint(&mut self) -> Res<String> {
        let p = self.hit().ok_or("Наведите прицел на блок")?.p;
        if self.session.corners.len() >= 2 {
            self.session.corners.clear()
        }
        if self.session.corners.is_empty() {
            self.session.corners.push(p);
            return Ok("Первая точка".into());
        }
        let a = self.session.corners[0].min(p);
        let b = self.session.corners[0].max(p);
        if (b - a).max_element() > 63 {
            return Err("Максимум 64 × 64 × 64".into());
        }
        let dir = self.session.dir.as_ref().ok_or("Нет активного мира")?;
        let mut data = Vec::from(*b"BPR1");
        data.extend_from_slice(bytemuck::cast_slice(&(b - a + P::ONE).to_array()));
        for y in a.y..=b.y {
            for z in a.z..=b.z {
                for x in a.x..=b.x {
                    data.extend_from_slice(&self.w.get(P::new(x, y, z)).to_le_bytes())
                }
            }
        }
        let name = format!("plan_{}.bprint", self.session.elapsed);
        atomic(&dir.join(&name), &data)?;
        self.session.corners.push(p);
        Ok(name)
    }
}
#[derive(Serialize)]
pub struct Entry {
    name: String,
    seed: String,
    elapsed: u64,
    challenge: bool,
}
#[tauri::command]
pub fn worlds(app: AppHandle) -> Res<Vec<Entry>> {
    let path = app.path().app_data_dir().map_err(err)?.join("worlds");
    fs::create_dir_all(&path).map_err(err)?;
    let mut list: Vec<_> = fs::read_dir(path)
        .map_err(err)?
        .flatten()
        .filter_map(|d| {
            if !d.file_type().ok()?.is_dir() {
                return None;
            }
            let level: Level =
                serde_json::from_slice(&fs::read(d.path().join("level.json")).ok()?).ok()?;
            Some(Entry {
                name: d.file_name().to_string_lossy().into_owned(),
                seed: level.seed.to_string(),
                elapsed: level.elapsed,
                challenge: level.challenge,
            })
        })
        .collect();
    list.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(list)
}
#[tauri::command]
pub fn enter(
    app: AppHandle,
    s: State<'_, Shared>,
    name: String,
    seed: String,
    action: String,
) -> Res<Input> {
    let name = name.trim();
    if name.is_empty()
        || name.chars().count() > 36
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || " _-".contains(c))
    {
        return Err("Имя должно содержать от 1 до 36 букв, цифр, пробелов, _ или -".into());
    }
    let dir = app
        .path()
        .app_data_dir()
        .map_err(err)?
        .join("worlds")
        .join(name);
    if dir.is_symlink() {
        return Err("Недопустимый каталог".into());
    }
    let mut g = s.lock();
    g.open_dir(
        dir,
        seed.parse()
            .map_err(|_| "Сид должен быть целым числом от 0 до 18446744073709551615")?,
        &action,
    )?;
    Ok(g.input.clone())
}
#[test]
fn rle_roundtrip() -> Res<()> {
    let r = crate::gameplay::registry::load().map_err(err)?;
    let mut c = Chunk::default();
    c.cells.fill(0xf025);
    let compressed = encode(&c);
    assert_eq!(decode(&compressed, &r)?.cells, c.cells);
    assert!(decode(&compressed[..5], &r).is_err());
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn save_and_replay() -> Res<()> {
        let r = std::sync::Arc::new(crate::gameplay::registry::load().map_err(err)?);
        let game = new_game(r, 1847);
        let mut g = game.lock();
        let dir = std::env::temp_dir().join(format!(
            "buildshaft-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(err)?
                .as_nanos()
        ));
        g.open_dir(dir.clone(), 1847, "challenge")?;
        g.input.keys = 1;
        for _ in 0..5 {
            g.tick()
        }
        g.action(Action::Open);
        g.action(Action::Slot(3, true, false));
        g.action(Action::Close);
        g.input.keys = 16;
        for _ in 0..10 {
            g.tick()
        }
        let end = g.pos;
        g.w.set(P::new(4, 100, 4), 18);
        g.open_box(P::new(4, 100, 4), 18);
        g.stores[0].slots[0] = crate::gameplay::inventory::Stack::new(1003, 2);
        g.close_box();
        g.save()?;
        g.open_dir(dir.clone(), 0, "load")?;
        assert_eq!(g.pos, end);
        assert_eq!(g.stores[0].slots[0].n, 2);
        assert_eq!(g.w.get(P::new(4, 100, 4)), 18);
        g.open_dir(dir.clone(), 0, "replay")?;
        for _ in 0..15 {
            g.tick()
        }
        assert_eq!(g.pos, end);
        assert_eq!(g.session.elapsed, 15);
        assert_eq!(g.w.get(P::new(4, 100, 4)), 0);
        fs::remove_dir_all(dir).map_err(err)?;
        Ok(())
    }
}
