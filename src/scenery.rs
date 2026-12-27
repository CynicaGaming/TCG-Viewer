//! The arenas. `tools/arenas` makes their pictures, in layers from the sky to the leaves in front of
//! the eye, and the shaders in `scenery/` put them together, light them and move them.

use std::sync::{Arc, Mutex, OnceLock};

use eframe::{
    egui::{
        self, Color32, ColorImage, Context, PaintCallback, Rect, TextureFilter, TextureHandle,
        TextureId, TextureOptions, TextureWrapMode, Ui, Vec2, pos2, vec2,
    },
    egui_glow::{CallbackFn, Painter, ShaderVersion},
    glow::{self, HasContext},
};

/// Covers the whole area with one triangle, counting down from the top like the pictures do.
const CORNERS: &str = "
out vec2 place;
void main() {
    vec2 corner = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    place = vec2(corner.x, 1.0 - corner.y);
    gl_Position = vec4(corner * 2.0 - 1.0, 0.0, 1.0);
}";
const COMMON: &str = include_str!("scenery/common.glsl");
const LAMPS: &str = include_str!("../data/arenas/lamps.glsl");

/// What the shaders call the pictures, in the order of `Pictures`, and random numbers.
const NAMES: [&str; 16] = [
    "sky",
    "far",
    "mid",
    "world_fire",
    "ground",
    "ground_fire",
    "shape",
    "kind",
    "way",
    "near",
    "near_fire",
    "near_shape",
    "front",
    "mirror",
    "slab",
    "grain",
];
type Pictures = [&'static [u8]; 15];
macro_rules! arena {
    ($name:literal) => {
        arena!($name: "sky.webp", "far.webp", "mid.webp", "world-fire.webp", "ground.webp",
            "ground-fire.webp", "shape.jpg", "kind.jpg", "way.jpg", "near.webp", "near-fire.webp",
            "near-shape.jpg", "front.webp", "mirror.webp", "slab.webp")
    };
    ($name:literal: $($file:literal),*) => {
        [$(include_bytes!(concat!("../data/arenas/", $name, "/", $file))),*]
    };
}
/// In the order of `SCENES`, after "None".
const ARENAS: [Pictures; 5] = [
    arena!("plains"),
    arena!("island"),
    arena!("swamp"),
    arena!("mountain"),
    arena!("forest"),
];
/// How many small things are in the air at most, as `drift.vert.glsl` numbers them.
const DRIFTING: i32 = 2600 + 27;
/// How often the picture is halved to spread its light.
const LEVELS: usize = 6;

/// Made in the first frame. Nothing if this computer can't.
static STUDIO: OnceLock<Option<Mutex<Studio>>> = OnceLock::new();

/// A picture to draw into.
#[derive(Clone, Copy)]
struct Canvas {
    texture: glow::Texture,
    frame: glow::Framebuffer,
    size: [i32; 2],
}

struct Studio {
    scene: glow::Program,
    drift: glow::Program,
    blur: glow::Program,
    last: glow::Program,
    corners: glow::VertexArray,
    /// The scene, its halves, and the shafts of light. They follow the size of the window.
    canvases: Vec<Canvas>,
}

pub struct Scenery {
    scene: usize,
    textures: [TextureHandle; 16],
    /// Follows the pointer softly.
    gaze: Vec2,
    time: f32,
    /// How long frames take of late, and how finely the arena is drawn because of it.
    pace: f32,
    fine: f32,
}

/// Decodes a picture, no larger than the graphics card can take.
fn decode(file: &[u8], largest: u32) -> ColorImage {
    let mut picture = image::load_from_memory(file)
        .expect("a valid picture")
        .into_rgba8();
    if picture.width().max(picture.height()) > largest {
        picture = image::DynamicImage::from(picture)
            .thumbnail(largest, largest)
            .into_rgba8();
    }
    let size = [picture.width() as usize, picture.height() as usize];
    // Not multiplied by the last number, because the shaders do that in linear light.
    let pixels = picture
        .pixels()
        .map(|p| Color32::from_rgba_premultiplied(p[0], p[1], p[2], p[3]))
        .collect();
    ColorImage::new(size, pixels)
}

impl Scenery {
    pub fn new(ctx: &Context, scene: usize) -> Self {
        let smooth = TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear));
        let largest = ctx.input(|i| i.max_texture_side) as u32;
        let mut images = std::thread::scope(|scope| {
            ARENAS[scene - 1]
                .map(|file| scope.spawn(move || decode(file, largest)))
                .map(|thread| Some(thread.join().expect("a valid picture")))
        });
        let numbers = std::iter::repeat_with(|| {
            let [r, g, b, a] = fastrand::u32(..).to_le_bytes();
            Color32::from_rgba_premultiplied(r, g, b, a)
        });
        let numbers = ColorImage::new([256, 256], numbers.take(256 * 256).collect());
        let repeat = TextureOptions {
            wrap_mode: TextureWrapMode::Repeat,
            ..TextureOptions::LINEAR
        };
        let mut numbers = Some(numbers);
        let textures = std::array::from_fn(|i| {
            let (image, options) = match NAMES[i] {
                "grain" => (numbers.take(), repeat),
                "slab" => (
                    images[i].take(),
                    TextureOptions {
                        wrap_mode: TextureWrapMode::MirroredRepeat,
                        ..smooth
                    },
                ),
                _ => (images[i].take(), smooth),
            };
            ctx.load_texture(NAMES[i], image.expect("used once"), options)
        });
        Self {
            scene,
            textures,
            gaze: Vec2::ZERO,
            time: 0.0,
            pace: 0.0,
            fine: 1.0,
        }
    }

    /// Fills the area with the part of the pictures in `view`. Piles of cards lie in the `zones`.
    pub fn paint(&mut self, ui: &Ui, area: Rect, view: Rect, moving: bool, zones: &[Rect]) {
        if matches!(STUDIO.get(), Some(None)) {
            ui.painter().rect_filled(area, 0.0, crate::MAT);
            return;
        }
        if STUDIO.get().is_none() {
            ui.ctx().request_repaint();
        }
        let on_picture = |pos: egui::Pos2| view.min + (pos - area.min) / area.size() * view.size();
        let pointer = ui.ctx().pointer_latest_pos().map(on_picture);
        // Still while another app is in use.
        if moving && ui.input(|i| i.focused) {
            let passed = ui.input(|i| i.stable_dt).min(0.1);
            self.time += passed;
            let wanted = pointer.map_or(Vec2::ZERO, |p| (p - pos2(0.5, 0.5)) * 2.0);
            self.gaze += (wanted - self.gaze) * (1.0 - (-passed * 2.5).exp());
            // A graphics card that can't keep up draws the arena less finely. The cards stay sharp.
            self.pace += (passed - self.pace) * 0.02;
            if self.pace > 1.0 / 28.0 && self.fine > 0.5 {
                self.fine = (self.fine * 0.84).max(0.5);
                self.pace = 0.0;
            }
            ui.ctx().request_repaint_after_secs(1.0 / 60.0);
        }
        let mut places = [0.0; 64];
        let count = zones.len().min(16);
        for (place, zone) in places.chunks_mut(4).zip(zones) {
            let corner = (zone.min - area.min) / area.size();
            let size = zone.size() / area.size();
            place.copy_from_slice(&[corner.x, corner.y, size.x, size.y]);
        }
        let look = Look {
            scene: self.scene as i32 - 1,
            view: [view.min.x, view.min.y, view.width(), view.height()],
            gaze: self.gaze,
            time: self.time,
            moving,
            points: area.size(),
            places,
            count: count as i32,
            fine: self.fine,
        };
        let textures = self.textures.each_ref().map(TextureHandle::id);
        let draw = move |info: egui::PaintCallbackInfo, painter: &Painter| {
            let studio = STUDIO.get_or_init(|| {
                Studio::new(painter.gl())
                    .inspect_err(|problem| eprintln!("scenery: {problem}"))
                    .ok()
                    .map(Mutex::new)
            });
            if let Some(studio) = studio {
                let mut studio = studio.lock().unwrap_or_else(|broken| broken.into_inner());
                studio.draw(painter, &look, textures, &info.viewport_in_pixels());
            }
        };
        ui.painter().add(PaintCallback {
            rect: area,
            callback: Arc::new(CallbackFn::new(draw)),
        });
    }
}

/// The shadow a card throws, and its thin edge that catches the light of the arena. Both lie outside
/// the card, because its picture may not be changed.
pub fn lay(painter: &egui::Painter, card: Rect, angle: f32, scene: usize, lifted: bool) {
    // The color of shadows, of the sun at the upper left, and of what glows at the sides.
    let [dark, sun, side] = [
        [[34, 22, 8], [255, 226, 160], [120, 96, 50]],
        [[4, 16, 30], [214, 236, 246], [40, 110, 130]],
        [[6, 10, 8], [120, 146, 118], [70, 110, 44]],
        [[20, 5, 3], [150, 128, 140], [255, 112, 30]],
        [[6, 14, 5], [226, 236, 150], [60, 120, 50]],
    ][scene - 1];
    let height = card.width().max(card.height());
    let rise = if lifted { 0.13 } else { 0.028 };
    for (far, soft, strong) in [(rise, rise * 2.6, 130), (0.004, 0.035, 150)] {
        let [r, g, b] = dark;
        let shape = egui::Shadow {
            offset: [(height * far * 0.7) as i8, (height * far) as i8],
            blur: (height * soft).min(250.0) as u8,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(r, g, b, strong),
        };
        let radius = card.width() * 0.047;
        painter.add(shape.as_shape(card, radius).with_angle(angle));
    }

    let edge = (card.width() * 0.011).clamp(0.8, 2.4);
    let mut outline = Vec::new();
    egui::epaint::tessellator::path::rounded_rectangle(
        &mut outline,
        egui::epaint::RoundedRect::new(card.expand(edge), card.width() * 0.047 + edge),
    );
    let turn = egui::emath::Rot2::from_angle(angle);
    let screen = painter.ctx().content_rect();
    let across = (card.center().x - screen.center().x) / screen.width() * 2.0;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(card.center(), Color32::BLACK);
    for pos in &outline {
        let out = turn * (*pos - card.center());
        let facing = (out / (card.size() / 2.0).length()).normalized();
        let sunny = (-facing.dot(vec2(0.66, 0.75))).max(0.0);
        let near = (facing.x * across).max(0.0) + 0.15;
        let part = |i: usize| {
            (12.0 + sun[i] as f32 * sunny * 0.8 + side[i] as f32 * near).min(255.0) as u8
        };
        mesh.colored_vertex(
            card.center() + out,
            Color32::from_rgb(part(0), part(1), part(2)),
        );
    }
    let count = outline.len() as u32;
    for i in 0..count {
        mesh.add_triangle(0, i + 1, (i + 1) % count + 1);
    }
    painter.add(mesh);
}

/// What the shaders need to know in a frame.
struct Look {
    scene: i32,
    view: [f32; 4],
    gaze: Vec2,
    time: f32,
    moving: bool,
    points: Vec2,
    places: [f32; 64],
    count: i32,
    fine: f32,
}

// SAFETY of all of these: plain OpenGL calls in the frame of the context that egui has made
// current. egui sets its own state again after a callback.
impl Studio {
    fn new(gl: &glow::Context) -> Result<Self, String> {
        let drops = include_str!("scenery/drift.vert.glsl");
        let scene = LAMPS.to_owned() + include_str!("scenery/scene.glsl");
        Ok(Self {
            scene: compile(gl, CORNERS, &scene)?,
            drift: compile(
                gl,
                &(COMMON.to_owned() + drops),
                include_str!("scenery/drift.glsl"),
            )?,
            blur: compile(gl, CORNERS, include_str!("scenery/blur.glsl"))?,
            last: compile(gl, CORNERS, include_str!("scenery/final.glsl"))?,
            corners: unsafe { gl.create_vertex_array()? },
            canvases: Vec::new(),
        })
    }

    /// Makes the canvases again when the size is another one.
    fn fit(&mut self, gl: &glow::Context, size: [i32; 2]) -> Result<(), String> {
        if self.canvases.first().is_some_and(|c| c.size == size) {
            return Ok(());
        }
        unsafe {
            for canvas in self.canvases.drain(..) {
                gl.delete_framebuffer(canvas.frame);
                gl.delete_texture(canvas.texture);
            }
            let half = |level: usize| size.map(|side| (side >> level).max(1));
            for size in (0..=LEVELS).chain([1]).map(half) {
                self.canvases.push(canvas(gl, size)?);
            }
        }
        Ok(())
    }

    fn draw(
        &mut self,
        painter: &Painter,
        look: &Look,
        textures: [TextureId; 16],
        port: &egui::epaint::ViewportInPixels,
    ) {
        let gl = painter.gl();
        let size = [port.width_px, port.height_px]
            .map(|side| ((side as f32 * look.fine).round() as i32).max(8));
        if let Err(problem) = self.fit(gl, size) {
            eprintln!("scenery: {problem}");
            return;
        }
        let [whole, halves @ .., shafts] = &self.canvases[..] else {
            return;
        };
        let grain = painter.texture(textures[15]);
        unsafe {
            gl.bind_vertex_array(Some(self.corners));
            gl.disable(glow::BLEND);
            gl.disable(glow::SCISSOR_TEST);
            let onto = |canvas: &Canvas| {
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(canvas.frame));
                gl.viewport(0, 0, canvas.size[0], canvas.size[1]);
            };
            let bind = |program, unit: u32, name: &str, texture| {
                gl.active_texture(glow::TEXTURE0 + unit);
                gl.bind_texture(glow::TEXTURE_2D, texture);
                gl.uniform_1_i32(gl.get_uniform_location(program, name).as_ref(), unit as i32);
            };

            // The arena itself, and what is in the air.
            onto(whole);
            look.tell(gl, self.scene);
            for (i, name) in NAMES.iter().enumerate() {
                bind(self.scene, i as u32, name, painter.texture(textures[i]));
            }
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            look.tell(gl, self.drift);
            bind(self.drift, 0, "kind", painter.texture(textures[7]));
            bind(self.drift, 1, "grain", grain);
            gl.enable(glow::BLEND);
            // The alpha says how much of the sky is in view, so it stays.
            gl.blend_func_separate(glow::ONE, glow::ONE_MINUS_SRC_ALPHA, glow::ZERO, glow::ONE);
            gl.draw_arrays_instanced(glow::TRIANGLE_STRIP, 0, 4, DRIFTING);
            gl.disable(glow::BLEND);

            // Its light spreads through ever smaller halves and back.
            look.tell(gl, self.blur);
            bind(self.blur, 1, "grain", grain);
            let blur = |from: &Canvas, to: &Canvas, stage: i32| {
                onto(to);
                bind(self.blur, 0, "from", Some(from.texture));
                let at = |name| gl.get_uniform_location(self.blur, name);
                gl.uniform_1_i32(at("stage").as_ref(), stage);
                let [w, h] = from.size.map(|side| 1.0 / side as f32);
                gl.uniform_2_f32(at("pixel").as_ref(), w, h);
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
            };
            for i in 0..LEVELS {
                blur(&self.canvases[i], &self.canvases[i + 1], 0);
            }
            blur(&halves[1], shafts, 2);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE);
            for pair in halves.windows(2).rev() {
                blur(&pair[1], &pair[0], 1);
            }
            gl.disable(glow::BLEND);

            gl.bind_framebuffer(glow::FRAMEBUFFER, painter.intermediate_fbo());
            gl.viewport(
                port.left_px,
                port.from_bottom_px,
                port.width_px,
                port.height_px,
            );
            gl.enable(glow::SCISSOR_TEST);
            look.tell(gl, self.last);
            bind(self.last, 0, "lit", Some(whole.texture));
            bind(self.last, 1, "bloom", Some(halves[0].texture));
            bind(self.last, 2, "shafts", Some(shafts.texture));
            bind(self.last, 3, "grain", grain);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_vertex_array(None);
        }
    }
}

impl Look {
    /// Turns to a program and hands it the numbers. It skips the ones it has no use for.
    unsafe fn tell(&self, gl: &glow::Context, program: glow::Program) {
        unsafe {
            gl.use_program(Some(program));
            let at = |name: &str| gl.get_uniform_location(program, name);
            gl.uniform_4_f32_slice(at("view").as_ref(), &self.view);
            gl.uniform_2_f32(at("gaze").as_ref(), self.gaze.x, self.gaze.y);
            gl.uniform_2_f32(at("points").as_ref(), self.points.x, self.points.y);
            gl.uniform_1_f32(at("time").as_ref(), self.time);
            gl.uniform_1_f32(at("moving").as_ref(), self.moving as u8 as f32);
            gl.uniform_1_i32(at("scene").as_ref(), self.scene);
            gl.uniform_4_f32_slice(at("zones").as_ref(), &self.places);
            gl.uniform_1_i32(at("zone_count").as_ref(), self.count);
        }
    }
}

fn compile(gl: &glow::Context, vertex: &str, fragment: &str) -> Result<glow::Program, String> {
    let version = ShaderVersion::get(gl);
    if !version.is_new_shader_interface() {
        return Err("too old".into());
    }
    let head = format!(
        "{}\nprecision highp float;\nprecision highp int;\n",
        version.version_declaration()
    );
    unsafe {
        let program = gl.create_program()?;
        for (kind, common, text) in [
            (glow::VERTEX_SHADER, "", vertex),
            (glow::FRAGMENT_SHADER, COMMON, fragment),
        ] {
            let shader = gl.create_shader(kind)?;
            gl.shader_source(shader, &format!("{head}{common}{text}"));
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                return Err(gl.get_shader_info_log(shader));
            }
            gl.attach_shader(program, shader);
            gl.delete_shader(shader); // once the program no longer needs it
        }
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            return Err(gl.get_program_info_log(program));
        }
        Ok(program)
    }
}

/// An empty picture whose light can be brighter than white.
unsafe fn canvas(gl: &glow::Context, size: [i32; 2]) -> Result<Canvas, String> {
    unsafe {
        let texture = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        let set = |name, value: u32| gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
        set(glow::TEXTURE_MIN_FILTER, glow::LINEAR);
        set(glow::TEXTURE_MAG_FILTER, glow::LINEAR);
        set(glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE);
        set(glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE);
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA16F as i32,
            size[0],
            size[1],
            0,
            glow::RGBA,
            glow::HALF_FLOAT,
            glow::PixelUnpackData::Slice(None),
        );
        let frame = gl.create_framebuffer()?;
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(frame));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(texture),
            0,
        );
        match gl.check_framebuffer_status(glow::FRAMEBUFFER) {
            glow::FRAMEBUFFER_COMPLETE => Ok(Canvas {
                texture,
                frame,
                size,
            }),
            problem => Err(format!("can't draw into a picture: {problem:#x}")),
        }
    }
}

/// The size of the pictures of an arena.
pub const SIZE: Vec2 = vec2(3840.0, 2160.0);
/// The part of a picture that is calm ground: its far edge, and how far in from both sides it begins.
const FLOOR_TOP: f32 = 0.27;
const FLOOR_SIDE: f32 = 0.10;

/// The part of the pictures to show, so that the ground begins `header` below the top of the area.
/// It can be squeezed a little, which keeps the scenery at the sides in view. In a very wide window
/// the foreground goes.
pub fn view(area: Rect, header: f32) -> Rect {
    let wide = area.aspect_ratio() / SIZE.x * SIZE.y;
    let above = header / area.height();
    let width = (wide / 0.84).min(1.0);
    let height = (1.0 - FLOOR_TOP) / (1.0 - above) / wide.max(1.0);
    Rect::from_min_size(
        pos2((1.0 - width) / 2.0, FLOOR_TOP - height * above),
        vec2(width, height),
    )
}

/// From where to where the ground reaches on the screen.
pub fn floor(area: Rect, header: f32) -> egui::Rangef {
    let view = view(area, header);
    let inset = (FLOOR_SIDE - view.min.x) / view.width() * area.width();
    area.x_range().shrink(inset.max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ground_begins_below_the_header() {
        for size in [
            vec2(1020.0, 800.0),
            vec2(1920.0, 1080.0),
            vec2(3440.0, 1440.0),
        ] {
            let area = Rect::from_min_size(pos2(0.0, 0.0), size);
            let view = view(area, 100.0);
            assert!(view.min.x >= 0.0 && view.min.y >= 0.0 && view.max.y <= 1.0001);
            let top = (FLOOR_TOP - view.min.y) / view.height() * size.y;
            assert!((top - 100.0).abs() < 0.1);
            let floor = floor(area, 100.0);
            assert!(floor.min >= 0.0 && floor.span() > size.x * 0.75);
        }
    }

    #[test]
    fn every_arena_has_its_pictures() {
        assert_eq!(ARENAS.len() + 1, crate::settings::SCENES.len());
        for pictures in ARENAS {
            for (file, name) in pictures.iter().zip(NAMES) {
                let size = decode(file, u32::MAX).resolution();
                let wide = size[0] as f32 / size[1] as f32;
                match name {
                    "sky" | "far" | "mid" | "world_fire" => {
                        assert!((wide - 16.0 / 9.0 / 0.20).abs() < 0.05, "{name}")
                    }
                    "ground" | "near" => assert_eq!(size, [SIZE.x as usize, SIZE.y as usize]),
                    "slab" => assert_eq!(size[0], size[1]),
                    _ => assert!((wide - 16.0 / 9.0).abs() < 0.01, "{name}"),
                }
            }
        }
    }
}
