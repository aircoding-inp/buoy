//! The pictures of the game that he makes with a key, to show them later with what he writes to a place. They lie in `shots/<game>` with a list
//! of when and where each was made, and go by themselves after a week: what he has used lies with the mark or the words by then.
//! And how much room each game takes on the disk, for the page where he clears it.

use super::*;

const LIST: &str = "list.json";
const KEPT_MS: u64 = 7 * me::DAY_MS;
/// So many of them the page has where he writes: the newest. All of them it has only where he clears them away.
const AT_HAND: usize = 12;

/// `spot`: where he stood, as a mark lies, if that was known. `shelf`: by which name the page has it; `bytes`: how large the file is.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Shot { file: String, at: u64, #[serde(default, skip_serializing_if = "Value::is_null")] spot: Value, #[serde(skip)] shelf: String, #[serde(skip)] bytes: u64 }

/// Those of every game, read when one of them is first asked for; what he called the window for with a key, with another number each time; and
/// what the games weigh, as long as he looks at that.
#[derive(Default)]
pub(super) struct Shots { all: Option<BTreeMap<String, Vec<Shot>>>, come: Option<Value>, calls: u64, weighed: Option<Value> }

impl Program {
    fn shots_at(&self, game: &str) -> PathBuf { self.world.data.join("shots").join(game) }
    /// All that are there; old ones are gone.
    fn shots(&mut self) -> &mut BTreeMap<String, Vec<Shot>> {
        if self.shots.all.is_none() {
            let (now, mut all) = ((self.clock)(), BTreeMap::new());
            for game in std::fs::read_dir(self.world.data.join("shots")).into_iter().flatten().flatten().filter_map(|f| f.file_name().into_string().ok()) {
                let at = self.shots_at(&game);
                let l: Vec<Shot> = std::fs::read(at.join(LIST)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
                let (mut keep, old): (Vec<Shot>, Vec<Shot>) = l.into_iter().filter(|s| at.join(&s.file).is_file()).partition(|s| now < s.at + KEPT_MS);
                for s in &old { let _ = std::fs::remove_file(at.join(&s.file)); }
                for s in &mut keep { s.bytes = std::fs::metadata(at.join(&s.file)).map_or(0, |m| m.len()); s.shelf = self.put(Where::Disk(at.join(&s.file)), ".jpg"); }
                all.insert(game.clone(), keep);
                if !old.is_empty() { self.shots.all = Some(std::mem::take(&mut all)); self.shots_keep(&game); all = self.shots.all.take().unwrap_or_default(); }
            }
            self.shots.all = Some(all);
        }
        self.shots.all.get_or_insert_default()
    }
    fn shots_keep(&mut self, game: &str) {
        let l = self.shots.all.as_ref().and_then(|a| a.get(game)).cloned().unwrap_or_default();
        let r = serde_json::to_vec(&l).map_err(|e| e.to_string()).and_then(|b| files::put(&self.shots_at(game).join(LIST), &b));
        if let Err(e) = r { self.unsaved("the list of his pictures", e); }
    }
    /// What the hub has of the open game: pictures that he made, and that he calls the window.
    pub(super) fn shots_take(&mut self, game: &str, new: Vec<crate::hub::Kept>, wish: Option<crate::hub::Wish>) {
        let (at, now) = (self.shots_at(game), (self.clock)());
        for (i, k) in new.into_iter().enumerate() {
            let file = format!("{}.jpg", now + i as u64);
            if let Err(e) = files::put(&at.join(&file), &k.picture) { self.unsaved("a picture of the game", e); continue; }
            let shelf = self.put(Where::Disk(at.join(&file)), ".jpg");
            let (bytes, known) = (k.picture.len() as u64, k.spot.is_some());
            self.shots().entry(game.into()).or_default().push(Shot { file, at: now, spot: k.spot.unwrap_or_default(), shelf, bytes });
            self.shots_keep(game);
            let here = self.shots().get(game).map_or(0, Vec::len);
            self.world.journal.say(|| format!("a picture of {game} is kept: {bytes} bytes, {}, {here} here", if known { "the place known" } else { "the place not known" }));
        }
        if let Some(w) = wish {
            self.shots.calls += 1;
            self.shots.come = Some(json!({ "n": self.shots.calls, "game": game, "put": w.put, "spot": w.spot }));
            self.world.journal.say(|| format!("the window is called from {game}: {}, {}", if w.put { "a new mark" } else { "the map around him" }, if w.spot.is_some() { "the place known" } else { "the place not known" }));
            (self.world.show)();
        }
    }
    /// The page deletes some of them, has gone where he called it, or looks at what the games weigh.
    pub(super) fn shots_order(&mut self, v: &Value) -> Result<(), String> {
        let t = |k: &str| v[k].as_str().unwrap_or_default();
        match t("what") {
            "drop" => {
                let (game, names): (_, BTreeSet<&str>) = (t("game"), v["files"].as_array().into_iter().flatten().filter_map(Value::as_str).collect());
                let at = self.shots_at(game);
                let (gone, stay): (Vec<Shot>, Vec<Shot>) = self.shots().remove(game).unwrap_or_default().into_iter().partition(|s| names.contains(s.file.as_str()));
                for s in &gone { let _ = std::fs::remove_file(at.join(&s.file)); }
                self.world.journal.say(|| format!("{} pictures of {game} deleted, {} bytes, {} stay", gone.len(), gone.iter().map(|s| s.bytes).sum::<u64>(), stay.len()));
                self.unshelve(gone.into_iter().map(|s| s.shelf).collect());
                self.shots().insert(game.into(), stay);
                self.shots_keep(game);
            }
            "came" => { self.shots.come = None; return Ok(()) }
            "weigh" => {}
            "leave" => { self.shots.weighed = None; return Ok(()) }
            // What a plugin of a game that is not open has fetched, one kind of it.
            "spare" => {
                let w = self.whole(t("plugin")).ok_or("no such plugin")?;
                let m = w.manifests().find(|m| m.id == t("part")).ok_or("no such part")?.clone();
                self.data_of(t("plugin"), &m).drop_group(t("name"))?;
            }
            other => return Err(format!("unknown order \"{other}\" for his pictures")),
        }
        if self.shots.weighed.is_some() || t("what") == "weigh" { self.shots.weighed = Some(self.weighed()); }
        Ok(())
    }
    /// The shelf has been emptied: they get their places there anew when they are next asked for.
    pub(super) fn shots_anew(&mut self) { self.shots.all = None; if self.shots.weighed.is_some() { self.shots.weighed = Some(self.weighed()); } }
    /// The bytes of one, for what he shows with it.
    pub(super) fn shot(&mut self, game: &str, file: &str) -> Option<Vec<u8>> {
        let at = self.shots_at(game);
        self.shots().get(game)?.iter().find(|s| s.file == file).and_then(|s| std::fs::read(at.join(&s.file)).ok())
    }
    /// Those of one game, the newest first, with how many bytes each has.
    fn shots_of(&mut self, game: &str, most: usize) -> Vec<Value> {
        self.shots().get(game).into_iter().flatten().rev().take(most).map(|s| json!({ "file": s.file, "at": s.at, "spot": s.spot, "src": s.shelf, "bytes": s.bytes })).collect()
    }
    pub(super) fn shots_state(&mut self, game: &str) -> Value { json!({ "come": self.shots.come, "all": self.shots_of(game, AT_HAND) }) }
    pub(super) fn weighed_state(&self) -> Option<&Value> { self.shots.weighed.as_ref() }
    /// Game by game: what its plugins weigh, what each of them has fetched, kind by kind, and his pictures of it.
    fn weighed(&mut self) -> Value {
        let none = BTreeMap::new();
        let games: Vec<Value> = self.all_games().into_iter().map(|(game, _)| {
            let (mut plugins, mut parts) = (0, vec![]);
            for id in self.of_game(&game) {
                let Some(f) = self.plugins.get(&id) else { continue };
                plugins += weight(f.folder.clone(), &none);
                let Some(w) = self.whole(&id) else { continue };
                for m in w.manifests() {
                    for g in self.data_of(&id, m).groups(|_| None) { parts.push(json!({ "plugin": id, "part": m.id, "name": g.name, "whole": g.whole, "all": g.all, "here": g.here, "bytes": g.bytes })); }
                }
            }
            json!({ "game": game, "plugins": plugins, "parts": parts, "shots": self.shots_of(&game, usize::MAX) })
        }).collect();
        json!(games)
    }
}
