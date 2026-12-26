//! Card images, decoded in the background. The screen asks for what it needs every frame,
//! so workers always do what is visible now and skip what has been scrolled past.

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};

use crate::{cards::Face, scryfall};
use eframe::egui::{
    ColorImage, Context, TextureFilter, TextureHandle, TextureId, TextureOptions, Vec2,
};

/// Image path, whether it is the full size rather than half, and the first and last percent of its
/// height to show.
type Key = (String, bool, (u32, u32));
const WHOLE: (u32, u32) = (0, 100);
const HALF: (u32, u32) = (336, 468);
/// About 1 MB of graphics memory each, or 3 MB at full size.
const KEEP: usize = 250;
/// Before trying again to get a picture that failed.
const PAUSE: Duration = Duration::from_secs(15);

/// Artwork that still has a strip of the printed card above or below it, and what to keep.
/// shortcut: found by eye in the December 2026 cards, look again when new sets are added.
#[rustfmt::skip]
const STRIPS: [(&str, u32, u32); 22] = [
    ("07ab720d-40fc-4315-bc8d-c7073cea588b", 0, 78), // Unwavering Initiate
    ("7365ffff-b171-4275-9fdb-e622f8456858", 0, 78), // Honored Hydra
    ("01b55966-0910-484d-9b2b-0a59233c44c4", 0, 78), // Darkstar Augur
    ("7cdd8679-93a7-4e58-a6f3-b48897697e89", 0, 78), // Pawpatch Recruit
    ("60ca146d-4e88-4e87-a775-9cfbc9e6b9f2", 0, 78), // City's Blessing // Elemental
    ("0886657d-afb0-4f1f-9af7-960724793077", 0, 78), // Radiation
    ("91613970-c25c-4959-b5b0-b6e2a7657634", 0, 78), // Map
    ("1df4f7a8-590a-4d90-b163-49ac88a915b6", 0, 78), // Vizier of Many Faces
    ("b1776802-c1d7-4d4d-926f-ab3748942b62", 0, 78), // Council of Reeds
    ("20f22bef-e00f-461b-a75b-c5ad49865044", 0, 78), // Dinosaur
    ("3b3d0482-c747-4eca-947b-9af1a2cc9b29", 0, 78), // Osgood, Operation Double
    ("398fbcd8-fac7-4396-9c69-5c72695121a9", 0, 78), // Human Citizen
    ("f67d6b6d-c57e-431f-ae80-a9658d628827", 0, 78), // Illusion Villain
    ("bcf0514e-63b3-4695-93ae-527524d48c25", 0, 85), // Rowan Kenrith
    ("406a3ae5-f57e-40ff-8eac-a01781f2329f", 0, 85), // Will Kenrith
    ("54820d80-f32e-4e2f-a0e2-4db781444217", 8, 100), // Stella Lee, Wild Card
    ("3e2c6447-e599-4b89-8a34-e46aa306a3f7", 8, 100), // Talon Gates of Madara
    ("dcf7a304-4a45-42ed-9b1e-d36ae1963b66", 8, 100), // Kibo, Uktabi Prince
    ("bd5cc052-7175-4bb8-a52c-f1fb80cb731a", 8, 100), // Nuka-Cola Vending Machine
    ("e9c3a74f-6b39-42f6-a144-592f83846d9b", 8, 100), // Pirated Copy
    ("5065ae25-c96e-489b-aea9-d077c2df513d", 8, 100), // T-45 Power Armor
    ("6f8fca40-1f5c-4f93-8c02-b697fa592c11", 8, 100), // Vogar, Necropolis Tyrant
];

/// The part of the artwork file that is artwork.
fn clean(face: &Face) -> (u32, u32) {
    let kind = &face.type_line;
    if kind.contains("Saga") && kind.contains("Creature") {
        return (14, 88); // printed with text above the picture and the type below it
    }
    if kind.contains("Attraction") {
        return (6, 100);
    }
    let strip = STRIPS.iter().find(|(id, ..)| face.image.contains(id));
    strip.map_or(WHOLE, |&(_, top, bottom)| (top, bottom))
}

#[derive(Default)]
struct Jobs {
    wanted: Vec<Key>,
    working: HashSet<Key>,
}

pub struct Images {
    ctx: Context,
    ready: HashMap<Key, (TextureHandle, u64)>,
    failed: HashMap<Key, Instant>,
    wanted: Vec<Key>,
    frame: u64,
    jobs: Arc<(Mutex<Jobs>, Condvar)>,
    done: mpsc::Receiver<(Key, Option<ColorImage>)>,
}

fn decode(path: PathBuf, full: bool, (top, bottom): (u32, u32)) -> Option<ColorImage> {
    let mut picture = image::open(path).ok()?;
    if (top, bottom) != WHOLE {
        let (width, height) = (picture.width(), picture.height());
        picture = picture.crop_imm(0, height * top / 100, width, height * (bottom - top) / 100);
    }
    if !full {
        picture = picture.thumbnail_exact(HALF.0, HALF.1);
    }
    let rgb = picture.into_rgb8();
    Some(ColorImage::from_rgb(
        [rgb.width() as usize, rgb.height() as usize],
        &rgb,
    ))
}

impl Images {
    pub fn new(folder: PathBuf, ctx: Context) -> Self {
        let jobs = Arc::new((Mutex::new(Jobs::default()), Condvar::new()));
        let (send, done) = mpsc::channel();
        // More than decoding needs, because some are waiting for a download.
        for _ in 0..6 {
            let (jobs, send, ctx, folder) =
                (Arc::clone(&jobs), send.clone(), ctx.clone(), folder.clone());
            thread::spawn(move || {
                loop {
                    let mut queue = jobs.0.lock().unwrap();
                    let key = loop {
                        match queue.wanted.pop() {
                            Some(key) => break key,
                            None => queue = jobs.1.wait(queue).unwrap(),
                        }
                    };
                    queue.working.insert(key.clone());
                    drop(queue);
                    let picture = scryfall::picture(&folder, &key.0)
                        .ok()
                        .and_then(|()| decode(folder.join(&key.0), key.1, key.2));
                    if send.send((key, picture)).is_err() {
                        return; // the app has closed
                    }
                    ctx.request_repaint();
                }
            });
        }
        Self {
            ctx,
            ready: HashMap::new(),
            failed: HashMap::new(),
            wanted: Vec::new(),
            frame: 0,
            jobs,
            done,
        }
    }

    /// The image and its size if it is ready. If not, it loads and the screen repaints by itself.
    pub fn get(&mut self, path: &str, full: bool) -> Option<(TextureId, Vec2)> {
        self.part(path, full, WHOLE)
    }

    fn part(&mut self, path: &str, full: bool, rows: (u32, u32)) -> Option<(TextureId, Vec2)> {
        let key = (path.to_string(), full, rows);
        if let Some((texture, used)) = self.ready.get_mut(&key) {
            *used = self.frame;
            return Some((texture.id(), texture.resolution_vec2()));
        }
        if self.failed.get(&key).is_none_or(|at| at.elapsed() > PAUSE) {
            self.wanted.push(key);
        }
        // Show the half-size one, if we have it, while the full one loads.
        let half = self
            .ready
            .get(&(path.to_string(), false, rows))
            .filter(|_| full)?;
        Some((half.0.id(), half.0.resolution_vec2()))
    }

    /// The artwork alone, without the printed card around it.
    pub fn art(&mut self, face: &Face) -> Option<(TextureId, Vec2)> {
        self.part(
            &face.image.replacen("images/", "art/", 1),
            true,
            clean(face),
        )
    }

    /// Call once at the end of every frame.
    pub fn end_frame(&mut self) {
        let mut jobs = self.jobs.0.lock().unwrap();
        for (key, picture) in self.done.try_iter() {
            jobs.working.remove(&key);
            let options = TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear));
            if let Some(picture) = picture {
                let texture = self.ctx.load_texture(&key.0, picture, options);
                self.failed.remove(&key);
                self.ready.insert(key, (texture, self.frame));
                self.ctx.request_repaint();
            } else {
                self.failed.insert(key, Instant::now());
                self.ctx.request_repaint_after(PAUSE);
            }
        }
        jobs.wanted = std::mem::take(&mut self.wanted);
        jobs.wanted.reverse(); // workers take from the end
        let Jobs { wanted, working } = &mut *jobs;
        wanted.retain(|key| !working.contains(key) && !self.ready.contains_key(key));
        drop(jobs);
        self.jobs.1.notify_all();

        if self.ready.len() > KEEP {
            let mut ages: Vec<u64> = self.ready.values().map(|(_, used)| *used).collect();
            ages.sort_unstable_by(|a, b| b.cmp(a));
            let oldest = ages[KEEP].min(self.frame.saturating_sub(1)); // never drop what is on screen
            self.ready.retain(|_, (_, used)| *used > oldest);
        }
        self.frame += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::sample;

    #[test]
    fn printed_strips_are_left_out_of_the_art() {
        let rows = |kind: &str, image: &str| {
            let mut card = sample("Card", kind, "U");
            card.faces[0].image = image.into();
            clean(&card.faces[0])
        };
        assert_eq!(rows("Enchantment Creature — Saga Elemental", ""), (14, 88));
        assert_eq!(rows("Enchantment — Saga", ""), WHOLE);
        assert_eq!(
            rows("Artifact", &format!("images/x/{}.jpg", STRIPS[0].0)),
            (0, 78)
        );
        assert!(
            STRIPS
                .iter()
                .all(|(_, top, bottom)| top < bottom && *bottom <= 100)
        );
    }
}
