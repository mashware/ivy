use super::super::{
    code,
    load::{Job, Kind, Loaded, Picture},
    palette::Palette,
};
use eframe::egui;
use std::{
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

#[derive(Default)]
pub(super) struct Local {
    pub path: String,
    pub source: Option<PathBuf>,
    pub digest: u64,
    pub observed: Option<SystemTime>,
    document: Option<Loaded>,
    code: code::CodeState,
    text_job: Option<(PathBuf, Job)>,
    image_job: Option<(PathBuf, Job<(Picture, u64)>)>,
    image: Option<egui::TextureHandle>,
    scale: f32,
    pub error: String,
}

impl Local {
    pub fn loading(&self) -> bool {
        self.text_job.is_some() || self.image_job.is_some()
    }
    pub fn start(&mut self, directory: &Path, ctx: &egui::Context) {
        if self.text_job.is_some() || self.image_job.is_some() {
            self.error = "A file is still loading.".into();
            return;
        }
        if self.path.trim().is_empty() {
            self.error = "Choose a local path.".into();
            return;
        }
        let path = PathBuf::from(&self.path);
        let path = if path.is_absolute() {
            path
        } else {
            directory.join(path)
        };
        let image = super::super::image::is_image(&path);
        if image {
            match Job::native_image(
                path.clone(),
                ctx.input(|input| input.max_texture_side),
                ctx.clone(),
            ) {
                Ok(job) => self.image_job = Some((path, job)),
                Err(error) => self.error = error,
            }
        } else {
            match Job::start_with_base(
                path.clone(),
                Kind::of_document(&path),
                String::new(),
                ctx.clone(),
            ) {
                Ok(job) => self.text_job = Some((path, job)),
                Err(error) => self.error = error,
            }
        }
    }
    pub fn poll(&mut self, ctx: &egui::Context) {
        if let Some((path, job)) = &self.text_job
            && let Some(result) = job.poll()
        {
            match result {
                Ok(document) => {
                    let mut hash = std::collections::hash_map::DefaultHasher::new();
                    document.text.hash(&mut hash);
                    self.digest = hash.finish();
                    self.observed = Some(SystemTime::now());
                    self.source = Some(path.clone());
                    self.document = Some(document);
                    self.image = None;
                    self.code.reset();
                    self.error.clear();
                }
                Err(error) => self.error = error,
            }
            self.text_job = None;
        }
        if let Some((path, job)) = &self.image_job
            && let Some(result) = job.poll()
        {
            match result {
                Ok((picture, digest)) => {
                    let (_, display) = picture.into_parts();
                    self.digest = digest;
                    self.observed = Some(SystemTime::now());
                    self.source = Some(path.clone());
                    self.document = None;
                    self.image = Some(ctx.load_texture(
                        format!("native-local-{:x}", self.digest),
                        display,
                        egui::TextureOptions::LINEAR,
                    ));
                    self.scale = 1.0;
                    self.error.clear();
                }
                Err(error) => self.error = error,
            }
            self.image_job = None;
        }
        if self.text_job.is_some() || self.image_job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
    pub fn show(&mut self, ui: &mut egui::Ui, theme: &crate::theme::Theme) {
        if let Some(image) = &self.image {
            ui.horizontal(|ui| {
                if ui.button("−").clicked() {
                    self.scale = (self.scale / 1.25).max(0.05);
                }
                if ui.button("+").clicked() {
                    self.scale = (self.scale * 1.25).min(8.0);
                }
            });
            egui::ScrollArea::both()
                .id_salt("native-image-scroll")
                .show(ui, |ui| {
                    ui.add(
                        egui::Image::new(image).fit_to_exact_size(image.size_vec2() * self.scale),
                    );
                });
        } else if let Some(document) = &self.document {
            if let Some(markdown) = &document.markdown {
                markdown.show(ui, true);
            }
            if let Some(code) = &document.code {
                let roles = crate::theme::Roles::of(theme);
                code::show(code, &mut self.code, ui, &Palette::of(theme, &roles));
            }
        }
    }
}
