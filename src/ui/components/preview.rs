//! Photo-free component fixture. Compiled only for tests, including PNG export.
use super::{State::*, *};
use crate::{
    decode::Apartment,
    geometry::{GRID_WIDTH, pt, rect},
    icons::Icon,
    paint::Align::{Left, Right},
    style::*,
};
use windows::Win32::{Graphics::Imaging::*, System::Com::*};

const WIDTH: u32 = 1000;
const HEIGHT: u32 = 808;

fn surface(c: &mut Canvas, r: Rect, title: &str) {
    c.rounded(r, POPOVER_RADIUS, PANEL);
    c.outline(r, POPOVER_RADIUS, LINE, 1.);
    c.text(
        rect(r.x + 22., r.y + 13., r.w - 44., 30.),
        title,
        14.,
        true,
        INK,
        Left,
    );
}

fn render(c: &mut Canvas, theme: Palette, dpi: f32) -> windows::core::Result<()> {
    c.begin(STAGE, theme);
    c.brand(pt(48., 45.), 34.);
    c.text(
        rect(80., 23., 260., 44.),
        "Xuan   /   原生组件",
        19.,
        true,
        INK,
        Left,
    );
    c.icon(rect(874., 29., 28., 32.), Icon::Contrast, 17., MUTED);
    let name = if theme == Palette::Light {
        "浅色模式"
    } else {
        "深色模式"
    };
    c.text(rect(902., 29., 66., 32.), name, 13., false, TEXT, Right);
    let mut page = Row::new(rect(32., 90., 936., 518.), 20.);
    let mut left = Column::new(page.take(458.), 20.);
    let mut right = Column::new(page.take(458.), 20.);
    let buttons = left.take(222.);
    surface(c, buttons, "按钮与工具栏");
    let mut row = Row::new(rect(buttons.x + 22., buttons.y + 60., 414., 36.), 10.);
    Button::primary("打开文件夹").draw(c, row.take(114.), Idle);
    Button::danger("删除").draw(c, row.take(90.), Idle);
    Button::secondary("取消").draw(c, row.take(90.), Idle);
    Button::secondary("不可用").draw(c, row.take(90.), Disabled);

    let mut row = Row::new(rect(buttons.x + 22., buttons.b() - 60., 414., 36.), 10.);
    for (icon, state) in [
        (Icon::Folder, Idle),
        (Icon::Sliders, Idle),
        (Icon::Grid, Idle),
        (Icon::Compare, Hovered),
        (Icon::Pin, Idle),
        (Icon::Link, Pressed),
        (Icon::Info, Idle),
        (Icon::Settings, Idle),
    ] {
        let r = row.take(42.);
        IconButton::new(icon, 18.)
            .selected(matches!(icon, Icon::Grid))
            .draw(c, r, state);
        if state == Hovered {
            Tooltip::draw(c, buttons, r, "双图对照   C");
        }
    }

    let settings = left.take(276.);
    surface(c, settings, "开关与滑杆");
    let mut rows = Column::new(
        rect(settings.x + 12., settings.y + 50., settings.w - 24., 84.),
        4.,
    );
    Switch::new(Icon::Bolt, "标记后自动前进", "A", false).draw(c, rows.take(40.), Idle);
    Switch::new(Icon::Grid, "缓存网格缩略图", "", true).draw(c, rows.take(40.), Idle);
    let line = rect(settings.x + 22., settings.y + 150., settings.w - 44., 30.);
    c.text(line, "缩略图大小", 13., false, TEXT, Left);
    Slider {
        scale: GRID_WIDTH,
        value: 258.,
    }
    .draw(c, rect(line.r() - 236., line.y, 236., 30.), Idle);
    let line = line.shift(0., 54.);
    c.text(line, "选片进度", 13., false, TEXT, Left);
    c.text(line, "68 / 100", 12., false, MUTED, Right);
    ProgressBar::new(68, 100, LINE, JADE).draw(c, rect(line.x, line.b() + 5., line.w, 4.));

    let menu = right.take(222.);
    Popover::draw(c, menu);
    Popover::heading(c, menu, "整理选片结果", "当前列表 · 100 张");
    let mut options = Column::new(rect(menu.x + 10., menu.y + 58., menu.w - 20., 150.), 5.);
    MenuItem::new(Icon::Export, "导出保留照片…", "46 张", TEXT).draw(c, options.take(40.), Hovered);
    MenuItem::new(Icon::Refresh, "同步 XMP…", "100 张", TEXT).draw(c, options.take(40.), Idle);
    c.fill(options.take(1.).inset(10., 0.), LINE);
    MenuItem::new(Icon::Trash, "清理待删照片…", "3 张", DANGER).draw(c, options.take(40.), Idle);

    let area = right.take(276.);
    let dialog = Dialog::draw(c, area, 404., 196.);
    let title = Dialog::heading(dialog);
    c.text(title, "移入回收站？", 18., true, INK, Left);
    c.text(
        title.shift(0., 40.),
        "3 张照片   ·   6 个文件",
        14.,
        true,
        TEXT,
        Left,
    );
    c.text(
        title.shift(0., 64.),
        "包含同名 RAW 和 JPG，可从回收站还原。",
        12.5,
        false,
        MUTED,
        Left,
    );
    let confirm = Dialog::action(dialog, 124.);
    Button::secondary("取消").draw(c, Dialog::before(confirm, 88.), Idle);
    Button::danger("移入回收站").draw(c, confirm, Idle);

    let tabs = rect(32., 628., 458., 148.);
    surface(c, tabs, "视图切换");
    let modes = [
        (Icon::Viewer, "单张"),
        (Icon::Compare, "对照"),
        (Icon::Grid, "网格"),
    ];
    let row = Tab::row(c, rect(54., 697., 240., 36.), modes.len(), dpi);
    for (i, ((face, target), (icon, label))) in row.zip(modes).enumerate() {
        Tab {
            target,
            selected: i == 0,
            tinted: i == 1,
            content: TabContent::Icon(icon, label, Some(12.5)),
        }
        .draw(c, face, if i == 1 { Hovered } else { Idle });
    }
    c.text(
        rect(315., 697., 156., 36.),
        "选中  /  悬停  /  默认",
        12.,
        false,
        MUTED,
        Right,
    );
    let cards = rect(510., 628., 458., 148.);
    surface(c, cards, "照片选择");
    for (i, selected) in [true, false].into_iter().enumerate() {
        let r = rect(532. + i as f32 * 213., 684., 201., 62.);
        Card::Photo.draw(c, r, selected, false);
        CheckBox::Normal.draw(c, rect(r.x + 14., r.cy() - 8.5, 17., 17.), selected);
        let label = if selected {
            "DSC00100.RAW"
        } else {
            "DSC00200.RAW"
        };
        c.text(
            rect(r.x + 43., r.y, r.w - 50., r.h),
            label,
            LABEL_SIZE,
            selected,
            if selected { JADE } else { TEXT },
            Left,
        );
    }
    c.end()
}

#[test]
fn native_component_gallery() -> windows::core::Result<()> {
    let _com = Apartment::new(COINIT_APARTMENTTHREADED)?;
    let wic: IWICImagingFactory =
        unsafe { CoCreateInstance(&CLSID_WICImagingFactory2, None, CLSCTX_INPROC_SERVER)? };
    for (theme, name) in [(Palette::Light, "light"), (Palette::Dark, "dark")] {
        for dpi in [1., 1.25, 1.5, 2.] {
            let w = (WIDTH as f32 * dpi) as u32;
            let h = (HEIGHT as f32 * dpi) as u32;
            let (mut canvas, bmp) = Canvas::offscreen(&wic, w, h, dpi)?;
            render(&mut canvas, theme, dpi)?;
            let mut pixels = vec![0; (w * h * 4) as usize];
            unsafe {
                bmp.CopyPixels(std::ptr::null(), w * 4, &mut pixels)?;
            }
            // Flat swatches and control interiors only. Font rasterization is
            // driver-dependent and must not become a brittle golden test.
            for (x, y, rgb) in [
                (8, 8, STAGE),
                (46, 140, PANEL),
                (68, 157, ACCENT),
                (194, 157, DANGER),
                (927, 157, HOVER),
                (564, 100, FLOATING),
                (64, 715, ACTIVE_TAB),
                (134, 715, WELL),
                (541, 715, TINT),
                (754, 715, SURFACE),
            ] {
                let offset =
                    4 * ((y as f32 * dpi) as usize * w as usize + (x as f32 * dpi) as usize);
                let color = u32::from_le_bytes(pixels[offset..offset + 4].try_into().unwrap());
                assert_eq!(
                    color,
                    0xff000000 | theme.resolve(rgb),
                    "{theme:?} at {dpi}x, {x},{y}"
                );
            }
            if dpi == 1. && std::env::var_os("XUAN_COMPONENT_PREVIEW").is_some() {
                let dir = std::path::Path::new("target/component-preview");
                std::fs::create_dir_all(dir).unwrap();
                for p in pixels.as_chunks_mut::<4>().0 {
                    p.swap(0, 2);
                }
                let file = std::fs::File::create(dir.join(format!("{name}.png"))).unwrap();
                let mut enc = png::Encoder::new(file, w, h);
                enc.set_color(png::ColorType::Rgba);
                enc.set_depth(png::BitDepth::Eight);
                enc.write_header()
                    .unwrap()
                    .write_image_data(&pixels)
                    .unwrap();
            }
        }
    }
    Ok(())
}
