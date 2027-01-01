//! What a player has from before 0.4.0. Until then one plugin of ours brought a game and another worked in all of them, and what both kept lay
//! in the game's folder. Now each plugin stands by itself in one game: the two become the parts of one, and it goes on with what they kept.
//!
//! Every step can be done again: whatever breaks off is finished at the next start.

use super::*;
use crate::shop::{patient, put_folder};

/// Of ours, without parts, and from a time when that was usual.
fn old<'a>(all: &'a [(PathBuf, Whole, Origin)], brings: bool) -> impl Iterator<Item = &'a (PathBuf, Whole, Origin)> { all.iter().filter(move |(_, w, o)| o.from == Via::Ours && w.is.parts.is_empty() && w.is.game.is_some() == brings) }
fn called(by: &str, id: &str) -> String { format!("{by}-{id}") }
fn say(at: &Path) -> impl Fn(std::io::Error) -> String + '_ { move |e| format!("{}: {e}", at.display()) }

impl Program {
    /// Makes one plugin of two that belong together, without asking anybody for anything. Whether the folders are others now.
    pub(super) fn put_together(&mut self, all: &[(PathBuf, Whole, Origin)]) -> Result<bool, String> {
        let list = self.known().clone();
        let now: BTreeSet<&String> = list.games.iter().flat_map(|g| &g.packs).map(|p| &p.id).collect();
        let new = self.world.data.join("new");
        let mut gone: Vec<&PathBuf> = old(all, false).map(|f| &f.0).collect();
        for (folder, by, since) in old(all, true).filter(|b| !now.contains(&b.1.is.id)) {
            // Also if it was laid together before, and only taking the old ones away broke off.
            let mut one = list.games.iter().any(|g| g.by.as_ref() == Some(&by.is.id)) || all.iter().any(|a| a.2.from == Via::Ours && a.1.is.parts.contains(&by.is.id));
            for (from, f, _) in old(all, false) {
                let id = called(&by.is.id, &f.is.id);
                let head = Whole::head(&id, &f.is.name, &f.is.version, &[&by.is, &f.is]);
                let parts = [(folder, &by.is.id), (from, &f.is.id)];
                let read = |n: &str| match n.split_once('/') { None => Ok(head.clone()), Some((p, n)) => { let at = parts.iter().find(|a| a.1 == p).ok_or(n)?.0.join(n); std::fs::read_to_string(&at).map_err(say(&at)) } };
                let Ok(w) = Whole::read(For::Player, read) else { continue };
                one = true;
                if all.iter().any(|a| a.1.is.id == id) { continue; }
                let at = new.join(&id);
                let _ = std::fs::remove_dir_all(&at);
                for (from, p) in parts { copy(from, &at.join(p))?; }
                files::put(&at.join("plugin.toml"), head.as_bytes())?;
                // First whose it is: a folder of which nobody knows that would be a stranger's.
                let print = self.origins.print(&at, &w)?;
                self.origins.put(&id, Origin { from: Via::Ours, print, since: since.since, deeds: Deeds::of(&w), ..Origin::default() })?;
                // Before it stands: from then on nobody looks at this again.
                if self.of(&w.game().id).off.contains(&f.is.id) { self.about(&id).off = true; self.keep(); }
                put_folder(&at, &self.world.plugins.join(&id))?;
                self.world.journal.say(|| format!("{} and {} are {id} now", by.is.id, f.is.id));
            }
            if one { gone.push(folder); }
        }
        // Away in one step, or not at all: half a folder would be a broken plugin.
        for g in &gone {
            let away = new.join(name(g));
            let _ = std::fs::remove_dir_all(&away);
            std::fs::create_dir_all(&new).and_then(|()| patient(|| std::fs::rename(g, &away))).map_err(say(g))?;
            let _ = std::fs::remove_dir_all(&away);
        }
        Ok(!gone.is_empty())
    }
    /// Not to be used as long as not all are together: what the player had, and what he would do with it now, would not reach the one made of the two.
    pub(super) fn apart(&self, w: &Whole, o: &Origin) -> bool {
        let heir = self.kept.games.get(&w.game().id).map_or("", |g| g.heir.as_str());
        o.from == Via::Ours && (heir.is_empty() || heir != w.is.id && (w.is.parts.is_empty() || w.is.parts.iter().any(|p| p == heir)))
    }

    /// What was kept for a game goes on in the plugin of ours that knows its places: once, and from then on `heir` says so, whether it is there or not.
    /// Where that fails the plugin is `late`, and the other games go on.
    pub(super) fn inherit(&mut self) -> Result<(), String> {
        let all: Vec<(String, String, Vec<String>)> = self.plugins.iter().filter(|(_, f)| f.origin.from == Via::Ours).filter_map(|(id, f)| {
            let w = f.is.as_ref().ok()?;
            w.manifests().any(|m| m.gives.iter().any(|g| g == "places@1")).then(|| (w.game().id.clone(), id.clone(), w.manifests().map(|m| m.id.clone()).collect()))
        }).collect();
        self.late.clear();
        let (mut failed, mut why) = (BTreeSet::new(), vec![]);
        for (game, id, parts) in all {
            let heir = self.of(&game).heir.clone();
            // Without a list an old one stands alone, until the one comes that it is a part of.
            let moves = heir.is_empty() || heir != id && parts.contains(&heir);
            if failed.contains(&game) || !moves && heir != id { continue; }
            if moves && let Err(e) = self.hand_over(&game, &heir, &id, &parts) {
                self.late.insert(id);
                failed.insert(game);
                why.push(e);
                continue;
            }
            let old = (heir != id).then(|| self.kept.plugins.remove(&heir)).flatten().unwrap_or_default();
            // Also what came later from a folder beside an older program.
            let had = moves && parts.iter().any(|p| std::fs::read_dir(self.state(&id).join(p).join("data")).is_ok_and(|mut d| d.next().is_some()));
            let was = self.of(&game);
            let (fetch, home) = (std::mem::take(&mut was.fetch), std::mem::take(&mut was.home));
            let changed = moves || !fetch.is_empty() || !home.is_empty() || !was.off.is_empty();
            was.off.clear();
            was.heir = id.clone();
            let its = self.about(&id);
            if its.fetch.is_none() && !fetch.is_empty() { its.fetch = Some(fetch.values().all(|f| *f)); }
            its.fetch = its.fetch.or(old.fetch);
            // Until 0.3.6 ours fetched without asking: what is there says yes.
            if its.fetch.is_none() && had { its.fetch = Some(true); }
            if its.home.is_empty() { its.home = if home.is_empty() { old.home } else { home }; }
            if changed { self.keep(); }
        }
        if why.is_empty() { Ok(()) } else { Err(why.join("; ")) }
    }
    /// `heir`: the plugin that has it now, or none yet. Two records are never laid over each other: if there is one in the new place already, that is an error.
    fn hand_over(&mut self, game: &str, heir: &str, id: &str, parts: &[String]) -> Result<(), String> {
        let (at, to) = (self.game_at(game), self.state(id));
        let (from, was) = if heir.is_empty() { (at.clone(), game) } else { (self.state(heir), heir) };
        let pictures = [SEEN, OWN];
        // Also one that was being written when the program ended.
        let picture = |n: &str| pictures.contains(&n.strip_suffix(".part").unwrap_or(n));
        // One that cannot be looked into is not an empty one.
        let there = match std::fs::read_dir(&from).and_then(|d| d.collect::<Result<Vec<_>, _>>()) { Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![], r => r.map_err(say(&from))? };
        if there.iter().any(|f| !picture(&f.file_name().to_string_lossy())) {
            // Who still runs there writes there, and only Windows would refuse to move the folder then.
            if !heir.is_empty() { let lock = from.join("lock"); crate::machine::alone(&lock).map_err(say(&lock))?; }
            if let Some(g) = self.keys.games.get_mut(game).filter(|_| !heir.is_empty()) { within(&mut g.keys, heir, id); within(&mut g.pad, heir, id); }
            // Where he has keys of his own only in there.
            if parts.iter().any(|p| from.join(p).is_dir()) { self.rename_keys(id, parts)?; }
            if let Some(p) = to.parent() { std::fs::create_dir_all(p).map_err(say(p))?; }
            patient(|| std::fs::rename(&from, &to)).map_err(say(&to))?;
        }
        for p in pictures.iter().filter(|p| to.join(p).exists() && !at.join(p).exists()) {
            std::fs::create_dir_all(&at).and_then(|()| patient(|| std::fs::rename(to.join(p), at.join(p)))).map_err(say(&at))?;
        }
        // A backup is found by the name of the folder that it is of.
        for f in std::fs::read_dir(self.world.data.join("backup")).into_iter().flatten().flatten().flat_map(|d| std::fs::read_dir(d.path()).into_iter().flatten().flatten()) {
            let name = f.file_name().to_string_lossy().into_owned();
            if let Some(rest) = name.strip_prefix(&format!("{was} ")) { patient(|| std::fs::rename(f.path(), f.path().with_file_name(format!("{id} {rest}")))).map_err(say(&f.path()))?; }
        }
        Ok(())
    }
    /// A plugin that worked in several games had one key in all of them.
    fn rename_keys(&mut self, id: &str, parts: &[String]) -> Result<(), String> {
        for p in parts.iter().filter(|p| *p != id) {
            let list = &self.known().games;
            let others = list.iter().filter_map(|g| Some((g.by.as_ref()?, g))).flat_map(|(by, g)| g.plugins.iter().filter(move |o| o.id == *p || by == p).map(move |o| called(by, &o.id)));
            let there = self.wholes().filter(|w| !w.is.parts.is_empty() && w.part(p).is_some()).map(|w| w.is.id.clone());
            let to: BTreeSet<String> = others.chain(there).chain([id.to_string()]).map(|w| format!("{w}/{p}")).collect();
            self.keys.before.renamed(p, &to.into_iter().collect::<Vec<_>>());
        }
        let b = serde_json::to_vec_pretty(&self.keys).map_err(|e| e.to_string())?;
        self.write(KEYS, b)
    }

    /// Where the player's record of a game lies.
    pub(super) fn record_at(&self, game: &str) -> PathBuf { self.kept.games.get(game).filter(|o| !o.heir.is_empty()).map_or_else(|| self.game_at(game), |o| self.state(&o.heir)) }
}

/// The keys of a plugin that is a part of another now.
fn within<T>(all: &mut BTreeMap<String, T>, plugin: &str, of: &str) {
    let its: Vec<(String, T)> = all.extract_if(.., |n, _| n.split_once('/').is_some_and(|n| n.0 == plugin)).collect();
    all.extend(its.into_iter().map(|(n, k)| (format!("{of}/{n}"), k)));
}
fn copy(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(say(to))?;
    for f in std::fs::read_dir(from).map_err(say(from))? {
        let f = f.map_err(say(from))?.path();
        let to = to.join(name(&f));
        if f.is_dir() { copy(&f, &to)?; } else { std::fs::copy(&f, &to).map_err(say(&to))?; }
    }
    Ok(())
}
