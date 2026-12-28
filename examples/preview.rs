//! Offscreen UI regression fixture. Only writes to target/preview.
use std::{
    env, fs,
    path::PathBuf,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{Graphics::Imaging::*, System::Com::*},
    core::Result,
};
use xuan::{
    catalog::Catalog,
    decode::{Apartment, Level},
    geometry::pt,
    model::{Action, Hit, Modal, Model, Scope, Target},
    paint::Canvas,
    review::{Filter, Mark, Review},
    store::Preferences,
    ui,
};

// Adjacent tabs divide the visual gap between their click targets. Disabled
// options must leave their own space inert instead of selecting a neighbour.
fn check_tabs(hits: &[Hit], actions: &[Action]) {
    // The sort menu also uses SetOrder in the list above the tabs.
    let first = hits.iter().rfind(|h| h.action == actions[0]).unwrap().rect;
    for (i, &action) in actions.iter().enumerate() {
        let left = first.x + i as f32 * first.w;
        for x in [left + 0.5, left + first.w - 0.5] {
            assert_eq!(ui::hit_at(hits, pt(x, first.cy())), action);
        }
    }
}

// Test actual D2D hit boxes at all chrome breakpoints. In this mode no
// screenshots are saved, including when the input is a real camera folder.
fn check_controls(hits: &[Hit], m: &Model) {
    let l = m.layout();
    let controls = hits
        .iter()
        .filter(|h| {
            h.action != Action::Header
                && (l.header.contains(h.rect.center())
                    || l.foot.contains(h.rect.center())
                    || m.grid
                        && h.rect.center().y < l.header.b() + 44.
                        && h.rect.x >= m.sidebar_width())
        })
        .collect::<Vec<_>>();
    for action in [
        Action::OpenPhoto,
        Action::Compare,
        Action::ShowGrid,
        Action::Appearance,
        Action::Settings,
        Action::Arrange,
        Action::Assist,
        Action::Organize,
        Action::Quit,
    ] {
        assert!(
            controls.iter().any(|h| h.action == action),
            "missing {action:?}"
        );
    }
    check_tabs(
        hits,
        &[Action::OpenPhoto, Action::Compare, Action::ShowGrid],
    );
    for a in [
        Action::ToggleFull,
        Action::PaceMenu,
        Action::Sources,
        Action::PhotoMenu,
        Action::ToggleInfo,
        Action::ToggleStrip,
    ] {
        assert_eq!(
            controls.iter().filter(|h| h.action == a).count(),
            usize::from(!m.grid),
            "misplaced {a:?} in {:?}",
            m.size
        );
        if !m.grid {
            assert!(
                controls
                    .iter()
                    .any(|h| h.action == a && l.foot.contains(h.rect.center()))
            );
        }
    }
    for (i, h) in controls.iter().enumerate() {
        let a = h.rect;
        assert!(
            a.x >= 0. && a.r() <= l.window.r() && a.y >= 0. && a.b() <= l.window.b(),
            "off-screen {:?} at {:?}",
            h.action,
            m.size
        );
        assert_eq!(
            ui::hit_at(hits, a.center()),
            h.action,
            "covered button at {:?}",
            m.size
        );
        for other in &controls[..i] {
            let overlap = a.intersection(other.rect);
            assert!(
                overlap.w * overlap.h <= 0.1,
                "{:?} and {:?} overlap at {:?}",
                h.action,
                other.action,
                m.size
            );
        }
    }
    if m.comparing() {
        assert_eq!(ui::hit_at(hits, l.divider.center()), Action::Divider);
        assert_eq!(ui::hit_at(hits, l.reference.center()), Action::Reference);
        assert_eq!(ui::hit_at(hits, l.stage.center()), Action::Canvas);
    }
}
fn layout_sweep(wic: &IWICImagingFactory, m: &mut Model) -> Result<()> {
    assert!(m.review.len() >= 2, "Use an album with at least two photos");
    let (mut canvas, _) = Canvas::offscreen(wic, 1520, 540, 1.)?;
    let mut checked = 0;
    for grid in [false, true] {
        m.set_grid(grid);
        for pair in [false, true] {
            if pair && (grid || !m.begin_compare()) {
                continue;
            }
            for width in [
                820, 889, 890, 934, 935, 954, 955, 999, 1000, 1059, 1060, 1089, 1090, 1159, 1160,
                1200, 1440,
            ] {
                m.resize(width as f32, 530., 1.);
                for alternate in [false, true] {
                    m.light = alternate;
                    m.info = alternate && !grid;
                    m.prefs.auto_advance = alternate;
                    m.pair.split = if alternate { 0.7 } else { 0.5 };
                    m.zoom.ratio = if alternate && !grid { 2. } else { 1. };
                    m.scanning = !alternate && !grid;
                    m.loader.receive();
                    let hits = ui::draw(&mut canvas, m)?;
                    check_controls(&hits, m);
                    checked += 1;
                }
            }
        }
    }
    // Repeat the breakpoints with the extra group controls visible, then
    // check popup hit targets in both themes at the minimum window size.
    m.scanning = false;
    m.info = false;
    m.review.set_view(
        xuan::analysis::View::Burst(0),
        vec![true; m.catalog.photos.len()],
        Some(0),
    );
    for mode in 0..3 {
        m.set_grid(mode == 2);
        if mode == 1 {
            assert!(m.begin_compare())
        }
        for width in [
            820, 865, 889, 900, 934, 935, 954, 955, 999, 1000, 1059, 1060, 1089, 1090, 1159, 1160,
            1440,
        ] {
            m.resize(width as f32, 530., 1.);
            for light in [false, true] {
                m.light = light;
                let hits = ui::draw(&mut canvas, m)?;
                check_controls(&hits, m);
                for h in hits
                    .iter()
                    .filter(|h| matches!(h.action, Action::ChooseMember(_)))
                {
                    assert_eq!(ui::hit_at(&hits, h.rect.center()), h.action);
                }
                checked += 1;
            }
        }
    }
    m.review.set_view(xuan::analysis::View::All, vec![], None);
    m.resize(820., 530., 1.);
    m.menu_pos = pt(792., 25.);
    m.shots = vec![Default::default(); m.catalog.photos.len()];
    let mut panel = xuan::facets::Panel::default();
    panel.refresh(&m.catalog, &m.shots, m.review.bounds());
    m.parameters = Some(panel);
    let mut map = ui::HitMap::default();
    for light in [false, true] {
        m.light = light;
        m.assist.report = None;
        for modal in [
            Modal::Organize,
            Modal::Arrange,
            Modal::Sort,
            Modal::Export {
                target: Target::Current,
                scope: Scope::Raw,
            },
            Modal::Delete {
                target: Target::Current,
                scope: Scope::Jpeg,
            },
            Modal::Parameters,
            Modal::Assist,
            Modal::Appearance,
            Modal::Settings,
            Modal::ClearCache,
            Modal::PaceMenu,
            Modal::Sources,
            Modal::PhotoMenu,
            Modal::Help,
            Modal::Sidecars,
            Modal::Context,
            Modal::Assist,
        ] {
            m.modal = modal;
            ui::draw_into(&mut canvas, m, &mut map)?;
            let hits = map.regions();
            match modal {
                Modal::Arrange => check_tabs(
                    hits,
                    &[
                        Filter::All,
                        Filter::Picks,
                        Filter::Rejects,
                        Filter::Unmarked,
                    ]
                    .map(Action::Filter),
                ),
                Modal::Sort => check_tabs(
                    hits,
                    &[false, true].map(|descending| {
                        Action::SetOrder(xuan::order::Order {
                            descending,
                            ..m.prefs.order
                        })
                    }),
                ),
                Modal::Export { .. } | Modal::Delete { .. } => {
                    let [_, raw, jpg] = m.file_plan().available;
                    check_tabs(
                        hits,
                        &[
                            Action::Choose(Scope::All),
                            if raw > 0 {
                                Action::Choose(Scope::Raw)
                            } else {
                                Action::None
                            },
                            if jpg > 0 {
                                Action::Choose(Scope::Jpeg)
                            } else {
                                Action::None
                            },
                        ],
                    );
                }
                _ => {}
            }
            let menu = map.menu(None);
            if modal.popover() {
                let first = menu.step(false).expect("first focusable menu control");
                let last = menu.step(true).expect("last focusable menu control");
                assert!(map.menu(Some(last)).step(false) == Some(first));
                assert!(map.menu(Some(first)).step(true) == Some(last));
                assert_eq!(ui::hit_at(hits, first.rect.center()), first.action);
                assert_eq!(ui::hit_at(hits, last.rect.center()), last.action);
            } else {
                assert!(menu.step(false).is_none());
            }
            let mut buttons: Vec<&Hit> = Vec::new();
            for h in hits {
                let b = h.rect;
                if h.action == Action::None || b.w >= m.size.x {
                    continue;
                }
                assert!(
                    b.x >= 0. && b.y >= 0. && b.r() <= m.size.x && b.b() <= m.size.y,
                    "off-screen {:?} in {modal:?}",
                    h.action
                );
                assert_eq!(
                    ui::hit_at(hits, b.center()),
                    h.action,
                    "covered in {modal:?}"
                );
                for &other in &buttons {
                    let a = b.intersection(other.rect);
                    assert!(
                        a.w * a.h <= 0.1,
                        "{:?} and {:?} overlap in {modal:?}",
                        h.action,
                        other.action
                    );
                }
                buttons.push(h);
            }
            if modal == Modal::Assist {
                let mut report = xuan::analysis::Report::default();
                report.photos = vec![None; m.catalog.photos.len()];
                report.copies = vec![true; m.catalog.photos.len()];
                m.assist.report = Some(report);
                m.assist.summarize(m.review.bounds());
            }
            checked += 1;
        }
    }
    m.modal = Modal::None;
    m.set_grid(true);
    for width in [820, 935, 1090, 1200, 1440] {
        m.resize(width as f32, 530., 1.);
        for light in [false, true] {
            m.light = light;
            for n in [1, 2, 4]
                .into_iter()
                .filter(|&n| n <= m.catalog.photos.len())
            {
                m.review.select_at(0, false, false);
                m.review.select_at(n - 1, false, true);
                let hits = ui::draw(&mut canvas, m)?;
                let bar = hits
                    .iter()
                    .filter(|h| h.rect.center().y > m.size.y - 71.)
                    .collect::<Vec<_>>();
                for action in [
                    Action::PhotoMenu,
                    Action::Delete(Target::Selection),
                    Action::Export(Target::Selection),
                    Action::Deselect,
                    Action::Mark(Mark::Pick),
                    Action::Mark(Mark::Reject),
                ] {
                    let hit = bar
                        .iter()
                        .find(|h| h.action == action)
                        .expect("selection action");
                    assert_eq!(ui::hit_at(&hits, hit.rect.center()), action);
                }
                assert_eq!(bar.iter().any(|h| h.action == Action::Compare), n == 2);
                let trigger = bar.iter().find(|h| h.action == Action::PhotoMenu).unwrap();
                m.menu_pos = trigger.rect.center();
                m.modal = Modal::PhotoMenu;
                let menu = ui::draw(&mut canvas, m)?;
                assert!(
                    menu.iter()
                        .any(|h| h.action == Action::Sidecars(xuan::model::XmpScope::Selection))
                );
                assert_eq!(ui::hit_at(&menu, m.menu_pos), Action::PhotoMenu);
                m.modal = Modal::None;
                checked += 2;
            }
        }
    }
    println!("{checked} native layouts checked");
    Ok(())
}

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let path = args.next().map(PathBuf::from);
    let focus = args
        .next()
        .and_then(|s| s.to_str()?.parse().ok())
        .unwrap_or(0);
    let _apartment = Apartment::new(COINIT_APARTMENTTHREADED)?;
    let wic: IWICImagingFactory =
        unsafe { CoCreateInstance(&CLSID_WICImagingFactory2, None, CLSCTX_INPROC_SERVER)? };
    let dir = PathBuf::from("target/preview");
    fs::create_dir_all(&dir).unwrap();
    let mut m = Model::new(Preferences::default(), || {});
    if let Some(path) = path {
        let mut catalog = Catalog::read(&path).unwrap();
        for extra in args {
            catalog.append(Catalog::read(&PathBuf::from(extra)).unwrap());
        }
        let catalog = Arc::new(catalog);
        let review = Review::new(vec![Mark::None; catalog.photos.len()], focus);
        m.install(catalog, review, false);
    }
    if env::var_os("XUAN_CHECK_LAYOUTS").is_some() {
        return layout_sweep(&wic, &mut m);
    }
    m.light = env::var_os("XUAN_PREVIEW_LIGHT").is_some();
    let shot = |m: &mut Model, name: &str, w: u32, h: u32, scale: f32| -> Result<()> {
        m.resize(w as f32 / scale, h as f32 / scale, scale);
        m.request(true);
        let started = Instant::now();
        loop {
            let updates = m.loader.receive();
            if m.learn_dimensions(&updates) && m.grid {
                m.settle_grid();
            }
            let done = if m.modal == Modal::Duplicates && m.duplicates.ready {
                let d = &m.duplicates;
                d.group().is_none_or(|g| {
                    let key = m.key(g.keep, Level::Fast);
                    (d.pane == xuan::model::duplicates::Pane::Bulk || m.loader.cached(key))
                        && m.duplicate_strip()
                            .all(|i| m.loader.cached(m.key(d.groups[i].keep, Level::Strip)))
                })
            } else if m.review.is_empty() {
                true
            } else if m.grid {
                m.grid_layout().range(m.review.len()).all(|i| {
                    let k = m.key(m.review.visible[i], m.grid_level());
                    m.loader.cached(k)
                        || m.loader
                            .thumbnail(k)
                            .is_some_and(|(source, _)| source.level >= k.level)
                })
            } else {
                let l = m.layout();
                let key = m.active_key().unwrap();
                let need = if let Some(level) = m.raw {
                    level
                } else if m.zoom.active() || m.fitted().h.max(m.fitted().w) * scale > 3150. {
                    Level::Full
                } else if m.fitted().h.max(m.fitted().w) * scale > 1540. {
                    Level::Fit
                } else {
                    Level::Fast
                };
                m.reference_key()
                    .is_none_or(|k| m.loader.cached(k) || m.loader.failed(k).is_some())
                    && m.loader.cached(key.at(need))
                    && (l.strip.h == 0.
                        || l.strip_range(m.strip_offset, m.review.len()).all(|i| {
                            let key = m.key(m.review.visible[i], Level::Strip);
                            m.loader.cached(key)
                                || m.loader.cached(key.at(Level::Grid))
                                || m.loader.cached(key.at(Level::GridFine))
                        }))
            };
            if done || started.elapsed() > Duration::from_secs(8) {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let (mut canvas, bmp) = Canvas::offscreen(&wic, w, h, scale)?;
        let hits = ui::draw(&mut canvas, m)?;
        let mut data = vec![0; w as usize * h as usize * 4];
        unsafe {
            bmp.CopyPixels(std::ptr::null(), w * 4, &mut data)?;
        }
        for p in data.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
        }
        let mut enc = png::Encoder::new(
            fs::File::create(dir.join(format!("{name}.png"))).unwrap(),
            w,
            h,
        );
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(if env::var_os("XUAN_PREVIEW_GUIDE").is_some() {
            png::Compression::High
        } else {
            png::Compression::Fast
        });
        let mut out = enc.write_header().unwrap();
        out.write_image_data(&data).unwrap();
        println!(
            "{name}: {} hit boxes, {:.1} MB resident, {:.0} ms",
            hits.len(),
            m.loader.memory_bytes() as f32 / 1048576.,
            started.elapsed().as_secs_f32() * 1000.
        );
        Ok(())
    };
    if env::var_os("XUAN_PREVIEW_DUPLICATES").is_some() && m.review.len() >= 2 {
        use xuan::model::duplicates::{Overlay, Pane};
        m.duplicates.enter(&m.catalog, &m.review);
        m.modal = Modal::Duplicates;
        shot(&mut m, "duplicate-scope", 980, 620, 1.)?;
        let album = m.catalog.clone();
        let ids = m
            .duplicates
            .candidates(&album, &m.review)
            .collect::<Vec<_>>();
        let job = xuan::task::Task::spawn("preview-exact-copies", move |gate| {
            xuan::duplicates::scan(&album, &ids, gate, &Default::default())
        })?;
        let report = loop {
            match job.poll() {
                Ok(result) => break result?,
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    thread::sleep(Duration::from_millis(20))
                }
                Err(e) => panic!("{e}"),
            }
        };
        m.duplicates.install(&m.catalog, &m.review, report);
        shot(&mut m, "duplicate-review", 1200, 760, 1.)?;
        m.light = !m.light;
        shot(&mut m, "duplicate-small", 1025, 663, 1.25)?;
        m.duplicates.pane = Pane::Bulk;
        for g in &mut m.duplicates.groups {
            g.selected = g.extras() > 0;
        }
        shot(&mut m, "duplicate-bulk", 1200, 760, 1.)?;
        m.duplicates.overlay = Overlay::Confirm;
        shot(&mut m, "duplicate-confirm", 820, 530, 1.)?;
        return Ok(());
    }
    if env::var_os("XUAN_PREVIEW_MENUS").is_some() && m.review.len() >= 2 {
        m.prefs.theme = if m.light {
            xuan::store::Theme::Light
        } else {
            xuan::store::Theme::Dark
        };
        m.cache_bytes = Some(0);
        m.review.edit([(0, Mark::Pick, 5), (1, Mark::Reject, 0)]);
        for (modal, name) in [
            (Modal::Appearance, "appearance"),
            (Modal::Settings, "settings"),
            (Modal::Arrange, "filters"),
            (Modal::Sort, "sort"),
            (Modal::Organize, "organize"),
            (Modal::PaceMenu, "pace"),
            (Modal::PhotoMenu, "photo"),
            (Modal::Sources, "sources"),
            (Modal::Assist, "assist"),
            (Modal::Folders(0), "folders"),
        ] {
            m.resize(1200., 760., 1.);
            m.modal = Modal::None;
            let (mut canvas, _) = Canvas::offscreen(&wic, 1200, 760, 1.)?;
            let action = match modal {
                Modal::Appearance => Action::Appearance,
                Modal::Settings => Action::Settings,
                Modal::Arrange | Modal::Sort => Action::Arrange,
                Modal::Organize => Action::Organize,
                Modal::PaceMenu => Action::PaceMenu,
                Modal::PhotoMenu => Action::PhotoMenu,
                Modal::Sources => Action::Sources,
                Modal::Assist => Action::Assist,
                Modal::Folders(_) => Action::Folders,
                _ => unreachable!(),
            };
            m.menu_pos = ui::draw(&mut canvas, &m)?
                .iter()
                .find(|h| h.action == action)
                .unwrap()
                .rect
                .center();
            m.modal = modal;
            shot(&mut m, name, 1200, 760, 1.)?;
        }
        m.modal = Modal::None;
        shot(&mut m, "narrow", 820, 530, 1.)?;
        if m.begin_compare() {
            shot(&mut m, "pair", 1200, 760, 1.)?;
            m.end_compare();
        }
        m.set_grid(true);
        m.review.select_at(0, false, false);
        m.review.select_at(1, false, true);
        shot(&mut m, "grid-pair", 1200, 760, 1.)?;
        m.menu_pos = pt(962., 716.);
        m.modal = Modal::PhotoMenu;
        shot(&mut m, "selection-menu", 1200, 760, 1.)?;
        m.modal = Modal::Delete {
            target: Target::Selection,
            scope: Scope::All,
        };
        shot(&mut m, "selection-confirm", 1200, 760, 1.)?;
        return Ok(());
    }
    if env::var_os("XUAN_PREVIEW_GUIDE").is_some() && m.review.len() >= 6 {
        shot(&mut m, "viewer", 1440, 900, 1.)?;
        if m.review.pos >= 5 {
            for pos in m.review.pos - 5..=m.review.pos {
                m.recent.submitted(m.review.visible[pos]);
            }
            m.recent.open = true;
            shot(&mut m, "recall", 1120, 720, 1.)?;
            m.recent.open = false;
        }
        if m.begin_compare() {
            shot(&mut m, "compare", 1440, 900, 1.)?;
            m.end_compare();
        }
        m.set_grid(true);
        m.review.edit([
            (0, Mark::Pick, 5),
            (1, Mark::None, 4),
            (2, Mark::None, 0),
            (3, Mark::None, 3),
        ]);
        m.review.select_at(0, false, false);
        m.review.select_at(3, false, true);
        shot(&mut m, "select", 1200, 740, 1.)?;
        return Ok(());
    }
    if env::var_os("XUAN_PREVIEW_STUDY").is_some() && !m.review.is_empty() {
        let album = m.catalog.clone();
        let analysis = xuan::task::Task::spawn("study-preview", move |gate| {
            xuan::analysis::run(&album, gate, &Default::default())
        })
        .unwrap();
        m.set_grid(true);
        m.modal = Modal::Assist;
        shot(&mut m, "start-analysis", 960, 610, 1.)?;
        let (report, shots) = loop {
            match analysis.poll() {
                Ok(result) => break result.unwrap(),
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    thread::sleep(Duration::from_millis(30))
                }
                Err(e) => panic!("{e}"),
            }
        };
        m.assist.report = Some(report);
        m.assist.summarize(m.review.bounds());
        m.shots = shots;
        shot(&mut m, "assistant", 1152, 720, 1.)?;
        m.modal = Modal::Parameters;
        let mut panel = xuan::facets::Panel::default();
        panel.field = 5;
        panel.refresh(&m.catalog, &m.shots, m.review.bounds());
        panel.toggle(0);
        panel.refresh(&m.catalog, &m.shots, m.review.bounds());
        m.parameters = Some(panel);
        shot(&mut m, "parameters", 1060, 690, 1.)?;
        m.modal = Modal::None;
        for (i, stars) in [5, 3, 0, 4, 2, 0]
            .into_iter()
            .enumerate()
            .take(m.review.len())
        {
            m.review
                .edit([(i, if i == 0 { Mark::Pick } else { Mark::None }, stars)]);
        }
        shot(&mut m, "study-grid", 1240, 792, 1.)?;
        m.set_grid(false);
        m.info = true;
        shot(&mut m, "histogram", 1420, 980, 1.)?;
        m.info = false;
        m.modal = Modal::Arrange;
        m.menu_pos = pt(246., 25.);
        shot(&mut m, "filters", 1120, 720, 1.)?;
        m.menu_pos = pt(704., 25.);
        m.modal = Modal::Organize;
        shot(&mut m, "organize", 960, 600, 1.)?;
        return Ok(());
    }
    shot(&mut m, "viewer", 1440, 900, 1.)?;
    if m.review.is_empty() {
        return Ok(());
    }
    if env::var_os("XUAN_PREVIEW_4K").is_some() {
        shot(&mut m, "4k", 3840, 2160, 2.)?;
    }
    m.scanning = true;
    shot(&mut m, "paging", 1440, 900, 1.)?;
    m.scanning = false;
    if m.begin_compare() {
        shot(&mut m, "compare", 1440, 900, 1.)?;
        shot(&mut m, "pair-small", 820, 530, 1.)?;
        m.end_compare();
    }
    m.mark(Mark::Pick, false);
    m.info = true;
    shot(&mut m, "info", 1280, 810, 1.)?;
    if env::var_os("XUAN_PREVIEW_RAW").is_some() {
        m.raw = Some(Level::Sensor);
        shot(&mut m, "raw", 1280, 810, 1.)?;
        m.raw = None;
    }
    m.info = false;
    shot(&mut m, "compact", 840, 540, 1.)?;
    m.modal = Modal::Delete {
        target: Target::Current,
        scope: Scope::All,
    };
    shot(&mut m, "confirm", 1010, 630, 1.)?;
    m.modal = Modal::Help;
    shot(&mut m, "help", 1000, 650, 1.)?;
    m.modal = Modal::None;
    m.zoom_toggle(pt(510., 320.));
    shot(&mut m, "zoom", 1280, 800, 1.)?;
    m.set_grid(true);
    if m.review.len() > 3 {
        let reject = if m.review.id() == Some(2) { 1 } else { 2 };
        m.review.marks[reject] = Mark::Reject;
        m.review.rejects = 1;
        m.modal = Modal::Delete {
            target: Target::Rejects,
            scope: Scope::Jpeg,
        };
        shot(&mut m, "batch", 1100, 700, 1.)?;
        m.modal = Modal::None;
    }
    shot(&mut m, "grid", 1340, 860, 1.)?;
    if m.review.len() > 4 {
        m.review.select_at(0, false, false);
        m.review.select_at(3, false, true);
        shot(&mut m, "select", 1200, 740, 1.)?;
        shot(&mut m, "small", 820, 530, 1.)?;
        m.menu_pos = pt(445., 220.);
        m.modal = Modal::Context;
        shot(&mut m, "context", 960, 630, 1.)?;
        m.modal = Modal::Delete {
            target: Target::Selection,
            scope: Scope::All,
        };
        shot(&mut m, "selection-delete", 1000, 640, 1.)?;
        m.modal = Modal::Folders(0);
        shot(&mut m, "folders", 1080, 650, 1.)?;
        m.menu_pos = pt(775., 25.);
        m.modal = Modal::Appearance;
        shot(&mut m, "appearance", 1024, 640, 1.)?;
        m.modal = Modal::None;
    }
    m.set_grid(false);
    m.filter(Filter::Picks);
    shot(&mut m, "picks", 1024, 640, 1.)?;
    Ok(())
}
