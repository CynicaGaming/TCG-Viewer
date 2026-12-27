//! The lands around the table. The graphics card lights and moves them, with `scenery.glsl`.

use std::sync::{Arc, OnceLock};

use eframe::{
    egui::{
        self, Context, PaintCallback, Rect, TextureFilter, TextureHandle, TextureId,
        TextureOptions, TextureWrapMode, Ui, Vec2, pos2, vec2,
    },
    egui_glow::{CallbackFn, Painter, ShaderVersion},
    glow::{self, HasContext},
};

const SHADER: &str = include_str!("scenery.glsl");
/// Covers the whole area with one triangle, counting down from the top like the pictures do.
const CORNERS: &str = "
out vec2 place;
void main() {
    vec2 corner = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    place = vec2(corner.x, 1.0 - corner.y);
    gl_Position = vec4(corner * 2.0 - 1.0, 0.0, 1.0);
}";

/// The pictures of one land, as `tools/make_scenes.py` describes them.
type Pictures = [&'static [u8]; 3];
macro_rules! land {
    ($name:literal) => {
        [
            include_bytes!(concat!("../data/scenes/", $name, ".jpg")),
            include_bytes!(concat!("../data/scenes/", $name, "-relief.jpg")),
            include_bytes!(concat!("../data/scenes/", $name, "-traits.jpg")),
        ]
    };
}
/// In the order of `SCENES`, after "None".
const LANDS: [Pictures; 5] = [
    land!("plains"),
    land!("island"),
    land!("swamp"),
    land!("mountain"),
    land!("forest"),
];

struct Program {
    program: glow::Program,
    corners: glow::VertexArray,
}

/// Made in the first frame. Nothing if this computer can't, which leaves the plain picture.
static PROGRAM: OnceLock<Option<Program>> = OnceLock::new();

pub struct Scenery {
    scene: usize,
    /// Colors, relief, traits and random numbers.
    textures: [TextureHandle; 4],
    /// Follows the pointer softly.
    gaze: Vec2,
    time: f32,
}

/// Decodes a picture, no larger than the graphics card can take.
pub fn load(ctx: &Context, name: &str, file: &[u8], options: TextureOptions) -> TextureHandle {
    let mut picture = image::load_from_memory(file)
        .expect("a valid picture")
        .into_rgb8();
    let largest = ctx.input(|i| i.max_texture_side) as u32;
    if picture.width().max(picture.height()) > largest {
        picture = image::DynamicImage::from(picture)
            .thumbnail(largest, largest)
            .into_rgb8();
    }
    let size = [picture.width() as usize, picture.height() as usize];
    ctx.load_texture(name, egui::ColorImage::from_rgb(size, &picture), options)
}

impl Scenery {
    pub fn new(ctx: &Context, scene: usize) -> Self {
        let smooth = TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear));
        let [colors, relief, traits] = LANDS[scene - 1];
        let numbers: Vec<u8> = std::iter::repeat_with(|| fastrand::u8(..))
            .take(256 * 256 * 4)
            .collect();
        // Not multiplied by the last number, which is a random one like the others.
        let numbers = numbers
            .chunks(4)
            .map(|n| egui::Color32::from_rgba_premultiplied(n[0], n[1], n[2], n[3]))
            .collect();
        let numbers = egui::ColorImage::new([256, 256], numbers);
        let repeat = TextureOptions {
            wrap_mode: TextureWrapMode::Repeat,
            ..TextureOptions::LINEAR
        };
        Self {
            scene,
            textures: [
                load(ctx, "colors", colors, smooth),
                load(ctx, "relief", relief, smooth),
                load(ctx, "traits", traits, smooth),
                ctx.load_texture("grain", numbers, repeat),
            ],
            gaze: Vec2::ZERO,
            time: 0.0,
        }
    }

    /// Fills the area with the part of the pictures in `view`.
    pub fn paint(&mut self, ui: &Ui, area: Rect, view: Rect, moving: bool) {
        let [colors, ..] = &self.textures;
        if matches!(PROGRAM.get(), Some(None)) {
            ui.painter()
                .image(colors.id(), area, view, egui::Color32::WHITE);
            return;
        }
        if PROGRAM.get().is_none() {
            ui.ctx().request_repaint();
        }
        let on_picture = |pos: egui::Pos2| view.min + (pos - area.min) / area.size() * view.size();
        let pointer = ui.ctx().pointer_latest_pos().map(on_picture);
        if moving {
            let passed = ui.input(|i| i.stable_dt).min(0.1);
            self.time += passed;
            let wanted = pointer.map_or(Vec2::ZERO, |p| (p - pos2(0.5, 0.5)) * 2.0);
            self.gaze += (wanted - self.gaze) * (1.0 - (-passed * 2.5).exp());
            // Calm enough for 30 frames a second, and still while another app is in use.
            if ui.input(|i| i.focused) {
                ui.ctx().request_repaint_after_secs(1.0 / 30.0);
            }
        }
        let (scene, gaze, time) = (self.scene, self.gaze, self.time);
        let pointer = pointer.unwrap_or(pos2(-9.0, -9.0)).to_vec2();
        let textures = self.textures.each_ref().map(TextureHandle::id);
        let draw = move |_: egui::PaintCallbackInfo, painter: &Painter| {
            if let Some(made) = PROGRAM.get_or_init(|| make(painter.gl()).ok()) {
                let values = [
                    (
                        "view",
                        vec![view.min.x, view.min.y, view.width(), view.height()],
                    ),
                    ("pointer", vec![pointer.x, pointer.y]),
                    ("gaze", vec![gaze.x, gaze.y]),
                    ("time", vec![time]),
                ];
                run(painter, made, scene, textures, &values);
            }
        };
        ui.painter().add(PaintCallback {
            rect: area,
            callback: Arc::new(CallbackFn::new(draw)),
        });
    }
}

fn make(gl: &glow::Context) -> Result<Program, String> {
    let version = ShaderVersion::get(gl);
    if !version.is_new_shader_interface() {
        return Err("too old".into());
    }
    let head = format!(
        "{}\nprecision highp float;\nprecision highp int;\n",
        version.version_declaration()
    );
    // SAFETY: plain OpenGL calls in the frame of the context that egui has made current.
    unsafe {
        let program = gl.create_program()?;
        for (kind, text) in [
            (glow::VERTEX_SHADER, CORNERS),
            (glow::FRAGMENT_SHADER, SHADER),
        ] {
            let shader = gl.create_shader(kind)?;
            gl.shader_source(shader, &format!("{head}{text}"));
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                let problem = gl.get_shader_info_log(shader);
                eprintln!("scenery: {problem}");
                return Err(problem);
            }
            gl.attach_shader(program, shader);
            gl.delete_shader(shader); // once the program no longer needs it
        }
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            return Err(gl.get_program_info_log(program));
        }
        let corners = gl.create_vertex_array()?;
        Ok(Program { program, corners })
    }
}

fn run(
    painter: &Painter,
    made: &Program,
    scene: usize,
    textures: [TextureId; 4],
    values: &[(&str, Vec<f32>)],
) {
    let gl = painter.gl();
    // SAFETY: as in `make`. egui sets its own state again after this.
    unsafe {
        gl.use_program(Some(made.program));
        gl.bind_vertex_array(Some(made.corners));
        gl.disable(glow::BLEND);
        let at = |name: &str| gl.get_uniform_location(made.program, name);
        for (i, name) in ["colors", "relief", "traits", "grain"].iter().enumerate() {
            gl.active_texture(glow::TEXTURE0 + i as u32);
            gl.bind_texture(glow::TEXTURE_2D, painter.texture(textures[i]));
            gl.uniform_1_i32(at(name).as_ref(), i as i32);
        }
        gl.uniform_1_i32(at("scene").as_ref(), scene as i32);
        for (name, value) in values {
            match value[..] {
                [x] => gl.uniform_1_f32(at(name).as_ref(), x),
                [x, y] => gl.uniform_2_f32(at(name).as_ref(), x, y),
                [x, y, z, w] => gl.uniform_4_f32(at(name).as_ref(), x, y, z, w),
                _ => {}
            }
        }
        gl.draw_arrays(glow::TRIANGLES, 0, 3);
        gl.active_texture(glow::TEXTURE0);
        gl.bind_vertex_array(None);
    }
}

/// The size of the pictures of a land.
pub const SIZE: Vec2 = vec2(2560.0, 1440.0);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_land_has_its_pictures() {
        assert_eq!(LANDS.len() + 1, crate::settings::SCENES.len());
        for [colors, relief, traits] in LANDS {
            let size = |file| {
                let picture = image::load_from_memory(file).unwrap();
                (picture.width(), picture.height())
            };
            assert_eq!(size(colors), (SIZE.x as u32, SIZE.y as u32));
            assert_eq!(size(relief), size(colors));
            assert_eq!(size(traits), (SIZE.x as u32 / 2, SIZE.y as u32 / 2));
        }
    }
}
