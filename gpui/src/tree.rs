// The Files tab: the open folder as a tree, like a project on Overleaf.
use super::*;
use dialogs::Then;
use pepe_resume::import::{template, Style};

#[derive(Clone)]
pub enum Ask { Project, File(String), Folder(String), Rename(String), Delete(String) }
fn folder_of(p: &str) -> String { p.rsplit_once('/').map_or(String::new(), |x| x.0.into()) }

impl Studio {
    pub fn refresh_tree(&mut self) { self.files = files::list(&self.root); self.tree = files::tree(&self.root); }
    /// Opens the folders above the current file so it can be seen.
    pub fn reveal_in_tree(&mut self) { let mut p = self.path.clone(); while let Some((up, _)) = p.clone().rsplit_once('/') { self.open_dirs.insert(up.into()); p = up.into(); } }
    pub fn file_tree(&self, cx: &mut Cx) -> AnyElement {
        let here = folder_of(&self.path);
        let ask = |id: &'static str, l: &'static str, a: Ask, cx: &mut Cx| Button::new(id).small().label(l).on_click(cx.listener(move |t, _, w, cx| t.ask_dialog(a.clone(), w, cx)));
        let mut list = v_flex().w_full();
        let mut skip: Option<usize> = None;
        for (i, it) in self.tree.iter().enumerate() {
            if skip.is_some_and(|d| it.depth > d) { continue; }
            skip = None;
            let (open, on, dir) = (self.open_dirs.contains(&it.path), self.path == it.path, it.dir);
            if dir && !open { skip = Some(it.depth); }
            let (p, q, r) = (it.path.clone(), it.path.clone(), it.path.clone());
            let icon = if dir { if open { IconName::FolderOpen } else { IconName::Folder } } else { IconName::File };
            list = list.child(h_flex().id(("node", i)).group("node").w_full().pl(px(it.depth as f32 * 14.)).gap_1()
                .child(div().flex_1().min_w_0().child(Button::new(("nb", i)).ghost().w_full().icon(icon).child(crate::left(it.name.clone())).selected(on).on_click(cx.listener(move |t, _, w, cx| t.open_node(p.clone(), dir, w, cx)))))
                .child(h_flex().invisible().group_hover("node", |s| s.visible())
                    .child(Button::new(("nr", i)).ghost().xsmall().label("Rename").on_click(cx.listener(move |t, _, w, cx| t.ask_dialog(Ask::Rename(q.clone()), w, cx))))
                    .child(Button::new(("nd", i)).ghost().xsmall().icon(Icon::empty().path("icons/trash.svg")).tooltip("Move to trash").on_click(cx.listener(move |t, _, w, cx| t.ask_dialog(Ask::Delete(r.clone()), w, cx))))));
        }
        let name = self.root.file_name().map_or(self.root.display().to_string(), |n| n.to_string_lossy().into_owned());
        v_flex().w_full().gap_2()
            .child(h_flex().flex_wrap().gap_1().child(ask("np", "New project", Ask::Project, cx)).child(ask("nf", "New file", Ask::File(here.clone()), cx)).child(ask("nd", "New folder", Ask::Folder(here.clone()), cx))
                .child(Button::new("up-load").small().label("Upload").on_click(cx.listener(move |_, _, w, cx| { let here = here.clone(); cx.spawn_in(w, async move |me, cx| { if let Some(f) = rfd::AsyncFileDialog::new().pick_file().await { let _ = me.update_in(cx, |t, w, cx| { match files::import(&t.root, &here, f.path()) { Ok(p) => t.say(format!("Added {p}"), w, cx), Err(e) => t.fail(e, w, cx) } t.refresh_tree(); cx.notify(); }); } }).detach(); }))))
            .child(h_flex().gap_2().child(div().flex_1().min_w_0().truncate().font_semibold().child(name)).child(Button::new("chg").ghost().xsmall().label("Change").tooltip("Open another folder").on_click(cx.listener(|t, _, w, cx| t.leave(Then::Folder, w, cx)))))
            .child(list).when(self.tree.is_empty(), |d| d.child("This folder is empty. Start with New project.")).into_any_element()
    }
    fn open_node(&mut self, p: String, dir: bool, w: &mut Window, cx: &mut Cx) {
        let ext = p.rsplit('.').next().unwrap_or("").to_lowercase();
        if dir { if !self.open_dirs.remove(&p) { self.open_dirs.insert(p); } cx.notify(); }
        else if ext == "typ" || pepe_resume::hub::is_hub(&p) { self.leave(Then::Open(p), w, cx) }
        else if let Err(e) = files::open_file(&self.root.join(&p)) { self.fail(e, w, cx) }
    }
    pub fn ask_dialog(&mut self, a: Ask, w: &mut Window, cx: &mut Cx) {
        let place = |f: &str| if f.is_empty() { "the main folder".to_string() } else { f.to_string() };
        let (title, note, go, start) = match &a {
            Ask::Project => ("New project", "Makes a folder with a main.typ in it, ready to fill in.".to_string(), "Create project", String::new()),
            Ask::File(f) => ("New file", format!("In {}. A name without an ending becomes a .typ resume from the template.", place(f)), "Create file", String::new()),
            Ask::Folder(f) => ("New folder", format!("In {}.", place(f)), "Create folder", String::new()),
            Ask::Rename(p) => ("Rename", format!("New name for {p}"), "Rename", p.rsplit('/').next().unwrap_or("").to_string()),
            Ask::Delete(p) => ("Delete", format!("Move {p} to the trash folder (.pepe-resume/trash)? You can get it back from there."), "Delete", String::new()),
        };
        let input = cx.new(|cx| InputState::new(w, cx).default_value(start).placeholder("Name"));
        let named = !matches!(a, Ask::Delete(_));
        if named { input.update(cx, |i, cx| i.focus(w, cx)); }
        let me = cx.entity().downgrade();
        w.open_dialog(cx, move |d, _, _| {
            let (me, a, i) = (me.clone(), a.clone(), input.clone());
            d.title(title).child(v_flex().gap_2().child(note.clone()).when(named, |d| d.child(Input::new(&input)))).footer(h_flex().gap_2()
                .child(Button::new("ask-go").primary().label(go).on_click(move |_, w, cx| { let n = i.read(cx).value().to_string(); if me.update(cx, |t, cx| t.answer(a.clone(), &n, w, cx)).unwrap_or(true) { w.close_dialog(cx); } }))
                .child(Button::new("ask-no").label("Cancel").on_click(|_, w, cx| w.close_dialog(cx))))
        });
    }
    fn answer(&mut self, a: Ask, name: &str, w: &mut Window, cx: &mut Cx) -> bool {
        let start = template(Style::Sde);
        let done = match a {
            Ask::Project => files::new_project(&self.root, name, start).map(|p| { self.open_dirs.insert(folder_of(&p)); Some(p) }),
            Ask::File(f) => files::new_file(&self.root, &f, name, start).map(|p| { self.open_dirs.insert(f); Some(p).filter(|p| p.ends_with(".typ")) }),
            Ask::Folder(f) => files::new_folder(&self.root, &f, name).map(|p| { self.open_dirs.extend([f, p]); None }),
            Ask::Rename(p) => files::rename(&self.root, &p, name).map(|to| {
                // Keep the open file open when it, or a folder above it, gets a new name.
                if self.path == p { self.path = to.clone(); } else if let Some(rest) = self.path.strip_prefix(&format!("{p}/")) { self.path = format!("{to}/{rest}"); }
                if self.open_dirs.remove(&p) { self.open_dirs.insert(to); }
                self.remember();
                None
            }),
            Ask::Delete(p) => files::trash(&self.root, &p).map(|_| { if self.path == p || self.path.starts_with(&format!("{p}/")) { self.saved = self.src.clone(); self.open_default(w, cx); } None }),
        };
        self.refresh_tree();
        cx.notify();
        match done { Ok(p) => { if let Some(p) = p { self.leave(Then::Open(p), w, cx); } true } Err(e) => { self.fail(e, w, cx); false } }
    }
}
