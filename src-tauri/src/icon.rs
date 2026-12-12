use base64::{engine::general_purpose::STANDARD, Engine as _};
use image::{imageops, Rgba, RgbaImage};
use objc2::AnyThread;
use objc2_app_kit::{NSImage, NSWorkspace, NSWorkspaceIconCreationOptions};
use objc2_foundation::NSString;
use serde::Serialize;
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

pub const ICON_SIZE: u32 = 1024;
pub const CONTENT_RATIO: f32 = 0.8;
pub const SQUIRCLE_EXPONENT: f32 = 5.0;
pub const CHROME_APP: &str = "/Applications/Google Chrome.app";
const MAX_SOURCE_BYTES: usize = 30 * 1024 * 1024;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IconPreview {
    pub data_url: String,
    pub file_name: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IconStatus {
    pub chrome_found: bool,
    pub custom_active: bool,
    pub can_restore: bool,
    pub current_icon: Option<String>,
    pub native_icon: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DockIcons {
    pub finder: String,
    pub safari: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IconFallback {
    pub path: String,
    pub message: String,
}

fn config_dir() -> Result<PathBuf, String> {
    if let Some(dir) = std::env::var_os("CHROMIFY_CONFIG_DIR") {
        let dir = PathBuf::from(dir);
        fs::create_dir_all(&dir)
            .map_err(|error| format!("Could not create config folder: {error}"))?;
        return Ok(dir);
    }
    let home = std::env::var_os("HOME").ok_or("HOME is not set")?;
    let dir = PathBuf::from(home).join(".config").join("chromify");
    fs::create_dir_all(&dir).map_err(|error| format!("Could not create config folder: {error}"))?;
    Ok(dir)
}

fn preview_path() -> Result<PathBuf, String> {
    Ok(config_dir()?.join("preview.png"))
}

fn applied_path() -> Result<PathBuf, String> {
    Ok(config_dir()?.join("applied-icon.png"))
}

fn backup_png_path() -> Result<PathBuf, String> {
    Ok(config_dir()?.join("backup-icon.png"))
}

fn backup_icns_path() -> Result<PathBuf, String> {
    Ok(config_dir()?.join("backup-icon.icns"))
}

fn data_url(bytes: &[u8]) -> String {
    format!("data:image/png;base64,{}", STANDARD.encode(bytes))
}

fn read_data_url(path: &Path) -> Option<String> {
    fs::read(path).ok().map(|bytes| data_url(&bytes))
}

fn chrome_app_path() -> PathBuf {
    std::env::var_os("CHROMIFY_CHROME_APP")
        .map(PathBuf::from)
        .filter(|path| path.is_dir())
        .unwrap_or_else(|| PathBuf::from(CHROME_APP))
}

fn chrome_app_string() -> String {
    chrome_app_path().to_string_lossy().into_owned()
}

fn chrome_found() -> bool {
    chrome_app_path().is_dir()
}

fn native_chrome_icon() -> Option<String> {
    let icns = chrome_app_path()
        .join("Contents")
        .join("Resources")
        .join("app.icns");
    if icns.is_file() {
        if let Ok(png) = convert_icns_to_png(&icns) {
            return Some(data_url(&png));
        }
    }
    ns_icon_data_url(&chrome_app_string())
}

fn ns_icon_data_url(path: &str) -> Option<String> {
    let image = NSImage::initWithContentsOfFile(NSImage::alloc(), &NSString::from_str(path))?;
    let tiff = image.TIFFRepresentation()?;
    let decoded = image::load_from_memory(&tiff.to_vec()).ok()?;
    let rgba = decoded.to_rgba8();
    let resized = imageops::resize(&rgba, 256, 256, imageops::FilterType::Lanczos3);
    let mut png = Vec::new();
    resized
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .ok()?;
    Some(data_url(&png))
}

fn convert_icns_to_png(icns: &Path) -> Result<Vec<u8>, String> {
    let dir = temp_dir()?;
    let png = dir.join("converted.png");
    let status = Command::new("/usr/bin/sips")
        .args(["-s", "format", "png"])
        .arg(icns)
        .arg("--out")
        .arg(&png)
        .status()
        .map_err(|error| format!("Could not run sips: {error}"))?;
    if !status.success() || !png.is_file() {
        return Err("Could not convert the .icns image.".to_string());
    }
    let bytes = fs::read(&png).map_err(|error| error.to_string())?;
    let _ = fs::remove_file(&png);
    Ok(bytes)
}

fn temp_dir() -> Result<PathBuf, String> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|time| time.as_millis())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("chromify-icon-{}-{}", std::process::id(), stamp));
    fs::create_dir_all(&dir).map_err(|error| format!("Could not create temp folder: {error}"))?;
    Ok(dir)
}

fn decode_source(file_name: &str, bytes: &[u8]) -> Result<RgbaImage, String> {
    if bytes.is_empty() {
        return Err("The image file is empty.".to_string());
    }
    if bytes.len() > MAX_SOURCE_BYTES {
        return Err("The image is larger than 30 MB.".to_string());
    }

    let extension = Path::new(file_name)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if extension == "icns" {
        let dir = temp_dir()?;
        let source = dir.join("source.icns");
        fs::write(&source, bytes).map_err(|error| format!("Could not cache the image: {error}"))?;
        let png = convert_icns_to_png(&source)?;
        let _ = fs::remove_dir_all(&dir);
        return image::load_from_memory(&png)
            .map(|image| image.to_rgba8())
            .map_err(|error| format!("Could not read the .icns image: {error}"));
    }

    image::load_from_memory(bytes)
        .map(|image| image.to_rgba8())
        .map_err(|error| format!("Could not read the image: {error}"))
}

/// Draws the source image into a transparent 1024 px canvas with a 10% margin
/// and clips it to an Apple-style superellipse (squircle).
pub fn render_squircle(source: &RgbaImage) -> RgbaImage {
    let size = ICON_SIZE;
    let content = (size as f32 * CONTENT_RATIO).round() as u32;
    let offset = (size - content) / 2;

    let source_width = source.width().max(1) as f32;
    let source_height = source.height().max(1) as f32;
    let scale = (content as f32 / source_width).min(content as f32 / source_height);
    let target_width = ((source_width * scale).round() as u32).max(1);
    let target_height = ((source_height * scale).round() as u32).max(1);

    let resized = imageops::resize(
        source,
        target_width,
        target_height,
        imageops::FilterType::Lanczos3,
    );

    let mut output = RgbaImage::from_pixel(size, size, Rgba([0, 0, 0, 0]));
    let x = offset + (content.saturating_sub(target_width)) / 2;
    let y = offset + (content.saturating_sub(target_height)) / 2;
    imageops::overlay(&mut output, &resized, x as i64, y as i64);
    apply_squircle_mask(&mut output, offset, content);
    output
}

fn apply_squircle_mask(image: &mut RgbaImage, offset: u32, content: u32) {
    let radius = content as f32 / 2.0;
    const SAMPLES: u32 = 4;

    for y in 0..content {
        for x in 0..content {
            let mut inside = 0;
            for sample_y in 0..SAMPLES {
                for sample_x in 0..SAMPLES {
                    let nx = ((x as f32 + (sample_x as f32 + 0.5) / SAMPLES as f32) - radius) / radius;
                    let ny = ((y as f32 + (sample_y as f32 + 0.5) / SAMPLES as f32) - radius) / radius;
                    if nx.abs().powf(SQUIRCLE_EXPONENT) + ny.abs().powf(SQUIRCLE_EXPONENT) <= 1.0 {
                        inside += 1;
                    }
                }
            }
            let alpha = image.get_pixel_mut(offset + x, offset + y);
            let coverage = inside as f32 / (SAMPLES * SAMPLES) as f32;
            alpha[3] = ((alpha[3] as f32) * coverage).round() as u8;
        }
    }
}

fn save_preview(image: &RgbaImage) -> Result<String, String> {
    let path = preview_path()?;
    image
        .save(&path)
        .map_err(|error| format!("Could not save the preview: {error}"))?;
    read_data_url(&path).ok_or_else(|| "Could not read the preview.".to_string())
}

#[tauri::command]
pub fn preview_icon(file_name: String, data_base64: String) -> Result<IconPreview, String> {
    let bytes = STANDARD
        .decode(data_base64)
        .map_err(|_| "The image data is not valid.".to_string())?;
    let source = decode_source(&file_name, &bytes)?;
    let rendered = render_squircle(&source);
    let url = save_preview(&rendered)?;
    Ok(IconPreview {
        data_url: url,
        file_name,
    })
}

#[tauri::command]
pub fn icon_status() -> IconStatus {
    let applied = applied_path().ok().filter(|path| path.is_file());
    let custom_active = icon_resource_path().is_file() || applied.is_some();
    let current_icon = applied
        .as_deref()
        .and_then(read_data_url)
        .or_else(custom_icon_data_url)
        .or_else(native_chrome_icon);
    let can_restore = custom_active
        || backup_png_path()
            .map(|path| path.is_file())
            .unwrap_or(false);
    IconStatus {
        chrome_found: chrome_found(),
        custom_active,
        can_restore,
        current_icon,
        native_icon: native_chrome_icon(),
    }
}

#[tauri::command]
pub fn dock_icons() -> DockIcons {
    let finder = convert_icns_to_png(Path::new(
        "/System/Library/CoreServices/Finder.app/Contents/Resources/Finder.icns",
    ))
    .map(|bytes| data_url(&bytes))
    .unwrap_or_default();
    let safari = convert_icns_to_png(Path::new(
        "/Applications/Safari.app/Contents/Resources/AppIcon.icns",
    ))
    .map(|bytes| data_url(&bytes))
    .unwrap_or_default();
    DockIcons { finder, safari }
}

fn ensure_backup() -> Result<(), String> {
    let png_path = backup_png_path()?;
    if png_path.is_file() {
        return Ok(());
    }
    if !chrome_found() {
        return Err("Google Chrome was not found in /Applications.".to_string());
    }

    let icns = chrome_app_path()
        .join("Contents")
        .join("Resources")
        .join("app.icns");
    if icns.is_file() {
        let icns_backup = backup_icns_path()?;
        fs::copy(&icns, &icns_backup)
            .map_err(|error| format!("Could not back up the Chrome icon: {error}"))?;
        let png = convert_icns_to_png(&icns_backup)?;
        fs::write(&png_path, png)
            .map_err(|error| format!("Could not save the icon backup: {error}"))?;
        return Ok(());
    }

    if let Some(url) = ns_icon_data_url(&chrome_app_string()) {
        if let Some(encoded) = url.strip_prefix("data:image/png;base64,") {
            let bytes = STANDARD
                .decode(encoded)
                .map_err(|_| "Could not read the Chrome icon.".to_string())?;
            fs::write(&png_path, bytes)
                .map_err(|error| format!("Could not save the icon backup: {error}"))?;
            return Ok(());
        }
    }

    Err("Could not back up the current Chrome icon.".to_string())
}

fn icon_resource_path() -> PathBuf {
    chrome_app_path().join("Icon\r")
}

fn escape_shell(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn escape_applescript(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

fn current_uid() -> Option<u32> {
    let output = Command::new("/usr/bin/id").arg("-u").output().ok()?;
    String::from_utf8_lossy(&output.stdout).trim().parse().ok()
}

/// Explains whether the block is a Unix permission problem or macOS App
/// Management (TCC), which also denies root writes to Chrome.app.
fn write_denial_reason(app: &Path) -> String {
    let app_text = app.display();
    let stat = Command::new("/usr/bin/stat")
        .args(["-f", "%Su:%Sg %Sp", &app.to_string_lossy()])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .unwrap_or_else(|| "unknown owner/permissions".to_string());

    let mode_writable = fs::metadata(app)
        .ok()
        .map(|meta| {
            let mode = meta.mode();
            if current_uid() == Some(meta.uid()) {
                mode & 0o200 != 0
            } else {
                mode & 0o002 != 0
            }
        })
        .unwrap_or(false);

    let probe = app.join(".chromify-write-probe");
    let probe_ok = fs::write(&probe, b"chromify").is_ok();
    if probe_ok {
        let _ = fs::remove_file(&probe);
    }

    if mode_writable && !probe_ok {
        format!(
            "macOS blocked the write to {app_text} (owner/permissions: {stat}). Unix permissions allow writing, so the block comes from App Management (System Settings → Privacy & Security → App Management). Allow Chromify or Terminal there, or use the fallback: copy the squircle and press Cmd + I on Chrome."
        )
    } else if !mode_writable {
        format!(
            "macOS denied the write to {app_text} (owner/permissions: {stat}). The current user cannot modify this bundle; grant write access or use the fallback: copy the squircle and press Cmd + I on Chrome."
        )
    } else {
        format!("The bundle {app_text} refused the icon change (owner/permissions: {stat}).")
    }
}

fn run_admin_script(body: &str) -> Result<(), String> {
    let dir = temp_dir()?;
    let script = dir.join("icon.sh");
    let contents = format!("#!/bin/sh\nset -e\n{body}\n");
    fs::write(&script, contents)
        .map_err(|error| format!("Could not prepare the admin action: {error}"))?;
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700))
        .map_err(|error| format!("Could not prepare the admin action: {error}"))?;

    let command = format!("/bin/sh {}", script.display());
    let applescript = format!(
        "do shell script \"{}\" with administrator privileges",
        escape_applescript(&command)
    );
    let output = Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(applescript)
        .output()
        .map_err(|error| format!("Could not ask macOS for administrator rights: {error}"))?;

    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Err(if stderr.is_empty() { stdout } else { stderr })
    }
}

fn describe_admin_failure(detail: &str, app: &Path) -> String {
    let lowered = detail.to_lowercase();
    if lowered.contains("user canceled") || lowered.contains("(-128)") || lowered.contains("отмен") {
        return "The administrator request was canceled. No changes were made.".to_string();
    }
    if lowered.contains("not permitted") || lowered.contains("permission denied") {
        if detail.is_empty() {
            write_denial_reason(app)
        } else {
            format!("{detail}. {}", write_denial_reason(app))
        }
    } else {
        write_denial_reason(app)
    }
}

fn icns_chunk(kind: &[u8; 4], png: &[u8]) -> Vec<u8> {
    let mut chunk = Vec::with_capacity(8 + png.len());
    chunk.extend_from_slice(kind);
    chunk.extend_from_slice(&((8 + png.len()) as u32).to_be_bytes());
    chunk.extend_from_slice(png);
    chunk
}

/// Builds a modern ICNS container with PNG payloads. `sips` on current macOS
/// versions refuses to write `.icns`, so Chromify writes the container itself.
fn encode_png_as_icns(path: &Path) -> Result<Vec<u8>, String> {
    let source = image::open(path)
        .map_err(|error| format!("Could not read the squircle: {error}"))?
        .to_rgba8();

    let sizes: [(u32, &[u8; 4]); 7] = [
        (16, b"icp4"),
        (32, b"icp5"),
        (64, b"icp6"),
        (128, b"ic07"),
        (256, b"ic08"),
        (512, b"ic09"),
        (1024, b"ic10"),
    ];

    let mut chunks = Vec::new();
    for (size, kind) in sizes {
        let resized = imageops::resize(&source, size, size, imageops::FilterType::Lanczos3);
        let mut png = Vec::new();
        resized
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .map_err(|error| format!("Could not encode the .icns payload: {error}"))?;
        chunks.extend(icns_chunk(kind, &png));
    }

    let mut output = Vec::with_capacity(8 + chunks.len());
    output.extend_from_slice(b"icns");
    output.extend_from_slice(&((8 + chunks.len()) as u32).to_be_bytes());
    output.extend_from_slice(&chunks);
    Ok(output)
}

fn png_to_icns(preview: &Path) -> Result<PathBuf, String> {
    let dir = temp_dir()?;
    let icns = dir.join("icon.icns");
    let bytes = encode_png_as_icns(preview)?;
    fs::write(&icns, bytes).map_err(|error| format!("Could not write the .icns file: {error}"))?;
    Ok(icns)
}

fn set_icon_with_admin(preview: &Path) -> Result<(), String> {
    let app = chrome_app_path();
    let icns = png_to_icns(preview)?;
    let body = format!(
        "APP={}\nICNS={}\ncp \"$ICNS\" \"$APP/Icon$(printf '\\r')\"\n/usr/bin/SetFile -a C \"$APP\"",
        escape_shell(&app.to_string_lossy()),
        escape_shell(&icns.to_string_lossy()),
    );
    run_admin_script(&body).map_err(|error| describe_admin_failure(&error, &app))?;
    if !icon_resource_path().is_file() {
        return Err(format!(
            "The custom icon file was not created. {}",
            write_denial_reason(&app)
        ));
    }
    Ok(())
}

fn clear_icon_with_admin() -> Result<(), String> {
    let app = chrome_app_path();
    let body = format!(
        "APP={}\nrm -f \"$APP/Icon$(printf '\\r')\"\n/usr/bin/SetFile -a c \"$APP\"",
        escape_shell(&app.to_string_lossy()),
    );
    run_admin_script(&body).map_err(|error| describe_admin_failure(&error, &app))?;
    if icon_resource_path().is_file() {
        return Err(format!(
            "The custom icon file is still present. {}",
            write_denial_reason(&app)
        ));
    }
    Ok(())
}

fn admin_allowed() -> bool {
    std::env::var_os("CHROMIFY_NO_ADMIN").is_none()
}

fn set_file_icon(image_path: Option<&Path>) -> Result<(), String> {
    if !chrome_found() {
        return Err("Google Chrome was not found in /Applications.".to_string());
    }

    let workspace = NSWorkspace::sharedWorkspace();
    let app_path = NSString::from_str(&chrome_app_string());
    let image = match image_path {
        Some(path) => {
            let path = path.to_str().ok_or("The icon path is not valid UTF-8.")?;
            Some(
                NSImage::initWithContentsOfFile(NSImage::alloc(), &NSString::from_str(path))
                    .ok_or("Could not open the generated icon.")?,
            )
        }
        None => None,
    };

    let applied = workspace.setIcon_forFile_options(
        image.as_deref(),
        &app_path,
        NSWorkspaceIconCreationOptions(0),
    );
    if !applied {
        return Err(format!(
            "NSWorkspace could not set the Chrome icon. {}",
            write_denial_reason(&chrome_app_path())
        ));
    }
    Ok(())
}

fn refresh_dock() {
    let _ = Command::new("/usr/bin/killall").arg("Dock").status();
}

fn custom_icon_data_url() -> Option<String> {
    let resource = icon_resource_path();
    if !resource.is_file() {
        return None;
    }
    let png = convert_icns_to_png(&resource).ok()?;
    Some(data_url(&png))
}

#[tauri::command]
pub fn apply_icon() -> Result<IconStatus, String> {
    let preview = preview_path()?;
    if !preview.is_file() {
        return Err("Choose an image before applying it.".to_string());
    }
    ensure_backup()?;

    let native_result = set_file_icon(Some(&preview));
    let native_ok = native_result.is_ok() && icon_resource_path().is_file();
    if !native_ok {
        if !admin_allowed() {
            return Err(native_result.err().unwrap_or_else(|| {
                "macOS refused to change the Chrome icon.".to_string()
            }));
        }
        set_icon_with_admin(&preview)?;
    }

    fs::copy(&preview, applied_path()?)
        .map_err(|error| format!("Could not remember the applied icon: {error}"))?;
    refresh_dock();
    Ok(icon_status())
}

#[tauri::command]
pub fn restore_icon() -> Result<IconStatus, String> {
    // Clearing the custom icon lets Finder fall back to the bundle's own
    // app.icns, which is the most faithful native icon.
    let resource = icon_resource_path();
    if resource.is_file() {
        let native_ok = set_file_icon(None).is_ok() && !icon_resource_path().is_file();
        if !native_ok {
            if !admin_allowed() {
                return Err(
                    "macOS refused to clear the custom Chrome icon.".to_string()
                );
            }
            clear_icon_with_admin()?;
        }
    }

    let applied = applied_path()?;
    if applied.is_file() {
        let _ = fs::remove_file(applied);
    }
    refresh_dock();
    Ok(icon_status())
}

#[tauri::command]
pub fn icon_fallback() -> Result<IconFallback, String> {
    let preview = preview_path()?;
    if !preview.is_file() {
        return Err("Choose an image before applying it.".to_string());
    }

    let home = std::env::var_os("HOME").ok_or("HOME is not set")?;
    let desktop = PathBuf::from(home).join("Desktop");
    fs::create_dir_all(&desktop)
        .map_err(|error| format!("Could not open the Desktop folder: {error}"))?;
    let mut target = desktop.join("Chromify Chrome Icon.png");
    let mut index = 2;
    while target.is_file() {
        target = desktop.join(format!("Chromify Chrome Icon {index}.png"));
        index += 1;
    }
    fs::copy(&preview, &target)
        .map_err(|error| format!("Could not copy the squircle: {error}"))?;

    let path = target.to_string_lossy().to_string();
    let clipboard = format!(
        "set the clipboard to (read (POSIX file \"{}\") as «class PNGf»)",
        escape_applescript(&path)
    );
    let _ = Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(clipboard)
        .status();
    let info = format!(
        "tell application \"Finder\"\nactivate\nopen information window of (POSIX file \"{}\" as alias)\nend tell",
        escape_applescript(&chrome_app_string())
    );
    let _ = Command::new("/usr/bin/osascript").arg("-e").arg(info).status();

    Ok(IconFallback {
        message: "Squircle copied to the clipboard and Finder Get Info opened.".to_string(),
        path,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(width: u32, height: u32, color: [u8; 4]) -> RgbaImage {
        RgbaImage::from_pixel(width, height, Rgba(color))
    }

    #[test]
    fn squircle_keeps_center_and_clears_corners() {
        let rendered = render_squircle(&solid(100, 100, [200, 30, 40, 255]));
        assert_eq!(rendered.dimensions(), (ICON_SIZE, ICON_SIZE));
        assert_eq!(rendered.get_pixel(0, 0)[3], 0);
        assert_eq!(rendered.get_pixel(ICON_SIZE - 1, 0)[3], 0);
        assert_eq!(rendered.get_pixel(0, ICON_SIZE - 1)[3], 0);
        let offset = ((ICON_SIZE as f32 * (1.0 - CONTENT_RATIO) / 2.0).round()) as u32;
        assert_eq!(rendered.get_pixel(offset, offset)[3], 0);
        assert_eq!(rendered.get_pixel(ICON_SIZE / 2, ICON_SIZE / 2)[3], 255);
    }

    #[test]
    fn squircle_leaves_a_transparent_margin() {
        let rendered = render_squircle(&solid(100, 100, [20, 120, 220, 255]));
        let margin = (ICON_SIZE as f32 * (1.0 - CONTENT_RATIO) / 2.0) as u32;
        assert_eq!(rendered.get_pixel(margin / 2, ICON_SIZE / 2)[3], 0);
        assert_ne!(rendered.get_pixel(margin + 4, ICON_SIZE / 2)[3], 0);
    }

    #[test]
    fn squircle_keeps_wide_images_inside_the_content_box() {
        let rendered = render_squircle(&solid(400, 200, [10, 200, 120, 255]));
        let center = ICON_SIZE / 2;
        assert_eq!(rendered.get_pixel(center, 0)[3], 0);
        assert_eq!(rendered.get_pixel(center, 200)[3], 0);
        assert_eq!(rendered.get_pixel(center, center)[3], 255);
    }

    #[test]
    fn icns_container_embeds_png_sizes_and_can_be_read_back() {
        let rendered = render_squircle(&solid(256, 256, [30, 140, 90, 255]));
        let dir = temp_dir().expect("temp folder");
        let png = dir.join("source.png");
        rendered.save(&png).expect("save png");

        let icns = encode_png_as_icns(&png).expect("encode icns");
        assert_eq!(&icns[..4], b"icns");
        assert_eq!(
            u32::from_be_bytes(icns[4..8].try_into().unwrap()) as usize,
            icns.len()
        );
        for kind in [b"icp4", b"icp5", b"icp6", b"ic07", b"ic08", b"ic09", b"ic10"] {
            assert!(
                icns.windows(4).any(|window| window == kind),
                "missing {} chunk",
                String::from_utf8_lossy(kind)
            );
        }

        let icns_path = dir.join("icon.icns");
        fs::write(&icns_path, &icns).expect("write icns");
        let png_path = dir.join("converted.png");
        let status = Command::new("/usr/bin/sips")
            .args(["-s", "format", "png"])
            .arg(&icns_path)
            .arg("--out")
            .arg(&png_path)
            .status()
            .expect("run sips");
        assert!(status.success(), "sips could not read the generated .icns");
        assert!(png_path.is_file());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn preview_survives_a_render_round_trip() {
        let rendered = render_squircle(&solid(256, 256, [90, 90, 90, 255]));
        let dir = temp_dir().expect("temp folder");
        let path = dir.join("round-trip.png");
        rendered.save(&path).expect("save preview");
        let decoded = image::open(&path).expect("read preview").to_rgba8();
        assert_eq!(decoded.dimensions(), (ICON_SIZE, ICON_SIZE));
        assert_eq!(decoded.get_pixel(ICON_SIZE / 2, ICON_SIZE / 2)[3], 255);
        let _ = fs::remove_dir_all(&dir);
    }

    fn save_test_preview() {
        let rendered = render_squircle(&solid(512, 512, [10, 132, 255, 255]));
        rendered
            .save(preview_path().expect("preview path"))
            .expect("save preview");
    }

    /// Probes the real Chrome bundle and prints whether the block is Unix
    /// permissions or App Management. Run explicitly:
    /// `CHROMIFY_CONFIG_DIR=/tmp/chromify-icon-config \
    ///  cargo test live_real_chrome_permission_diagnosis -- --ignored --nocapture`
    #[test]
    #[ignore = "probes the real /Applications/Google Chrome.app bundle"]
    fn live_real_chrome_permission_diagnosis() {
        save_test_preview();
        let app = chrome_app_path();
        eprintln!("bundle: {}", app.display());
        eprintln!("Icon\\r exists: {}", icon_resource_path().is_file());
        match set_file_icon(Some(&preview_path().expect("preview"))) {
            Ok(()) => eprintln!("NSWorkspace: unexpectedly succeeded"),
            Err(error) => eprintln!("NSWorkspace: {error}"),
        }
        eprintln!("cause: {}", write_denial_reason(&app));
    }

    /// Copies the squircle to the Desktop and opens Finder Get Info. Run:
    /// `CHROMIFY_CONFIG_DIR=/tmp/chromify-icon-config \
    ///  cargo test live_real_chrome_fallback -- --ignored --nocapture`
    #[test]
    #[ignore = "copies a file to the Desktop and opens Finder Get Info"]
    fn live_real_chrome_fallback() {
        save_test_preview();
        let outcome = icon_fallback().expect("fallback");
        eprintln!("fallback path: {}", outcome.path);
        assert!(Path::new(&outcome.path).is_file());
    }

    /// Attempts the full apply/restore flow on the real Chrome bundle. It will
    /// fail while App Management denies writes; the test prints the exact
    /// cause. Run with `CHROMIFY_CONFIG_DIR=/tmp/chromify-icon-config` and
    /// without `CHROMIFY_NO_ADMIN`.
    #[test]
    #[ignore = "may show a macOS administrator prompt against the real Chrome bundle"]
    fn live_real_chrome_admin_roundtrip() {
        save_test_preview();
        match apply_icon() {
            Ok(status) => {
                eprintln!("apply succeeded: custom_active={}", status.custom_active);
                let restored = restore_icon().expect("restore");
                eprintln!("restore: custom_active={}", restored.custom_active);
            }
            Err(error) => {
                eprintln!("apply failed: {error}");
                match restore_icon() {
                    Ok(status) => eprintln!(
                        "restore after failed apply: custom_active={} can_restore={}",
                        status.custom_active, status.can_restore
                    ),
                    Err(restore_error) => eprintln!("restore failed: {restore_error}"),
                }
            }
        }
        eprintln!("Icon\\r exists: {}", icon_resource_path().is_file());
    }

    /// Applies and restores the icon on the bundle named by CHROMIFY_CHROME_APP.
    /// Run explicitly:
    /// `CHROMIFY_CHROME_APP=/tmp/ChromifyIconTest.app \
    ///  CHROMIFY_CONFIG_DIR=/tmp/chromify-icon-config \
    ///  cargo test live_icon_roundtrip -- --ignored --nocapture`
    #[test]
    #[ignore = "changes the Finder icon of the bundle in CHROMIFY_CHROME_APP"]
    fn live_icon_roundtrip() {
        let app = chrome_app_path();
        assert!(app.is_dir(), "CHROMIFY_CHROME_APP must point at a bundle");
        let icns = app.join("Contents").join("Resources").join("app.icns");
        assert!(icns.is_file(), "app.icns missing in the test bundle");
        let before = fs::read(&icns).expect("read app.icns");

        let rendered = render_squircle(&solid(512, 512, [10, 132, 255, 255]));
        rendered.save(preview_path().expect("preview path")).expect("save preview");

        let applied = apply_icon().expect("apply icon");
        eprintln!("apply: custom_active={} can_restore={}", applied.custom_active, applied.can_restore);
        assert!(applied.custom_active);
        let resource = app.join("Icon\r");
        eprintln!("apply: custom icon resource present={}", resource.is_file());
        assert!(resource.is_file());

        let after = fs::read(&icns).expect("re-read app.icns");
        eprintln!("apply: app.icns unchanged={}", before == after);
        assert_eq!(before, after, "the bundle's app.icns must stay untouched");

        let restored = restore_icon().expect("restore icon");
        eprintln!("restore: custom_active={} can_restore={}", restored.custom_active, restored.can_restore);
        assert!(!restored.custom_active);
        eprintln!("restore: custom icon resource removed={}", !resource.exists());
        assert!(!resource.exists());
    }
}
