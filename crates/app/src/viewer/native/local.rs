use super::super::{
    code,
    load::{Job, Loaded, Picture},
    palette::Palette,
};
use eframe::egui;
use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

type SnapshotJob<T> = (PathBuf, Job<(T, u64, SystemTime)>);

#[derive(Default)]
pub(super) struct Local {
    pub path: String,
    pub source: Option<PathBuf>,
    pub digest: u64,
    pub observed: Option<SystemTime>,
    document: Option<Loaded>,
    code: code::CodeState,
    text_job: Option<SnapshotJob<Loaded>>,
    image_job: Option<SnapshotJob<Picture>>,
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
            match Job::native_text(path.clone(), ctx.clone()) {
                Ok(job) => self.text_job = Some((path, job)),
                Err(error) => self.error = error,
            }
        }
    }
    pub fn poll(&mut self, ctx: &egui::Context) {
        if let Some((path, job)) = &self.text_job
            && let Some(result) = super::super::load::take(job)
        {
            match result {
                Ok((document, digest, observed)) => {
                    self.digest = digest;
                    self.observed = Some(observed);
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
            && let Some(result) = super::super::load::take(job)
        {
            match result {
                Ok((picture, digest, observed)) => {
                    let (_, display) = picture.into_parts();
                    self.digest = digest;
                    self.observed = Some(observed);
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn delayed_poll_keeps_the_worker_snapshot_and_observation_time() {
        let path = std::env::temp_dir().join(format!(
            "ivy-native-local-{}-{:?}.txt",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::write(&path, "original snapshot").unwrap();
        let ctx = egui::Context::default();
        let mut local = Local {
            path: path.to_string_lossy().into_owned(),
            ..Default::default()
        };
        local.start(&std::env::temp_dir(), &ctx);
        let deadline = Instant::now() + Duration::from_secs(5);
        let result = loop {
            if let Some(value) =
                super::super::super::load::take(&local.text_job.as_ref().unwrap().1)
            {
                break value;
            }
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        };
        let after_read = SystemTime::now();
        let expected_observed = result.as_ref().unwrap().2;
        let expected_digest = result.as_ref().unwrap().1;
        std::thread::sleep(Duration::from_millis(10));
        let (job, sender) = super::super::super::load::stalled();
        sender
            .send(result)
            .unwrap_or_else(|_| panic!("receiver dropped"));
        local.text_job.as_mut().unwrap().1 = job;
        std::fs::write(&path, "changed on disk").unwrap();
        local.poll(&ctx);
        assert_eq!(local.document.as_ref().unwrap().text, "original snapshot");
        assert_eq!(local.observed, Some(expected_observed));
        assert_eq!(local.digest, expected_digest);
        assert!(local.observed.unwrap() <= after_read);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn delayed_image_poll_preserves_worker_observation_time() {
        let path = std::env::temp_dir().join(format!(
            "ivy-native-image-{}-{:?}.png",
            std::process::id(),
            std::thread::current().id()
        ));
        image::RgbaImage::from_pixel(2, 2, image::Rgba([4, 5, 6, 255]))
            .save(&path)
            .unwrap();
        let ctx = egui::Context::default();
        let mut local = Local {
            path: path.to_string_lossy().into_owned(),
            ..Default::default()
        };
        local.start(&std::env::temp_dir(), &ctx);
        let deadline = Instant::now() + Duration::from_secs(5);
        let result = loop {
            if let Some(value) =
                super::super::super::load::take(&local.image_job.as_ref().unwrap().1)
            {
                break value;
            }
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        };
        let after_read = SystemTime::now();
        let expected_observed = result.as_ref().unwrap().2;
        let expected_digest = result.as_ref().unwrap().1;
        std::thread::sleep(Duration::from_millis(10));
        let (job, sender) = super::super::super::load::stalled();
        sender
            .send(result)
            .unwrap_or_else(|_| panic!("receiver dropped"));
        local.image_job.as_mut().unwrap().1 = job;
        image::RgbaImage::from_pixel(2, 2, image::Rgba([7, 8, 9, 255]))
            .save(&path)
            .unwrap();
        local.poll(&ctx);
        assert!(local.image.is_some());
        assert_eq!(local.observed, Some(expected_observed));
        assert_eq!(local.digest, expected_digest);
        assert!(local.observed.unwrap() <= after_read);
        std::fs::remove_file(path).unwrap();
    }
}
