use eframe::egui;
use image::{imageops, DynamicImage, Rgba, RgbaImage};
use std::{
    error::Error,
    fs,
    io::{BufWriter, Write},
    path::Path,
};

const MM_PER_INCH: f32 = 25.4;
const A4_W_MM: f32 = 210.0;
const A4_H_MM: f32 = 297.0;

fn mm_to_px(mm: f32, dpi: f32) -> u32 {
    (mm / MM_PER_INCH * dpi).round() as u32
}

// ---------------------------------------------------------------- data

struct Settings {
    dpi: f32,
    diameter_mm: f32,
    hole_mm: f32,
    gap_mm: f32,
    margin_mm: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self { dpi: 300.0, diameter_mm: 37.0, hole_mm: 6.0, gap_mm: 3.0, margin_mm: 5.0 }
    }
}

struct Cover {
    name: String,
    img: RgbaImage, // flattened onto white at load time
    copies: u32,
    zoom: f32,  // 1.0 = fill the circle; below 1.0 pads with white
    pan_x: f32, // fraction of the label diameter
    pan_y: f32,
}

struct Grid {
    page_w: u32,
    page_h: u32,
    d: u32,
    hole: u32,
    gap: u32,
    cols: u32,
    rows: u32,
    x0: u32,
    y0: u32,
}

fn grid(s: &Settings) -> Grid {
    let page_w = mm_to_px(A4_W_MM, s.dpi);
    let page_h = mm_to_px(A4_H_MM, s.dpi);
    let d = mm_to_px(s.diameter_mm, s.dpi).max(2);
    let hole = mm_to_px(s.hole_mm, s.dpi);
    let gap = mm_to_px(s.gap_mm, s.dpi);
    let margin = mm_to_px(s.margin_mm, s.dpi);
    let usable_w = page_w.saturating_sub(2 * margin);
    let usable_h = page_h.saturating_sub(2 * margin);
    let cols = ((usable_w + gap) / (d + gap)).max(1);
    let rows = ((usable_h + gap) / (d + gap)).max(1);
    let grid_w = cols * d + (cols - 1) * gap;
    let grid_h = rows * d + (rows - 1) * gap;
    Grid {
        page_w,
        page_h,
        d,
        hole,
        gap,
        cols,
        rows,
        x0: page_w.saturating_sub(grid_w) / 2,
        y0: page_h.saturating_sub(grid_h) / 2,
    }
}

// ------------------------------------------------------------ rendering

fn flatten_on_white(src: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::from_pixel(src.width(), src.height(), Rgba([255, 255, 255, 255]));
    imageops::overlay(&mut out, src, 0, 0);
    out
}

/// Scale/pan the cover into a d x d square, then cut the circle and centre hole.
fn render_label(c: &Cover, d: u32, hole: u32) -> RgbaImage {
    let (w, h) = c.img.dimensions();
    let fill = (d as f32 / w as f32).max(d as f32 / h as f32);
    let s = fill * c.zoom;
    let rw = ((w as f32 * s).round() as u32).max(1);
    let rh = ((h as f32 * s).round() as u32).max(1);
    let resized = imageops::resize(&c.img, rw, rh, imageops::FilterType::Lanczos3);

    let mut canvas = RgbaImage::from_pixel(d, d, Rgba([255, 255, 255, 255]));
    let ox = ((d as f32 - rw as f32) / 2.0 + c.pan_x * d as f32).round() as i64;
    let oy = ((d as f32 - rh as f32) / 2.0 + c.pan_y * d as f32).round() as i64;
    imageops::overlay(&mut canvas, &resized, ox, oy);

    let centre = d as f32 / 2.0;
    let r_out = d as f32 / 2.0;
    let r_in = hole as f32 / 2.0;
    for (x, y, p) in canvas.enumerate_pixels_mut() {
        let dx = x as f32 + 0.5 - centre;
        let dy = y as f32 + 0.5 - centre;
        let dist = (dx * dx + dy * dy).sqrt();
        let outer = (r_out - dist + 0.5).clamp(0.0, 1.0); // antialiased edge
        let inner = (dist - r_in + 0.5).clamp(0.0, 1.0);
        p[3] = (outer * inner * 255.0).round() as u8;
    }
    canvas
}

fn compose_sheet(labels: &[&RgbaImage], g: &Grid) -> (RgbaImage, usize) {
    let mut sheet = RgbaImage::from_pixel(g.page_w, g.page_h, Rgba([255, 255, 255, 255]));
    let capacity = (g.cols * g.rows) as usize;
    let mut placed = 0;
    for (idx, label) in labels.iter().enumerate() {
        if idx >= capacity {
            break;
        }
        let col = idx as u32 % g.cols;
        let row = idx as u32 / g.cols;
        let x = g.x0 + col * (g.d + g.gap);
        let y = g.y0 + row * (g.d + g.gap);
        imageops::overlay(&mut sheet, *label, x as i64, y as i64);
        placed += 1;
    }
    (sheet, placed)
}

// -------------------------------------------------------------- output

fn save_png_with_dpi(path: &Path, img: &RgbaImage, dpi: f32) -> Result<(), Box<dyn Error>> {
    let file = fs::File::create(path)?;
    let mut enc = png::Encoder::new(BufWriter::new(file), img.width(), img.height());
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let ppm = (dpi / 0.0254).round() as u32; // pixels per metre
    enc.set_pixel_dims(Some(png::PixelDimensions { xppu: ppm, yppu: ppm, unit: png::Unit::Meter }));
    let mut writer = enc.write_header()?;
    writer.write_image_data(img.as_raw())?;
    Ok(())
}

/// Minimal single-page PDF holding one full-page RGB image.
/// The page is sized from the pixel count and dpi, so 300 dpi prints exactly at scale.
fn write_pdf(path: &Path, sheet: &RgbaImage, dpi: f32) -> Result<(), Box<dyn Error>> {
    use flate2::{write::ZlibEncoder, Compression};

    let (w, h) = sheet.dimensions();
    let rgb = DynamicImage::ImageRgba8(sheet.clone()).to_rgb8().into_raw();
    let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
    z.write_all(&rgb)?;
    let data = z.finish()?;

    let pw = w as f32 / dpi * 72.0;
    let ph = h as f32 / dpi * 72.0;
    let content = format!("q {pw:.3} 0 0 {ph:.3} 0 0 cm /Im0 Do Q");

    let mut buf: Vec<u8> = Vec::new();
    let mut offsets: Vec<usize> = Vec::new();
    buf.extend_from_slice(b"%PDF-1.4\n");

    offsets.push(buf.len());
    write!(buf, "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n")?;
    offsets.push(buf.len());
    write!(buf, "2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n")?;
    offsets.push(buf.len());
    write!(
        buf,
        "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.3} {ph:.3}] \
         /Resources << /XObject << /Im0 5 0 R >> >> /Contents 4 0 R >>\nendobj\n"
    )?;
    offsets.push(buf.len());
    write!(buf, "4 0 obj\n<< /Length {} >>\nstream\n{}\nendstream\nendobj\n", content.len(), content)?;
    offsets.push(buf.len());
    write!(
        buf,
        "5 0 obj\n<< /Type /XObject /Subtype /Image /Width {w} /Height {h} \
         /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n",
        data.len()
    )?;
    buf.extend_from_slice(&data);
    buf.extend_from_slice(b"\nendstream\nendobj\n");

    let xref_pos = buf.len();
    write!(buf, "xref\n0 6\n0000000000 65535 f \n")?;
    for off in &offsets {
        write!(buf, "{off:010} 00000 n \n")?;
    }
    write!(buf, "trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n")?;

    fs::write(path, buf)?;
    Ok(())
}

// ------------------------------------------------------------------ UI

#[derive(Default)]
struct App {
    s: Settings,
    covers: Vec<Cover>,
    selected: Option<usize>,
    preview: Option<egui::TextureHandle>,
    status: String,
}

impl App {
    fn add_images(&mut self) {
        let Some(paths) = rfd::FileDialog::new()
            .add_filter("Images", &["avif", "png", "jpg", "jpeg", "webp"])
            .pick_files()
        else {
            return;
        };
        let mut errors = Vec::new();
        for p in paths {
            match image::open(&p) {
                Ok(img) => {
                    let name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                    self.covers.push(Cover {
                        name,
                        img: flatten_on_white(&img.to_rgba8()),
                        copies: 5,
                        zoom: 1.0,
                        pan_x: 0.0,
                        pan_y: 0.0,
                    });
                    self.selected = Some(self.covers.len() - 1);
                }
                Err(e) => errors.push(format!("{}: {e}", p.display())),
            }
        }
        self.status = if errors.is_empty() { "Loaded.".into() } else { errors.join("; ") };
    }

    fn refresh_preview(&mut self, ctx: &egui::Context) {
        self.preview = self.selected.and_then(|i| self.covers.get(i)).map(|c| {
            let g = grid(&self.s);
            let label = render_label(c, g.d, g.hole);
            let ci = egui::ColorImage::from_rgba_unmultiplied(
                [label.width() as usize, label.height() as usize],
                label.as_raw(),
            );
            ctx.load_texture("preview", ci, egui::TextureOptions::LINEAR)
        });
    }

    fn export_labels(&mut self) {
        let Some(dir) = rfd::FileDialog::new().pick_folder() else { return };
        let g = grid(&self.s);
        let mut n = 0;
        for c in &self.covers {
            let label = render_label(c, g.d, g.hole);
            let path = dir.join(format!("{}.png", c.name));
            match save_png_with_dpi(&path, &label, self.s.dpi) {
                Ok(()) => n += 1,
                Err(e) => {
                    self.status = format!("Failed on {}: {e}", c.name);
                    return;
                }
            }
        }
        self.status = format!("Saved {n} label PNGs to {}", dir.display());
    }

    fn export_sheet(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("sheet.pdf")
            .add_filter("PDF or PNG", &["pdf", "png"])
            .save_file()
        else {
            return;
        };
        let g = grid(&self.s);
        let rendered: Vec<(RgbaImage, u32)> =
            self.covers.iter().map(|c| (render_label(c, g.d, g.hole), c.copies)).collect();
        let mut items: Vec<&RgbaImage> = Vec::new();
        for (img, copies) in &rendered {
            for _ in 0..*copies {
                items.push(img);
            }
        }
        let (sheet, placed) = compose_sheet(&items, &g);
        let is_png = path.extension().map(|e| e.eq_ignore_ascii_case("png")).unwrap_or(false);
        let res = if is_png {
            save_png_with_dpi(&path, &sheet, self.s.dpi)
        } else {
            write_pdf(&path, &sheet, self.s.dpi)
        };
        self.status = match res {
            Ok(()) if placed < items.len() => format!(
                "Saved {}, but only {placed} of {} labels fit on one page.",
                path.display(),
                items.len()
            ),
            Ok(()) => format!("Saved {} ({placed} labels).", path.display()),
            Err(e) => format!("Export failed: {e}"),
        };
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut dirty = false;
        let (mut do_add, mut do_labels, mut do_sheet, mut do_remove) = (false, false, false, false);
        let mut new_sel: Option<usize> = None;

        egui::SidePanel::left("settings").min_width(240.0).show(ctx, |ui| {
            ui.heading("Settings");
            egui::Grid::new("settings_grid").num_columns(2).show(ui, |ui| {
                ui.label("Resolution");
                dirty |= ui.add(egui::DragValue::new(&mut self.s.dpi).range(72.0..=1200.0).suffix(" dpi")).changed();
                ui.end_row();
                ui.label("Diameter");
                dirty |= ui.add(egui::DragValue::new(&mut self.s.diameter_mm).range(10.0..=150.0).speed(0.1).suffix(" mm")).changed();
                ui.end_row();
                ui.label("Hole");
                dirty |= ui.add(egui::DragValue::new(&mut self.s.hole_mm).range(0.0..=50.0).speed(0.1).suffix(" mm")).changed();
                ui.end_row();
                ui.label("Gap");
                ui.add(egui::DragValue::new(&mut self.s.gap_mm).range(0.0..=20.0).speed(0.1).suffix(" mm"));
                ui.end_row();
                ui.label("Page margin");
                ui.add(egui::DragValue::new(&mut self.s.margin_mm).range(0.0..=30.0).speed(0.1).suffix(" mm"));
                ui.end_row();
            });
            let g = grid(&self.s);
            ui.separator();
            ui.label(format!("Label: {} px, hole: {} px", g.d, g.hole));
            ui.label(format!("A4 sheet: {} x {} = {} labels", g.cols, g.rows, g.cols * g.rows));
            ui.separator();
            if ui.button("Add covers...").clicked() {
                do_add = true;
            }
            ui.add_enabled_ui(!self.covers.is_empty(), |ui| {
                if ui.button("Export label PNGs...").clicked() {
                    do_labels = true;
                }
                if ui.button("Export A4 sheet (PDF/PNG)...").clicked() {
                    do_sheet = true;
                }
            });
            ui.separator();
            ui.label(&self.status);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Covers");
            for (i, c) in self.covers.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    if ui.selectable_label(self.selected == Some(i), &c.name).clicked() {
                        new_sel = Some(i);
                    }
                    ui.add(egui::DragValue::new(&mut c.copies).range(0..=99).prefix("x "));
                });
            }
            if let Some(i) = self.selected {
                if let Some(c) = self.covers.get_mut(i) {
                    ui.separator();
                    ui.label(format!("Adjust: {}", c.name));
                    dirty |= ui.add(egui::Slider::new(&mut c.zoom, 0.5..=3.0).text("zoom")).changed();
                    dirty |= ui.add(egui::Slider::new(&mut c.pan_x, -0.5..=0.5).text("pan x")).changed();
                    dirty |= ui.add(egui::Slider::new(&mut c.pan_y, -0.5..=0.5).text("pan y")).changed();
                    if ui.button("Remove this cover").clicked() {
                        do_remove = true;
                    }
                }
            }
            if let Some(tex) = &self.preview {
                ui.separator();
                ui.add(egui::Image::new(tex).fit_to_original_size(1.0));
            }
        });

        if do_add {
            self.add_images();
            dirty = true;
        }
        if let Some(i) = new_sel {
            self.selected = Some(i);
            dirty = true;
        }
        if do_remove {
            if let Some(i) = self.selected.take() {
                self.covers.remove(i);
                self.selected = if self.covers.is_empty() { None } else { Some(0) };
            }
            dirty = true;
        }
        if do_labels {
            self.export_labels();
        }
        if do_sheet {
            self.export_sheet();
        }
        if dirty {
            self.refresh_preview(ctx);
            ctx.request_repaint();
        }
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([900.0, 700.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Vinyl Coaster Label Generator",
        options,
        Box::new(|_cc| Ok(Box::new(App::default()))),
    )
}
