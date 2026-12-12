//! The window: controls on the left, pictures on the right.

use std::sync::Arc;

use eframe::egui::{
    self, Align2, Color32, ColorImage, FontId, Frame, Rect, RichText, Sense, Slider, Stroke,
    TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2,
};

use crate::colour::{Exposure, Light, hue, peak, spectral};
use crate::profile::{self, short};
use crate::scene::{PITCH, SIZE, Scene, Shape, WAVELENGTHS, focal_length, furthest};
use crate::side_view::{STEPS, SideView, distance};
use crate::simulation::{Screen, Source};
use crate::theme;

/// Seconds that the screen needs to travel through the whole scene.
const TRAVEL_TIME: f64 = 12.0;

/// What the picture of the screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    /// The light as a camera would see it.
    Light,
    /// The phase of the wave as a colour.
    Phase,
}

/// The window and everything it shows.
pub struct Viewer {
    /// What the light passes.
    scene: Scene,
    /// Distance of the screen in metres.
    z: f64,
    /// Whether the screen moves by itself.
    playing: bool,
    /// What the picture of the screen shows.
    view: View,
    /// How much to lift faint light, as a power of ten.
    lift: f32,
    /// Magnification of the pictures.
    zoom: f32,
    /// The computation of the side view.
    side: Option<SideView>,
    /// Columns of the side view, one after the other.
    columns: Vec<Light>,
    /// The light right behind the object.
    sources: Arc<Vec<Source>>,
    /// The light on the screen.
    screen: Option<Screen>,
    /// The scene and distance that `screen` shows.
    shown: Option<(Scene, f64)>,
    /// The picture of the side view.
    side_texture: TextureHandle,
    /// The picture of the screen.
    screen_texture: TextureHandle,
    /// View and lift that the pictures were made with.
    developed: Option<(View, f32)>,
    /// What went wrong, if anything.
    error: Option<String>,
}

impl Viewer {
    /// Creates the window contents and applies the theme.
    #[must_use]
    pub fn new(ctx: &egui::Context) -> Self {
        theme::apply(ctx);

        let texture =
            |name: &str| ctx.load_texture(name, ColorImage::example(), TextureOptions::LINEAR);

        Self {
            scene: Scene::default(),
            z: focal_length(),
            playing: false,
            view: View::Light,
            lift: 0.3,
            zoom: 2.5,
            side: None,
            columns: vec![[0.0; 3]; STEPS * SIZE],
            sources: Arc::default(),
            screen: None,
            shown: None,
            side_texture: texture("side"),
            screen_texture: texture("screen"),
            developed: None,
            error: None,
        }
    }

    /// Returns whether light of a single wavelength is shown as phase.
    fn shows_phase(&self) -> bool {
        self.view == View::Phase && !self.scene.white
    }

    /// Moves the screen if it plays.
    fn advance(&mut self, ui: &Ui) {
        if self.playing {
            let step = f64::from(ui.input(|input| input.stable_dt.min(0.1))) / TRAVEL_TIME;
            self.z = (self.z + step * furthest()) % furthest();
            ui.ctx().request_repaint();
        }
    }

    /// Returns the value of `result`, or keeps the error to show it.
    fn checked<T>(&mut self, result: Result<T, wave_optics::Error>) -> Option<T> {
        self.error = result.as_ref().err().map(ToString::to_string);
        result.ok()
    }

    /// Computes what the controls ask for and is not there yet.
    fn compute(&mut self, ctx: &egui::Context) {
        let scene_changed = self.shown.is_none_or(|(scene, _)| scene != self.scene);
        let screen_changed = self.shown != Some((self.scene, self.z));
        self.shown = Some((self.scene, self.z));

        // The old side view stays until the new one covers it.
        if scene_changed {
            let sources = self.checked(Source::all(&self.scene)).unwrap_or_default();
            self.sources = Arc::new(sources);
            self.side = Some(SideView::start(Arc::clone(&self.sources), ctx.clone()));
        }
        if screen_changed {
            self.screen = self.checked(Screen::new(&self.sources, self.z));
        }

        let mut side_changed = scene_changed;
        for column in self.side.iter_mut().flat_map(SideView::finished) {
            let start = column.step * SIZE;
            self.columns[start..start + SIZE].copy_from_slice(&column.light);
            side_changed = true;
        }

        let look = (self.view, self.lift);
        let look_changed = self.developed != Some(look);
        self.developed = Some(look);

        if side_changed || look_changed {
            self.develop_side();
        }
        if screen_changed || look_changed {
            self.develop_screen();
        }
    }

    /// Returns the exposure for a picture with the given brightest value.
    fn exposure(&self, brightest: f32) -> Exposure {
        Exposure {
            brightest,
            lift: 10.0_f32.powf(self.lift),
        }
    }

    /// Turns the side view into a picture.
    fn develop_side(&mut self) {
        let exposure = self.exposure(brightest(&self.columns));
        let pixels = (0..SIZE)
            .rev()
            .flat_map(|x| (0..STEPS).map(move |step| step * SIZE + x))
            .map(|index| exposure.develop(self.columns[index]))
            .collect();

        self.side_texture.set(
            ColorImage::new([STEPS, SIZE], pixels),
            TextureOptions::LINEAR,
        );
    }

    /// Turns the light on the screen into a picture.
    fn develop_screen(&mut self) {
        let Some(screen) = &self.screen else { return };
        let exposure = self.exposure(brightest(&screen.light));

        let pixels = match &screen.field {
            Some(field) if self.shows_phase() => field
                .iter()
                .map(|&value| exposure.develop_phase(value))
                .collect(),
            _ => screen
                .light
                .iter()
                .map(|&light| exposure.develop(light))
                .collect(),
        };

        self.screen_texture.set(
            ColorImage::new([SIZE, SIZE], pixels),
            TextureOptions::LINEAR,
        );
    }

    /// Shows all controls.
    fn controls(&mut self, ui: &mut Ui) {
        ui.add_space(6.0);
        ui.label(RichText::new("wave-optics").size(22.0).color(theme::STRONG));
        ui.label(RichText::new("Light behind small openings").color(theme::MUTED));

        self.object_controls(ui);
        self.light_controls(ui);
        self.screen_controls(ui);
        self.picture_controls(ui);

        if let Some(error) = &self.error {
            ui.add_space(12.0);
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
    }

    /// Shows the controls for the object.
    fn object_controls(&mut self, ui: &mut Ui) {
        heading(ui, "Object");
        ui.horizontal_wrapped(|ui| {
            for shape in Shape::ALL {
                ui.selectable_value(&mut self.scene.shape, shape, shape.name());
            }
        });

        let mut radius = self.scene.radius * 1e3;
        let slider = Slider::new(&mut radius, 0.1..=0.4)
            .suffix(" mm")
            .fixed_decimals(2);
        ui.add_enabled_ui(self.scene.shape.has_radius(), |ui| {
            labelled(ui, "Radius", slider);
        });
        self.scene.radius = radius * 1e-3;

        ui.add_enabled(
            self.scene.shape.takes_lens(),
            egui::Checkbox::new(
                &mut self.scene.lens,
                format!("Lens, focal length {:.1} mm", focal_length() * 1e3),
            ),
        );

        ui.label(RichText::new(self.scene.shape.hint(self.scene.has_lens())).color(theme::MUTED));
    }

    /// Shows the controls for the light.
    fn light_controls(&mut self, ui: &mut Ui) {
        heading(ui, "Light");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.scene.white, true, "White");
            ui.selectable_value(&mut self.scene.white, false, "One colour");
        });

        ui.add_enabled_ui(!self.scene.white, |ui| {
            labelled(
                ui,
                "Wavelength",
                Slider::new(&mut self.scene.nm, WAVELENGTHS)
                    .suffix(" nm")
                    .fixed_decimals(0),
            );
            spectrum(ui, (!self.scene.white).then_some(self.scene.nm));
        });
    }

    /// Shows the controls for the distance.
    fn screen_controls(&mut self, ui: &mut Ui) {
        heading(ui, "Screen");

        let mut z = self.z * 1e3;
        let slider = Slider::new(&mut z, 0.0..=furthest() * 1e3)
            .suffix(" mm")
            .fixed_decimals(2);
        labelled(ui, "Distance", slider);
        self.z = z * 1e-3;

        ui.horizontal(|ui| {
            if ui
                .button(if self.playing { "Pause" } else { "Play" })
                .clicked()
            {
                self.playing = !self.playing;
            }
            if self.scene.has_lens() && ui.button("Go to focus").clicked() {
                self.z = focal_length();
                self.playing = false;
            }
        });
    }

    /// Shows the controls for the look of the pictures.
    fn picture_controls(&mut self, ui: &mut Ui) {
        heading(ui, "Picture");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.view, View::Light, "Light");
            ui.add_enabled_ui(!self.scene.white, |ui| {
                ui.selectable_value(&mut self.view, View::Phase, "Phase")
                    .on_disabled_hover_text("White light has no single phase. Choose one colour.");
            });
        });

        labelled(
            ui,
            "Faint light",
            Slider::new(&mut self.lift, -1.0..=3.0).show_value(false),
        );
        labelled(
            ui,
            "Zoom",
            Slider::new(&mut self.zoom, 1.2..=6.0)
                .suffix("×")
                .fixed_decimals(1),
        );
    }

    /// Returns the visible part of a picture along one axis, as shares of its size.
    fn visible(&self) -> (f32, f32) {
        (0.5 - 0.5 / self.zoom, 0.5 + 0.5 / self.zoom)
    }

    /// Returns the width of the visible part in millimetres.
    fn visible_width(&self) -> f32 {
        (SIZE as f64 * PITCH * 1e3) as f32 / self.zoom
    }

    /// Shows the path of the light. Dragging moves the screen.
    fn side_view(&mut self, ui: &mut Ui, size: Vec2) {
        let (response, painter) = ui.allocate_painter(size, Sense::click_and_drag());
        let rect = response.rect;
        let (from, to) = self.visible();
        let uv = Rect::from_min_max(pos2(0.0, from), pos2(1.0, to));
        painter.image(self.side_texture.id(), rect, uv, Color32::WHITE);

        if let Some(pointer) = response.interact_pointer_pos() {
            let share = ((pointer.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
            self.z = f64::from(share) * distance(STEPS - 1);
            self.playing = false;
        }

        let x = rect.left() + rect.width() * (self.z / furthest()) as f32;
        painter.vline(
            x,
            rect.y_range(),
            Stroke::new(4.0, theme::SPACE.gamma_multiply(0.7)),
        );
        painter.vline(x, rect.y_range(), Stroke::new(1.5, theme::ACCENT));

        // The label stays inside the picture.
        let (align, offset) = if x > rect.center().x {
            (Align2::RIGHT_TOP, -8.0)
        } else {
            (Align2::LEFT_TOP, 8.0)
        };
        let text = painter.layout_no_wrap(
            format!("Screen at {:.2} mm", self.z * 1e3),
            FontId::proportional(13.0),
            theme::ACCENT,
        );
        let plate = align.anchor_size(
            pos2(x + offset, rect.top() + 8.0),
            text.size() + vec2(14.0, 8.0),
        );
        painter.rect_filled(plate, 5.0, theme::SPACE.gamma_multiply(0.85));
        painter.galley(plate.min + vec2(7.0, 4.0), text, theme::ACCENT);

        response.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
    }

    /// Shows the light on the screen.
    fn screen_view(&self, ui: &mut Ui, side: f32) {
        let (response, painter) = ui.allocate_painter(Vec2::splat(side), Sense::hover());
        let (from, to) = self.visible();
        let uv = Rect::from_min_max(pos2(from, from), pos2(to, to));
        painter.image(self.screen_texture.id(), response.rect, uv, Color32::WHITE);
    }

    /// Shows the colour scale of the screen.
    fn scale(&self, ui: &mut Ui, width: f32) {
        let top = self
            .screen
            .as_ref()
            .map_or(0.0, |screen| brightest(&screen.light));
        let exposure = self.exposure(top);
        let tint = self.tint();

        if self.shows_phase() {
            scale_bar(ui, width, ["−π", "phase", "π"], |share| {
                hue((share - 0.5) * std::f32::consts::TAU)
            });
        } else {
            let label = format!("{}× the incoming light", short(self.brightest_light()));
            scale_bar(ui, width, ["dark", "", &label], |share| {
                exposure.develop(tint.map(|part| part * share * top))
            });
        }
    }

    /// Returns how bright `light` is compared with the incoming light. A colour mix of white
    /// light counts with the average of its parts.
    fn brightness(&self, light: Light) -> f32 {
        if self.scene.white {
            light.iter().sum::<f32>() / 3.0
        } else {
            peak(light)
        }
    }

    /// Returns the highest brightness on the screen.
    fn brightest_light(&self) -> f32 {
        let pixels = self.screen.iter().flat_map(|screen| &screen.light);
        pixels
            .map(|&light| self.brightness(light))
            .fold(0.0, f32::max)
    }

    /// Returns the colour of the light with a strongest part of 1.
    fn tint(&self) -> Light {
        if self.scene.white {
            return [1.0; 3];
        }

        let colour = spectral(self.scene.nm as f32);
        colour.map(|part| part / peak(colour))
    }

    /// Shows the brightness along the centre line of the screen.
    fn profile_view(&self, ui: &mut Ui, size: Vec2) {
        let Some(screen) = &self.screen else { return };
        let (from, to) = self.visible();
        let columns = (from * SIZE as f32) as usize..=(to * SIZE as f32) as usize - 1;
        let row = SIZE / 2 * SIZE;

        let values: Vec<f32> = columns
            .map(|x| self.brightness(screen.light[row + x]))
            .collect();

        profile::show(ui, size, &values, self.visible_width(), theme::ACCENT);
    }

    /// Shows all pictures.
    fn pictures(&mut self, ui: &mut Ui) {
        const GAP: f32 = 28.0;
        const CAPTIONS: f32 = 74.0;

        let space = ui.available_size();
        let side = (space.x * 0.44)
            .min((space.y - CAPTIONS - 40.0) * 0.76)
            .max(200.0);
        let height = space.y - CAPTIONS;

        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                let width = space.x - side - GAP;
                ui.set_width(width);
                caption(
                    ui,
                    "Path of the light",
                    "cut through the middle, drag to move the screen",
                );
                self.side_view(ui, vec2(width, height));
                distances(ui, width);
            });
            ui.add_space(GAP - 2.0 * ui.spacing().item_spacing.x);
            ui.vertical(|ui| {
                ui.set_width(side);
                let kind = if self.shows_phase() {
                    "phase of the wave"
                } else {
                    "what a camera sees"
                };
                caption(ui, "On the screen", kind);
                self.screen_view(ui, side);
                self.scale(ui, side);
                ui.add_space(6.0);
                caption(ui, "Across the middle", "times the incoming light");

                let rest = ui.available_height().max(90.0);
                self.profile_view(ui, vec2(side, rest));
            });
        });
    }
}

impl eframe::App for Viewer {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.advance(ui);

        egui::Panel::left("controls")
            .exact_size(300.0)
            .resizable(false)
            .frame(Frame::new().fill(theme::PANEL).inner_margin(16.0))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.controls(ui));
            });

        // After the controls, so that the pictures never lag behind them.
        self.compute(ui.ctx());

        egui::CentralPanel::default()
            .frame(Frame::new().fill(theme::SPACE).inner_margin(20.0))
            .show(ui, |ui| self.pictures(ui));
    }
}

/// Returns the brightest value in a picture.
fn brightest(picture: &[Light]) -> f32 {
    picture.iter().copied().map(peak).fold(0.0, f32::max)
}

/// Shows the heading of a group of controls.
fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(14.0);
    ui.label(RichText::new(text).size(15.0).color(theme::STRONG));
}

/// Shows a slider below its name.
fn labelled(ui: &mut Ui, name: &str, slider: Slider<'_>) {
    let label = ui.label(RichText::new(name).color(theme::MUTED));
    ui.add(slider).labelled_by(label.id);
}

/// Shows the title of a picture with a short explanation.
fn caption(ui: &mut Ui, title: &str, text: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(15.0).color(theme::STRONG));
        ui.label(RichText::new(text).color(theme::MUTED));
    });
}

/// Shows the distances below the side view.
fn distances(ui: &mut Ui, width: f32) {
    let (response, painter) = ui.allocate_painter(vec2(width, 16.0), Sense::hover());
    let rect = response.rect;

    for tick in 0..=4_u8 {
        let share = f32::from(tick) / 4.0;
        let align = match tick {
            0 => Align2::LEFT_TOP,
            4 => Align2::RIGHT_TOP,
            _ => Align2::CENTER_TOP,
        };

        painter.text(
            pos2(rect.left() + rect.width() * share, rect.top()),
            align,
            format!("{:.1} mm", furthest() * 1e3 * f64::from(share)),
            FontId::proportional(11.0),
            theme::MUTED,
        );
    }
}

/// Shows a strip of colours with labels at the start, the middle and the end.
fn scale_bar(ui: &mut Ui, width: f32, labels: [&str; 3], colour: impl Fn(f32) -> Color32) {
    let (response, painter) = ui.allocate_painter(vec2(width, 26.0), Sense::hover());
    let rect = response.rect;
    strip(
        &painter,
        Rect::from_min_size(rect.min, vec2(rect.width(), 8.0)),
        colour,
    );

    let aligns = [
        Align2::LEFT_BOTTOM,
        Align2::CENTER_BOTTOM,
        Align2::RIGHT_BOTTOM,
    ];
    let anchors = [rect.left(), rect.center().x, rect.right()];

    for ((label, align), x) in labels.into_iter().zip(aligns).zip(anchors) {
        let anchor = pos2(x, rect.bottom());
        painter.text(
            anchor,
            align,
            label,
            FontId::proportional(11.0),
            theme::MUTED,
        );
    }
}

/// Shows the visible spectrum with a marker.
fn spectrum(ui: &mut Ui, marked: Option<f64>) {
    let (response, painter) = ui.allocate_painter(vec2(ui.available_width(), 14.0), Sense::hover());
    let rect = response.rect;
    let (start, end) = (*WAVELENGTHS.start(), *WAVELENGTHS.end());

    strip(&painter, rect.shrink2(vec2(0.0, 3.0)), |share| {
        let light = spectral((start + (end - start) * f64::from(share)) as f32);
        Exposure {
            brightest: 2.6,
            lift: 0.5,
        }
        .develop(light)
    });

    if let Some(nm) = marked {
        let x = rect.left() + rect.width() * ((nm - start) / (end - start)) as f32;
        painter.vline(x, rect.y_range(), Stroke::new(2.0, theme::STRONG));
    }
}

/// Fills `rect` with colours from left to right.
fn strip(painter: &egui::Painter, rect: Rect, colour: impl Fn(f32) -> Color32) {
    const PARTS: u16 = 128;

    let mut mesh = egui::Mesh::default();
    for part in 0..=PARTS {
        let share = f32::from(part) / f32::from(PARTS);
        let x = rect.left() + rect.width() * share;
        mesh.colored_vertex(pos2(x, rect.top()), colour(share));
        mesh.colored_vertex(pos2(x, rect.bottom()), colour(share));
    }

    for part in 1..=u32::from(PARTS) {
        let corner = 2 * part;
        mesh.add_triangle(corner - 2, corner - 1, corner);
        mesh.add_triangle(corner - 1, corner, corner + 1);
    }

    painter.add(egui::Shape::mesh(mesh));
}
