use super::*;
use std::time::SystemTime;

impl Job<(Loaded, u64, SystemTime)> {
    pub(in crate::viewer) fn native_text(
        path: PathBuf,
        ctx: egui::Context,
    ) -> Result<Self, String> {
        spawn(ctx, move || {
            use std::hash::{Hash, Hasher};
            let kind = Kind::of_document(&path);
            let text = if kind == Kind::Markdown {
                read_markdown(&path)?
            } else {
                read_text(&path)?
            };
            let observed = SystemTime::now();
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            text.hash(&mut hash);
            let markdown = if kind == Kind::Markdown {
                Some(super::super::markdown::MarkdownDocument::parse(&text)?)
            } else {
                None
            };
            let code = if kind == Kind::Code {
                Some(super::super::code::CodeDocument::parse(&path, &text))
            } else {
                None
            };
            Ok((
                Loaded {
                    text,
                    markdown,
                    code,
                    diff: None,
                },
                hash.finish(),
                observed,
            ))
        })
    }
}

impl Job<(Picture, u64, SystemTime)> {
    pub(in crate::viewer) fn native_image(
        path: PathBuf,
        max_side: usize,
        ctx: egui::Context,
    ) -> Result<Self, String> {
        spawn(ctx, move || {
            use std::hash::{Hash, Hasher};
            let picture = decode_image(&path, max_side, None)?;
            let observed = SystemTime::now();
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            picture.original.width().hash(&mut hash);
            picture.original.height().hash(&mut hash);
            picture.original.as_raw().hash(&mut hash);
            Ok((picture, hash.finish(), observed))
        })
    }
}
