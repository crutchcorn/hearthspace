//! Text-only desktop icons must render glyphs, not a transparent success image.
use std::{env, fs, process::Command};

use hearthspace_desktop::{app_catalog::AppCatalog, app_icon};

const CHILD: &str = "HEARTHSPACE_TEXT_ICON_CHILD";
const ICON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48"><text x="2" y="42" font-family="Open Sans" font-size="40" fill="#00ff00">XT</text></svg>"##;

#[test]
fn xterm_and_uxterm_text_icons_render_through_the_application_catalog() {
    let fixture = tempfile::tempdir().unwrap();
    let share = fixture.path().join("share");
    let apps = share.join("applications");
    let theme = share.join("icons/hicolor");
    let artwork = theme.join("scalable/apps");
    let fonts = fixture.path().join("fonts");
    fs::create_dir_all(&apps).unwrap();
    fs::create_dir_all(&artwork).unwrap();
    fs::create_dir_all(&fonts).unwrap();
    fs::write(theme.join("index.theme"), "[Icon Theme]\nName=hicolor\nDirectories=scalable/apps\n\n[scalable/apps]\nSize=48\nMinSize=1\nMaxSize=512\nType=Scalable\nContext=Applications\n").unwrap();
    fs::write(artwork.join("mini.xterm.svg"), ICON).unwrap();
    // Reuse the repository's existing licensed font as test data, without
    // depending on which fonts or icon themes the test host has installed.
    fs::write(
        fonts.join("OpenSans-Regular.ttf"),
        include_bytes!("../../../vendor/xwayland-satellite/OpenSans-Regular.ttf"),
    )
    .unwrap();
    let config = fixture.path().join("fonts.conf");
    fs::write(
        &config,
        format!(
            "<?xml version=\"1.0\"?><!DOCTYPE fontconfig SYSTEM \"fonts.dtd\"><fontconfig><dir>{}</dir></fontconfig>",
            fonts.display()
        ),
    )
    .unwrap();
    for (id, class) in [("debian-xterm", "XTerm"), ("debian-uxterm", "UXTerm")] {
        fs::write(
            apps.join(format!("{id}.desktop")),
            format!("[Desktop Entry]\nType=Application\nName={class}\nExec=true\nIcon=mini.xterm\nStartupWMClass={class}\n"),
        )
        .unwrap();
    }
    let output = Command::new(env::current_exe().unwrap())
        .args(["--exact", "render_text_icons_in_child", "--nocapture"])
        .env_clear()
        .env(CHILD, "1")
        .env("HOME", fixture.path())
        .env("XDG_DATA_HOME", &share)
        .env("XDG_DATA_DIRS", &share)
        .env("FONTCONFIG_FILE", config)
        .env("GSETTINGS_BACKEND", "memory")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn render_text_icons_in_child() {
    if env::var_os(CHILD).is_none() {
        return;
    }
    let catalog = AppCatalog::load();
    for class in ["XTerm", "UXTerm"] {
        let app = catalog.app_for_window(class).expect("installed launcher");
        let rendered = app_icon::resolve_app(app).expect("resolved mini.xterm SVG");
        assert_eq!((rendered.width, rendered.height), (48, 48));
        assert!(
            rendered
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[3] > 0),
            "{class} rendered a blank icon instead of its text glyphs"
        );
        assert!(
            rendered
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[3] == 0)
        );
        assert_eq!(app_icon::resolve_window(&catalog, class), Some(rendered));
    }
}

#[test]
#[ignore = "requires the installed XTerm and UXTerm launchers, artwork, and fonts"]
fn installed_xterm_and_uxterm_icons_have_visible_artwork() {
    let catalog = AppCatalog::load();
    for class in ["XTerm", "UXTerm"] {
        let app = catalog.app_for_window(class).expect("installed launcher");
        let rendered = app_icon::resolve_app(app).expect("installed icon");
        assert!(
            rendered
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .any(|pixel| pixel[3] > 0)
        );
        assert_eq!(
            app_icon::resolve_window(&catalog, class),
            Some(rendered.clone())
        );
        if let Some(directory) = env::var_os("HEARTHSPACE_ICON_EVIDENCE") {
            let directory = std::path::PathBuf::from(directory);
            fs::create_dir_all(&directory).unwrap();
            image::save_buffer_with_format(
                directory.join(format!("{class}.png")),
                &rendered.rgba,
                rendered.width,
                rendered.height,
                image::ColorType::Rgba8,
                image::ImageFormat::Png,
            )
            .unwrap();
        }
    }
}
