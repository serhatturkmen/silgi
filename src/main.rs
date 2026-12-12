#![cfg_attr(not(windows), allow(dead_code))]
// Windows'ta konsol penceresi açılmasın.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[macro_use]
mod i18n;
mod leftovers;
mod model;
mod platform;
mod settings;

use i18n::t;
use model::*;
use platform::Outcome;
use slint::{ComponentHandle, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

slint::include_modules!();

const ICON_SIZE: u32 = 48;

struct Job {
    programs: Vec<Program>,
    leftovers: Vec<Leftover>,
    removed: usize,
    problems: usize,
}

struct State {
    desktop: Vec<Program>,
    store: Vec<Program>,
    checked: HashSet<String>,
    icons: HashMap<String, slint::Image>,
    search: String,
    sort: i32,
    page: i32,
    rows: Rc<VecModel<ProgramRow>>,
    pending: Vec<String>,
    pending_force: bool,
    job: Option<Job>,
    job_items: Rc<VecModel<JobItem>>,
    leftover_rows: Rc<VecModel<LeftoverRow>>,
    toast_timer: slint::Timer,
    settings: settings::Settings,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    static UI: RefCell<Option<slint::Weak<AppWindow>>> = const { RefCell::new(None) };
}

/// UI iş parçacığında durum ve pencereyle çalışır.
fn with<R>(f: impl FnOnce(&mut State, &AppWindow) -> R) -> Option<R> {
    let ui = UI.with(|u| u.borrow().as_ref().and_then(|w| w.upgrade()))?;
    STATE.with(|s| s.borrow_mut().as_mut().map(|st| f(st, &ui)))
}

/// Arka plandan UI iş parçacığına iş gönderir.
fn post(f: impl FnOnce(&mut State, &AppWindow) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || {
        with(f);
    });
}

fn hsv_color(hue: u32, s: f32, v: f32) -> slint::Color {
    let h = hue as f32 / 60.0;
    let c = v * s;
    let x = c * (1.0 - ((h % 2.0) - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    slint::Color::from_rgb_f32(r + m, g + m, b + m)
}

fn make_row(p: &Program, st: &State) -> ProgramRow {
    let icon = st.icons.get(&p.id).cloned();
    ProgramRow {
        id: p.id.clone().into(),
        name: p.name.clone().into(),
        publisher: p.publisher.clone().into(),
        version: p.version.clone().into(),
        size: format_size(p.size_kb * 1024).into(),
        date: format_date(&p.install_date).into(),
        initials: initials(&p.name).into(),
        tint: hsv_color(hue_for(&p.name), 0.55, 0.95),
        has_icon: icon.is_some(),
        icon: icon.unwrap_or_default(),
        checked: st.checked.contains(&p.id),
        store: p.kind == Kind::Store,
    }
}

fn find_program<'a>(st: &'a State, id: &str) -> Option<&'a Program> {
    st.desktop.iter().chain(st.store.iter()).find(|p| p.id == id)
}

fn visible(st: &State) -> Vec<&Program> {
    let list = if st.page == 1 { &st.store } else { &st.desktop };
    let q = st.search.trim().to_lowercase();
    let mut v: Vec<&Program> = list
        .iter()
        .filter(|p| q.is_empty() || p.name.to_lowercase().contains(&q) || p.publisher.to_lowercase().contains(&q))
        .collect();
    match st.sort {
        1 => v.sort_by_key(|p| std::cmp::Reverse(p.size_kb)),
        2 => v.sort_by(|a, b| b.install_date.cmp(&a.install_date)),
        _ => v.sort_by_key(|p| p.name.to_lowercase()),
    }
    v
}

fn refresh_rows(st: &mut State, ui: &AppWindow) {
    let rows: Vec<ProgramRow> = visible(st).into_iter().map(|p| make_row(p, st)).collect();
    st.rows.set_vec(rows);
    update_summary(st, ui);
}

fn update_summary(st: &State, ui: &AppWindow) {
    let list = if st.page == 1 { &st.store } else { &st.desktop };
    let total: u64 = list.iter().map(|p| p.size_kb * 1024).sum();
    let count = list.len();
    let summary = if count == 0 {
        if (st.page == 0 && ui.get_loading()) || (st.page == 1 && ui.get_store_loading()) {
            t("Programlar okunuyor", "Reading programs").to_string()
        } else {
            t("Liste boş", "Empty list").to_string()
        }
    } else if total > 0 {
        tf!("{count} program · {}", "{count} programs · {}", format_size(total))
    } else {
        tf!("{count} uygulama", "{count} apps")
    };
    ui.set_summary(summary.into());
    ui.set_desktop_count(count_text(st.desktop.len()));
    ui.set_store_count(count_text(st.store.len()));

    let selected: Vec<&Program> = st.checked.iter().filter_map(|id| find_program(st, id)).collect();
    ui.set_selected_count(selected.len() as i32);
    ui.set_selected_size(format_size(selected.iter().map(|p| p.size_kb * 1024).sum()).into());
}

fn count_text(n: usize) -> SharedString {
    if n == 0 {
        SharedString::new()
    } else {
        n.to_string().into()
    }
}

/// Tek bir satırı yeniden çizer (tüm listeyi baştan kurmadan).
fn update_row(st: &State, id: &str) {
    let Some(p) = find_program(st, id) else { return };
    for i in 0..st.rows.row_count() {
        if st.rows.row_data(i).is_some_and(|r| r.id == id) {
            st.rows.set_row_data(i, make_row(p, st));
            break;
        }
    }
}

fn toast(st: &mut State, ui: &AppWindow, msg: impl Into<SharedString>) {
    ui.set_toast(msg.into());
    let weak = ui.as_weak();
    st.toast_timer.start(slint::TimerMode::SingleShot, Duration::from_millis(3800), move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_toast(SharedString::new());
        }
    });
}

// ---------------------------------------------------------------------------
// Yükleme
// ---------------------------------------------------------------------------

fn load_desktop() {
    with(|st, ui| {
        ui.set_loading(true);
        update_summary(st, ui);
    });
    std::thread::spawn(|| {
        let programs = platform::list_desktop_programs();
        let for_icons = programs.clone();
        post(move |st, ui| {
            let ids: HashSet<&str> = programs.iter().map(|p| p.id.as_str()).collect();
            st.checked.retain(|id| ids.contains(id.as_str()) || id.starts_with("appx|"));
            st.desktop = programs;
            ui.set_loading(false);
            refresh_rows(st, ui);
        });
        load_icons_and_sizes(for_icons);
    });
}

fn load_store() {
    with(|st, ui| {
        ui.set_store_loading(true);
        update_summary(st, ui);
    });
    std::thread::spawn(|| {
        let programs = platform::list_store_programs();
        post(move |st, ui| {
            st.store = programs;
            ui.set_store_loading(false);
            if st.page == 1 {
                refresh_rows(st, ui);
            } else {
                update_summary(st, ui);
            }
        });
    });
}

/// Simgeleri ve boyutu bilinmeyen programların klasör boyutunu arka planda
/// hesaplar, sonuçları gruplar halinde arayüze yollar.
fn load_icons_and_sizes(programs: Vec<Program>) {
    type Batch = Vec<(String, Option<SharedPixelBuffer<Rgba8Pixel>>, Option<u64>)>;
    let mut batch: Batch = Vec::new();
    let flush = |batch: &mut Batch| {
        if batch.is_empty() {
            return;
        }
        let items = std::mem::take(batch);
        post(move |st, ui| {
            let mut sizes_changed = false;
            for (id, icon, size) in items {
                if let Some(buf) = icon {
                    st.icons.insert(id.clone(), slint::Image::from_rgba8(buf));
                }
                if let Some(kb) = size {
                    if let Some(p) = st.desktop.iter_mut().find(|p| p.id == id) {
                        p.size_kb = kb;
                        sizes_changed = true;
                    }
                }
                update_row(st, &id);
            }
            if sizes_changed {
                update_summary(st, ui);
            }
        });
    };
    for p in &programs {
        let icon = platform::load_icon(p, ICON_SIZE)
            .map(|(w, h, px)| SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&px, w, h));
        let size = if p.size_kb == 0 {
            let loc = p.install_location.trim().trim_matches('"');
            let path = std::path::Path::new(loc);
            if !loc.is_empty() && path.is_dir() && is_safe_to_delete(loc) {
                Some(dir_size(path, 60_000) / 1024).filter(|kb| *kb > 0)
            } else {
                None
            }
        } else {
            None
        };
        if icon.is_some() || size.is_some() {
            batch.push((p.id.clone(), icon, size));
        }
        if batch.len() >= 12 {
            flush(&mut batch);
        }
    }
    flush(&mut batch);
}

// ---------------------------------------------------------------------------
// Kaldırma akışı
// ---------------------------------------------------------------------------

fn open_confirm(st: &mut State, ui: &AppWindow, ids: Vec<String>, force: bool) {
    let programs: Vec<&Program> = ids.iter().filter_map(|id| find_program(st, id)).collect();
    if programs.is_empty() {
        return;
    }
    let title = if force {
        tf!("{} zorla kaldırılsın mı?", "Force uninstall {}?", programs[0].name)
    } else if programs.len() == 1 {
        tf!("{} kaldırılsın mı?", "Uninstall {}?", programs[0].name)
    } else {
        tf!("{} program kaldırılsın mı?", "Uninstall {} programs?", programs.len())
    };
    let text = if force {
        t("Programın kaldırıcısı çalıştırılmaz. Silgi programın klasörlerini, kısayollarını ve kayıt girdilerini arar, silmeden önce hepsini sana gösterir. Kaldırıcısı bozuk ya da eksik programlar için kullan.", "The program's uninstaller is not run. Silgi looks for its folders, shortcuts and registry entries and shows you everything before deleting. Use this for programs with a broken or missing uninstaller.").to_string()
    } else if programs.len() == 1 {
        if programs[0].kind == Kind::Store {
            t("Uygulama bu kullanıcı için kaldırılacak.", "The app will be removed for this user.").to_string()
        } else {
            t("Programın kendi kaldırıcısı çalıştırılacak. Açılan pencereleri tamamladıktan sonra Silgi kalıntıları arar.", "The program's own uninstaller will run. After you finish its windows, Silgi scans for leftovers.").to_string()
        }
    } else {
        let mut names: Vec<String> = programs.iter().take(5).map(|p| format!("• {}", p.name)).collect();
        if programs.len() > 5 {
            names.push(tf!("ve {} program daha", "and {} more", programs.len() - 5));
        }
        tf!("Programlar sırayla kaldırılacak:\n{}", "Programs will be uninstalled one by one:\n{}", names.join("\n"))
    };
    let has_desktop = programs.iter().any(|p| p.kind == Kind::Desktop);
    st.pending = ids;
    st.pending_force = force;
    ui.set_confirm_title(title.into());
    ui.set_confirm_text(text.into());
    ui.set_confirm_force(force);
    ui.set_confirm_has_desktop(has_desktop);
    ui.set_confirm_open(true);
}

enum JobMsg {
    Item(usize, i32, String),
    Subtitle(String),
    Done(Vec<Leftover>, usize, usize, Option<String>),
}

fn job_post(msg: JobMsg) {
    post(move |st, ui| handle_job_msg(st, ui, msg));
}

fn handle_job_msg(st: &mut State, ui: &AppWindow, msg: JobMsg) {
    match msg {
        JobMsg::Item(i, state, status) => {
            if let Some(mut item) = st.job_items.row_data(i) {
                item.state = state;
                item.status = status.into();
                st.job_items.set_row_data(i, item);
            }
        }
        JobMsg::Subtitle(s) => ui.set_job_subtitle(s.into()),
        JobMsg::Done(leftovers, removed, problems, warning) => {
            if let Some(w) = warning {
                toast(st, ui, w);
            }
            // Kaldırılanları listeden düş.
            let gone: Vec<String> = st
                .job
                .as_ref()
                .map(|j| j.programs.iter().map(|p| p.id.clone()).collect())
                .unwrap_or_default();
            let mut still = HashSet::new();
            for i in 0..st.job_items.row_count() {
                if let Some(item) = st.job_items.row_data(i) {
                    if item.state != 2 {
                        if let Some(id) = gone.get(i) {
                            still.insert(id.clone());
                        }
                    }
                }
            }
            st.desktop.retain(|p| !gone.contains(&p.id) || still.contains(&p.id));
            st.store.retain(|p| !gone.contains(&p.id) || still.contains(&p.id));
            st.checked.retain(|id| !gone.contains(id) || still.contains(id));
            refresh_rows(st, ui);

            if let Some(job) = st.job.as_mut() {
                job.removed = removed;
                job.problems = problems;
                job.leftovers = leftovers;
            }
            show_leftovers_or_finish(st, ui);
        }
    }
}

fn show_leftovers_or_finish(st: &mut State, ui: &AppWindow) {
    let Some(job) = st.job.as_ref() else { return };
    if job.leftovers.is_empty() {
        finish_job(st, ui, 0, 0, 0);
        return;
    }
    let rows: Vec<LeftoverRow> = job
        .leftovers
        .iter()
        .map(|l| LeftoverRow {
            checked: l.confidence == Confidence::High,
            kind: l.kind.label().into(),
            kind_id: match l.kind { LeftoverKind::File => 0, LeftoverKind::Folder => 1, LeftoverKind::Registry => 2 },
            path: l.path.clone().into(),
            size: format_size(l.size_bytes).into(),
            medium: l.confidence == Confidence::Medium,
            program: l.program.clone().into(),
        })
        .collect();
    st.leftover_rows.set_vec(rows);
    update_leftover_summary(st, ui);
    ui.set_job_phase(2);
}

fn update_leftover_summary(st: &State, ui: &AppWindow) {
    let Some(job) = st.job.as_ref() else { return };
    let mut count = 0;
    let mut bytes = 0;
    for (i, l) in job.leftovers.iter().enumerate() {
        if st.leftover_rows.row_data(i).is_some_and(|r| r.checked) {
            count += 1;
            bytes += l.size_bytes;
        }
    }
    let size = format_size(bytes);
    ui.set_leftover_summary(
        tf!(
            "{} öge bulundu · {} seçili{}",
            "{} items found · {} selected{}",
            job.leftovers.len(),
            count,
            if size.is_empty() { String::new() } else { format!(" ({size})") }
        )
        .into(),
    );
}

fn finish_job(st: &mut State, ui: &AppWindow, cleaned: usize, cleaned_bytes: u64, errors: usize) {
    let Some(job) = st.job.as_ref() else { return };
    let mut parts = Vec::new();
    if job.removed > 0 {
        parts.push(tf!("{} program kaldırıldı", "{} programs uninstalled", job.removed));
    }
    if cleaned > 0 {
        let size = format_size(cleaned_bytes);
        parts.push(if size.is_empty() {
            tf!("{cleaned} kalıntı temizlendi", "{cleaned} leftovers cleaned")
        } else {
            tf!("{cleaned} kalıntı temizlendi ({size})", "{cleaned} leftovers cleaned ({size})")
        });
    }
    if job.problems > 0 {
        parts.push(tf!("{} programda sorun çıktı", "{} programs had problems", job.problems));
    }
    if errors > 0 {
        parts.push(tf!("{errors} öge silinemedi", "{errors} items could not be deleted"));
    }
    if parts.is_empty() {
        parts.push(t("Değişiklik yapılmadı", "No changes made").into());
    }
    ui.set_job_title(if job.problems > 0 || errors > 0 { t("Tamamlandı, uyarılarla", "Done, with warnings").into() } else { t("Tamamlandı", "Done").into() });
    ui.set_job_subtitle(parts.join(" · ").into());
    ui.set_deleting(false);
    ui.set_job_phase(3);
}

fn start_job(st: &mut State, ui: &AppWindow) {
    let force = st.pending_force;
    let programs: Vec<Program> = st.pending.iter().filter_map(|id| find_program(st, id).cloned()).collect();
    st.pending.clear();
    if programs.is_empty() {
        return;
    }
    let quiet = ui.get_opt_quiet();
    let restore = ui.get_opt_restore() && !force && programs.iter().any(|p| p.kind == Kind::Desktop);
    let scan = ui.get_opt_scan() || force;

    st.job_items.set_vec(
        programs
            .iter()
            .map(|p| JobItem { name: p.name.clone().into(), status: t("Sırada", "Queued").into(), state: 0 })
            .collect::<Vec<_>>(),
    );
    ui.set_job_title(if force { t("Zorla kaldırılıyor", "Force uninstalling").into() } else { t("Kaldırılıyor", "Uninstalling").into() });
    ui.set_job_subtitle(
        if programs.len() == 1 { t("1 program", "1 program").to_string() } else { tf!("{} program sırayla kaldırılıyor", "Uninstalling {} programs one by one", programs.len()) }.into(),
    );
    ui.set_job_phase(1);
    st.job = Some(Job { programs: programs.clone(), leftovers: Vec::new(), removed: 0, problems: 0 });

    std::thread::spawn(move || {
        let mut warning = None;
        if restore {
            job_post(JobMsg::Subtitle(t("Geri yükleme noktası oluşturuluyor…", "Creating a restore point…").into()));
            if let Err(e) = platform::create_restore_point() {
                warning = Some(e);
            }
        }
        let mut leftovers = Vec::new();
        let mut removed = 0;
        let mut problems = 0;
        let total = programs.len();
        for (i, p) in programs.iter().enumerate() {
            job_post(JobMsg::Subtitle(format!("{} / {} · {}", i + 1, total, p.name)));
            if force {
                job_post(JobMsg::Item(i, 1, t("Kalıntılar aranıyor…", "Scanning for leftovers…").into()));
                let found = platform::scan_leftovers(p, true);
                job_post(JobMsg::Item(i, 2, tf!("{} öge bulundu", "{} items found", found.len())));
                leftovers.extend(found);
                continue;
            }
            job_post(JobMsg::Item(i, 1, t("Kaldırıcı çalışıyor…", "Uninstaller running…").into()));
            match platform::run_uninstall(p, quiet) {
                Outcome::Removed => {
                    removed += 1;
                    if scan && p.kind == Kind::Desktop {
                        job_post(JobMsg::Item(i, 1, t("Kalıntılar aranıyor…", "Scanning for leftovers…").into()));
                        let found = platform::scan_leftovers(p, false);
                        let n = found.len();
                        leftovers.extend(found);
                        job_post(JobMsg::Item(
                            i,
                            2,
                            if n == 0 { t("Kaldırıldı, temiz", "Removed, clean").into() } else { tf!("Kaldırıldı · {n} kalıntı", "Removed · {n} leftovers") },
                        ));
                    } else {
                        job_post(JobMsg::Item(i, 2, t("Kaldırıldı", "Removed").into()));
                    }
                }
                Outcome::StillPresent => {
                    problems += 1;
                    job_post(JobMsg::Item(i, 3, t("Hâlâ kurulu görünüyor", "Still appears installed").into()));
                }
                Outcome::Failed(e) => {
                    problems += 1;
                    job_post(JobMsg::Item(i, 4, e));
                }
            }
        }
        job_post(JobMsg::Done(leftovers, removed, problems, warning));
    });
}

fn delete_selected_leftovers(st: &mut State, ui: &AppWindow) {
    let Some(job) = st.job.as_ref() else { return };
    let selected: Vec<Leftover> = job
        .leftovers
        .iter()
        .enumerate()
        .filter(|(i, _)| st.leftover_rows.row_data(*i).is_some_and(|r| r.checked))
        .map(|(_, l)| l.clone())
        .collect();
    if selected.is_empty() {
        finish_job(st, ui, 0, 0, 0);
        return;
    }
    ui.set_deleting(true);
    std::thread::spawn(move || {
        let mut ok = 0;
        let mut bytes = 0;
        let mut errors = 0;
        for l in &selected {
            match platform::delete_leftover(l) {
                Ok(()) => {
                    ok += 1;
                    bytes += l.size_bytes;
                }
                Err(_) => errors += 1,
            }
        }
        post(move |st, ui| finish_job(st, ui, ok, bytes, errors));
    });
}

// ---------------------------------------------------------------------------

fn main() -> Result<(), slint::PlatformError> {
    let ui = AppWindow::new()?;
    let settings = settings::Settings::load();
    i18n::set_english(i18n::resolve(&settings.lang));
    ui.global::<L>().set_en(i18n::is_en());
    ui.set_dark(settings.dark);
    ui.set_opt_quiet(settings.quiet);
    ui.set_opt_restore(settings.restore);
    ui.set_opt_scan(settings.scan);
    ui.set_version(env!("CARGO_PKG_VERSION").into());

    let rows = Rc::new(VecModel::<ProgramRow>::default());
    let job_items = Rc::new(VecModel::<JobItem>::default());
    let leftover_rows = Rc::new(VecModel::<LeftoverRow>::default());
    ui.set_programs(ModelRc::from(rows.clone()));
    ui.set_job_items(ModelRc::from(job_items.clone()));
    ui.set_leftovers(ModelRc::from(leftover_rows.clone()));

    UI.with(|u| *u.borrow_mut() = Some(ui.as_weak()));
    STATE.with(|s| {
        *s.borrow_mut() = Some(State {
            desktop: Vec::new(),
            store: Vec::new(),
            checked: HashSet::new(),
            icons: HashMap::new(),
            search: String::new(),
            sort: 0,
            page: 0,
            rows,
            pending: Vec::new(),
            pending_force: false,
            job: None,
            job_items,
            leftover_rows,
            toast_timer: slint::Timer::default(),
            settings,
        })
    });

    ui.on_search_edited(|text| {
        with(|st, ui| {
            st.search = text.to_string();
            refresh_rows(st, ui);
        });
    });
    ui.on_sort_changed(|i| {
        with(|st, ui| {
            st.sort = i;
            refresh_rows(st, ui);
        });
    });
    ui.on_page_changed(|p| {
        with(|st, ui| {
            st.page = p;
            if p != 2 {
                refresh_rows(st, ui);
            }
        });
    });
    ui.on_toggle_row(|id| {
        with(|st, ui| {
            let id = id.to_string();
            if !st.checked.remove(&id) {
                st.checked.insert(id.clone());
            }
            update_row(st, &id);
            update_summary(st, ui);
        });
    });
    ui.on_select_all_visible(|| {
        with(|st, ui| {
            let ids: Vec<String> = visible(st).iter().map(|p| p.id.clone()).collect();
            st.checked.extend(ids);
            refresh_rows(st, ui);
        });
    });
    ui.on_clear_selection(|| {
        with(|st, ui| {
            st.checked.clear();
            refresh_rows(st, ui);
        });
    });
    ui.on_refresh(|| {
        let page = with(|st, _| st.page).unwrap_or(0);
        if page == 1 {
            load_store();
        } else {
            load_desktop();
        }
    });
    ui.on_uninstall_one(|id| {
        with(|st, ui| open_confirm(st, ui, vec![id.to_string()], false));
    });
    ui.on_force_one(|id| {
        with(|st, ui| open_confirm(st, ui, vec![id.to_string()], true));
    });
    ui.on_uninstall_selected(|| {
        with(|st, ui| {
            // Ekrandaki sırayı koru: önce masaüstü, sonra Store.
            let ids: Vec<String> = st
                .desktop
                .iter()
                .chain(st.store.iter())
                .filter(|p| st.checked.contains(&p.id))
                .map(|p| p.id.clone())
                .collect();
            open_confirm(st, ui, ids, false);
        });
    });
    ui.on_open_folder(|id| {
        with(|st, _| {
            if let Some(p) = find_program(st, &id) {
                platform::open_location(p);
            }
        });
    });
    ui.on_confirm_cancel(|| {
        with(|st, ui| {
            st.pending.clear();
            ui.set_confirm_open(false);
        });
    });
    ui.on_confirm_accept(|| {
        with(|st, ui| {
            ui.set_confirm_open(false);
            save_settings(st, ui);
            start_job(st, ui);
        });
    });
    ui.on_toggle_leftover(|i| {
        with(|st, ui| {
            let i = i as usize;
            if let Some(mut r) = st.leftover_rows.row_data(i) {
                r.checked = !r.checked;
                st.leftover_rows.set_row_data(i, r);
            }
            update_leftover_summary(st, ui);
        });
    });
    ui.on_set_all_leftovers(|on| {
        with(|st, ui| {
            for i in 0..st.leftover_rows.row_count() {
                if let Some(mut r) = st.leftover_rows.row_data(i) {
                    r.checked = on;
                    st.leftover_rows.set_row_data(i, r);
                }
            }
            update_leftover_summary(st, ui);
        });
    });
    ui.on_delete_leftovers(|| {
        with(delete_selected_leftovers);
    });
    ui.on_skip_leftovers(|| {
        with(|st, ui| finish_job(st, ui, 0, 0, 0));
    });
    ui.on_job_close(|| {
        with(|st, ui| {
            ui.set_job_phase(0);
            st.job = None;
            st.leftover_rows.set_vec(Vec::new());
        });
        // Kayıtlarla senkron kalmak için listeyi sessizce yenile.
        load_desktop();
    });
    ui.on_open_backups(platform::open_backups);
    ui.on_theme_changed(|| {
        with(save_settings);
    });
    ui.on_language_changed(|| {
        with(|st, ui| {
            let en = ui.global::<L>().get_en();
            i18n::set_english(en);
            st.settings.lang = if en { "en" } else { "tr" }.into();
            save_settings(st, ui);
            refresh_rows(st, ui);
        });
    });

    load_desktop();
    load_store();

    ui.run()?;
    with(save_settings);
    Ok(())
}

fn save_settings(st: &mut State, ui: &AppWindow) {
    st.settings.dark = ui.get_dark();
    st.settings.quiet = ui.get_opt_quiet();
    st.settings.restore = ui.get_opt_restore();
    st.settings.scan = ui.get_opt_scan();
    st.settings.save();
}
